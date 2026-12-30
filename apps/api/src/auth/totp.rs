use super::{
    auth_success, enforce_auth_limit, error, hash_token, new_token, session_user, AuthState, User,
};
use argon2::{
    password_hash::{PasswordHash, PasswordVerifier},
    Argon2,
};
use axum::{
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use hmac::{Hmac, Mac};
use rand::{rngs::OsRng, RngCore};
use ring::aead;
use serde::Deserialize;
use sha1::Sha1;
use sqlx::PgPool;
use std::{
    fmt::Write as FmtWrite,
    net::SocketAddr,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use subtle::ConstantTimeEq;

type HmacSha1 = Hmac<Sha1>;

pub fn router() -> Router<AuthState> {
    Router::new()
        .route("/v1/auth/totp/status", get(status))
        .route("/v1/auth/totp/setup", post(setup))
        .route("/v1/auth/totp/confirm", post(confirm))
        .route("/v1/auth/totp/disable", post(disable))
        .route("/v1/auth/totp/login", post(login))
}

#[derive(Deserialize)]
struct CodeInput {
    code: String,
}

#[derive(Deserialize)]
struct SetupInput {
    password: String,
}

#[derive(Deserialize)]
struct DisableInput {
    password: String,
    code: String,
}

#[derive(Deserialize)]
struct LoginInput {
    challenge: String,
    code: String,
}

fn fail(status: StatusCode, message: &str) -> Response {
    error(status, message).into_response()
}

async fn require_user(db: &PgPool, headers: &HeaderMap) -> Result<i64, Response> {
    match session_user(db, headers).await {
        Ok(Some((user_id, _))) => Ok(user_id),
        Ok(None) => Err(fail(
            StatusCode::UNAUTHORIZED,
            "A valid, verified login session is required.",
        )),
        Err(err) => {
            tracing::error!("Authenticator session lookup failed: {err}");
            Err(fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify your session.",
            ))
        }
    }
}

async fn rate_limit(
    state: &AuthState,
    client: SocketAddr,
    action: &'static str,
    maximum: usize,
) -> Result<(), Response> {
    enforce_auth_limit(
        &state.redis,
        client.ip(),
        action,
        maximum,
        Duration::from_secs(15 * 60),
        "Too many authenticator attempts. Try again later.",
    )
    .await
}

fn encryption_key() -> Result<[u8; 32], ()> {
    let encoded = std::env::var("KATZBOX_TOTP_ENCRYPTION_KEY").map_err(|_| ())?;
    let decoded = STANDARD.decode(encoded.trim()).map_err(|_| ())?;
    decoded.try_into().map_err(|_| ())
}

fn encrypt_secret(plaintext: &[u8]) -> Result<Vec<u8>, ()> {
    let key_bytes = encryption_key()?;
    let unbound = aead::UnboundKey::new(&aead::AES_256_GCM, &key_bytes).map_err(|_| ())?;
    let key = aead::LessSafeKey::new(unbound);

    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);

    let mut ciphertext = plaintext.to_vec();
    key.seal_in_place_append_tag(
        aead::Nonce::assume_unique_for_key(nonce_bytes),
        aead::Aad::empty(),
        &mut ciphertext,
    )
    .map_err(|_| ())?;

    let mut output = nonce_bytes.to_vec();
    output.extend_from_slice(&ciphertext);
    Ok(output)
}

fn decrypt_secret(encrypted: &[u8]) -> Result<Vec<u8>, ()> {
    if encrypted.len() < 12 + 16 {
        return Err(());
    }

    let key_bytes = encryption_key()?;
    let unbound = aead::UnboundKey::new(&aead::AES_256_GCM, &key_bytes).map_err(|_| ())?;
    let key = aead::LessSafeKey::new(unbound);

    let nonce_bytes: [u8; 12] = encrypted[..12].try_into().map_err(|_| ())?;
    let mut ciphertext = encrypted[12..].to_vec();

    let plaintext = key
        .open_in_place(
            aead::Nonce::assume_unique_for_key(nonce_bytes),
            aead::Aad::empty(),
            &mut ciphertext,
        )
        .map_err(|_| ())?;

    Ok(plaintext.to_vec())
}

fn base32_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

    let mut output = String::new();
    let mut buffer = 0u32;
    let mut bits = 0u32;

    for byte in bytes {
        buffer = (buffer << 8) | (*byte as u32);
        bits += 8;

        while bits >= 5 {
            bits -= 5;
            output.push(ALPHABET[((buffer >> bits) & 31) as usize] as char);
            buffer &= (1u32 << bits).wrapping_sub(1);
        }
    }

    if bits > 0 {
        output.push(ALPHABET[((buffer << (5 - bits)) & 31) as usize] as char);
    }

    output
}

fn uri_component(value: &str) -> String {
    let mut output = String::new();

    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            output.push(byte as char);
        } else {
            let _ = write!(output, "%{byte:02X}");
        }
    }

    output
}

fn totp_code(secret: &[u8], counter: u64) -> String {
    let mut mac = HmacSha1::new_from_slice(secret).expect("HMAC accepts any key size");
    mac.update(&counter.to_be_bytes());
    let digest = mac.finalize().into_bytes();

    let offset = (digest[19] & 0x0f) as usize;
    let binary = (((digest[offset] & 0x7f) as u32) << 24)
        | ((digest[offset + 1] as u32) << 16)
        | ((digest[offset + 2] as u32) << 8)
        | (digest[offset + 3] as u32);

    format!("{:06}", binary % 1_000_000)
}

fn verify_totp(secret: &[u8], supplied: &str) -> Option<i64> {
    let code = supplied.trim();

    if code.len() != 6 || !code.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }

    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();

    let current_step = now / 30;

    for step in [
        current_step.saturating_sub(1),
        current_step,
        current_step.saturating_add(1),
    ] {
        let expected = totp_code(secret, step);

        if bool::from(expected.as_bytes().ct_eq(code.as_bytes())) {
            return Some(step as i64);
        }
    }

    None
}

fn recovery_code_hash(code: &str) -> Option<Vec<u8>> {
    let normalized = code.trim().to_ascii_uppercase().replace('-', "");

    if normalized.len() != 16
        || !normalized
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || (b'2'..=b'7').contains(&byte))
    {
        return None;
    }

    Some(hash_token(&normalized).to_vec())
}

fn generate_recovery_code() -> String {
    let mut random = [0u8; 10];
    OsRng.fill_bytes(&mut random);

    let raw = base32_encode(&random);
    format!(
        "{}-{}-{}-{}",
        &raw[0..4],
        &raw[4..8],
        &raw[8..12],
        &raw[12..16]
    )
}

async fn status(State(state): State<AuthState>, headers: HeaderMap) -> Response {
    let user_id = match require_user(&state.db, &headers).await {
        Ok(id) => id,
        Err(response) => return response,
    };

    let enabled = match sqlx::query_scalar::<_, bool>(
        "SELECT totp_enabled_at IS NOT NULL FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_one(&state.db)
    .await
    {
        Ok(value) => value,
        Err(err) => {
            tracing::error!("Authenticator status lookup failed: {err}");
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load authenticator status.",
            );
        }
    };

    let recovery_codes_remaining = match sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM totp_recovery_codes WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_one(&state.db)
    .await
    {
        Ok(value) => value,
        Err(err) => {
            tracing::error!("Recovery-code count failed: {err}");
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load recovery-code status.",
            );
        }
    };

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "enabled": enabled,
            "recovery_codes_remaining": recovery_codes_remaining
        })),
    )
        .into_response()
}

async fn setup(
    State(state): State<AuthState>,
    ConnectInfo(client): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<SetupInput>,
) -> Response {
    if let Err(response) = rate_limit(&state, client, "totp_setup", 5).await {
        return response;
    }

    let user_id = match require_user(&state.db, &headers).await {
        Ok(id) => id,
        Err(response) => return response,
    };

    let (password_hash, enabled) = match sqlx::query_as::<_, (String, bool)>(
        "SELECT password_hash, totp_enabled_at IS NOT NULL FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_one(&state.db)
    .await
    {
        Ok(value) => value,
        Err(err) => {
            tracing::error!("Authenticator setup status lookup failed: {err}");
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not start authenticator setup.",
            );
        }
    };

    let parsed_hash = match PasswordHash::new(&password_hash) {
        Ok(value) => value,
        Err(err) => {
            tracing::error!("Stored password hash is invalid: {err}");
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify account password.",
            );
        }
    };

    if Argon2::default()
        .verify_password(input.password.as_bytes(), &parsed_hash)
        .is_err()
    {
        return fail(
            StatusCode::UNAUTHORIZED,
            "The account password is incorrect.",
        );
    }

    if enabled {
        return fail(
            StatusCode::CONFLICT,
            "An authenticator is already enabled. Disable it before setting up another one.",
        );
    }

    let mut secret = [0u8; 20];
    OsRng.fill_bytes(&mut secret);

    let encrypted = match encrypt_secret(&secret) {
        Ok(value) => value,
        Err(()) => {
            tracing::error!("TOTP encryption key is missing or invalid.");
            return fail(
                StatusCode::SERVICE_UNAVAILABLE,
                "Authenticator setup is unavailable. The server encryption key is not configured.",
            );
        }
    };

    let result = sqlx::query(
        r#"
        UPDATE users
        SET totp_pending_secret_enc = $2,
            totp_pending_expires_at = NOW() + INTERVAL '10 minutes'
        WHERE id = $1 AND totp_enabled_at IS NULL
        "#,
    )
    .bind(user_id)
    .bind(&encrypted)
    .execute(&state.db)
    .await;

    match result {
        Ok(result) if result.rows_affected() == 1 => {}
        Ok(_) => {
            return fail(
                StatusCode::CONFLICT,
                "Authenticator setup could not be started.",
            )
        }
        Err(err) => {
            tracing::error!("Authenticator pending-secret save failed: {err}");
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not save authenticator setup.",
            );
        }
    }

    let email = match sqlx::query_scalar::<_, String>("SELECT email FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(&state.db)
        .await
    {
        Ok(value) => value,
        Err(err) => {
            tracing::error!("Authenticator account label lookup failed: {err}");
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not finish authenticator setup.",
            );
        }
    };

    let secret_text = base32_encode(&secret);
    let label = uri_component(&format!("Katz-box:{email}"));
    let issuer = uri_component("Katz-box");
    let email_encoded = uri_component(&email);

    let otpauth_uri = format!(
        "otpauth://totp/{label}?secret={secret_text}&issuer={issuer}&algorithm=SHA1&digits=6&period=30&account={email_encoded}"
    );

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "secret": secret_text,
            "otpauth_uri": otpauth_uri,
            "expires_in_seconds": 600
        })),
    )
        .into_response()
}

async fn confirm(
    State(state): State<AuthState>,
    ConnectInfo(client): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<CodeInput>,
) -> Response {
    if let Err(response) = rate_limit(&state, client, "totp_confirm", 8).await {
        return response;
    }

    let user_id = match require_user(&state.db, &headers).await {
        Ok(id) => id,
        Err(response) => return response,
    };

    let pending = match sqlx::query_scalar::<_, Vec<u8>>(
        r#"
        SELECT totp_pending_secret_enc
        FROM users
        WHERE id = $1
          AND totp_enabled_at IS NULL
          AND totp_pending_secret_enc IS NOT NULL
          AND totp_pending_expires_at > NOW()
        "#,
    )
    .bind(user_id)
    .fetch_optional(&state.db)
    .await
    {
        Ok(Some(value)) => value,
        Ok(None) => {
            return fail(
                StatusCode::CONFLICT,
                "Authenticator setup has expired. Start setup again.",
            )
        }
        Err(err) => {
            tracing::error!("Pending authenticator lookup failed: {err}");
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify authenticator setup.",
            );
        }
    };

    let secret = match decrypt_secret(&pending) {
        Ok(value) => value,
        Err(()) => {
            tracing::error!("Pending authenticator secret could not be decrypted.");
            return fail(
                StatusCode::SERVICE_UNAVAILABLE,
                "Authenticator verification is unavailable. Check the server encryption key.",
            );
        }
    };

    let Some(step) = verify_totp(&secret, &input.code) else {
        return fail(
            StatusCode::UNAUTHORIZED,
            "That authenticator code is invalid or expired.",
        );
    };

    let recovery_codes: Vec<String> = (0..10).map(|_| generate_recovery_code()).collect();

    let mut tx = match state.db.begin().await {
        Ok(tx) => tx,
        Err(err) => {
            tracing::error!("Authenticator activation transaction failed: {err}");
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not enable authenticator protection.",
            );
        }
    };

    let activated = sqlx::query(
        r#"
        UPDATE users
        SET totp_secret_enc = totp_pending_secret_enc,
            totp_pending_secret_enc = NULL,
            totp_pending_expires_at = NULL,
            totp_enabled_at = NOW(),
            totp_last_used_step = $2
        WHERE id = $1
          AND totp_enabled_at IS NULL
          AND totp_pending_secret_enc IS NOT NULL
          AND totp_pending_expires_at > NOW()
        "#,
    )
    .bind(user_id)
    .bind(step)
    .execute(&mut *tx)
    .await;

    match activated {
        Ok(result) if result.rows_affected() == 1 => {}
        Ok(_) => {
            return fail(
                StatusCode::CONFLICT,
                "Authenticator setup expired. Start again.",
            )
        }
        Err(err) => {
            tracing::error!("Authenticator activation failed: {err}");
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not enable authenticator protection.",
            );
        }
    }

    for code in &recovery_codes {
        let Some(code_hash) = recovery_code_hash(code) else {
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not create recovery codes.",
            );
        };

        if let Err(err) =
            sqlx::query("INSERT INTO totp_recovery_codes (user_id, code_hash) VALUES ($1, $2)")
                .bind(user_id)
                .bind(code_hash)
                .execute(&mut *tx)
                .await
        {
            tracing::error!("Recovery-code insertion failed: {err}");
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not save recovery codes.",
            );
        }
    }

    if let Err(err) = tx.commit().await {
        tracing::error!("Authenticator activation commit failed: {err}");
        return fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not finish enabling authenticator protection.",
        );
    }

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "enabled": true,
            "recovery_codes": recovery_codes,
            "message": "Authenticator protection enabled. Save these recovery codes now; they will not be shown again."
        })),
    )
        .into_response()
}

async fn login(
    State(state): State<AuthState>,
    ConnectInfo(client): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<LoginInput>,
) -> Response {
    if let Err(response) = rate_limit(&state, client, "totp_login", 5).await {
        return response;
    }

    if input.challenge.len() != 43 || input.code.len() > 64 {
        return fail(
            StatusCode::UNAUTHORIZED,
            "The sign-in challenge or authenticator code is invalid.",
        );
    }

    let challenge_hash = hash_token(&input.challenge);

    let user_id = match sqlx::query_scalar::<_, i64>(
        r#"
        UPDATE totp_login_challenges
        SET attempts = attempts + 1
        WHERE challenge_hash = $1
          AND expires_at > NOW()
          AND consumed_at IS NULL
          AND attempts < 5
        RETURNING user_id
        "#,
    )
    .bind(&challenge_hash)
    .fetch_optional(&state.db)
    .await
    {
        Ok(Some(id)) => id,
        Ok(None) => {
            return fail(
                StatusCode::UNAUTHORIZED,
                "The sign-in challenge expired or has too many attempts.",
            )
        }
        Err(err) => {
            tracing::error!("TOTP challenge lookup failed: {err}");
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify authenticator challenge.",
            );
        }
    };

    let encrypted_secret = match sqlx::query_scalar::<_, Vec<u8>>(
        "SELECT totp_secret_enc FROM users WHERE id = $1 AND totp_enabled_at IS NOT NULL",
    )
    .bind(user_id)
    .fetch_optional(&state.db)
    .await
    {
        Ok(Some(value)) => value,
        Ok(None) => {
            return fail(
                StatusCode::UNAUTHORIZED,
                "Authenticator sign-in is unavailable for this account.",
            )
        }
        Err(err) => {
            tracing::error!("TOTP login secret lookup failed: {err}");
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify authenticator challenge.",
            );
        }
    };

    let secret = match decrypt_secret(&encrypted_secret) {
        Ok(value) => value,
        Err(()) => {
            tracing::error!("Active authenticator secret could not be decrypted.");
            return fail(
                StatusCode::SERVICE_UNAVAILABLE,
                "Authenticator verification is temporarily unavailable.",
            );
        }
    };

    let step = verify_totp(&secret, &input.code);
    let recovery_hash = if step.is_none() {
        recovery_code_hash(&input.code)
    } else {
        None
    };

    if step.is_none() && recovery_hash.is_none() {
        return fail(
            StatusCode::UNAUTHORIZED,
            "The authenticator or recovery code is invalid.",
        );
    }

    let mut tx = match state.db.begin().await {
        Ok(tx) => tx,
        Err(err) => {
            tracing::error!("TOTP login transaction failed: {err}");
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not complete sign-in.",
            );
        }
    };

    if let Some(step) = step {
        let consumed = sqlx::query(
            r#"
            UPDATE users
            SET totp_last_used_step = $2
            WHERE id = $1
              AND (totp_last_used_step IS NULL OR totp_last_used_step < $2)
            "#,
        )
        .bind(user_id)
        .bind(step)
        .execute(&mut *tx)
        .await;

        match consumed {
            Ok(result) if result.rows_affected() == 1 => {}
            Ok(_) => {
                return fail(
                    StatusCode::UNAUTHORIZED,
                    "That authenticator code has already been used. Wait for the next code.",
                )
            }
            Err(err) => {
                tracing::error!("TOTP replay-protection update failed: {err}");
                return fail(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not verify authenticator code.",
                );
            }
        }
    } else if let Some(code_hash) = recovery_hash {
        let consumed =
            sqlx::query("DELETE FROM totp_recovery_codes WHERE user_id = $1 AND code_hash = $2")
                .bind(user_id)
                .bind(code_hash)
                .execute(&mut *tx)
                .await;

        match consumed {
            Ok(result) if result.rows_affected() == 1 => {}
            Ok(_) => {
                return fail(
                    StatusCode::UNAUTHORIZED,
                    "That recovery code has already been used or is invalid.",
                )
            }
            Err(err) => {
                tracing::error!("Recovery-code consumption failed: {err}");
                return fail(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not verify recovery code.",
                );
            }
        }
    }

    let consumed_challenge = sqlx::query(
        r#"
        UPDATE totp_login_challenges
        SET consumed_at = NOW()
        WHERE challenge_hash = $1
          AND user_id = $2
          AND consumed_at IS NULL
          AND expires_at > NOW()
        "#,
    )
    .bind(&challenge_hash)
    .bind(user_id)
    .execute(&mut *tx)
    .await;

    match consumed_challenge {
        Ok(result) if result.rows_affected() == 1 => {}
        Ok(_) => {
            return fail(
                StatusCode::UNAUTHORIZED,
                "The sign-in challenge has expired or has already been used.",
            )
        }
        Err(err) => {
            tracing::error!("TOTP challenge consumption failed: {err}");
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not complete sign-in.",
            );
        }
    }

    let user = match sqlx::query_as::<_, User>(
        r#"
        SELECT id, username, email, password_hash, did, email_verified
        FROM users
        WHERE id = $1 AND email_verified = TRUE
        "#,
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    {
        Ok(Some(user)) => user,
        Ok(None) => return fail(StatusCode::UNAUTHORIZED, "Account is not available."),
        Err(err) => {
            tracing::error!("TOTP authenticated user lookup failed: {err}");
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not complete sign-in.",
            );
        }
    };

    let token = new_token();
    let token_hash = hash_token(&token);

    if let Err(err) = sqlx::query(
        r#"
        INSERT INTO sessions (user_id, token_hash, expires_at)
        VALUES ($1, $2, NOW() + INTERVAL '30 days')
        "#,
    )
    .bind(user_id)
    .bind(&token_hash)
    .execute(&mut *tx)
    .await
    {
        tracing::error!("TOTP session creation failed: {err}");
        return fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not create login session.",
        );
    }

    if let Err(err) = tx.commit().await {
        tracing::error!("TOTP login commit failed: {err}");
        return fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not complete sign-in.",
        );
    }

    auth_success(StatusCode::OK, user, token, &headers)
}

async fn disable(
    State(state): State<AuthState>,
    ConnectInfo(client): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<DisableInput>,
) -> Response {
    if let Err(response) = rate_limit(&state, client, "totp_disable", 5).await {
        return response;
    }

    let user_id = match require_user(&state.db, &headers).await {
        Ok(id) => id,
        Err(response) => return response,
    };

    let (password_hash, encrypted_secret) = match sqlx::query_as::<_, (String, Vec<u8>)>(
        r#"
        SELECT password_hash, totp_secret_enc
        FROM users
        WHERE id = $1 AND totp_enabled_at IS NOT NULL
        "#,
    )
    .bind(user_id)
    .fetch_optional(&state.db)
    .await
    {
        Ok(Some(value)) => value,
        Ok(None) => {
            return fail(
                StatusCode::CONFLICT,
                "Authenticator protection is not enabled.",
            )
        }
        Err(err) => {
            tracing::error!("Authenticator disable lookup failed: {err}");
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify authenticator settings.",
            );
        }
    };

    let parsed_hash = match PasswordHash::new(&password_hash) {
        Ok(value) => value,
        Err(err) => {
            tracing::error!("Stored password hash is invalid: {err}");
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify account password.",
            );
        }
    };

    if Argon2::default()
        .verify_password(input.password.as_bytes(), &parsed_hash)
        .is_err()
    {
        return fail(
            StatusCode::UNAUTHORIZED,
            "The account password is incorrect.",
        );
    }

    let secret = match decrypt_secret(&encrypted_secret) {
        Ok(value) => value,
        Err(()) => {
            tracing::error!("Authenticator secret could not be decrypted during disable.");
            return fail(
                StatusCode::SERVICE_UNAVAILABLE,
                "Authenticator settings are temporarily unavailable.",
            );
        }
    };

    let step = verify_totp(&secret, &input.code);
    let recovery_hash = if step.is_none() {
        recovery_code_hash(&input.code)
    } else {
        None
    };

    if step.is_none() && recovery_hash.is_none() {
        return fail(
            StatusCode::UNAUTHORIZED,
            "The authenticator or recovery code is invalid.",
        );
    }

    let mut tx = match state.db.begin().await {
        Ok(tx) => tx,
        Err(err) => {
            tracing::error!("Authenticator disable transaction failed: {err}");
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not disable authenticator protection.",
            );
        }
    };

    if let Some(step) = step {
        let consumed = sqlx::query(
            r#"
            UPDATE users
            SET totp_last_used_step = $2
            WHERE id = $1
              AND (totp_last_used_step IS NULL OR totp_last_used_step < $2)
            "#,
        )
        .bind(user_id)
        .bind(step)
        .execute(&mut *tx)
        .await;

        match consumed {
            Ok(result) if result.rows_affected() == 1 => {}
            Ok(_) => {
                return fail(
                    StatusCode::UNAUTHORIZED,
                    "That authenticator code has already been used.",
                )
            }
            Err(err) => {
                tracing::error!("Authenticator disable replay check failed: {err}");
                return fail(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not verify authenticator code.",
                );
            }
        }
    } else if let Some(code_hash) = recovery_hash {
        let consumed =
            sqlx::query("DELETE FROM totp_recovery_codes WHERE user_id = $1 AND code_hash = $2")
                .bind(user_id)
                .bind(code_hash)
                .execute(&mut *tx)
                .await;

        match consumed {
            Ok(result) if result.rows_affected() == 1 => {}
            Ok(_) => {
                return fail(
                    StatusCode::UNAUTHORIZED,
                    "That recovery code has already been used or is invalid.",
                )
            }
            Err(err) => {
                tracing::error!("Authenticator recovery-code check failed: {err}");
                return fail(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not verify recovery code.",
                );
            }
        }
    }

    if let Err(err) = sqlx::query(
        r#"
        UPDATE users
        SET totp_secret_enc = NULL,
            totp_pending_secret_enc = NULL,
            totp_pending_expires_at = NULL,
            totp_enabled_at = NULL,
            totp_last_used_step = NULL
        WHERE id = $1
        "#,
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await
    {
        tracing::error!("Authenticator disable update failed: {err}");
        return fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not disable authenticator protection.",
        );
    }

    if let Err(err) = sqlx::query("DELETE FROM totp_recovery_codes WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await
    {
        tracing::error!("Authenticator recovery-code cleanup failed: {err}");
        return fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not finish disabling authenticator protection.",
        );
    }

    if let Err(err) = tx.commit().await {
        tracing::error!("Authenticator disable commit failed: {err}");
        return fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not finish disabling authenticator protection.",
        );
    }

    (StatusCode::OK, Json(serde_json::json!({"enabled": false}))).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base32_encoding_matches_known_value() {
        assert_eq!(base32_encode(b"foo"), "MZXW6");
    }

    #[test]
    fn totp_matches_rfc_6238_sha1_vector() {
        let secret = b"12345678901234567890";
        assert_eq!(totp_code(secret, 1), "287082");
    }

    #[test]
    fn recovery_code_hash_accepts_normalized_codes() {
        let code = "ABCD-EFGH-IJKL-MNOP";
        assert!(recovery_code_hash(code).is_some());
        assert_eq!(
            recovery_code_hash(code),
            recovery_code_hash("abcdefghijklmnop")
        );
        assert!(recovery_code_hash("ABCD-EFGH-IJKL-0123").is_none());
        assert!(recovery_code_hash("ABCD-EFGH-IJKL-89AB").is_none());
        assert!(recovery_code_hash("ABCD-EFGH-IJKL-MN_P").is_none());
    }
}
