use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};

#[derive(Debug, Serialize, FromRow)]
struct Profile {
    username: String,
    display_name: String,
    bio: String,
    avatar_url: Option<String>,
    follower_count: i64,
    following_count: i64,
    is_following: bool,
}

#[derive(Deserialize)]
struct UpdateProfile {
    display_name: String,
    bio: String,
    avatar_url: Option<String>,
}

fn error(status: StatusCode, message: &'static str) -> axum::response::Response {
    (status, Json(serde_json::json!({"error": message}))).into_response()
}

async fn get_profile(
    Path(username): Path<String>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> axum::response::Response {
    let viewer = match crate::auth::session_user(&db, &headers).await {
        Ok(user) => user.map(|u| u.0),
        Err(err) => {
            tracing::error!("Profile session lookup failed: {err}");
            return error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load profile.");
        }
    };

    let result = sqlx::query_as::<_, Profile>(
        r#"
        SELECT u.username,
               COALESCE(NULLIF(u.display_name, ''), u.username) AS display_name,
               u.bio,
               u.avatar_url,
               (SELECT COUNT(*) FROM user_follows f
                WHERE f.followed_id = u.id) AS follower_count,
               (SELECT COUNT(*) FROM user_follows f
                WHERE f.follower_id = u.id) AS following_count,
               ($2::BIGINT IS NOT NULL AND EXISTS (
                   SELECT 1 FROM user_follows f
                   WHERE f.follower_id = $2 AND f.followed_id = u.id
               )) AS is_following
        FROM users u
        WHERE LOWER(u.username) = LOWER($1)
          AND u.email_verified = TRUE
        "#,
    )
    .bind(username)
    .bind(viewer)
    .fetch_optional(&db)
    .await;

    match result {
        Ok(Some(profile)) => Json(profile).into_response(),
        Ok(None) => error(StatusCode::NOT_FOUND, "Profile not found."),
        Err(err) => {
            tracing::error!("Profile query failed: {err}");
            error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load profile.")
        }
    }
}

async fn update_profile(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<UpdateProfile>,
) -> axum::response::Response {
    let (user_id, _) = match crate::auth::session_user(&db, &headers).await {
        Ok(Some(user)) => user,
        Ok(None) => {
            return error(
                StatusCode::UNAUTHORIZED,
                "A valid login session is required.",
            )
        }
        Err(err) => {
            tracing::error!("Profile edit session lookup failed: {err}");
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify login session.",
            );
        }
    };

    let display_name = input.display_name.trim();
    let bio = input.bio.trim();
    let avatar_url = input
        .avatar_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if display_name.is_empty() || display_name.len() > 60 {
        return error(
            StatusCode::BAD_REQUEST,
            "Display name must contain 1 to 60 bytes.",
        );
    }
    if bio.len() > 280 {
        return error(StatusCode::BAD_REQUEST, "Bio must be 280 bytes or fewer.");
    }
    if let Some(url) = avatar_url {
        if url.len() > 2048 || !url.starts_with("https://") {
            return error(
                StatusCode::BAD_REQUEST,
                "Avatar must use an HTTPS URL no longer than 2048 bytes.",
            );
        }
    }

    match sqlx::query(
        "UPDATE users SET display_name=$1, bio=$2, avatar_url=$3, updated_at=NOW() WHERE id=$4",
    )
    .bind(display_name)
    .bind(bio)
    .bind(avatar_url)
    .bind(user_id)
    .execute(&db)
    .await
    {
        Ok(done) if done.rows_affected() == 1 => {
            Json(serde_json::json!({"message": "Profile updated."})).into_response()
        }
        Ok(_) => error(StatusCode::NOT_FOUND, "Account not found."),
        Err(err) => {
            tracing::error!("Profile update failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not update profile.",
            )
        }
    }
}

async fn follow_profile(
    Path(username): Path<String>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> axum::response::Response {
    let (follower_id, _) = match crate::auth::session_user(&db, &headers).await {
        Ok(Some(user)) => user,
        Ok(None) => {
            return error(
                StatusCode::UNAUTHORIZED,
                "A valid login session is required.",
            )
        }
        Err(err) => {
            tracing::error!("Follow session lookup failed: {err}");
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify login session.",
            );
        }
    };

    let followed_id = match sqlx::query_scalar::<_, i64>(
        "SELECT id FROM users WHERE LOWER(username)=LOWER($1) AND email_verified=TRUE",
    )
    .bind(username)
    .fetch_optional(&db)
    .await
    {
        Ok(Some(id)) => id,
        Ok(None) => return error(StatusCode::NOT_FOUND, "Account not found."),
        Err(err) => {
            tracing::error!("Follow target lookup failed: {err}");
            return error(StatusCode::INTERNAL_SERVER_ERROR, "Could not find account.");
        }
    };

    if follower_id == followed_id {
        return error(StatusCode::BAD_REQUEST, "You cannot follow yourself.");
    }

    match sqlx::query(
        "INSERT INTO user_follows (follower_id, followed_id) VALUES ($1,$2) ON CONFLICT DO NOTHING",
    )
    .bind(follower_id)
    .bind(followed_id)
    .execute(&db)
    .await
    {
        Ok(done) => {
            if done.rows_affected() > 0 {
                if let Err(err) = sqlx::query(
                    "INSERT INTO notifications (recipient_id, actor_id, kind)
                     VALUES ($1, $2, 'follow')",
                )
                .bind(followed_id)
                .bind(follower_id)
                .execute(&db)
                .await
                {
                    tracing::error!("Follow notification insert failed: {err}");
                }
            }
            Json(serde_json::json!({"following": true})).into_response()
        }
        Err(err) => {
            tracing::error!("Follow insert failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not follow account.",
            )
        }
    }
}

async fn unfollow_profile(
    Path(username): Path<String>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> axum::response::Response {
    let (follower_id, _) = match crate::auth::session_user(&db, &headers).await {
        Ok(Some(user)) => user,
        Ok(None) => {
            return error(
                StatusCode::UNAUTHORIZED,
                "A valid login session is required.",
            )
        }
        Err(err) => {
            tracing::error!("Unfollow session lookup failed: {err}");
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify login session.",
            );
        }
    };

    match sqlx::query(
        r#"DELETE FROM user_follows
           WHERE follower_id=$1
           AND followed_id=(SELECT id FROM users WHERE LOWER(username)=LOWER($2))"#,
    )
    .bind(follower_id)
    .bind(username)
    .execute(&db)
    .await
    {
        Ok(_) => Json(serde_json::json!({"following": false})).into_response(),
        Err(err) => {
            tracing::error!("Unfollow query failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not unfollow account.",
            )
        }
    }
}

pub fn router(db: PgPool) -> Router {
    Router::new()
        .route("/v1/profiles/:username", get(get_profile))
        .route("/v1/profile", put(update_profile))
        .route(
            "/v1/profiles/:username/follow",
            post(follow_profile).delete(unfollow_profile),
        )
        .with_state(db)
}
