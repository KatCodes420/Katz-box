mod recovery;
mod totp;

use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{
    extract::{ConnectInfo, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::IntoResponse,
    routing::post,
    Json, Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::{rngs::OsRng, RngCore};
use redis::aio::ConnectionManager;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgPool};
use std::{
    net::{IpAddr, SocketAddr},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Debug, FromRow)]
struct User {
    id: i64,
    username: String,
    email: String,
    password_hash: String,
    did: Option<String>,
    email_verified: bool,
}

#[derive(Serialize)]
struct UserResponse {
    id: i64,
    username: String,
    email: String,
    did: Option<String>,
    email_verified: bool,
}

impl From<User> for UserResponse {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            username: user.username,
            email: user.email,
            did: user.did,
            email_verified: user.email_verified,
        }
    }
}

#[derive(Deserialize)]
pub struct RegisterInput {
    username: String,
    email: String,
    password: String,
}

#[derive(Deserialize)]
pub struct LoginInput {
    email: String,
    password: String,
}

#[derive(Serialize)]
struct AuthResponse {
    user: UserResponse,
    #[serde(skip_serializing_if = "Option::is_none")]
    token: Option<String>,
    token_type: &'static str,
}

#[derive(Clone)]
pub struct AuthState {
    pub db: PgPool,
    pub redis: ConnectionManager,
}

const SESSION_COOKIE: &str = "katzbox_session";
const SESSION_MAX_AGE: i64 = 30 * 24 * 60 * 60;

fn cookie_secure() -> bool {
    std::env::var("COOKIE_SECURE")
        .map(|v| v.eq_ignore_ascii_case("true"))
        .unwrap_or(true)
}

fn session_cookie(token: &str) -> String {
    let mut value = format!(
        "{SESSION_COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={SESSION_MAX_AGE}"
    );
    if cookie_secure() {
        value.push_str("; Secure");
    }
    value
}

fn clear_session_cookie() -> String {
    let mut value = format!("{SESSION_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0");
    if cookie_secure() {
        value.push_str("; Secure");
    }
    value
}

fn auth_success(
    status: StatusCode,
    user: User,
    token: String,
    headers: &HeaderMap,
) -> axum::response::Response {
    let response_token = if headers
        .get("x-katzbox-client")
        .and_then(|v| v.to_str().ok())
        == Some("web")
    {
        None
    } else {
        Some(token.clone())
    };

    let mut response = (
        status,
        Json(AuthResponse {
            user: user.into(),
            token: response_token,
            token_type: "Bearer",
        }),
    )
        .into_response();

    if let Ok(value) = HeaderValue::from_str(&session_cookie(&token)) {
        response.headers_mut().insert(header::SET_COOKIE, value);
    }
    response
}

fn cleared_cookie_response() -> axum::response::Response {
    let mut response = StatusCode::NO_CONTENT.into_response();
    if let Ok(value) = HeaderValue::from_str(&clear_session_cookie()) {
        response.headers_mut().insert(header::SET_COOKIE, value);
    }
    response
}

fn error(status: StatusCode, message: &str) -> impl IntoResponse {
    (status, Json(serde_json::json!({ "error": message })))
}

fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

fn new_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn valid_username(value: &str) -> bool {
    (3..=24).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn valid_email(value: &str) -> bool {
    if value.is_empty() || value.len() > 254 || value.bytes().any(|b| b.is_ascii_whitespace()) {
        return false;
    }

    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };

    !local.is_empty()
        && !domain.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

fn session_token(headers: &HeaderMap) -> Option<String> {
    if let Some(value) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(token) = value.strip_prefix("Bearer ") {
            if !token.is_empty()
                && token.len() <= 128
                && token
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Some(token.to_owned());
            }
        }
    }

    let cookies = headers.get(header::COOKIE)?.to_str().ok()?;
    let token = cookies.split(';').find_map(|part| {
        let (name, value) = part.trim().split_once('=')?;
        (name == SESSION_COOKIE).then_some(value)
    })?;

    if token.is_empty()
        || token.len() > 128
        || !token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return None;
    }
    Some(token.to_owned())
}

// Redis-backed atomic sliding-window rate limiter.
const RATE_LIMIT_SCRIPT: &str = r#"
local now = tonumber(ARGV[3])
local window = tonumber(ARGV[2])
local maximum = tonumber(ARGV[1])

redis.call('ZREMRANGEBYSCORE', KEYS[1], '-inf', now - window)

local count = redis.call('ZCARD', KEYS[1])
if count >= maximum then
    return 0
end

local sequence = redis.call('INCR', KEYS[2])
local member = tostring(now) .. ':' .. tostring(sequence)

redis.call('ZADD', KEYS[1], now, member)
redis.call('PEXPIRE', KEYS[1], window)
redis.call('PEXPIRE', KEYS[2], window)

return 1
"#;

fn rate_limit_keys(ip: IpAddr, action: &str) -> (String, String) {
    let digest = Sha256::digest(ip.to_string().as_bytes());
    let ip_hash = digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();

    let prefix = format!("katzbox:ratelimit:{action}:{ip_hash}");
    (format!("{prefix}:events"), format!("{prefix}:sequence"))
}

pub(super) async fn allow_auth_attempt(
    redis: &ConnectionManager,
    ip: IpAddr,
    action: &'static str,
    maximum: usize,
    window: Duration,
) -> Result<bool, redis::RedisError> {
    let (events_key, sequence_key) = rate_limit_keys(ip, action);

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u64::MAX as u128) as u64;

    let window_ms = window.as_millis().max(1).min(u64::MAX as u128) as u64;

    let mut connection = redis.clone();

    let result: i64 = redis::Script::new(RATE_LIMIT_SCRIPT)
        .key(events_key)
        .key(sequence_key)
        .arg(maximum)
        .arg(window_ms)
        .arg(now_ms)
        .invoke_async(&mut connection)
        .await?;

    Ok(result == 1)
}

async fn enforce_auth_limit(
    redis: &ConnectionManager,
    ip: IpAddr,
    action: &'static str,
    maximum: usize,
    window: Duration,
    limit_message: &'static str,
) -> Result<(), axum::response::Response> {
    match allow_auth_attempt(redis, ip, action, maximum, window).await {
        Ok(true) => Ok(()),
        Ok(false) => Err((
            StatusCode::TOO_MANY_REQUESTS,
            Json(serde_json::json!({"error": limit_message})),
        )
            .into_response()),
        Err(err) => {
            tracing::error!("Redis authentication rate limiter failed: {err}");
            Err((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({
                    "error": "Authentication is temporarily unavailable. Try again shortly."
                })),
            )
                .into_response())
        }
    }
}

pub fn router(state: AuthState) -> Router {
    Router::new()
        .route("/v1/auth/register", post(register))
        .route("/v1/auth/login", post(login))
        .route("/v1/auth/logout", post(logout))
        .route("/v1/auth/me", axum::routing::get(me))
        .merge(recovery::router())
        .merge(totp::router())
        .with_state(state)
}

async fn register(
    State(state): State<AuthState>,
    ConnectInfo(client): ConnectInfo<SocketAddr>,
    _headers: HeaderMap,
    Json(input): Json<RegisterInput>,
) -> impl IntoResponse {
    let db = state.db.clone();
    let redis = state.redis.clone();
    if let Err(response) = enforce_auth_limit(
        &redis,
        client.ip(),
        "register",
        3,
        Duration::from_secs(60 * 60),
        "Too many registration attempts. Try again later.",
    )
    .await
    {
        return response;
    }

    let username = input.username.trim();
    let email = input.email.trim().to_lowercase();

    if !valid_username(username) {
        return error(
            StatusCode::BAD_REQUEST,
            "Username must be 3-24 characters: letters, numbers, or underscores.",
        )
        .into_response();
    }

    if !valid_email(&email) {
        return error(StatusCode::BAD_REQUEST, "Enter a valid email address.").into_response();
    }

    if !(12..=128).contains(&input.password.len()) {
        return error(
            StatusCode::BAD_REQUEST,
            "Password must be between 12 and 128 bytes.",
        )
        .into_response();
    }

    let salt = SaltString::generate(&mut OsRng);
    let password_hash = match Argon2::default().hash_password(input.password.as_bytes(), &salt) {
        Ok(hash) => hash.to_string(),
        Err(err) => {
            tracing::error!("Password hashing failed: {err}");
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not create account.",
            )
            .into_response();
        }
    };

    let mut tx = match db.begin().await {
        Ok(tx) => tx,
        Err(err) => {
            tracing::error!("Registration transaction failed: {err}");
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not create account.",
            )
            .into_response();
        }
    };

    let user = match sqlx::query_as::<_, User>(
        r#"
        INSERT INTO users (username, email, password_hash, email_verified)
        VALUES ($1, $2, $3, FALSE)
        RETURNING id, username, email, password_hash, did, email_verified
        "#,
    )
    .bind(username)
    .bind(&email)
    .bind(&password_hash)
    .fetch_one(&mut *tx)
    .await
    {
        Ok(user) => user,
        Err(sqlx::Error::Database(err)) if err.code().as_deref() == Some("23505") => {
            return error(
                StatusCode::CONFLICT,
                "Username or email is already registered.",
            )
            .into_response();
        }
        Err(err) => {
            tracing::error!("User registration failed: {err}");
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not create account.",
            )
            .into_response();
        }
    };

    if let Err(err) = tx.commit().await {
        tracing::error!("Registration commit failed: {err}");
        return error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not create account.",
        )
        .into_response();
    }

    if let Err(err) = recovery::issue_and_log(&db, user.id, "verify_email").await {
        tracing::error!("Verification link creation failed: {err}");
        return error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Account created, but the verification link could not be generated. Request another link.",
        )
        .into_response();
    }

    (
        StatusCode::ACCEPTED,
        Json(serde_json::json!({
            "message": "Account created. Check the development email output for your verification link."
        })),
    ).into_response()
}

async fn login(
    State(state): State<AuthState>,
    ConnectInfo(client): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<LoginInput>,
) -> impl IntoResponse {
    let db = state.db.clone();
    let redis = state.redis.clone();
    if let Err(response) = enforce_auth_limit(
        &redis,
        client.ip(),
        "login",
        5,
        Duration::from_secs(15 * 60),
        "Too many sign-in attempts. Try again later.",
    )
    .await
    {
        return response;
    }

    let email = input.email.trim().to_lowercase();

    let user = match sqlx::query_as::<_, User>(
        r#"
        SELECT id, username, email, password_hash, did, email_verified
        FROM users
        WHERE LOWER(email) = $1
        "#,
    )
    .bind(&email)
    .fetch_optional(&db)
    .await
    {
        Ok(Some(user)) => user,
        Ok(None) => {
            return error(StatusCode::UNAUTHORIZED, "Invalid email or password.").into_response();
        }
        Err(err) => {
            tracing::error!("Login query failed: {err}");
            return error(StatusCode::INTERNAL_SERVER_ERROR, "Could not sign in.").into_response();
        }
    };

    let parsed_hash = match PasswordHash::new(&user.password_hash) {
        Ok(hash) => hash,
        Err(err) => {
            tracing::error!("Stored password hash is invalid: {err}");
            return error(StatusCode::INTERNAL_SERVER_ERROR, "Could not sign in.").into_response();
        }
    };

    if Argon2::default()
        .verify_password(input.password.as_bytes(), &parsed_hash)
        .is_err()
    {
        return error(StatusCode::UNAUTHORIZED, "Invalid email or password.").into_response();
    }

    if !user.email_verified {
        return error(
            StatusCode::FORBIDDEN,
            "Please verify your email address before signing in.",
        )
        .into_response();
    }

    let totp_enabled = match sqlx::query_scalar::<_, bool>(
        "SELECT totp_enabled_at IS NOT NULL FROM users WHERE id = $1",
    )
    .bind(user.id)
    .fetch_one(&db)
    .await
    {
        Ok(enabled) => enabled,
        Err(err) => {
            tracing::error!("Authenticator login status lookup failed: {err}");
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify account security settings.",
            )
            .into_response();
        }
    };

    if totp_enabled {
        let challenge = new_token();
        let challenge_hash = hash_token(&challenge);

        let _ = sqlx::query(
            "DELETE FROM totp_login_challenges WHERE expires_at < NOW() OR consumed_at IS NOT NULL",
        )
        .execute(&db)
        .await;

        if let Err(err) = sqlx::query(
            r#"
            INSERT INTO totp_login_challenges (challenge_hash, user_id, expires_at)
            VALUES ($1, $2, NOW() + INTERVAL '5 minutes')
            "#,
        )
        .bind(&challenge_hash)
        .bind(user.id)
        .execute(&db)
        .await
        {
            tracing::error!("Authenticator login challenge creation failed: {err}");
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not start authenticator verification.",
            )
            .into_response();
        }

        return (
            StatusCode::OK,
            Json(serde_json::json!({
                "requires_totp": true,
                "challenge": challenge,
                "expires_in_seconds": 300
            })),
        )
            .into_response();
    }

    let token = new_token();
    let token_hash = hash_token(&token);

    if let Err(err) = sqlx::query(
        r#"
        INSERT INTO sessions (user_id, token_hash, expires_at)
        VALUES ($1, $2, NOW() + INTERVAL '30 days')
        "#,
    )
    .bind(user.id)
    .bind(&token_hash)
    .execute(&db)
    .await
    {
        tracing::error!("Login session creation failed: {err}");
        return error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not create session.",
        )
        .into_response();
    }

    auth_success(StatusCode::OK, user, token, &headers)
}

async fn me(State(state): State<AuthState>, headers: HeaderMap) -> impl IntoResponse {
    let db = state.db.clone();
    let Some(token) = session_token(&headers) else {
        return error(StatusCode::UNAUTHORIZED, "Authentication required.").into_response();
    };

    let token_hash = hash_token(&token);

    let user = sqlx::query_as::<_, User>(
        r#"
        SELECT u.id, u.username, u.email, u.password_hash, u.did, u.email_verified
        FROM users u
        JOIN sessions s ON s.user_id = u.id
        WHERE s.token_hash = $1 AND s.expires_at > NOW()
        "#,
    )
    .bind(&token_hash)
    .fetch_optional(&db)
    .await;

    match user {
        Ok(Some(user)) => (StatusCode::OK, Json(UserResponse::from(user))).into_response(),
        Ok(None) => {
            error(StatusCode::UNAUTHORIZED, "Session is invalid or expired.").into_response()
        }
        Err(err) => {
            tracing::error!("Session lookup failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify session.",
            )
            .into_response()
        }
    }
}

async fn logout(State(state): State<AuthState>, headers: HeaderMap) -> impl IntoResponse {
    let db = state.db.clone();
    let Some(token) = session_token(&headers) else {
        return cleared_cookie_response();
    };

    let token_hash = hash_token(&token);

    match sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
        .bind(&token_hash)
        .execute(&db)
        .await
    {
        Ok(_) => cleared_cookie_response(),
        Err(err) => {
            tracing::error!("Session revocation failed: {err}");
            error(StatusCode::INTERNAL_SERVER_ERROR, "Could not sign out.").into_response()
        }
    }
}

/// Resolve a valid, unexpired Bearer session to its account.
pub async fn session_user(
    db: &PgPool,
    headers: &axum::http::HeaderMap,
) -> Result<Option<(i64, String)>, sqlx::Error> {
    let Some(token) = session_token(headers) else {
        return Ok(None);
    };

    let token_hash = hash_token(&token);

    sqlx::query_as::<_, (i64, String)>(
        r#"
        SELECT u.id, u.username
        FROM users u
        JOIN sessions s ON s.user_id = u.id
        WHERE s.token_hash = $1 AND s.expires_at > NOW()
          AND u.email_verified = TRUE
        "#,
    )
    .bind(&token_hash)
    .fetch_optional(db)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::{header, HeaderMap, HeaderValue};

    #[test]
    fn username_validation_enforces_length_and_characters() {
        assert!(valid_username("abc"));
        assert!(valid_username("katz_box_24"));
        assert!(valid_username("A".repeat(24).as_str()));

        assert!(!valid_username("ab"));
        assert!(!valid_username("A".repeat(25).as_str()));
        assert!(!valid_username("has space"));
        assert!(!valid_username("bad-name"));
        assert!(!valid_username(""));
    }

    #[test]
    fn email_validation_checks_basic_structure() {
        assert!(valid_email("creator@example.org"));
        assert!(valid_email("user.name+tag@example.co.uk"));

        assert!(!valid_email(""));
        assert!(!valid_email("missing-at.example.org"));
        assert!(!valid_email("@example.org"));
        assert!(!valid_email("user@"));
        assert!(!valid_email("user@.example.org"));
        assert!(!valid_email("user@example."));
    }

    #[test]
    fn generated_session_tokens_are_random_url_safe_strings() {
        let first = new_token();
        let second = new_token();

        assert_eq!(first.len(), 43);
        assert!(first
            .bytes()
            .all(|b| { b.is_ascii_alphanumeric() || b == b'-' || b == b'_' }));
        assert_ne!(first, second);
    }

    #[test]
    fn token_hashing_is_deterministic_and_sha256_sized() {
        let first = hash_token("test-session-token");
        let second = hash_token("test-session-token");
        let different = hash_token("another-session-token");

        assert_eq!(first.len(), 32);
        assert_eq!(first, second);
        assert_ne!(first, different);
    }

    #[test]
    fn extracts_bearer_session_token() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer abc123_token"),
        );

        assert_eq!(session_token(&headers).as_deref(), Some("abc123_token"));
    }

    #[test]
    fn extracts_session_token_from_cookie() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("theme=dark; katzbox_session=abc123_token; other=value"),
        );

        assert_eq!(session_token(&headers).as_deref(), Some("abc123_token"));
    }

    #[test]
    fn rejects_empty_or_invalid_session_cookies() {
        for cookie in [
            "katzbox_session=",
            "katzbox_session=bad.token",
            "katzbox_session=bad token",
        ] {
            let mut headers = HeaderMap::new();
            headers.insert(header::COOKIE, HeaderValue::from_str(cookie).unwrap());
            assert!(session_token(&headers).is_none(), "accepted: {cookie}");
        }
    }

    #[test]
    fn rejects_invalid_bearer_token_characters() {
        for token in ["bad.token", "bad token", "bad/token"] {
            let mut headers = HeaderMap::new();
            headers.insert(
                header::AUTHORIZATION,
                HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
            );
            assert!(session_token(&headers).is_none(), "accepted: {token}");
        }
    }

    #[test]
    fn rejects_oversized_bearer_tokens() {
        let mut headers = HeaderMap::new();
        let value = format!("Bearer {}", "a".repeat(129));
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_str(&value).unwrap(),
        );

        assert!(session_token(&headers).is_none());
    }

    #[test]
    fn session_cookie_contains_security_attributes() {
        let cookie = session_cookie("test_token");

        assert!(cookie.starts_with("katzbox_session=test_token;"));
        assert!(cookie.contains("Path=/"));
        assert!(cookie.contains("HttpOnly"));
        assert!(cookie.contains("SameSite=Lax"));
        assert!(cookie.contains("Max-Age=2592000"));
    }

    #[test]
    fn rate_limit_keys_hash_client_ips_and_separate_actions() {
        let ip: IpAddr = "192.0.2.123".parse().unwrap();

        let login = rate_limit_keys(ip, "login");
        let register = rate_limit_keys(ip, "register");

        assert!(!login.0.contains("192.0.2.123"));
        assert_ne!(login.0, register.0);
        assert_ne!(login.1, register.1);
    }
}
