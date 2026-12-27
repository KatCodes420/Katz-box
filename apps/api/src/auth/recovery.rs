use super::{enforce_auth_limit, hash_token, new_token, valid_email, AuthState};
use argon2::{
    password_hash::{PasswordHasher, SaltString},
    Argon2,
};
use axum::{
    extract::{ConnectInfo, State},
    http::StatusCode,
    routing::post,
    Json, Router,
};
use lettre::{
    message::header::ContentType, transport::smtp::authentication::Credentials, AsyncSmtpTransport,
    AsyncTransport, Message, Tokio1Executor,
};
use rand::rngs::OsRng;
use serde::Deserialize;
use sqlx::PgPool;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::{net::SocketAddr, time::Duration};

#[derive(Deserialize)]
struct EmailInput {
    email: String,
}

#[derive(Deserialize)]
struct TokenInput {
    token: String,
}

#[derive(Deserialize)]
struct ResetInput {
    token: String,
    password: String,
}

pub fn router() -> Router<AuthState> {
    Router::new()
        .route("/v1/auth/verify-email", post(verify_email))
        .route("/v1/auth/resend-verification", post(resend_verification))
        .route("/v1/auth/forgot-password", post(forgot_password))
        .route("/v1/auth/reset-password", post(reset_password))
}

pub async fn issue_and_log(
    db: &PgPool,
    user_id: i64,
    purpose: &'static str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let (path, lifetime, subject, message_intro) = match purpose {
        "verify_email" => (
            "/?verify=",
            "24 hours",
            "Verify your Katz-box email address",
            "Use the link below to verify your email address.",
        ),
        "reset_password" => (
            "/?reset=",
            "1 hour",
            "Reset your Katz-box password",
            "Use the link below to reset your password.",
        ),
        _ => return Ok(()),
    };

    let email: String = sqlx::query_scalar("SELECT email FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(db)
        .await?;

    let token = new_token();
    let digest = hash_token(&token);

    sqlx::query(
        "UPDATE email_action_tokens
         SET used_at = NOW()
         WHERE user_id = $1 AND purpose = $2 AND used_at IS NULL",
    )
    .bind(user_id)
    .bind(purpose)
    .execute(db)
    .await?;

    let interval = if purpose == "verify_email" {
        "24 hours"
    } else {
        "1 hour"
    };

    sqlx::query(
        "INSERT INTO email_action_tokens
         (user_id, purpose, token_hash, expires_at)
         VALUES ($1, $2, $3, NOW() + $4::interval)",
    )
    .bind(user_id)
    .bind(purpose)
    .bind(&digest)
    .bind(interval)
    .execute(db)
    .await?;

    let origin =
        std::env::var("KATZBOX_WEB_ORIGIN").unwrap_or_else(|_| "http://127.0.0.1:5173".to_owned());

    let link = format!("{}{}{}", origin.trim_end_matches('/'), path, token);

    let mode = std::env::var("KATZBOX_EMAIL_MODE").unwrap_or_else(|_| "console".to_owned());

    let delivery_result: Result<(), Box<dyn std::error::Error + Send + Sync>> = match mode.as_str()
    {
        "console" => {
            let mailbox = std::env::var("KATZBOX_LOCAL_MAIL_FILE")
                .unwrap_or_else(|_| format!("{}/../../.local-mail", env!("CARGO_MANIFEST_DIR")));

            std::fs::write(&mailbox, &link)?;

            #[cfg(unix)]
            std::fs::set_permissions(&mailbox, std::fs::Permissions::from_mode(0o600))?;

            tracing::info!(
                target: "katzbox::local_mail",
                "Local development email created. Purpose: {}. Expires in: {}.",
                purpose,
                lifetime
            );

            Ok(())
        }

        "smtp" => {
            let host = std::env::var("SMTP_HOST")?;
            let port: u16 = std::env::var("SMTP_PORT")?.parse()?;
            let from = std::env::var("SMTP_FROM")?;
            let security = std::env::var("SMTP_SECURITY").unwrap_or_else(|_| "starttls".to_owned());

            let body = format!(
                "{message_intro}\n\n{link}\n\nThis link expires in {lifetime}.\n\
                     If you did not request this email, you can ignore it."
            );

            let email_message = Message::builder()
                .from(from.parse()?)
                .to(email.parse()?)
                .subject(subject)
                .header(ContentType::TEXT_PLAIN)
                .body(body)?;

            let mailer = match security.as_str() {
                "none" => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&host)
                    .port(port)
                    .build(),
                "starttls" => {
                    let username = std::env::var("SMTP_USERNAME")?;
                    let password = std::env::var("SMTP_PASSWORD")?;
                    let credentials = Credentials::new(username, password);

                    AsyncSmtpTransport::<Tokio1Executor>::relay(&host)?
                        .port(port)
                        .credentials(credentials)
                        .build()
                }
                _ => {
                    return Err(format!(
                        "Unsupported SMTP_SECURITY '{}'. Use none or starttls.",
                        security
                    )
                    .into())
                }
            };

            mailer.send(email_message).await?;

            tracing::info!(
                "Authentication email delivered through SMTP. Purpose: {}.",
                purpose
            );

            Ok(())
        }

        _ => Err(format!(
            "Unsupported KATZBOX_EMAIL_MODE '{}'. Use console or smtp.",
            mode
        )
        .into()),
    };

    if let Err(err) = delivery_result {
        // Do not leave a valid but undelivered link active.
        if let Err(invalidate_err) = sqlx::query(
            "UPDATE email_action_tokens
             SET used_at = NOW()
             WHERE token_hash = $1 AND used_at IS NULL",
        )
        .bind(&digest)
        .execute(db)
        .await
        {
            tracing::error!("Could not invalidate an undelivered email token: {invalidate_err}");
        }

        return Err(err);
    }

    Ok(())
}

async fn verify_email(
    State(state): State<AuthState>,
    Json(input): Json<TokenInput>,
) -> axum::response::Response {
    let db = state.db.clone();
    if input.token.len() > 128 || input.token.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": "Verification link is invalid or expired."
            })),
        )
            .into_response();
    }

    let digest = hash_token(&input.token);
    let mut tx = match db.begin().await {
        Ok(tx) => tx,
        Err(err) => {
            tracing::error!("Verification transaction failed: {err}");
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "error": "Could not verify email."
                })),
            )
                .into_response();
        }
    };

    let user_id = match sqlx::query_scalar::<_, i64>(
        "UPDATE email_action_tokens
         SET used_at = NOW()
         WHERE token_hash = $1 AND purpose = 'verify_email'
           AND used_at IS NULL AND expires_at > NOW()
         RETURNING user_id",
    )
    .bind(&digest)
    .fetch_optional(&mut *tx)
    .await
    {
        Ok(Some(id)) => id,
        Ok(None) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "error": "Verification link is invalid, expired, or already used."
                })),
            )
                .into_response();
        }
        Err(err) => {
            tracing::error!("Verification token lookup failed: {err}");
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "error": "Could not verify email."
                })),
            )
                .into_response();
        }
    };

    if let Err(err) = sqlx::query("UPDATE users SET email_verified = TRUE WHERE id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await
    {
        tracing::error!("Email verification update failed: {err}");
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({
                "error": "Could not verify email."
            })),
        )
            .into_response();
    }

    if let Err(err) = tx.commit().await {
        tracing::error!("Verification commit failed: {err}");
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({
                "error": "Could not verify email."
            })),
        )
            .into_response();
    }

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "message": "Email verified. You can now sign in."
        })),
    )
        .into_response()
}

async fn resend_verification(
    State(state): State<AuthState>,
    ConnectInfo(client): ConnectInfo<SocketAddr>,
    Json(input): Json<EmailInput>,
) -> axum::response::Response {
    let db = state.db.clone();
    if let Err(response) = enforce_auth_limit(
        &state.redis,
        client.ip(),
        "resend_verification",
        3,
        Duration::from_secs(3600),
        "Too many requests. Try again later.",
    )
    .await
    {
        return response;
    }

    let email = input.email.trim().to_lowercase();
    if valid_email(&email) {
        match sqlx::query_as::<_, (i64, bool)>(
            "SELECT id, email_verified FROM users WHERE LOWER(email) = $1",
        )
        .bind(&email)
        .fetch_optional(&db)
        .await
        {
            Ok(Some((id, false))) => {
                if let Err(err) = issue_and_log(&db, id, "verify_email").await {
                    tracing::error!("Could not issue verification link: {err}");
                }
            }
            Ok(_) => {}
            Err(err) => tracing::error!("Resend verification lookup failed: {err}"),
        }
    }

    (
        StatusCode::ACCEPTED,
        Json(serde_json::json!({
            "message": "If the account needs verification, a link will be sent."
        })),
    )
        .into_response()
}

async fn forgot_password(
    State(state): State<AuthState>,
    ConnectInfo(client): ConnectInfo<SocketAddr>,
    Json(input): Json<EmailInput>,
) -> axum::response::Response {
    let db = state.db.clone();
    if let Err(response) = enforce_auth_limit(
        &state.redis,
        client.ip(),
        "forgot_password",
        3,
        Duration::from_secs(3600),
        "Too many requests. Try again later.",
    )
    .await
    {
        return response;
    }

    let email = input.email.trim().to_lowercase();
    if valid_email(&email) {
        match sqlx::query_scalar::<_, i64>("SELECT id FROM users WHERE LOWER(email) = $1")
            .bind(&email)
            .fetch_optional(&db)
            .await
        {
            Ok(Some(id)) => {
                if let Err(err) = issue_and_log(&db, id, "reset_password").await {
                    tracing::error!("Could not issue password reset link: {err}");
                }
            }
            Ok(None) => {}
            Err(err) => tracing::error!("Password recovery lookup failed: {err}"),
        }
    }

    (
        StatusCode::ACCEPTED,
        Json(serde_json::json!({
            "message": "If an account exists for that email, a reset link will be sent."
        })),
    )
        .into_response()
}

async fn reset_password(
    State(state): State<AuthState>,
    Json(input): Json<ResetInput>,
) -> axum::response::Response {
    let db = state.db.clone();
    if input.token.is_empty() || input.token.len() > 128 {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": "Reset link is invalid or expired."
            })),
        )
            .into_response();
    }

    if !(12..=128).contains(&input.password.len()) {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": "Password must be between 12 and 128 bytes."
            })),
        )
            .into_response();
    }

    let salt = SaltString::generate(&mut OsRng);
    let password_hash = match Argon2::default().hash_password(input.password.as_bytes(), &salt) {
        Ok(hash) => hash.to_string(),
        Err(err) => {
            tracing::error!("Password hashing failed: {err}");
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "error": "Could not reset password."
                })),
            )
                .into_response();
        }
    };

    let digest = hash_token(&input.token);
    let mut tx = match db.begin().await {
        Ok(tx) => tx,
        Err(err) => {
            tracing::error!("Password reset transaction failed: {err}");
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "error": "Could not reset password."
                })),
            )
                .into_response();
        }
    };

    // Atomically claim the token. Concurrent requests cannot both
    // consume the same token; transaction rollback restores it on failure.
    let user_id = match sqlx::query_scalar::<_, i64>(
        "UPDATE email_action_tokens
         SET used_at = NOW()
         WHERE token_hash = $1 AND purpose = 'reset_password'
           AND used_at IS NULL AND expires_at > NOW()
         RETURNING user_id",
    )
    .bind(&digest)
    .fetch_optional(&mut *tx)
    .await
    {
        Ok(Some(id)) => id,
        Ok(None) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "error": "Reset link is invalid, expired, or already used."
                })),
            )
                .into_response();
        }
        Err(err) => {
            tracing::error!("Password reset token lookup failed: {err}");
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "error": "Could not reset password."
                })),
            )
                .into_response();
        }
    };

    let update =
        sqlx::query("UPDATE users SET password_hash = $1, updated_at = NOW() WHERE id = $2")
            .bind(password_hash)
            .bind(user_id)
            .execute(&mut *tx)
            .await;

    if let Err(err) = update {
        tracing::error!("Password update failed: {err}");
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({
                "error": "Could not reset password."
            })),
        )
            .into_response();
    }

    if let Err(err) = sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await
    {
        tracing::error!("Session revocation after password reset failed: {err}");
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({
                "error": "Could not reset password."
            })),
        )
            .into_response();
    }

    if let Err(err) = tx.commit().await {
        tracing::error!("Password reset commit failed: {err}");
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({
                "error": "Could not reset password."
            })),
        )
            .into_response();
    }

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "message": "Password reset successfully. Please sign in again."
        })),
    )
        .into_response()
}

use axum::response::IntoResponse;
