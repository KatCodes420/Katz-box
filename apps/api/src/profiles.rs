use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Multipart, Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{FromRow, PgPool};
use std::path::PathBuf;
use tokio::io::AsyncWriteExt;

#[derive(Debug, Serialize, FromRow)]
struct Profile {
    username: String,
    display_name: String,
    bio: String,
    avatar_url: Option<String>,
    banner_url: Option<String>,
    avatar_frame_style: Option<String>,
    profile_banner_style: Option<String>,
    nameplate_name: Option<String>,
    nameplate_style: Option<String>,
    profile_badge_icons: Option<String>,
    display_name_font: Option<String>,
    display_name_effect: Option<String>,
    name_color: Option<String>,
    gradient_start: Option<String>,
    gradient_end: Option<String>,
    prism_color_1: Option<String>,
    prism_color_2: Option<String>,
    prism_color_3: Option<String>,
    prism_color_4: Option<String>,
    prism_color_5: Option<String>,
    profile_theme: Option<String>,
    profile_effect: Option<String>,
    avatar_decoration_style: Option<String>,
    follower_count: i64,
    following_count: i64,
    is_following: bool,
    games_activity_public: bool,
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

const MAX_PROFILE_BANNER_BYTES: usize = 8 * 1024 * 1024;

type ProfileApiError = (StatusCode, Json<Value>);

fn profile_api_error(status: StatusCode, message: &str) -> ProfileApiError {
    (status, Json(json!({"error": message})))
}

fn profile_banner_storage_dir() -> PathBuf {
    std::env::var_os("PROFILE_BANNER_STORAGE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("var/profile-banners"))
}

async fn ensure_profile_banner_storage() -> Result<PathBuf, ProfileApiError> {
    let directory = profile_banner_storage_dir();

    tokio::fs::create_dir_all(&directory).await.map_err(|err| {
        tracing::error!("Profile banner directory creation failed: {err}");
        profile_api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Profile banner storage is unavailable.",
        )
    })?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700))
            .await
            .map_err(|err| {
                tracing::error!("Profile banner directory security failed: {err}");
                profile_api_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not secure profile banner storage.",
                )
            })?;
    }

    Ok(directory)
}

fn profile_banner_format(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("jpg", "image/jpeg"))
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("png", "image/png"))
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(("webp", "image/webp"))
    } else {
        None
    }
}

async fn upload_profile_banner(
    State(db): State<PgPool>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Json<Value>, ProfileApiError> {
    let (user_id, username) = match crate::auth::session_user(&db, &headers).await {
        Ok(Some(user)) => user,
        Ok(None) => {
            return Err(profile_api_error(
                StatusCode::UNAUTHORIZED,
                "Sign in first.",
            ));
        }
        Err(err) => {
            tracing::error!("Profile banner session lookup failed: {err}");
            return Err(profile_api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify session.",
            ));
        }
    };

    let mut image: Option<(Vec<u8>, &'static str, &'static str)> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| profile_api_error(StatusCode::BAD_REQUEST, "Invalid banner upload."))?
    {
        if field.name() != Some("file") || image.is_some() {
            return Err(profile_api_error(
                StatusCode::BAD_REQUEST,
                "Upload exactly one image in the file field.",
            ));
        }

        let mut bytes = Vec::new();
        let mut field = field;

        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|_| profile_api_error(StatusCode::BAD_REQUEST, "Could not read image."))?
        {
            if bytes.len().saturating_add(chunk.len()) > MAX_PROFILE_BANNER_BYTES {
                return Err(profile_api_error(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "Profile banner exceeds the 8 MiB limit.",
                ));
            }
            bytes.extend_from_slice(&chunk);
        }

        if bytes.is_empty() {
            return Err(profile_api_error(
                StatusCode::BAD_REQUEST,
                "The banner image is empty.",
            ));
        }

        let (extension, content_type) = profile_banner_format(&bytes).ok_or_else(|| {
            profile_api_error(
                StatusCode::BAD_REQUEST,
                "Banner must be a JPEG, PNG, or WebP image.",
            )
        })?;

        image = Some((bytes, extension, content_type));
    }

    let (bytes, extension, content_type) = image
        .ok_or_else(|| profile_api_error(StatusCode::BAD_REQUEST, "A banner image is required."))?;

    let directory = ensure_profile_banner_storage().await?;

    let mut random = [0u8; 32];
    OsRng.fill_bytes(&mut random);
    let storage_key = format!("{}.{}", URL_SAFE_NO_PAD.encode(random), extension);
    let stored_path = directory.join(&storage_key);

    let mut options = tokio::fs::OpenOptions::new();
    options.write(true).create_new(true);

    #[cfg(unix)]
    options.mode(0o600);

    let mut file = options.open(&stored_path).await.map_err(|err| {
        tracing::error!("Profile banner file creation failed: {err}");
        profile_api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not store profile banner.",
        )
    })?;

    if let Err(err) = file.write_all(&bytes).await {
        tracing::error!("Profile banner file write failed: {err}");
        drop(file);
        let _ = tokio::fs::remove_file(&stored_path).await;
        return Err(profile_api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not store profile banner.",
        ));
    }

    if let Err(err) = file.sync_all().await {
        tracing::error!("Profile banner file sync failed: {err}");
        drop(file);
        let _ = tokio::fs::remove_file(&stored_path).await;
        return Err(profile_api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not finish storing profile banner.",
        ));
    }
    drop(file);

    let save_result: Result<Option<String>, sqlx::Error> = async {
        let mut tx = db.begin().await?;

        // Serialize replacements for this account.
        let _: i64 = sqlx::query_scalar("SELECT id FROM users WHERE id = $1 FOR UPDATE")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await?;

        let old_key = sqlx::query_scalar::<_, String>(
            "SELECT storage_key FROM profile_banner_assets WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO profile_banner_assets
                (user_id, storage_key, content_type, file_size, updated_at)
            VALUES ($1, $2, $3, $4, NOW())
            ON CONFLICT (user_id) DO UPDATE SET
                storage_key = EXCLUDED.storage_key,
                content_type = EXCLUDED.content_type,
                file_size = EXCLUDED.file_size,
                updated_at = NOW()
            "#,
        )
        .bind(user_id)
        .bind(&storage_key)
        .bind(content_type)
        .bind(bytes.len() as i64)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(old_key)
    }
    .await;

    match save_result {
        Ok(old_key) => {
            if let Some(old_key) = old_key {
                if old_key != storage_key
                    && std::path::Path::new(&old_key)
                        .file_name()
                        .and_then(|value| value.to_str())
                        == Some(&old_key)
                {
                    let _ = tokio::fs::remove_file(directory.join(old_key)).await;
                }
            }

            Ok(Json(json!({
                "uploaded": true,
                "banner_url": format!(
                    "/v1/profiles/{}/banner",
                    username
                ),
                "file_size": bytes.len()
            })))
        }
        Err(err) => {
            let _ = tokio::fs::remove_file(&stored_path).await;
            tracing::error!("Profile banner metadata save failed: {err}");
            Err(profile_api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not save profile banner.",
            ))
        }
    }
}

async fn get_profile_banner(
    Path(username): Path<String>,
    State(db): State<PgPool>,
) -> Result<Response, ProfileApiError> {
    let asset = sqlx::query_as::<_, (String, String)>(
        r#"
        SELECT b.storage_key, b.content_type
        FROM users u
        JOIN profile_banner_assets b ON b.user_id = u.id
        WHERE LOWER(u.username) = LOWER($1)
          AND u.email_verified = TRUE
        "#,
    )
    .bind(username)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Profile banner lookup failed: {err}");
        profile_api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load profile banner.",
        )
    })?
    .ok_or_else(|| profile_api_error(StatusCode::NOT_FOUND, "Profile banner not found."))?;

    let (key, content_type) = asset;
    if key.is_empty()
        || std::path::Path::new(&key)
            .file_name()
            .and_then(|value| value.to_str())
            != Some(&key)
        || !matches!(
            content_type.as_str(),
            "image/jpeg" | "image/png" | "image/webp"
        )
    {
        return Err(profile_api_error(
            StatusCode::NOT_FOUND,
            "Profile banner not found.",
        ));
    }

    let bytes = tokio::fs::read(profile_banner_storage_dir().join(&key))
        .await
        .map_err(|err| {
            if err.kind() != std::io::ErrorKind::NotFound {
                tracing::error!("Profile banner read failed: {err}");
            }
            profile_api_error(StatusCode::NOT_FOUND, "Profile banner not found.")
        })?;

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CACHE_CONTROL, "no-cache")
        .header("X-Content-Type-Options", "nosniff")
        .body(Body::from(bytes))
        .map_err(|_| {
            profile_api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not serve profile banner.",
            )
        })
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
               CASE WHEN EXISTS (
                   SELECT 1 FROM profile_banner_assets ba WHERE ba.user_id = u.id
               ) THEN '/v1/profiles/' || u.username || '/banner' ELSE NULL END AS banner_url,
               ci.avatar_frame_style,
               ci.profile_banner_style,
               ci.nameplate_name,
               ci.nameplate_style,
               ci.profile_badge_icons,
               ci.display_name_font,
               ci.display_name_effect,
               ci.name_color,
               ci.gradient_start,
               ci.gradient_end,
               ci.prism_color_1,
               ci.prism_color_2,
               ci.prism_color_3,
               ci.prism_color_4,
               ci.prism_color_5,
               ci.profile_theme,
               ci.profile_effect,
               ci.avatar_decoration_style,
               (SELECT COUNT(*) FROM user_follows f
                WHERE f.followed_id = u.id) AS follower_count,
               (SELECT COUNT(*) FROM user_follows f
                WHERE f.follower_id = u.id) AS following_count,
               ($2::BIGINT IS NOT NULL AND EXISTS (
                   SELECT 1 FROM user_follows f
                   WHERE f.follower_id = $2 AND f.followed_id = u.id
               )) AS is_following,
               u.games_activity_public
        FROM users u
        LEFT JOIN profile_cosmetic_public_identity ci ON ci.user_id=u.id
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

#[derive(Deserialize)]
struct UpdateGamesActivityPrivacy {
    public: bool,
}

#[derive(Debug, Serialize, FromRow)]
struct ProfileGameActivity {
    id: i64,
    title: String,
    summary: String,
    genre: String,
    game_type: String,
    total_play_seconds: i64,
    last_played_at: String,
}

async fn update_games_activity_privacy(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<UpdateGamesActivityPrivacy>,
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
            tracing::error!("Game activity privacy session lookup failed: {err}");
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify login session.",
            );
        }
    };

    match sqlx::query("UPDATE users SET games_activity_public=$1, updated_at=NOW() WHERE id=$2")
        .bind(input.public)
        .bind(user_id)
        .execute(&db)
        .await
    {
        Ok(done) if done.rows_affected() == 1 => {
            Json(serde_json::json!({"games_activity_public": input.public})).into_response()
        }
        Ok(_) => error(StatusCode::NOT_FOUND, "Account not found."),
        Err(err) => {
            tracing::error!("Game activity privacy update failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not update activity privacy.",
            )
        }
    }
}

async fn get_games_activity(
    Path(username): Path<String>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> axum::response::Response {
    let viewer = match crate::auth::session_user(&db, &headers).await {
        Ok(user) => user.map(|u| u.0),
        Err(err) => {
            tracing::error!("Games activity session lookup failed: {err}");
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load game activity.",
            );
        }
    };

    let target = match sqlx::query_as::<_, (i64, bool)>(
        "SELECT id, games_activity_public FROM users
         WHERE LOWER(username)=LOWER($1) AND email_verified=TRUE",
    )
    .bind(&username)
    .fetch_optional(&db)
    .await
    {
        Ok(Some(target)) => target,
        Ok(None) => return error(StatusCode::NOT_FOUND, "Profile not found."),
        Err(err) => {
            tracing::error!("Games activity profile lookup failed: {err}");
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load game activity.",
            );
        }
    };

    let is_owner = viewer == Some(target.0);
    if !is_owner && !target.1 {
        return error(
            StatusCode::FORBIDDEN,
            "This user keeps their gaming activity private.",
        );
    }

    let activity = match sqlx::query_as::<_, ProfileGameActivity>(
        r#"
        SELECT g.id,
               g.title,
               g.summary,
               g.genre,
               g.game_type,
               SUM(ps.played_seconds)::BIGINT AS total_play_seconds,
               MAX(ps.last_heartbeat_at)::text AS last_played_at
        FROM game_play_sessions ps
        JOIN games g ON g.id=ps.game_id
        WHERE ps.user_id=$1
          AND g.status='published'
          AND ($2::BOOLEAN OR g.visibility='public')
        GROUP BY g.id
        ORDER BY MAX(ps.last_heartbeat_at) DESC
        LIMIT 8
        "#,
    )
    .bind(target.0)
    .bind(is_owner)
    .fetch_all(&db)
    .await
    {
        Ok(activity) => activity,
        Err(err) => {
            tracing::error!("Games activity query failed: {err}");
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load game activity.",
            );
        }
    };

    Json(activity).into_response()
}

pub fn router(db: PgPool) -> Router {
    Router::new()
        .route("/v1/profiles/:username", get(get_profile))
        .route(
            "/v1/profiles/:username/games-activity",
            get(get_games_activity),
        )
        .route(
            "/v1/profile/banner",
            post(upload_profile_banner).layer(DefaultBodyLimit::max(9 * 1024 * 1024)),
        )
        .route("/v1/profiles/:username/banner", get(get_profile_banner))
        .route("/v1/profile", put(update_profile))
        .route(
            "/v1/profile/games-activity",
            put(update_games_activity_privacy),
        )
        .route(
            "/v1/profiles/:username/follow",
            post(follow_profile).delete(unfollow_profile),
        )
        .with_state(db)
}
