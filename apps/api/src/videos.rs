use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::Response,
    routing::get,
    Json, Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{FromRow, PgPool};
use std::{io::SeekFrom, path::PathBuf, time::Duration};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::process::Command;
use tokio_util::io::ReaderStream;

use crate::auth::session_user;

type ApiError = (StatusCode, Json<Value>);

const MAX_VIDEO_BYTES: usize = 512 * 1024 * 1024;
const MAX_DURATION_SECONDS: f64 = 7200.0;

fn error(status: StatusCode, message: &str) -> ApiError {
    (status, Json(json!({"error": message})))
}

async fn require_user(db: &PgPool, headers: &HeaderMap) -> Result<(i64, String), ApiError> {
    match session_user(db, headers).await {
        Ok(Some(user)) => Ok(user),
        Ok(None) => Err(error(
            StatusCode::UNAUTHORIZED,
            "Sign in with a verified account first.",
        )),
        Err(err) => {
            tracing::error!("Video session lookup failed: {err}");
            Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify your session.",
            ))
        }
    }
}

fn storage_dir() -> PathBuf {
    std::env::var_os("VIDEO_STORAGE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("var/video-private"))
}

async fn ensure_storage() -> Result<PathBuf, ApiError> {
    let dir = storage_dir();

    tokio::fs::create_dir_all(&dir).await.map_err(|err| {
        tracing::error!("Video storage directory creation failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Private video storage is unavailable.",
        )
    })?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))
            .await
            .map_err(|err| {
                tracing::error!("Could not secure video storage: {err}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not secure private video storage.",
                )
            })?;
    }

    Ok(dir)
}

struct TempVideo {
    path: PathBuf,
    file: Option<tokio::fs::File>,
    size: usize,
}

impl TempVideo {
    async fn create(dir: &std::path::Path) -> Result<Self, ApiError> {
        let mut random = [0u8; 32];
        OsRng.fill_bytes(&mut random);
        let path = dir.join(format!(".upload-{}.part", URL_SAFE_NO_PAD.encode(random)));

        let mut options = tokio::fs::OpenOptions::new();
        options.write(true).create_new(true);

        #[cfg(unix)]
        {
            options.mode(0o600);
        }

        let file = options.open(&path).await.map_err(|err| {
            tracing::error!("Could not create temporary video: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not create private video upload.",
            )
        })?;

        Ok(Self {
            path,
            file: Some(file),
            size: 0,
        })
    }

    async fn write_chunk(&mut self, chunk: &[u8]) -> Result<(), ApiError> {
        let new_size = self.size.checked_add(chunk.len()).ok_or_else(|| {
            error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "Video exceeds the upload limit.",
            )
        })?;

        if new_size > MAX_VIDEO_BYTES {
            return Err(error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "Video exceeds the 512 MB upload limit.",
            ));
        }

        let file = self.file.as_mut().ok_or_else(|| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Upload is already closed.",
            )
        })?;

        file.write_all(chunk).await.map_err(|err| {
            tracing::error!("Video upload write failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not save uploaded video.",
            )
        })?;

        self.size = new_size;
        Ok(())
    }

    async fn finish(&mut self) -> Result<(), ApiError> {
        let mut file = self.file.take().ok_or_else(|| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Upload is already closed.",
            )
        })?;

        file.flush().await.map_err(|_| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not finish video upload.",
            )
        })?;

        file.sync_all().await.map_err(|_| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not finish video upload.",
            )
        })?;

        drop(file);
        Ok(())
    }

    async fn promote(self, extension: &str) -> Result<(String, PathBuf), ApiError> {
        if self.file.is_some() {
            return Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Video upload was not finalized.",
            ));
        }

        let mut random = [0u8; 32];
        OsRng.fill_bytes(&mut random);

        let key = format!("{}.{}", URL_SAFE_NO_PAD.encode(random), extension);
        let final_path = self
            .path
            .parent()
            .ok_or_else(|| {
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Invalid video storage path.",
                )
            })?
            .join(&key);

        tokio::fs::rename(&self.path, &final_path)
            .await
            .map_err(|err| {
                tracing::error!("Video upload promotion failed: {err}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not finalize video storage.",
                )
            })?;

        Ok((key, final_path))
    }
}

impl Drop for TempVideo {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

async fn probe_video(path: &std::path::Path, extension: &str) -> Result<i64, ApiError> {
    let result = tokio::time::timeout(
        Duration::from_secs(30),
        Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-protocol_whitelist",
                "file",
                "-probesize",
                "20M",
                "-analyzeduration",
                "20M",
                "-show_entries",
                "format=format_name,duration:stream=codec_type",
                "-of",
                "json",
            ])
            .arg(path)
            .kill_on_drop(true)
            .output(),
    )
    .await
    .map_err(|_| error(StatusCode::BAD_REQUEST, "Video inspection timed out."))?
    .map_err(|err| {
        tracing::error!("Could not start ffprobe: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Video inspection is unavailable.",
        )
    })?;

    if !result.status.success() {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "The uploaded file is not a valid video.",
        ));
    }

    let data: Value = serde_json::from_slice(&result.stdout)
        .map_err(|_| error(StatusCode::BAD_REQUEST, "Could not inspect video format."))?;

    let format = data["format"]["format_name"].as_str().unwrap_or("");

    let format_ok = match extension {
        "mp4" => format.split(',').any(|v| v == "mp4"),
        "mov" => format.split(',').any(|v| v == "mov"),
        "webm" => format.split(',').any(|v| v == "matroska" || v == "webm"),
        "mkv" => format.split(',').any(|v| v == "matroska"),
        _ => false,
    };

    if !format_ok {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "The file contents do not match the selected video format.",
        ));
    }

    let has_video = data["streams"]
        .as_array()
        .map(|streams| streams.iter().any(|s| s["codec_type"] == "video"))
        .unwrap_or(false);

    if !has_video {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "The uploaded file does not contain a video stream.",
        ));
    }

    let seconds = data["format"]["duration"]
        .as_str()
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0 && *v <= MAX_DURATION_SECONDS)
        .ok_or_else(|| {
            error(
                StatusCode::BAD_REQUEST,
                "Video duration must be greater than zero and no more than two hours.",
            )
        })?;

    Ok((seconds * 1000.0).round() as i64)
}

#[derive(Serialize, FromRow)]
struct Video {
    id: i64,
    user_id: i64,
    title: String,
    description: String,
    source_format: String,
    source_bytes: i64,
    duration_ms: Option<i64>,
    visibility: String,
    is_short: bool,
    live_broadcast_id: Option<i64>,
    view_count: i64,
    status: String,
    created_at: String,
}

#[derive(Serialize, FromRow)]
struct OwnedVideo {
    id: i64,
    user_id: i64,
    title: String,
    description: String,
    source_format: String,
    source_bytes: i64,
    duration_ms: Option<i64>,
    visibility: String,
    is_short: bool,
    live_broadcast_id: Option<i64>,
    view_count: i64,
    status: String,
    processing_attempts: i32,
    processing_error: Option<String>,
    scheduled_publish_at: Option<String>,
    scheduled_visibility: Option<String>,
    created_at: String,
}

async fn probe_video_dimensions(path: &std::path::Path) -> Result<(i32, i32), ApiError> {
    let output = tokio::time::timeout(
        Duration::from_secs(30),
        Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-protocol_whitelist",
                "file",
                "-select_streams",
                "v:0",
                "-show_entries",
                "stream=width,height",
                "-of",
                "csv=s=x:p=0",
            ])
            .arg(path)
            .kill_on_drop(true)
            .output(),
    )
    .await
    .map_err(|_| error(StatusCode::BAD_REQUEST, "Video dimension probe timed out."))?
    .map_err(|_| {
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not inspect video dimensions.",
        )
    })?;

    if !output.status.success() {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Could not read video dimensions.",
        ));
    }

    let value = String::from_utf8_lossy(&output.stdout);
    let mut parts = value.trim().split('x');
    let width = parts
        .next()
        .and_then(|v| v.parse::<i32>().ok())
        .ok_or_else(|| error(StatusCode::BAD_REQUEST, "Invalid video width."))?;
    let height = parts
        .next()
        .and_then(|v| v.parse::<i32>().ok())
        .ok_or_else(|| error(StatusCode::BAD_REQUEST, "Invalid video height."))?;

    if width <= 0 || height <= 0 || width > 20000 || height > 20000 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Unsupported video dimensions.",
        ));
    }

    Ok((width, height))
}

async fn upload_video(
    State(db): State<PgPool>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;
    let dir = ensure_storage().await?;

    let mut title: Option<String> = None;
    let mut description = String::new();
    let mut visibility = "private".to_owned();
    let mut video_type = "normal".to_owned();
    let mut upload: Option<TempVideo> = None;
    let mut extension: Option<String> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid multipart video upload."))?
    {
        let name = field.name().unwrap_or("").to_owned();

        match name.as_str() {
            "title" => {
                if title.is_some() {
                    return Err(error(StatusCode::BAD_REQUEST, "Duplicate title field."));
                }
                let value = field
                    .text()
                    .await
                    .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid title field."))?;
                let value = value.trim().to_owned();
                if value.is_empty() || value.chars().count() > 160 {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "Video title must contain 1–160 characters.",
                    ));
                }
                title = Some(value);
            }
            "description" => {
                let value = field
                    .text()
                    .await
                    .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid description field."))?;
                if value.chars().count() > 3000 {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "Video description cannot exceed 3,000 characters.",
                    ));
                }
                description = value;
            }
            "visibility" => {
                let value = field
                    .text()
                    .await
                    .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid visibility field."))?;
                if !["private", "unlisted", "public"].contains(&value.as_str()) {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "Visibility must be private, unlisted, or public.",
                    ));
                }
                visibility = value;
            }
            "video_type" => {
                let value = field
                    .text()
                    .await
                    .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid video type."))?;
                if !["normal", "short"].contains(&value.as_str()) {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "Choose Normal Video or Short.",
                    ));
                }
                video_type = value;
            }
            "file" => {
                if upload.is_some() {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "Upload exactly one video file.",
                    ));
                }

                let filename = field.file_name().unwrap_or("").to_owned();
                let ext = filename
                    .rsplit('.')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();

                if !["mp4", "webm", "mov", "mkv"].contains(&ext.as_str()) {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "Supported video formats are MP4, WebM, MOV, and MKV.",
                    ));
                }

                let mut temp = TempVideo::create(&dir).await?;
                let mut field = field;

                while let Some(chunk) = field
                    .chunk()
                    .await
                    .map_err(|_| error(StatusCode::BAD_REQUEST, "Could not read uploaded video."))?
                {
                    temp.write_chunk(&chunk).await?;
                }

                if temp.size == 0 {
                    return Err(error(StatusCode::BAD_REQUEST, "The video file is empty."));
                }

                temp.finish().await?;
                extension = Some(ext);
                upload = Some(temp);
            }
            _ => {
                return Err(error(
                    StatusCode::BAD_REQUEST,
                    "Unexpected video upload field.",
                ));
            }
        }
    }

    let title =
        title.ok_or_else(|| error(StatusCode::BAD_REQUEST, "A video title is required."))?;

    let extension =
        extension.ok_or_else(|| error(StatusCode::BAD_REQUEST, "A video file is required."))?;

    let upload =
        upload.ok_or_else(|| error(StatusCode::BAD_REQUEST, "A video file is required."))?;

    let duration_ms = probe_video(&upload.path, &extension).await?;
    let (video_width, video_height) = probe_video_dimensions(&upload.path).await?;

    let is_short = video_type == "short";
    if is_short && video_height <= video_width {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Short videos must be portrait (height greater than width).",
        ));
    }
    if is_short && (duration_ms <= 0 || duration_ms > 180_000) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Short videos must be 3 minutes or shorter.",
        ));
    }

    let source_bytes = upload.size as i64;
    let (storage_key, final_path) = upload.promote(&extension).await?;

    let inserted = sqlx::query_as::<_, Video>(
        r#"
        INSERT INTO videos (
            user_id, title, description, source_storage_key,
            source_format, source_bytes, duration_ms, visibility, is_short,
            video_width, video_height, published_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11,
                CASE WHEN $8 = 'private' THEN NULL ELSE NOW() END)
        RETURNING id, user_id, title, description, source_format,
                  source_bytes, duration_ms, visibility, is_short, live_broadcast_id, view_count, status,
                  created_at::text AS created_at
        "#,
    )
    .bind(user_id)
    .bind(&title)
    .bind(&description)
    .bind(&storage_key)
    .bind(&extension)
    .bind(source_bytes)
    .bind(duration_ms)
    .bind(&visibility)
    .bind(is_short)
    .bind(video_width)
    .bind(video_height)
    .fetch_one(&db)
    .await;

    match inserted {
        Ok(video) => Ok((
            StatusCode::ACCEPTED,
            Json(json!({
                "video": video,
                "message": "Video uploaded and queued for processing."
            })),
        )),
        Err(err) => {
            let _ = tokio::fs::remove_file(&final_path).await;
            tracing::error!("Video database insert failed: {err}");
            Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not register uploaded video.",
            ))
        }
    }
}

#[derive(Deserialize)]
struct PublicVideoSearchParams {
    q: Option<String>,
}

#[derive(Serialize, FromRow)]
struct PublicVideoSearchResult {
    id: i64,
    user_id: i64,
    title: String,
    description: String,
    source_format: String,
    source_bytes: i64,
    duration_ms: Option<i64>,
    visibility: String,
    is_short: bool,
    live_broadcast_id: Option<i64>,
    view_count: i64,
    status: String,
    created_at: String,
    username: String,
}

async fn search_public_videos(
    State(db): State<PgPool>,
    Query(params): Query<PublicVideoSearchParams>,
) -> Result<Json<Vec<PublicVideoSearchResult>>, ApiError> {
    let query = params
        .q
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());

    if query.is_some_and(|value| value.chars().count() > 120) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Search text cannot exceed 120 characters.",
        ));
    }

    let results = sqlx::query_as::<_, PublicVideoSearchResult>(
        r#"
        SELECT v.id, v.user_id, v.title, v.description,
               v.source_format, v.source_bytes, v.duration_ms,
               v.visibility, v.is_short, v.live_broadcast_id,
               v.view_count, v.status,
               v.created_at::text AS created_at,
               u.username
        FROM videos v
        JOIN users u ON u.id = v.user_id
        WHERE v.status = 'ready'
          AND v.visibility = 'public'
          AND (
              $1::text IS NULL
              OR v.title ILIKE '%' || $1 || '%'
              OR v.description ILIKE '%' || $1 || '%'
              OR u.username ILIKE '%' || $1 || '%'
          )
        ORDER BY v.published_at DESC NULLS LAST, v.id DESC
        LIMIT 100
        "#,
    )
    .bind(query)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Public video search failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not search public videos.",
        )
    })?;

    Ok(Json(results))
}

async fn list_public(State(db): State<PgPool>) -> Result<Json<Vec<Video>>, ApiError> {
    let videos = sqlx::query_as::<_, Video>(
        r#"
        SELECT id, user_id, title, description, source_format,
               source_bytes, duration_ms, visibility, is_short, live_broadcast_id, view_count, status,
               created_at::text AS created_at
        FROM videos
        WHERE status = 'ready' AND visibility = 'public'
        ORDER BY published_at DESC NULLS LAST, id DESC
        LIMIT 50
        "#,
    )
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Public video listing failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load videos.")
    })?;

    Ok(Json(videos))
}

async fn list_shorts(State(db): State<PgPool>) -> Result<Json<Vec<Video>>, ApiError> {
    let videos = sqlx::query_as::<_, Video>(
        r#"
        SELECT id, user_id, title, description, source_format,
               source_bytes, duration_ms, visibility, is_short, live_broadcast_id, view_count, status,
               created_at::text AS created_at
        FROM videos
        WHERE status = 'ready'
          AND visibility = 'public'
          AND is_short = TRUE
        ORDER BY published_at DESC NULLS LAST, id DESC
        LIMIT 100
        "#,
    )
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Shorts listing failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load Shorts.")
    })?;

    Ok(Json(videos))
}

async fn list_mine(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<OwnedVideo>>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    let videos = sqlx::query_as::<_, OwnedVideo>(
        r#"
        SELECT id, user_id, title, description, source_format,
               source_bytes, duration_ms, visibility, is_short, live_broadcast_id,
               view_count, status, processing_attempts, processing_error,
               scheduled_publish_at::text AS scheduled_publish_at,
               scheduled_visibility,
               created_at::text AS created_at
        FROM videos
        WHERE user_id = $1 AND status <> 'removed'
        ORDER BY created_at DESC, id DESC
        LIMIT 100
        "#,
    )
    .bind(user_id)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("User video listing failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load your videos.",
        )
    })?;

    Ok(Json(videos))
}

async fn list_channel(
    State(db): State<PgPool>,
    Path(username): Path<String>,
) -> Result<Json<Vec<Video>>, ApiError> {
    let videos = sqlx::query_as::<_, Video>(
        r#"
        SELECT v.id, v.user_id, v.title, v.description, v.source_format,
               v.source_bytes, v.duration_ms, v.visibility, v.is_short, v.live_broadcast_id, v.view_count, v.status,
               v.created_at::text AS created_at
        FROM videos v
        JOIN users u ON u.id = v.user_id
        WHERE LOWER(u.username) = LOWER($1)
          AND u.email_verified = TRUE
          AND v.status = 'ready'
          AND v.visibility = 'public'
        ORDER BY v.published_at DESC NULLS LAST, v.id DESC
        LIMIT 100
        "#,
    )
    .bind(username)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Creator video listing failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load creator videos.",
        )
    })?;

    Ok(Json(videos))
}

async fn video_poster(
    State(db): State<PgPool>,
    Path(video_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let record = sqlx::query_as::<_, (i64, String, String, Option<String>)>(
        r#"
        SELECT user_id, visibility, status, poster_storage_key
        FROM videos
        WHERE id = $1
        "#,
    )
    .bind(video_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Video poster lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load video poster.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Video not found."))?;

    let (owner_id, visibility, status, poster_key) = record;

    if status != "ready" {
        return Err(error(StatusCode::NOT_FOUND, "Video poster not found."));
    }

    if visibility == "private" {
        let viewer = session_user(&db, &headers).await.map_err(|err| {
            tracing::error!("Video poster session lookup failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify access.",
            )
        })?;

        if viewer.as_ref().map(|user| user.0) != Some(owner_id) {
            return Err(error(StatusCode::NOT_FOUND, "Video not found."));
        }
    }

    let key =
        poster_key.ok_or_else(|| error(StatusCode::NOT_FOUND, "Video poster is unavailable."))?;

    if key.is_empty()
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
    {
        tracing::error!("Invalid poster storage key for video {video_id}");
        return Err(error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Video storage record is invalid.",
        ));
    }

    let bytes = tokio::fs::read(storage_dir().join(key))
        .await
        .map_err(|err| {
            tracing::error!("Could not read poster for video {video_id}: {err}");
            error(StatusCode::NOT_FOUND, "Video poster is unavailable.")
        })?;

    let mut response = Response::new(Body::from(bytes));
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("image/jpeg"));
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok(response)
}

fn valid_video_storage_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 160
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn valid_hls_segment_name(name: &str, prefix: &str) -> bool {
    let Some(number) = name
        .strip_prefix(&format!("{prefix}_"))
        .and_then(|value| value.strip_suffix(".ts"))
    else {
        return false;
    };

    !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
}

fn rewrite_hls_playlist(
    source: &str,
    segment_prefix: &str,
    segment_route_prefix: &str,
) -> Result<String, ()> {
    if !valid_video_storage_key(segment_prefix) {
        return Err(());
    }

    let mut rewritten = String::with_capacity(source.len() + 256);

    for line in source.lines() {
        let trimmed = line.trim();

        if trimmed.is_empty() || trimmed.starts_with('#') {
            rewritten.push_str(line);
            rewritten.push('\n');
            continue;
        }

        let Some(segment_name) = trimmed.strip_prefix("segments/") else {
            return Err(());
        };

        if !valid_hls_segment_name(segment_name, segment_prefix) {
            return Err(());
        }

        rewritten.push_str(segment_route_prefix);
        rewritten.push_str(segment_name);
        rewritten.push('\n');
    }

    Ok(rewritten)
}

async fn check_hls_video_access(
    db: &PgPool,
    video_id: i64,
    headers: &HeaderMap,
) -> Result<(), ApiError> {
    let record = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT user_id, visibility, status FROM videos WHERE id=$1",
    )
    .bind(video_id)
    .fetch_optional(db)
    .await
    .map_err(|err| {
        tracing::error!("HLS video access lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not check video access.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Video not found."))?;

    let (owner_id, visibility, status) = record;

    if status != "ready" {
        return Err(error(
            StatusCode::NOT_FOUND,
            "Video is not ready for playback.",
        ));
    }

    if visibility == "private" {
        let viewer = session_user(db, headers).await.map_err(|err| {
            tracing::error!("HLS viewer session lookup failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify video access.",
            )
        })?;

        if viewer.as_ref().map(|user| user.0) != Some(owner_id) {
            return Err(error(StatusCode::NOT_FOUND, "Video not found."));
        }
    }

    Ok(())
}

async fn hls_master_playlist(
    State(db): State<PgPool>,
    Path(video_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    check_hls_video_access(&db, video_id, &headers).await?;

    let key = sqlx::query_scalar::<_, Option<String>>(
        "SELECT hls_master_storage_key FROM videos WHERE id=$1",
    )
    .bind(video_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("HLS master lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load HLS playlist.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Adaptive streaming is unavailable."))?;

    if !valid_video_storage_key(&key) {
        return Err(error(
            StatusCode::NOT_FOUND,
            "Adaptive streaming is unavailable.",
        ));
    }

    let bytes = tokio::fs::read(storage_dir().join(key))
        .await
        .map_err(|err| {
            tracing::error!("Could not read HLS master for video {video_id}: {err}");
            error(StatusCode::NOT_FOUND, "Adaptive playlist is unavailable.")
        })?;

    let mut response = Response::new(Body::from(bytes));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/vnd.apple.mpegurl"),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok(response)
}

async fn hls_rendition_playlist(
    State(db): State<PgPool>,
    Path((video_id, rendition_id)): Path<(i64, i64)>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    check_hls_video_access(&db, video_id, &headers).await?;

    let record = sqlx::query_as::<_, (String, String)>(
        r#"
        SELECT playlist_storage_key, segment_prefix
        FROM video_renditions
        WHERE id=$1 AND video_id=$2
        "#,
    )
    .bind(rendition_id)
    .bind(video_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("HLS rendition lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load video quality.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Video quality not found."))?;

    let (playlist_key, segment_prefix) = record;

    if !valid_video_storage_key(&playlist_key) || !valid_video_storage_key(&segment_prefix) {
        return Err(error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Invalid video storage record.",
        ));
    }

    let source = tokio::fs::read_to_string(storage_dir().join(playlist_key))
        .await
        .map_err(|err| {
            tracing::error!("Could not read rendition playlist: {err}");
            error(
                StatusCode::NOT_FOUND,
                "Video quality playlist is unavailable.",
            )
        })?;

    let rewritten = rewrite_hls_playlist(
        &source,
        &segment_prefix,
        &format!("/v1/videos/{video_id}/hls/renditions/{rendition_id}/segments/"),
    )
    .map_err(|_| {
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Invalid HLS playlist or segment reference.",
        )
    })?;

    let mut response = Response::new(Body::from(rewritten));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/vnd.apple.mpegurl"),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok(response)
}

async fn hls_segment(
    State(db): State<PgPool>,
    Path((video_id, rendition_id, segment_name)): Path<(i64, i64, String)>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    check_hls_video_access(&db, video_id, &headers).await?;

    let segment_prefix = sqlx::query_scalar::<_, String>(
        "SELECT segment_prefix FROM video_renditions WHERE id=$1 AND video_id=$2",
    )
    .bind(rendition_id)
    .bind(video_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("HLS segment lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load video segment.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Video segment not found."))?;

    if !valid_video_storage_key(&segment_prefix)
        || !valid_hls_segment_name(&segment_name, &segment_prefix)
    {
        return Err(error(StatusCode::NOT_FOUND, "Video segment not found."));
    }

    let path = storage_dir().join(&segment_name);
    let file = tokio::fs::File::open(&path).await.map_err(|err| {
        tracing::error!("Could not open HLS segment for video {video_id}: {err}");
        error(StatusCode::NOT_FOUND, "Video segment is unavailable.")
    })?;

    let size = file
        .metadata()
        .await
        .map_err(|err| {
            tracing::error!("Could not read HLS segment metadata: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not read video segment.",
            )
        })?
        .len();

    if size == 0 {
        return Err(error(StatusCode::NOT_FOUND, "Video segment is empty."));
    }

    let mut response = Response::new(Body::from_stream(ReaderStream::new(file)));
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("video/mp2t"));
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    response.headers_mut().insert(
        header::CONTENT_LENGTH,
        HeaderValue::from_str(&size.to_string()).expect("valid content length"),
    );

    Ok(response)
}

async fn hls_audio_playlist(
    State(db): State<PgPool>,
    Path((video_id, audio_id)): Path<(i64, i64)>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    check_hls_video_access(&db, video_id, &headers).await?;

    let record = sqlx::query_as::<_, (String, String)>(
        r#"
        SELECT playlist_storage_key, segment_prefix
        FROM video_audio_tracks
        WHERE id=$1 AND video_id=$2
          AND playlist_storage_key IS NOT NULL
          AND segment_prefix IS NOT NULL
        "#,
    )
    .bind(audio_id)
    .bind(video_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("HLS audio playlist lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load audio playlist.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Audio track not found."))?;

    let (playlist_key, segment_prefix) = record;

    if !valid_video_storage_key(&playlist_key) || !valid_video_storage_key(&segment_prefix) {
        return Err(error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Invalid audio storage record.",
        ));
    }

    let source = tokio::fs::read_to_string(storage_dir().join(playlist_key))
        .await
        .map_err(|err| {
            tracing::error!("Could not read HLS audio playlist: {err}");
            error(StatusCode::NOT_FOUND, "Audio playlist is unavailable.")
        })?;

    let rewritten = rewrite_hls_playlist(
        &source,
        &segment_prefix,
        &format!("/v1/videos/{video_id}/hls/audio/{audio_id}/segments/"),
    )
    .map_err(|_| {
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Invalid audio playlist or segment reference.",
        )
    })?;

    let mut response = Response::new(Body::from(rewritten));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/vnd.apple.mpegurl"),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );

    Ok(response)
}

async fn hls_audio_segment(
    State(db): State<PgPool>,
    Path((video_id, audio_id, segment_name)): Path<(i64, i64, String)>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    check_hls_video_access(&db, video_id, &headers).await?;

    let segment_prefix = sqlx::query_scalar::<_, String>(
        r#"
        SELECT segment_prefix
        FROM video_audio_tracks
        WHERE id=$1 AND video_id=$2
          AND segment_prefix IS NOT NULL
        "#,
    )
    .bind(audio_id)
    .bind(video_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("HLS audio segment lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load audio segment.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Audio track not found."))?;

    if !valid_video_storage_key(&segment_prefix)
        || !valid_hls_segment_name(&segment_name, &segment_prefix)
    {
        return Err(error(StatusCode::NOT_FOUND, "Audio segment not found."));
    }

    let path = storage_dir().join(&segment_name);
    let file = tokio::fs::File::open(&path).await.map_err(|err| {
        tracing::error!("Could not open HLS audio segment: {err}");
        error(StatusCode::NOT_FOUND, "Audio segment is unavailable.")
    })?;

    let size = file
        .metadata()
        .await
        .map_err(|err| {
            tracing::error!("Could not read HLS audio segment metadata: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not read audio segment.",
            )
        })?
        .len();

    if size == 0 {
        return Err(error(StatusCode::NOT_FOUND, "Audio segment is empty."));
    }

    let mut response = Response::new(Body::from_stream(ReaderStream::new(file)));
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("video/mp2t"));
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    response.headers_mut().insert(
        header::CONTENT_LENGTH,
        HeaderValue::from_str(&size.to_string()).expect("valid content length"),
    );

    Ok(response)
}

#[derive(Debug, Serialize, FromRow)]
struct VideoOwnerProfile {
    username: String,
    display_name: String,
    avatar_url: Option<String>,
    follower_count: i64,
    is_following: bool,
    is_owner: bool,
}

async fn video_owner_profile(
    State(db): State<PgPool>,
    Path(video_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    check_hls_video_access(&db, video_id, &headers).await?;

    let viewer_id = match session_user(&db, &headers).await {
        Ok(Some((user_id, _))) => Some(user_id),
        Ok(None) => None,
        Err(err) => {
            tracing::error!("Video owner viewer lookup failed: {err}");
            return Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify the viewer.",
            ));
        }
    };

    let profile = sqlx::query_as::<_, VideoOwnerProfile>(
        r#"
        SELECT
            u.username,
            COALESCE(NULLIF(u.display_name, ''), u.username) AS display_name,
            u.avatar_url,
            (
                SELECT COUNT(*)::BIGINT
                FROM user_follows f
                WHERE f.followed_id = u.id
            ) AS follower_count,
            EXISTS (
                SELECT 1
                FROM user_follows f
                WHERE f.follower_id = $2::BIGINT
                  AND f.followed_id = u.id
            ) AS is_following,
            ($2::BIGINT IS NOT NULL AND u.id = $2::BIGINT) AS is_owner
        FROM videos v
        JOIN users u ON u.id = v.user_id
        WHERE v.id = $1
          AND u.email_verified = TRUE
        "#,
    )
    .bind(video_id)
    .bind(viewer_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Video owner profile lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load the video channel.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Video channel not found."))?;

    Ok(Json(json!({"profile": profile})))
}

const MAX_SUBTITLE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Serialize, FromRow)]
struct VideoSubtitleTrack {
    id: i64,
    video_id: i64,
    language_code: String,
    label: String,
    is_default: bool,
    created_at: String,
}

fn valid_subtitle_language(value: &str) -> bool {
    if value.len() < 2 || value.len() > 35 {
        return false;
    }

    let mut parts = value.split('-');
    let Some(language) = parts.next() else {
        return false;
    };

    (2..=8).contains(&language.len())
        && language.bytes().all(|b| b.is_ascii_alphabetic())
        && parts.all(|part| {
            (1..=8).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric())
        })
}

fn valid_webvtt(content: &str) -> bool {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);

    if content.contains('\0') || !content.starts_with("WEBVTT") {
        return false;
    }

    let remainder = &content[6..];
    remainder.is_empty()
        || remainder.starts_with('\n')
        || remainder.starts_with('\r')
        || remainder.starts_with(' ')
        || remainder.starts_with('\t')
}

fn parse_srt_timestamp(value: &str) -> Option<u64> {
    let separator = value.rfind(|c| c == ',' || c == '.')?;
    let clock = &value[..separator];
    let millis = &value[separator + 1..];

    if millis.len() != 3 || !millis.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }

    let parts: Vec<&str> = clock.split(':').collect();
    if parts.len() != 3 {
        return None;
    }

    let hours: u64 = parts[0].parse().ok()?;
    let minutes: u64 = parts[1].parse().ok()?;
    let seconds: u64 = parts[2].parse().ok()?;
    let milliseconds: u64 = millis.parse().ok()?;

    if parts[0].is_empty()
        || parts[1].len() != 2
        || parts[2].len() != 2
        || minutes >= 60
        || seconds >= 60
    {
        return None;
    }

    hours
        .checked_mul(3_600_000)?
        .checked_add(minutes.checked_mul(60_000)?)?
        .checked_add(seconds.checked_mul(1_000)?)?
        .checked_add(milliseconds)
}

fn format_vtt_timestamp(milliseconds: u64) -> String {
    let hours = milliseconds / 3_600_000;
    let minutes = (milliseconds / 60_000) % 60;
    let seconds = (milliseconds / 1_000) % 60;
    let millis = milliseconds % 1_000;

    format!("{hours:02}:{minutes:02}:{seconds:02}.{millis:03}")
}

fn convert_srt_to_webvtt(content: &str) -> Option<String> {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);

    if content.contains('\0') {
        return None;
    }

    let normalized = content.replace("\r\n", "\n").replace('\r', "\n");
    let mut output = String::from("WEBVTT\n\n");
    let mut cue_count = 0usize;

    for block in normalized.split("\n\n") {
        let lines: Vec<&str> = block
            .lines()
            .map(str::trim_end)
            .filter(|line| !line.trim().is_empty())
            .collect();

        if lines.is_empty() {
            continue;
        }

        let timing_index = if lines[0].contains("-->") {
            0
        } else if lines.len() > 1
            && lines[0].trim().bytes().all(|b| b.is_ascii_digit())
            && lines[1].contains("-->")
        {
            1
        } else {
            return None;
        };

        let (start, end) = lines[timing_index].split_once("-->")?;
        let start_ms = parse_srt_timestamp(start.trim())?;
        let end_ms = parse_srt_timestamp(end.trim())?;

        if end_ms < start_ms || timing_index + 1 >= lines.len() {
            return None;
        }

        output.push_str(&format!(
            "{} --> {}\n",
            format_vtt_timestamp(start_ms),
            format_vtt_timestamp(end_ms)
        ));

        for line in &lines[timing_index + 1..] {
            output.push_str(line);
            output.push('\n');
        }

        output.push('\n');
        cue_count += 1;
    }

    if cue_count == 0 {
        return None;
    }

    Some(output)
}

fn random_subtitle_key() -> String {
    let mut random = [0u8; 32];
    OsRng.fill_bytes(&mut random);
    format!("{}.vtt", URL_SAFE_NO_PAD.encode(random))
}

async fn require_video_owner(
    db: &PgPool,
    video_id: i64,
    headers: &HeaderMap,
) -> Result<i64, ApiError> {
    let (user_id, _) = require_user(db, headers).await?;

    let owner = sqlx::query_scalar::<_, i64>(
        "SELECT user_id FROM videos WHERE id=$1 AND status <> 'removed'",
    )
    .bind(video_id)
    .fetch_optional(db)
    .await
    .map_err(|err| {
        tracing::error!("Subtitle video-owner lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not verify video ownership.",
        )
    })?;

    if owner != Some(user_id) {
        return Err(error(StatusCode::NOT_FOUND, "Video not found."));
    }

    Ok(user_id)
}

async fn list_video_subtitles(
    State(db): State<PgPool>,
    Path(video_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Vec<VideoSubtitleTrack>>, ApiError> {
    check_hls_video_access(&db, video_id, &headers).await?;

    let tracks = sqlx::query_as::<_, VideoSubtitleTrack>(
        r#"
        SELECT id, video_id, language_code, label, is_default,
               created_at::text AS created_at
        FROM video_subtitle_tracks
        WHERE video_id=$1
        ORDER BY is_default DESC, id
        "#,
    )
    .bind(video_id)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Video subtitles listing failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load subtitles.",
        )
    })?;

    Ok(Json(tracks))
}

async fn upload_video_subtitle(
    State(db): State<PgPool>,
    Path(video_id): Path<i64>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    require_video_owner(&db, video_id, &headers).await?;

    let dir = ensure_storage().await?;
    let mut language_code: Option<String> = None;
    let mut label: Option<String> = None;
    let mut is_default = false;
    let mut default_seen = false;
    let mut subtitle_format: Option<String> = None;
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid subtitle upload."))?
    {
        let name = field.name().unwrap_or("").to_owned();

        match name.as_str() {
            "language_code" => {
                if language_code.is_some() {
                    return Err(error(StatusCode::BAD_REQUEST, "Duplicate language field."));
                }

                let value = field
                    .text()
                    .await
                    .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid subtitle language."))?;
                let value = value.trim().to_ascii_lowercase();

                if !valid_subtitle_language(&value) {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "Use a valid language code, such as en, de, or en-US.",
                    ));
                }

                language_code = Some(value);
            }
            "label" => {
                if label.is_some() {
                    return Err(error(StatusCode::BAD_REQUEST, "Duplicate label field."));
                }

                let value = field
                    .text()
                    .await
                    .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid subtitle label."))?;
                let value = value.trim().to_owned();

                if value.is_empty() || value.chars().count() > 100 {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "Subtitle label must contain 1–100 characters.",
                    ));
                }

                label = Some(value);
            }
            "is_default" => {
                if default_seen {
                    return Err(error(StatusCode::BAD_REQUEST, "Duplicate default field."));
                }
                default_seen = true;

                let value = field
                    .text()
                    .await
                    .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid default field."))?;

                is_default = match value.trim() {
                    "true" | "1" => true,
                    "false" | "0" => false,
                    _ => {
                        return Err(error(
                            StatusCode::BAD_REQUEST,
                            "Default must be true or false.",
                        ));
                    }
                };
            }
            "file" => {
                if file_bytes.is_some() {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "Upload exactly one VTT file.",
                    ));
                }

                let filename = field.file_name().unwrap_or("").to_owned();
                let extension = filename.rsplit('.').next().unwrap_or("");

                let format = if extension.eq_ignore_ascii_case("vtt") {
                    "vtt"
                } else if extension.eq_ignore_ascii_case("srt") {
                    "srt"
                } else {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "Subtitle files must use the .vtt or .srt format.",
                    ));
                };

                subtitle_format = Some(format.to_owned());

                let mut bytes = Vec::new();
                let mut field = field;

                while let Some(chunk) = field
                    .chunk()
                    .await
                    .map_err(|_| error(StatusCode::BAD_REQUEST, "Could not read subtitle file."))?
                {
                    if bytes.len().saturating_add(chunk.len()) > MAX_SUBTITLE_BYTES {
                        return Err(error(
                            StatusCode::PAYLOAD_TOO_LARGE,
                            "Subtitle files cannot exceed 2 MB.",
                        ));
                    }

                    bytes.extend_from_slice(&chunk);
                }

                if bytes.is_empty() {
                    return Err(error(StatusCode::BAD_REQUEST, "Subtitle file is empty."));
                }

                file_bytes = Some(bytes);
            }
            _ => {
                return Err(error(
                    StatusCode::BAD_REQUEST,
                    "Unexpected subtitle upload field.",
                ));
            }
        }
    }

    let language_code =
        language_code.ok_or_else(|| error(StatusCode::BAD_REQUEST, "Language is required."))?;
    let label =
        label.ok_or_else(|| error(StatusCode::BAD_REQUEST, "Subtitle label is required."))?;
    let file_bytes = file_bytes
        .ok_or_else(|| error(StatusCode::BAD_REQUEST, "A VTT or SRT file is required."))?;

    let content = std::str::from_utf8(&file_bytes).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "Subtitle file must contain valid UTF-8 text.",
        )
    })?;

    let storage_bytes = match subtitle_format.as_deref() {
        Some("srt") => {
            let converted = convert_srt_to_webvtt(content).ok_or_else(|| {
                error(
                    StatusCode::BAD_REQUEST,
                    "Invalid SRT file. Check cue numbers, timestamps, and subtitle text.",
                )
            })?;

            let bytes = converted.into_bytes();
            if bytes.len() > MAX_SUBTITLE_BYTES {
                return Err(error(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "Converted subtitles exceed the 2 MB limit.",
                ));
            }
            bytes
        }
        Some("vtt") => {
            if !valid_webvtt(content) {
                return Err(error(
                    StatusCode::BAD_REQUEST,
                    "Invalid WebVTT file. It must start with the WEBVTT signature.",
                ));
            }
            file_bytes
        }
        _ => {
            return Err(error(
                StatusCode::BAD_REQUEST,
                "Unsupported subtitle format.",
            ));
        }
    };

    let storage_key = random_subtitle_key();
    let path = dir.join(&storage_key);

    let mut options = tokio::fs::OpenOptions::new();
    options.write(true).create_new(true);

    #[cfg(unix)]
    {
        options.mode(0o600);
    }

    let mut output = options.open(&path).await.map_err(|err| {
        tracing::error!("Could not create subtitle file: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not store subtitle file.",
        )
    })?;

    let save_result = async {
        output.write_all(&storage_bytes).await?;
        output.sync_all().await?;
        Ok::<(), std::io::Error>(())
    }
    .await;

    drop(output);

    if let Err(err) = save_result {
        let _ = tokio::fs::remove_file(&path).await;
        tracing::error!("Subtitle file write failed: {err}");
        return Err(error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not save subtitle file.",
        ));
    }

    let inserted: Result<VideoSubtitleTrack, ApiError> = async {
        let mut tx = db.begin().await.map_err(|err| {
            tracing::error!("Subtitle transaction failed: {err}");
            error(StatusCode::INTERNAL_SERVER_ERROR, "Could not save subtitle.")
        })?;

        let has_default = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM video_subtitle_tracks WHERE video_id=$1 AND is_default=TRUE)",
        )
        .bind(video_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Subtitle default lookup failed: {err}");
            error(StatusCode::INTERNAL_SERVER_ERROR, "Could not save subtitle.")
        })?;

        let make_default = is_default || !has_default;

        if make_default {
            sqlx::query(
                "UPDATE video_subtitle_tracks SET is_default=FALSE WHERE video_id=$1",
            )
            .bind(video_id)
            .execute(&mut *tx)
            .await
            .map_err(|err| {
                tracing::error!("Could not update default subtitle: {err}");
                error(StatusCode::INTERNAL_SERVER_ERROR, "Could not save subtitle.")
            })?;
        }

        let track = sqlx::query_as::<_, VideoSubtitleTrack>(
            r#"
            INSERT INTO video_subtitle_tracks (
                video_id, language_code, label, storage_key, is_default
            )
            VALUES ($1,$2,$3,$4,$5)
            RETURNING id, video_id, language_code, label, is_default,
                      created_at::text AS created_at
            "#,
        )
        .bind(video_id)
        .bind(&language_code)
        .bind(&label)
        .bind(&storage_key)
        .bind(make_default)
        .fetch_one(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Subtitle database insert failed: {err}");
            error(StatusCode::INTERNAL_SERVER_ERROR, "Could not save subtitle.")
        })?;

        tx.commit().await.map_err(|err| {
            tracing::error!("Subtitle transaction commit failed: {err}");
            error(StatusCode::INTERNAL_SERVER_ERROR, "Could not save subtitle.")
        })?;

        Ok(track)
    }
    .await;

    match inserted {
        Ok(track) => Ok((StatusCode::CREATED, Json(json!({ "subtitle": track })))),
        Err(err) => {
            let _ = tokio::fs::remove_file(&path).await;
            Err(err)
        }
    }
}

async fn video_subtitle_file(
    State(db): State<PgPool>,
    Path((video_id, subtitle_id)): Path<(i64, i64)>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    check_hls_video_access(&db, video_id, &headers).await?;

    let key = sqlx::query_scalar::<_, String>(
        "SELECT storage_key FROM video_subtitle_tracks WHERE id=$1 AND video_id=$2",
    )
    .bind(subtitle_id)
    .bind(video_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Subtitle file lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load subtitle.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Subtitle not found."))?;

    if !valid_video_storage_key(&key) {
        return Err(error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Invalid subtitle storage record.",
        ));
    }

    let bytes = tokio::fs::read(storage_dir().join(key))
        .await
        .map_err(|err| {
            tracing::error!("Could not read subtitle {subtitle_id}: {err}");
            error(StatusCode::NOT_FOUND, "Subtitle file is unavailable.")
        })?;

    if bytes.len() > MAX_SUBTITLE_BYTES {
        return Err(error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Subtitle file is invalid.",
        ));
    }

    let content = std::str::from_utf8(&bytes).map_err(|_| {
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Subtitle file is invalid.",
        )
    })?;

    if !valid_webvtt(content) {
        return Err(error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Subtitle file is invalid.",
        ));
    }

    let mut response = Response::new(Body::from(bytes));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/vtt; charset=utf-8"),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok(response)
}

async fn set_default_video_subtitle(
    State(db): State<PgPool>,
    Path((video_id, subtitle_id)): Path<(i64, i64)>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    require_video_owner(&db, video_id, &headers).await?;

    let mut tx = db.begin().await.map_err(|err| {
        tracing::error!("Subtitle default transaction failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update default subtitle.",
        )
    })?;

    let exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM video_subtitle_tracks WHERE id=$1 AND video_id=$2)",
    )
    .bind(subtitle_id)
    .bind(video_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Subtitle lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update default subtitle.",
        )
    })?;

    if !exists {
        return Err(error(StatusCode::NOT_FOUND, "Subtitle not found."));
    }

    sqlx::query("UPDATE video_subtitle_tracks SET is_default=FALSE WHERE video_id=$1")
        .bind(video_id)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Could not clear default subtitle: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not update default subtitle.",
            )
        })?;

    sqlx::query("UPDATE video_subtitle_tracks SET is_default=TRUE WHERE id=$1 AND video_id=$2")
        .bind(subtitle_id)
        .bind(video_id)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Could not set default subtitle: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not update default subtitle.",
            )
        })?;

    tx.commit().await.map_err(|err| {
        tracing::error!("Subtitle default commit failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update default subtitle.",
        )
    })?;

    Ok(Json(
        json!({ "ok": true, "default_subtitle_id": subtitle_id }),
    ))
}

async fn delete_video_subtitle(
    State(db): State<PgPool>,
    Path((video_id, subtitle_id)): Path<(i64, i64)>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    require_video_owner(&db, video_id, &headers).await?;

    let key = sqlx::query_scalar::<_, String>(
        "SELECT storage_key FROM video_subtitle_tracks WHERE id=$1 AND video_id=$2",
    )
    .bind(subtitle_id)
    .bind(video_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Subtitle deletion lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not delete subtitle.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Subtitle not found."))?;

    sqlx::query("DELETE FROM video_subtitle_tracks WHERE id=$1 AND video_id=$2")
        .bind(subtitle_id)
        .bind(video_id)
        .execute(&db)
        .await
        .map_err(|err| {
            tracing::error!("Subtitle database deletion failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not delete subtitle.",
            )
        })?;

    if valid_video_storage_key(&key) {
        if let Err(err) = tokio::fs::remove_file(storage_dir().join(key)).await {
            if err.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!("Could not remove deleted subtitle file: {err}");
            }
        }
    }

    Ok(Json(json!({ "ok": true })))
}

fn parse_byte_range(value: &str, size: u64) -> Result<(u64, u64), ()> {
    if size == 0 || !value.starts_with("bytes=") || value.contains(',') {
        return Err(());
    }

    let spec = &value[6..];
    let (start_text, end_text) = spec.split_once('-').ok_or(())?;

    if start_text.is_empty() {
        let suffix: u64 = end_text.parse().map_err(|_| ())?;
        if suffix == 0 {
            return Err(());
        }
        let length = suffix.min(size);
        return Ok((size - length, size - 1));
    }

    let start: u64 = start_text.parse().map_err(|_| ())?;
    let end = if end_text.is_empty() {
        size - 1
    } else {
        end_text.parse::<u64>().map_err(|_| {})?.min(size - 1)
    };

    if start >= size || end < start {
        return Err(());
    }

    Ok((start, end))
}

async fn stream_video(
    State(db): State<PgPool>,
    Path(video_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let record = sqlx::query_as::<_, (i64, String, String, Option<String>)>(
        r#"
        SELECT user_id, visibility, status, playback_storage_key
        FROM videos
        WHERE id = $1
        "#,
    )
    .bind(video_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Video playback lookup failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load video.")
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Video not found."))?;

    let (owner_id, visibility, status, playback_key) = record;

    if status != "ready" {
        return Err(error(
            StatusCode::CONFLICT,
            "This video is not ready for playback yet.",
        ));
    }

    if visibility == "private" {
        let viewer = session_user(&db, &headers).await.map_err(|err| {
            tracing::error!("Video viewer session lookup failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify access.",
            )
        })?;

        if viewer.as_ref().map(|user| user.0) != Some(owner_id) {
            return Err(error(StatusCode::NOT_FOUND, "Video not found."));
        }
    }

    let key = playback_key
        .ok_or_else(|| error(StatusCode::CONFLICT, "Processed video file is unavailable."))?;

    if key.is_empty()
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
    {
        tracing::error!("Invalid playback storage key for video {video_id}");
        return Err(error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Video storage record is invalid.",
        ));
    }

    let path = storage_dir().join(key);

    let mut file = tokio::fs::File::open(&path).await.map_err(|err| {
        tracing::error!("Could not open video {video_id}: {err}");
        error(StatusCode::NOT_FOUND, "Video file is unavailable.")
    })?;

    let size = file
        .metadata()
        .await
        .map_err(|err| {
            tracing::error!("Could not read video metadata: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not read video file.",
            )
        })?
        .len();

    if size == 0 {
        return Err(error(StatusCode::NOT_FOUND, "Video file is empty."));
    }

    let range = headers
        .get(header::RANGE)
        .map(|value| value.to_str().map_err(|_| ()))
        .transpose()
        .map_err(|_| error(StatusCode::RANGE_NOT_SATISFIABLE, "Invalid byte range."))?;

    let (start, end, partial) = match range {
        Some(value) => match parse_byte_range(value, size) {
            Ok((start, end)) => (start, end, true),
            Err(()) => {
                let mut response = Response::new(Body::empty());
                *response.status_mut() = StatusCode::RANGE_NOT_SATISFIABLE;
                response.headers_mut().insert(
                    header::CONTENT_RANGE,
                    HeaderValue::from_str(&format!("bytes */{size}")).expect("valid content range"),
                );
                response
                    .headers_mut()
                    .insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
                return Ok(response);
            }
        },
        None => (0, size - 1, false),
    };

    let length = end - start + 1;

    file.seek(SeekFrom::Start(start)).await.map_err(|err| {
        tracing::error!("Video seek failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not seek video.")
    })?;

    let stream = ReaderStream::new(file.take(length));
    let mut response = Response::new(Body::from_stream(stream));

    *response.status_mut() = if partial {
        StatusCode::PARTIAL_CONTENT
    } else {
        StatusCode::OK
    };

    let response_headers = response.headers_mut();
    response_headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("video/mp4"));
    response_headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    response_headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    response_headers.insert(
        header::CONTENT_LENGTH,
        HeaderValue::from_str(&length.to_string()).expect("valid content length"),
    );

    if partial {
        response_headers.insert(
            header::CONTENT_RANGE,
            HeaderValue::from_str(&format!("bytes {start}-{end}/{size}"))
                .expect("valid content range"),
        );
    }

    Ok(response)
}

#[derive(Deserialize)]
struct UpdateLiveReplayDetails {
    title: String,
    description: String,
}

async fn update_live_replay_details(
    State(db): State<PgPool>,
    Path(video_id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<UpdateLiveReplayDetails>,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    let title = input.title.trim().to_owned();
    let description = input.description.trim().to_owned();

    if title.is_empty() || title.chars().count() > 160 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Replay title must contain between 1 and 160 characters.",
        ));
    }

    if description.chars().count() > 3000 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Replay description cannot exceed 3000 characters.",
        ));
    }

    let result = sqlx::query(
        r#"
        UPDATE videos
        SET title=$3,
            description=$4,
            updated_at=NOW()
        WHERE id=$1
          AND user_id=$2
          AND live_broadcast_id IS NOT NULL
          AND status NOT IN ('removed', 'hidden')
        "#,
    )
    .bind(video_id)
    .bind(user_id)
    .bind(&title)
    .bind(&description)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Livestream replay details update failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update replay details.",
        )
    })?;

    if result.rows_affected() == 0 {
        return Err(error(StatusCode::NOT_FOUND, "Replay not found."));
    }

    Ok(Json(json!({
        "ok": true,
        "title": title,
        "description": description
    })))
}

async fn update_live_broadcast_replay_details(
    State(db): State<PgPool>,
    Path(broadcast_id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<UpdateLiveReplayDetails>,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    if broadcast_id <= 0 {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid livestream ID."));
    }

    let title = input.title.trim().to_owned();
    let description = input.description.trim().to_owned();

    if title.is_empty() || title.chars().count() > 160 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Replay title must contain between 1 and 160 characters.",
        ));
    }

    if description.chars().count() > 3000 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Replay description cannot exceed 3000 characters.",
        ));
    }

    let mut tx = db.begin().await.map_err(|err| {
        tracing::error!("Could not begin livestream replay update: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update livestream replay details.",
        )
    })?;

    let broadcast_result = sqlx::query(
        r#"
        UPDATE live_broadcasts
        SET title = $3,
            description = $4,
            updated_at = NOW()
        WHERE id = $1 AND user_id = $2
        "#,
    )
    .bind(broadcast_id)
    .bind(user_id)
    .bind(&title)
    .bind(&description)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Livestream metadata update failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update livestream details.",
        )
    })?;

    if broadcast_result.rows_affected() == 0 {
        let _ = tx.rollback().await;
        return Err(error(StatusCode::NOT_FOUND, "Livestream not found."));
    }

    let replay_result = sqlx::query(
        r#"
        UPDATE videos
        SET title = $3,
            description = $4,
            updated_at = NOW()
        WHERE live_broadcast_id = $1
          AND user_id = $2
          AND status NOT IN ('removed', 'hidden')
        "#,
    )
    .bind(broadcast_id)
    .bind(user_id)
    .bind(&title)
    .bind(&description)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Livestream replay segment update failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update replay segments.",
        )
    })?;

    let updated_segments = replay_result.rows_affected();

    tx.commit().await.map_err(|err| {
        tracing::error!("Livestream replay update commit failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not save livestream replay details.",
        )
    })?;

    Ok(Json(json!({
        "ok": true,
        "broadcast_id": broadcast_id,
        "title": title,
        "description": description,
        "updated_segments": updated_segments
    })))
}

#[derive(Deserialize)]
struct LiveReplayProgressInput {
    video_id: i64,
    #[serde(rename = "current_time")]
    current_time_seconds: f64,
}

async fn get_live_replay_progress(
    State(db): State<PgPool>,
    Path(broadcast_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    if broadcast_id <= 0 {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid livestream ID."));
    }

    let record = sqlx::query_as::<_, (i64, f64, i64)>(
        r#"
        SELECT p.video_id,
               p.current_time_seconds,
               FLOOR(EXTRACT(EPOCH FROM p.updated_at) * 1000)::BIGINT
        FROM live_replay_progress p
        JOIN videos v ON v.id = p.video_id
        WHERE p.user_id = $1
          AND p.broadcast_id = $2
          AND v.live_broadcast_id = $2
          AND v.status = 'ready'
          AND (v.visibility <> 'private' OR v.user_id = $1)
        "#,
    )
    .bind(user_id)
    .bind(broadcast_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Live replay progress lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load replay progress.",
        )
    })?;

    let progress = record.map(|(video_id, current_time, updated_at)| {
        json!({
            "broadcast_id": broadcast_id,
            "video_id": video_id,
            "current_time": current_time,
            "updated_at": updated_at
        })
    });

    Ok(Json(json!({"progress": progress})))
}

async fn save_live_replay_progress(
    State(db): State<PgPool>,
    Path(broadcast_id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<LiveReplayProgressInput>,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    if broadcast_id <= 0 || input.video_id <= 0 {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid replay progress."));
    }

    if !input.current_time_seconds.is_finite()
        || input.current_time_seconds < 0.0
        || input.current_time_seconds > 7200.0
    {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Replay position must be between 0 and 7200 seconds.",
        ));
    }

    let video = sqlx::query_as::<_, (i64, String, String, Option<i64>)>(
        r#"
        SELECT user_id, visibility, status, duration_ms
        FROM videos
        WHERE id = $1 AND live_broadcast_id = $2
        "#,
    )
    .bind(input.video_id)
    .bind(broadcast_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Replay progress video lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not validate replay segment.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Replay segment not found."))?;

    let (owner_id, visibility, status, duration_ms) = video;

    if status != "ready" {
        return Err(error(StatusCode::CONFLICT, "Replay segment is not ready."));
    }

    if visibility == "private" && owner_id != user_id {
        return Err(error(StatusCode::NOT_FOUND, "Replay segment not found."));
    }

    if let Some(duration_ms) = duration_ms {
        if duration_ms > 0 && input.current_time_seconds > duration_ms as f64 / 1000.0 + 5.0 {
            return Err(error(
                StatusCode::BAD_REQUEST,
                "Replay position exceeds the segment duration.",
            ));
        }
    }

    let updated_at = sqlx::query_scalar::<_, i64>(
        r#"
        INSERT INTO live_replay_progress (
            user_id, broadcast_id, video_id, current_time_seconds, updated_at
        )
        VALUES ($1, $2, $3, $4, NOW())
        ON CONFLICT (user_id, broadcast_id)
        DO UPDATE SET
            video_id = EXCLUDED.video_id,
            current_time_seconds = EXCLUDED.current_time_seconds,
            updated_at = NOW()
        RETURNING FLOOR(EXTRACT(EPOCH FROM updated_at) * 1000)::BIGINT
        "#,
    )
    .bind(user_id)
    .bind(broadcast_id)
    .bind(input.video_id)
    .bind(input.current_time_seconds)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Live replay progress save failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not save replay progress.",
        )
    })?;

    Ok(Json(json!({
        "ok": true,
        "broadcast_id": broadcast_id,
        "video_id": input.video_id,
        "current_time": input.current_time_seconds,
        "updated_at": updated_at
    })))
}

async fn delete_live_replay_progress(
    State(db): State<PgPool>,
    Path(broadcast_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    if broadcast_id <= 0 {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid livestream ID."));
    }

    sqlx::query("DELETE FROM live_replay_progress WHERE user_id = $1 AND broadcast_id = $2")
        .bind(user_id)
        .bind(broadcast_id)
        .execute(&db)
        .await
        .map_err(|err| {
            tracing::error!("Live replay progress deletion failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not clear replay progress.",
            )
        })?;

    Ok(Json(json!({"ok": true})))
}

async fn ensure_replay_publishable(
    db: &PgPool,
    broadcast_id: i64,
    user_id: i64,
) -> Result<(), ApiError> {
    let record = sqlx::query_as::<_, (String, bool, bool)>(
        r#"
        SELECT b.status,
               EXISTS (
                   SELECT 1 FROM videos v
                   WHERE v.live_broadcast_id = b.id
                     AND v.user_id = b.user_id
                     AND v.status NOT IN ('removed', 'hidden')
               ),
               NOT EXISTS (
                   SELECT 1 FROM videos v
                   WHERE v.live_broadcast_id = b.id
                     AND v.user_id = b.user_id
                     AND v.status NOT IN ('ready', 'removed', 'hidden')
               )
        FROM live_broadcasts b
        WHERE b.id = $1 AND b.user_id = $2
        "#,
    )
    .bind(broadcast_id)
    .bind(user_id)
    .fetch_optional(db)
    .await
    .map_err(|err| {
        tracing::error!("Replay publishing check failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not check replay publishing status.",
        )
    })?;

    let Some((status, has_segments, all_ready)) = record else {
        return Err(error(StatusCode::NOT_FOUND, "Livestream replay not found."));
    };

    if status != "ended" {
        return Err(error(
            StatusCode::CONFLICT,
            "End the broadcast before publishing its replay.",
        ));
    }

    if !has_segments || !all_ready {
        return Err(error(
            StatusCode::CONFLICT,
            "Wait for every replay segment to finish processing before publishing.",
        ));
    }

    Ok(())
}

#[derive(Debug, Deserialize)]
struct ScheduleVideoInput {
    scheduled_at: String,
    visibility: String,
}

async fn schedule_video(
    State(db): State<PgPool>,
    Path(video_id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<ScheduleVideoInput>,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    if video_id <= 0 {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid video ID."));
    }

    if !matches!(input.visibility.as_str(), "public" | "unlisted") {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Scheduled visibility must be public or unlisted.",
        ));
    }

    let requested_time = input.scheduled_at.trim();
    if requested_time.is_empty() || requested_time.len() > 64 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Provide a valid scheduled date and time.",
        ));
    }

    let schedule_timestamp = sqlx::query_scalar::<_, String>("SELECT $1::timestamptz::text")
        .bind(requested_time)
        .fetch_one(&db)
        .await
        .map_err(|err| {
            let invalid_timestamp = matches!(
                &err,
                sqlx::Error::Database(database_error)
                    if matches!(
                        database_error.code().as_deref(),
                        Some("22007" | "22008" | "22009" | "22P02")
                    )
            );

            if invalid_timestamp {
                error(
                    StatusCode::BAD_REQUEST,
                    "Scheduled time must be a valid ISO date and time.",
                )
            } else {
                tracing::error!("Video schedule parsing failed: {err}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not validate scheduled time.",
                )
            }
        })?;

    let mut tx = db.begin().await.map_err(|err| {
        tracing::error!("Video scheduling transaction failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not schedule video.",
        )
    })?;

    let current = sqlx::query_as::<_, (String, Option<i64>, Option<String>)>(
        r#"
        SELECT status, live_broadcast_id, scheduled_publish_at::text
        FROM videos
        WHERE id = $1 AND user_id = $2
        FOR UPDATE
        "#,
    )
    .bind(video_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Video schedule lock failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not schedule video.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Video not found."))?;

    if current.1.is_some() {
        return Err(error(
            StatusCode::CONFLICT,
            "Livestream replays use their existing replay publishing controls.",
        ));
    }

    if !["processing", "ready"].contains(&current.0.as_str()) {
        return Err(error(
            StatusCode::CONFLICT,
            "Only videos that are processing or ready can be scheduled.",
        ));
    }

    if current.2.is_some() {
        return Err(error(
            StatusCode::CONFLICT,
            "This video already has a scheduled publication.",
        ));
    }

    let time_is_valid = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT $1::timestamptz > NOW() + INTERVAL '1 minute'
           AND $1::timestamptz <= NOW() + INTERVAL '365 days'
        "#,
    )
    .bind(&schedule_timestamp)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Video schedule range check failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not validate scheduled time.",
        )
    })?;

    if !time_is_valid {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Choose a time at least one minute in the future and within the next year.",
        ));
    }

    sqlx::query(
        r#"
        UPDATE videos
        SET visibility = 'private',
            published_at = NULL,
            scheduled_publish_at = $3::timestamptz,
            scheduled_visibility = $4,
            updated_at = NOW()
        WHERE id = $1 AND user_id = $2
        "#,
    )
    .bind(video_id)
    .bind(user_id)
    .bind(&schedule_timestamp)
    .bind(&input.visibility)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Video schedule update failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not schedule video.",
        )
    })?;

    tx.commit().await.map_err(|err| {
        tracing::error!("Video schedule commit failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not schedule video.",
        )
    })?;

    Ok(Json(json!({
        "ok": true,
        "video_id": video_id,
        "scheduled_publish_at": schedule_timestamp,
        "scheduled_visibility": input.visibility,
        "message": "Video scheduled. It will remain private until it is ready and the scheduled time arrives."
    })))
}

async fn cancel_video_schedule(
    State(db): State<PgPool>,
    Path(video_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    if video_id <= 0 {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid video ID."));
    }

    let result = sqlx::query(
        r#"
        UPDATE videos
        SET scheduled_publish_at = NULL,
            scheduled_visibility = NULL,
            visibility = 'private',
            published_at = NULL,
            updated_at = NOW()
        WHERE id = $1
          AND user_id = $2
          AND scheduled_publish_at IS NOT NULL
          AND status NOT IN ('removed', 'hidden')
        "#,
    )
    .bind(video_id)
    .bind(user_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Video schedule cancellation failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not cancel video schedule.",
        )
    })?;

    if result.rows_affected() == 0 {
        let owned = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM videos WHERE id = $1 AND user_id = $2)",
        )
        .bind(video_id)
        .bind(user_id)
        .fetch_one(&db)
        .await
        .map_err(|err| {
            tracing::error!("Video schedule ownership check failed: {err}");
            error(StatusCode::INTERNAL_SERVER_ERROR, "Could not verify video.")
        })?;

        return if owned {
            Err(error(
                StatusCode::CONFLICT,
                "This video does not have an active schedule.",
            ))
        } else {
            Err(error(StatusCode::NOT_FOUND, "Video not found."))
        };
    }

    Ok(Json(json!({
        "ok": true,
        "message": "Schedule cancelled. The video remains private."
    })))
}

async fn publish_due_videos_once(db: &PgPool) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;

    let due_ids = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT id
        FROM videos
        WHERE status = 'ready'
          AND scheduled_publish_at IS NOT NULL
          AND scheduled_publish_at <= NOW()
          AND scheduled_visibility IN ('public', 'unlisted')
        ORDER BY scheduled_publish_at, id
        LIMIT 50
        FOR UPDATE SKIP LOCKED
        "#,
    )
    .fetch_all(&mut *tx)
    .await?;

    for video_id in due_ids {
        let result = sqlx::query(
            r#"
            UPDATE videos
            SET visibility = scheduled_visibility,
                published_at = NOW(),
                scheduled_publish_at = NULL,
                scheduled_visibility = NULL,
                updated_at = NOW()
            WHERE id = $1
              AND status = 'ready'
              AND scheduled_publish_at <= NOW()
              AND scheduled_visibility IN ('public', 'unlisted')
            "#,
        )
        .bind(video_id)
        .execute(&mut *tx)
        .await?;

        if result.rows_affected() == 1 {
            tracing::info!("Published scheduled video {video_id}");
        }
    }

    tx.commit().await?;
    Ok(())
}

fn start_scheduled_video_publisher(db: PgPool) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(15));

        loop {
            interval.tick().await;

            if let Err(err) = publish_due_videos_once(&db).await {
                tracing::error!("Scheduled video publisher failed: {err}");
            }
        }
    });
}

#[derive(Deserialize)]
struct UpdateVideoVisibility {
    visibility: String,
}

async fn update_video_visibility(
    State(db): State<PgPool>,
    Path(video_id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<UpdateVideoVisibility>,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    if !matches!(input.visibility.as_str(), "private" | "unlisted" | "public") {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Visibility must be private, unlisted, or public.",
        ));
    }

    let current = sqlx::query_as::<_, (Option<i64>, bool)>(
        "SELECT live_broadcast_id, scheduled_publish_at IS NOT NULL
         FROM videos
         WHERE id = $1 AND user_id = $2
           AND status NOT IN ('removed', 'hidden')",
    )
    .bind(video_id)
    .bind(user_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Video visibility lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not check video visibility.",
        )
    })?;

    let Some((live_broadcast_id, is_scheduled)) = current else {
        return Err(error(StatusCode::NOT_FOUND, "Video not found."));
    };

    if is_scheduled {
        return Err(error(
            StatusCode::CONFLICT,
            "Cancel the scheduled publication before changing visibility.",
        ));
    }

    if input.visibility != "private" {
        if let Some(broadcast_id) = live_broadcast_id {
            ensure_replay_publishable(&db, broadcast_id, user_id).await?;
        }
    }

    let result = sqlx::query(
        r#"
        UPDATE videos
        SET visibility = $3,
            published_at = CASE
                WHEN $3 = 'public' AND visibility <> 'public' THEN NOW()
                ELSE published_at
            END,
            updated_at = NOW()
        WHERE id = $1
          AND user_id = $2
          AND scheduled_publish_at IS NULL
          AND status NOT IN ('removed', 'hidden')
        "#,
    )
    .bind(video_id)
    .bind(user_id)
    .bind(&input.visibility)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Video visibility update failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update video visibility.",
        )
    })?;

    if result.rows_affected() == 0 {
        return Err(error(
            StatusCode::CONFLICT,
            "The video changed or was scheduled. Refresh the channel and try again.",
        ));
    }

    Ok(Json(json!({
        "ok": true,
        "visibility": input.visibility
    })))
}

async fn update_replay_visibility(
    State(db): State<PgPool>,
    Path(broadcast_id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<UpdateVideoVisibility>,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    if broadcast_id <= 0 {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid livestream ID."));
    }

    if !matches!(input.visibility.as_str(), "private" | "unlisted" | "public") {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Visibility must be private, unlisted, or public.",
        ));
    }

    if input.visibility != "private" {
        ensure_replay_publishable(&db, broadcast_id, user_id).await?;
    }

    let result = sqlx::query(
        r#"
        UPDATE videos
        SET visibility = $3,
            published_at = CASE
                WHEN $3 = 'public' AND visibility <> 'public' THEN NOW()
                ELSE published_at
            END,
            updated_at = NOW()
        WHERE live_broadcast_id = $1
          AND user_id = $2
          AND status NOT IN ('removed', 'hidden')
        "#,
    )
    .bind(broadcast_id)
    .bind(user_id)
    .bind(&input.visibility)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Replay visibility update failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update replay visibility.",
        )
    })?;

    let updated_segments = result.rows_affected();
    if updated_segments == 0 {
        return Err(error(StatusCode::NOT_FOUND, "Livestream replay not found."));
    }

    Ok(Json(json!({
        "ok": true,
        "broadcast_id": broadcast_id,
        "visibility": input.visibility,
        "updated_segments": updated_segments
    })))
}

async fn retry_live_replay_processing(
    State(db): State<PgPool>,
    Path(video_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    let record = sqlx::query_as::<_, (String, bool)>(
        r#"
        SELECT v.source_storage_key,
               EXISTS (
                   SELECT 1
                   FROM live_recording_segments s
                   WHERE s.video_id = v.id
                     AND s.broadcast_id = v.live_broadcast_id
               )
        FROM videos v
        WHERE v.id = $1
          AND v.user_id = $2
          AND v.live_broadcast_id IS NOT NULL
          AND v.status = 'failed'
        "#,
    )
    .bind(video_id)
    .bind(user_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Livestream replay retry lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not check this replay.",
        )
    })?;

    let Some((source_key, is_recorded_segment)) = record else {
        return Err(error(
            StatusCode::NOT_FOUND,
            "Failed livestream replay not found.",
        ));
    };

    if !is_recorded_segment || !valid_video_storage_key(&source_key) {
        return Err(error(
            StatusCode::CONFLICT,
            "This recording cannot be retried.",
        ));
    }

    let root = tokio::fs::canonicalize(storage_dir())
        .await
        .map_err(|err| {
            tracing::error!("Replay storage lookup failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Private recording storage is unavailable.",
            )
        })?;

    let source_path = tokio::fs::canonicalize(root.join(&source_key))
        .await
        .map_err(|_| {
            error(
                StatusCode::CONFLICT,
                "The original recording source is missing. This replay cannot be retried.",
            )
        })?;

    if source_path.parent() != Some(root.as_path()) {
        return Err(error(
            StatusCode::CONFLICT,
            "The original recording source is unavailable.",
        ));
    }

    let metadata = tokio::fs::metadata(&source_path).await.map_err(|_| {
        error(
            StatusCode::CONFLICT,
            "The original recording source is unavailable.",
        )
    })?;

    if !metadata.is_file() || metadata.len() == 0 {
        return Err(error(
            StatusCode::CONFLICT,
            "The original recording source is empty or unavailable.",
        ));
    }

    let result = sqlx::query(
        r#"
        UPDATE videos
        SET status = 'processing',
            processing_attempts = 0,
            processing_error = NULL,
            processing_claimed_at = NULL,
            processing_claim_token = NULL,
            updated_at = NOW()
        WHERE id = $1
          AND user_id = $2
          AND live_broadcast_id IS NOT NULL
          AND status = 'failed'
        "#,
    )
    .bind(video_id)
    .bind(user_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Livestream replay retry update failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not queue this replay.",
        )
    })?;

    if result.rows_affected() != 1 {
        return Err(error(
            StatusCode::CONFLICT,
            "This replay has already been queued or changed.",
        ));
    }

    Ok(Json(json!({
        "id": video_id,
        "status": "processing",
        "message": "Replay queued for processing."
    })))
}

async fn delete_video(
    State(db): State<PgPool>,
    Path(video_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    let result = sqlx::query(
        r#"
        UPDATE videos
        SET status = 'removed', updated_at = NOW()
        WHERE id = $1 AND user_id = $2 AND status <> 'removed'
        "#,
    )
    .bind(video_id)
    .bind(user_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Video removal failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not remove video.")
    })?;

    if result.rows_affected() == 0 {
        return Err(error(StatusCode::NOT_FOUND, "Video not found."));
    }

    Ok(Json(json!({"ok": true})))
}

#[derive(Debug, Serialize, FromRow)]
struct MusicVideoSummary {
    id: i64,
    video_id: i64,
    title: String,
    description: String,
    visibility: String,
    status: String,
    duration_ms: i64,
    view_count: i64,
    created_at: String,
}

async fn list_music_videos(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<MusicVideoSummary>>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    let rows = sqlx::query_as::<_, MusicVideoSummary>(
        r#"
        SELECT mv.id, mv.video_id, mv.title, mv.description,
               mv.visibility, mv.status, mv.duration_ms,
               COALESCE(v.view_count, 0)::BIGINT AS view_count,
               mv.created_at::text AS created_at
        FROM music_videos mv
        JOIN videos v ON v.id = mv.video_id
        WHERE mv.artist_id = $1
          AND mv.status <> 'removed'
          AND v.status <> 'removed'
        ORDER BY mv.created_at DESC, mv.id DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Music-video library query failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load music videos.",
        )
    })?;

    Ok(Json(rows))
}

async fn upload_music_video(
    State(db): State<PgPool>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;
    let dir = ensure_storage().await?;

    let artist_exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM music_artists WHERE user_id = $1)",
    )
    .bind(user_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Music artist lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not verify artist profile.",
        )
    })?;

    if !artist_exists {
        return Err(error(
            StatusCode::CONFLICT,
            "Create your music artist profile before uploading a music video.",
        ));
    }

    let mut title: Option<String> = None;
    let mut description = String::new();
    let mut visibility = "private".to_owned();
    let mut release_id: Option<i64> = None;
    let mut track_id: Option<i64> = None;
    let mut upload: Option<TempVideo> = None;
    let mut extension: Option<String> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid music-video upload."))?
    {
        let name = field.name().unwrap_or("").to_owned();

        match name.as_str() {
            "title" => {
                if title.is_some() {
                    return Err(error(StatusCode::BAD_REQUEST, "Duplicate title field."));
                }
                let value = field
                    .text()
                    .await
                    .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid title."))?
                    .trim()
                    .to_owned();
                if value.is_empty() || value.chars().count() > 160 {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "Title must contain 1–160 characters.",
                    ));
                }
                title = Some(value);
            }
            "description" => {
                description = field
                    .text()
                    .await
                    .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid description."))?;
                if description.chars().count() > 3000 {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "Description cannot exceed 3,000 characters.",
                    ));
                }
            }
            "visibility" => {
                visibility = field
                    .text()
                    .await
                    .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid visibility."))?;
                if !["private", "unlisted", "public"].contains(&visibility.as_str()) {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "Visibility must be private, unlisted, or public.",
                    ));
                }
            }
            "release_id" | "track_id" => {
                let value = field
                    .text()
                    .await
                    .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid music association."))?;
                if !value.trim().is_empty() {
                    let parsed = value
                        .trim()
                        .parse::<i64>()
                        .ok()
                        .filter(|id| *id > 0)
                        .ok_or_else(|| {
                            error(StatusCode::BAD_REQUEST, "Invalid release or track ID.")
                        })?;
                    if name == "release_id" {
                        release_id = Some(parsed);
                    } else {
                        track_id = Some(parsed);
                    }
                }
            }
            "file" => {
                if upload.is_some() {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "Upload exactly one video file.",
                    ));
                }
                let filename = field.file_name().unwrap_or("").to_owned();
                let ext = filename
                    .rsplit('.')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if !["mp4", "webm", "mov", "mkv"].contains(&ext.as_str()) {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "Supported formats are MP4, WebM, MOV, and MKV.",
                    ));
                }

                let mut temp = TempVideo::create(&dir).await?;
                let mut field = field;
                while let Some(chunk) = field
                    .chunk()
                    .await
                    .map_err(|_| error(StatusCode::BAD_REQUEST, "Could not read uploaded video."))?
                {
                    temp.write_chunk(&chunk).await?;
                }
                if temp.size == 0 {
                    return Err(error(StatusCode::BAD_REQUEST, "The video file is empty."));
                }
                temp.finish().await?;
                extension = Some(ext);
                upload = Some(temp);
            }
            _ => {
                return Err(error(
                    StatusCode::BAD_REQUEST,
                    "Unexpected music-video upload field.",
                ))
            }
        }
    }

    let title =
        title.ok_or_else(|| error(StatusCode::BAD_REQUEST, "A music-video title is required."))?;
    let extension =
        extension.ok_or_else(|| error(StatusCode::BAD_REQUEST, "A video file is required."))?;
    let upload =
        upload.ok_or_else(|| error(StatusCode::BAD_REQUEST, "A video file is required."))?;

    if let Some(id) = release_id {
        let valid = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM music_releases WHERE id=$1 AND artist_id=$2)",
        )
        .bind(id)
        .bind(user_id)
        .fetch_one(&db)
        .await
        .map_err(|_| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify release.",
            )
        })?;
        if !valid {
            return Err(error(
                StatusCode::NOT_FOUND,
                "Music release not found for this artist.",
            ));
        }
    }

    if let Some(id) = track_id {
        let valid = sqlx::query_scalar::<_, bool>(
            r#"
            SELECT EXISTS(
                SELECT 1 FROM music_tracks
                WHERE id=$1 AND artist_id=$2
                  AND ($3::BIGINT IS NULL OR release_id=$3)
            )
            "#,
        )
        .bind(id)
        .bind(user_id)
        .bind(release_id)
        .fetch_one(&db)
        .await
        .map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "Could not verify track."))?;
        if !valid {
            return Err(error(
                StatusCode::NOT_FOUND,
                "Music track not found for this artist or release.",
            ));
        }
    }

    let duration_ms = probe_video(&upload.path, &extension).await?;
    let (video_width, video_height) = probe_video_dimensions(&upload.path).await?;
    if duration_ms <= 0 || duration_ms > (MAX_DURATION_SECONDS as i64 * 1000) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Music-video duration is outside the supported limit.",
        ));
    }

    let source_bytes = upload.size as i64;
    let (storage_key, final_path) = upload.promote(&extension).await?;

    let result = async {
        let mut tx = db.begin().await.map_err(|_| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not start video upload transaction.",
            )
        })?;

        let video_id = sqlx::query_scalar::<_, i64>(
            r#"
            INSERT INTO videos (
                user_id, title, description, source_storage_key,
                source_format, source_bytes, duration_ms, visibility, is_short,
                video_width, video_height, published_at
            )
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,FALSE,$9,$10,
                    CASE WHEN $8='private' THEN NULL ELSE NOW() END)
            RETURNING id
            "#,
        )
        .bind(user_id)
        .bind(&title)
        .bind(&description)
        .bind(&storage_key)
        .bind(&extension)
        .bind(source_bytes)
        .bind(duration_ms)
        .bind(&visibility)
        .bind(video_width)
        .bind(video_height)
        .fetch_one(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Music video processing job insert failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not queue music video.",
            )
        })?;

        let music_video_id = sqlx::query_scalar::<_, i64>(
            r#"
            INSERT INTO music_videos (
                artist_id, release_id, track_id, title, description,
                video_storage_key, source_format, duration_ms, source_bytes,
                visibility, status, published_at, video_id
            )
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,'processing',
                    CASE WHEN $10='private' THEN NULL ELSE NOW() END,$11)
            RETURNING id
            "#,
        )
        .bind(user_id)
        .bind(release_id)
        .bind(track_id)
        .bind(&title)
        .bind(&description)
        .bind(&storage_key)
        .bind(&extension)
        .bind(duration_ms)
        .bind(source_bytes)
        .bind(&visibility)
        .bind(video_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Music video record insert failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not create music video record.",
            )
        })?;

        tx.commit().await.map_err(|_| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not finish music-video upload.",
            )
        })?;

        Ok::<Value, ApiError>(json!({
            "music_video_id": music_video_id,
            "video_id": video_id,
            "title": title,
            "status": "processing",
            "message": "Music video uploaded and queued for processing."
        }))
    }
    .await;

    match result {
        Ok(data) => Ok((StatusCode::ACCEPTED, Json(data))),
        Err(err) => {
            let _ = tokio::fs::remove_file(&final_path).await;
            Err(err)
        }
    }
}

pub fn router(db: PgPool) -> Router {
    start_scheduled_video_publisher(db.clone());

    Router::new()
        .route("/v1/videos/search", get(search_public_videos))
        .route("/v1/videos", get(list_public).post(upload_video))
        .route(
            "/v1/music/videos",
            get(list_music_videos).post(upload_music_video),
        )
        .route("/v1/videos/mine", get(list_mine))
        .route(
            "/v1/videos/replays/:broadcast_id/visibility",
            axum::routing::put(update_replay_visibility),
        )
        .route("/v1/videos/shorts", get(list_shorts))
        .route("/v1/videos/channel/:username", get(list_channel))
        .route("/v1/videos/:video_id/owner", get(video_owner_profile))
        .route("/v1/videos/:video_id/poster", get(video_poster))
        .route("/v1/videos/:video_id/stream", get(stream_video))
        .route(
            "/v1/videos/:video_id/subtitles",
            get(list_video_subtitles).post(upload_video_subtitle),
        )
        .route(
            "/v1/videos/:video_id/subtitles/:subtitle_id/file",
            get(video_subtitle_file),
        )
        .route(
            "/v1/videos/:video_id/subtitles/:subtitle_id/default",
            axum::routing::put(set_default_video_subtitle),
        )
        .route(
            "/v1/videos/:video_id/subtitles/:subtitle_id",
            axum::routing::delete(delete_video_subtitle),
        )
        .route(
            "/v1/videos/:video_id/hls/master.m3u8",
            get(hls_master_playlist),
        )
        .route(
            "/v1/videos/:video_id/hls/renditions/:rendition_id/index.m3u8",
            get(hls_rendition_playlist),
        )
        .route(
            "/v1/videos/:video_id/hls/renditions/:rendition_id/segments/:segment_name",
            get(hls_segment),
        )
        .route(
            "/v1/videos/:video_id/hls/audio/:audio_id/index.m3u8",
            get(hls_audio_playlist),
        )
        .route(
            "/v1/videos/:video_id/hls/audio/:audio_id/segments/:segment_name",
            get(hls_audio_segment),
        )
        .route(
            "/v1/videos/:video_id/replay",
            axum::routing::put(update_live_replay_details),
        )
        .route(
            "/v1/videos/replays/:broadcast_id/details",
            axum::routing::put(update_live_broadcast_replay_details),
        )
        .route(
            "/v1/videos/replays/:broadcast_id/progress",
            get(get_live_replay_progress)
                .put(save_live_replay_progress)
                .delete(delete_live_replay_progress),
        )
        .route(
            "/v1/videos/:video_id/visibility",
            axum::routing::put(update_video_visibility),
        )
        .route(
            "/v1/videos/:video_id/schedule",
            axum::routing::post(schedule_video).delete(cancel_video_schedule),
        )
        .route(
            "/v1/videos/:video_id/retry-processing",
            axum::routing::post(retry_live_replay_processing),
        )
        .route("/v1/videos/:video_id", axum::routing::delete(delete_video))
        .layer(DefaultBodyLimit::max(MAX_VIDEO_BYTES + 1024 * 1024))
        .with_state(db)
}

#[cfg(test)]
mod video_validation_tests {
    use super::*;

    #[test]
    fn rendition_playlist_rewrites_segment_paths() {
        let source = "#EXTM3U\n#EXTINF:4.0,\nsegments/seg_00001.ts\n";
        let result =
            rewrite_hls_playlist(source, "seg", "/v1/videos/7/hls/renditions/3/segments/").unwrap();

        assert!(result.contains("#EXTM3U"));
        assert!(result.contains("/v1/videos/7/hls/renditions/3/segments/seg_00001.ts"));
        assert!(!result.contains("\nsegments/seg_00001.ts\n"));
    }

    #[test]
    fn audio_playlist_rewrites_segment_paths() {
        let source = "#EXTM3U\nsegments/audio_00001.ts\n";
        let result =
            rewrite_hls_playlist(source, "audio", "/v1/videos/7/hls/audio/4/segments/").unwrap();

        assert!(result.contains("/v1/videos/7/hls/audio/4/segments/audio_00001.ts"));
    }

    #[test]
    fn playlist_rewriter_preserves_empty_and_tag_lines() {
        let source = "#EXTM3U\n\n#EXT-X-VERSION:3\n";
        let result = rewrite_hls_playlist(source, "seg", "/segments/").unwrap();

        assert_eq!(result, source);
    }

    #[test]
    fn playlist_rewriter_rejects_traversal_and_invalid_paths() {
        for source in [
            "segments/../secret.ts\n",
            "../secret.ts\n",
            "other_00001.ts\n",
            "segments/wrong_00001.ts\n",
            "https://example.com/segment.ts\n",
        ] {
            assert!(
                rewrite_hls_playlist(source, "seg", "/segments/").is_err(),
                "unexpectedly accepted playlist: {source:?}"
            );
        }
    }

    #[test]
    fn playlist_rewriter_rejects_unsafe_segment_prefix() {
        assert!(
            rewrite_hls_playlist("segments/seg_00001.ts\n", "../unsafe", "/segments/",).is_err()
        );
    }

    #[test]
    fn storage_key_accepts_safe_names() {
        assert!(valid_video_storage_key("video_123.mp4"));
        assert!(valid_video_storage_key("abc-XYZ_09.ts"));
    }

    #[test]
    fn storage_key_rejects_unsafe_names() {
        assert!(!valid_video_storage_key(""));
        assert!(!valid_video_storage_key("../secret.mp4"));
        assert!(!valid_video_storage_key("folder/file.mp4"));
        assert!(!valid_video_storage_key("name with spaces.mp4"));
        assert!(!valid_video_storage_key(&"a".repeat(161)));
    }

    #[test]
    fn hls_segment_accepts_expected_names() {
        assert!(valid_hls_segment_name("seg_00001.ts", "seg"));
        assert!(valid_hls_segment_name("seg_1.ts", "seg"));
        assert!(valid_hls_segment_name(
            "random_prefix_12345.ts",
            "random_prefix"
        ));
    }

    #[test]
    fn hls_segment_rejects_traversal_and_wrong_prefixes() {
        assert!(!valid_hls_segment_name("../seg_00001.ts", "seg"));
        assert!(!valid_hls_segment_name("other_00001.ts", "seg"));
        assert!(!valid_hls_segment_name("seg_.ts", "seg"));
        assert!(!valid_hls_segment_name("seg_abc.ts", "seg"));
        assert!(!valid_hls_segment_name("seg_001.ts.m3u8", "seg"));
    }

    #[test]
    fn subtitle_language_accepts_valid_tags() {
        assert!(valid_subtitle_language("en"));
        assert!(valid_subtitle_language("en-US"));
        assert!(valid_subtitle_language("pt-BR"));
        assert!(valid_subtitle_language("zh-Hans"));
    }

    #[test]
    fn subtitle_language_rejects_invalid_tags() {
        assert!(!valid_subtitle_language(""));
        assert!(!valid_subtitle_language("e"));
        assert!(!valid_subtitle_language("en--US"));
        assert!(!valid_subtitle_language("-en"));
        assert!(!valid_subtitle_language("en-US-"));
        assert!(!valid_subtitle_language("en_US"));
        assert!(!valid_subtitle_language("en US"));
    }

    #[test]
    fn srt_converts_to_webvtt() {
        let source = "1\r\n00:00:01,000 --> 00:00:03,500\r\nHello world\r\n\r\n2\r\n00:00:04,000 --> 00:00:05,000\r\nSecond line\r\n";

        let converted = convert_srt_to_webvtt(source).unwrap();

        assert!(converted.starts_with("WEBVTT\n\n"));
        assert!(converted.contains("00:00:01.000 --> 00:00:03.500"));
        assert!(converted.contains("Hello world"));
        assert!(converted.contains("00:00:04.000 --> 00:00:05.000"));
        assert!(valid_webvtt(&converted));
    }

    #[test]
    fn srt_accepts_bom_and_lf_line_endings() {
        let source = "\u{feff}1\n00:00:01,000 --> 00:00:02,000\nHello\n";
        let converted = convert_srt_to_webvtt(source).unwrap();

        assert!(converted.contains("Hello"));
        assert!(valid_webvtt(&converted));
    }

    #[test]
    fn srt_rejects_invalid_cues_and_timestamps() {
        for source in [
            "",
            "not a subtitle",
            "1\n00:00:03,000 --> 00:00:01,000\nBackwards",
            "1\n00:61:01,000 --> 00:00:02,000\nInvalid minutes",
            "1\n00:00:01,00 --> 00:00:02,000\nInvalid milliseconds",
            "1\n00:00:01,000 --> 00:00:02,000\n",
            "1\ninvalid --> timestamp\nText",
            "1\n00:00:01,000 --> 00:00:02,000\nText\0",
        ] {
            assert!(
                convert_srt_to_webvtt(source).is_none(),
                "unexpectedly accepted SRT: {source:?}"
            );
        }
    }

    #[test]
    fn webvtt_accepts_valid_headers() {
        assert!(valid_webvtt("WEBVTT"));
        assert!(valid_webvtt(
            "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nHello"
        ));
        assert!(valid_webvtt("WEBVTT\r\n"));
        assert!(valid_webvtt("\u{feff}WEBVTT\n"));
        assert!(valid_webvtt("WEBVTT metadata\n"));
    }

    #[test]
    fn webvtt_rejects_invalid_headers_and_null_bytes() {
        assert!(!valid_webvtt(""));
        assert!(!valid_webvtt("NOT WEBVTT"));
        assert!(!valid_webvtt("WEBVTTbad"));
        assert!(!valid_webvtt("WEBVTT\0"));
        assert!(!valid_webvtt("\u{feff}NOT WEBVTT"));
    }
}
