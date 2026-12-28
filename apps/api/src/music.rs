use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Multipart, Path, State},
    http::{header, HeaderMap, StatusCode},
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
use tokio::{
    io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt},
    process::Command,
};
use tokio_util::io::ReaderStream;

use crate::auth::session_user;

type ApiError = (StatusCode, Json<Value>);

fn error(status: StatusCode, message: &str) -> ApiError {
    (status, Json(json!({ "error": message })))
}

async fn require_user(db: &PgPool, headers: &HeaderMap) -> Result<(i64, String), ApiError> {
    match session_user(db, headers).await {
        Ok(Some(user)) => Ok(user),
        Ok(None) => Err(error(
            StatusCode::UNAUTHORIZED,
            "Sign in with a verified account first.",
        )),
        Err(err) => {
            tracing::error!("Music session lookup failed: {err}");
            Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify your session.",
            ))
        }
    }
}

#[derive(Debug, Serialize, FromRow)]
struct Artist {
    user_id: i64,
    artist_name: String,
    bio: String,
    created_at: String,
    updated_at: String,
}

#[derive(Debug, Deserialize)]
struct ArtistInput {
    artist_name: String,
    #[serde(default)]
    bio: String,
}

async fn get_artist(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Artist>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    sqlx::query_as::<_, Artist>(
        r#"
        SELECT user_id, artist_name, bio,
               created_at::text AS created_at,
               updated_at::text AS updated_at
        FROM music_artists
        WHERE user_id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Music artist lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load artist profile.",
        )
    })?
    .map(Json)
    .ok_or_else(|| {
        error(
            StatusCode::NOT_FOUND,
            "You have not created an artist profile yet.",
        )
    })
}

async fn save_artist(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<ArtistInput>,
) -> Result<Json<Artist>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    let artist_name = input.artist_name.trim();
    let bio = input.bio.trim();

    if artist_name.is_empty() || artist_name.chars().count() > 80 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Artist name must contain 1–80 characters.",
        ));
    }

    if bio.chars().count() > 2000 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Artist biography cannot exceed 2000 characters.",
        ));
    }

    let artist = sqlx::query_as::<_, Artist>(
        r#"
        INSERT INTO music_artists (user_id, artist_name, bio)
        VALUES ($1, $2, $3)
        ON CONFLICT (user_id) DO UPDATE
        SET artist_name = EXCLUDED.artist_name,
            bio = EXCLUDED.bio,
            updated_at = NOW()
        RETURNING user_id, artist_name, bio,
                  created_at::text AS created_at,
                  updated_at::text AS updated_at
        "#,
    )
    .bind(user_id)
    .bind(artist_name)
    .bind(bio)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Music artist save failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not save artist profile.",
        )
    })?;

    Ok(Json(artist))
}

#[derive(Debug, Deserialize)]
struct CreateRelease {
    title: String,
    #[serde(default)]
    description: String,
    release_type: String,
    #[serde(default = "private_visibility")]
    visibility: String,
}

fn private_visibility() -> String {
    "private".to_owned()
}

#[derive(Debug, Serialize, FromRow)]
struct Release {
    id: i64,
    title: String,
    description: String,
    release_type: String,
    visibility: String,
    status: String,
    created_at: String,
    updated_at: String,
}

async fn create_release(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<CreateRelease>,
) -> Result<(StatusCode, Json<Release>), ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    let title = input.title.trim();
    let description = input.description.trim();

    if title.is_empty() || title.chars().count() > 160 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Release title must contain 1–160 characters.",
        ));
    }

    if description.chars().count() > 3000 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Description cannot exceed 3000 characters.",
        ));
    }

    if !["single", "ep", "album", "compilation"].contains(&input.release_type.as_str()) {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid release type."));
    }

    if !["public", "unlisted", "private"].contains(&input.visibility.as_str()) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Invalid release visibility.",
        ));
    }

    let release = sqlx::query_as::<_, Release>(
        r#"
        INSERT INTO music_releases (
            artist_id, title, description, release_type, visibility
        )
        SELECT user_id, $2, $3, $4, $5
        FROM music_artists
        WHERE user_id = $1
        RETURNING id, title, description, release_type, visibility, status,
                  created_at::text AS created_at,
                  updated_at::text AS updated_at
        "#,
    )
    .bind(user_id)
    .bind(title)
    .bind(description)
    .bind(&input.release_type)
    .bind(&input.visibility)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Music release creation failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not create release.",
        )
    })?
    .ok_or_else(|| {
        error(
            StatusCode::CONFLICT,
            "Create your artist profile before creating a release.",
        )
    })?;

    Ok((StatusCode::CREATED, Json(release)))
}

async fn list_releases(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<Release>>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    let releases = sqlx::query_as::<_, Release>(
        r#"
        SELECT id, title, description, release_type, visibility, status,
               created_at::text AS created_at,
               updated_at::text AS updated_at
        FROM music_releases
        WHERE artist_id = $1
        ORDER BY created_at DESC, id DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Music release listing failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load releases.",
        )
    })?;

    Ok(Json(releases))
}

#[derive(Debug, Deserialize)]
struct UpdateRelease {
    title: String,
    #[serde(default)]
    description: String,
    release_type: String,
    visibility: String,
}

// Only draft releases can be edited. This deliberately prevents an edit
// request from silently changing an already published catalogue entry.
async fn update_release(
    State(db): State<PgPool>,
    Path(release_id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<UpdateRelease>,
) -> Result<Json<Release>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    if release_id <= 0 {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid release ID."));
    }

    let title = input.title.trim();
    let description = input.description.trim();

    if title.is_empty() || title.chars().count() > 160 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Release title must contain 1–160 characters.",
        ));
    }

    if description.chars().count() > 3000 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Description cannot exceed 3000 characters.",
        ));
    }

    if !["single", "ep", "album", "compilation"].contains(&input.release_type.as_str()) {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid release type."));
    }

    if !["public", "unlisted", "private"].contains(&input.visibility.as_str()) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Invalid release visibility.",
        ));
    }

    let release = sqlx::query_as::<_, Release>(
        r#"
        UPDATE music_releases
        SET title = $3,
            description = $4,
            release_type = $5,
            visibility = $6,
            updated_at = NOW()
        WHERE id = $1
          AND artist_id = $2
          AND status = 'draft'
        RETURNING id, title, description, release_type, visibility, status,
                  created_at::text AS created_at,
                  updated_at::text AS updated_at
        "#,
    )
    .bind(release_id)
    .bind(user_id)
    .bind(title)
    .bind(description)
    .bind(&input.release_type)
    .bind(&input.visibility)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Music release update failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update release.",
        )
    })?;

    match release {
        Some(release) => Ok(Json(release)),
        None => {
            let owned = sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT 1 FROM music_releases WHERE id = $1 AND artist_id = $2)",
            )
            .bind(release_id)
            .bind(user_id)
            .fetch_one(&db)
            .await
            .map_err(|err| {
                tracing::error!("Music release ownership check failed: {err}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not update release.",
                )
            })?;

            if owned {
                Err(error(
                    StatusCode::CONFLICT,
                    "Only draft releases can be edited.",
                ))
            } else {
                Err(error(StatusCode::NOT_FOUND, "Release not found."))
            }
        }
    }
}

// Publishing is atomic: the release becomes public only if it has at least
// one track and every track has completed processing and has a playback key.
async fn publish_release(
    State(db): State<PgPool>,
    Path(release_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Release>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    if release_id <= 0 {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid release ID."));
    }

    let mut tx = db.begin().await.map_err(|err| {
        tracing::error!("Music release publishing transaction failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not publish release.",
        )
    })?;

    // This is the same lock acquired by the final track-upload insert.
    let current_status = sqlx::query_scalar::<_, String>(
        "SELECT status FROM music_releases WHERE id = $1 AND artist_id = $2 FOR UPDATE",
    )
    .bind(release_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Music release lock failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not publish release.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Release not found."))?;

    if !["draft", "processing"].contains(&current_status.as_str()) {
        return Err(error(
            StatusCode::CONFLICT,
            "Only draft or processing releases can be published.",
        ));
    }

    // This query runs after the row lock is acquired, so it sees uploads
    // committed by any upload transaction that held the lock before us.
    let (track_count, unready_count) = sqlx::query_as::<_, (i64, i64)>(
        r#"
            SELECT COUNT(*),
                   COUNT(*) FILTER (
                       WHERE status <> 'ready'
                          OR playback_storage_key IS NULL
                          OR BTRIM(playback_storage_key) = ''
                          OR playback_opus_storage_key IS NULL
                          OR BTRIM(playback_opus_storage_key) = ''
                   )
            FROM music_tracks
            WHERE release_id = $1 AND artist_id = $2
            "#,
    )
    .bind(release_id)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Music release readiness check failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not verify release tracks.",
        )
    })?;

    if track_count == 0 || unready_count > 0 {
        return Err(error(
            StatusCode::CONFLICT,
            "Release cannot be published yet. It needs at least one track, and every track must have ready status and a playback asset.",
        ));
    }

    let release = sqlx::query_as::<_, Release>(
        r#"
        UPDATE music_releases
        SET status = 'published',
            published_at = NOW(),
            scheduled_at = NULL,
            updated_at = NOW()
        WHERE id = $1 AND artist_id = $2
        RETURNING id, title, description, release_type, visibility, status,
                  created_at::text AS created_at,
                  updated_at::text AS updated_at
        "#,
    )
    .bind(release_id)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Music release status update failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not publish release.",
        )
    })?;

    tx.commit().await.map_err(|err| {
        tracing::error!("Music release publishing commit failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not publish release.",
        )
    })?;

    Ok(Json(release))
}

const MAX_TRACK_BYTES: usize = 100 * 1024 * 1024;
const MAX_DEMO_BYTES: usize = 10 * 1024 * 1024;

#[derive(Clone, Copy)]
enum AudioKind {
    Master,
    Demo,
}

struct ProbedAudio {
    format: String,
    duration_ms: i64,
}

fn music_storage_dir() -> PathBuf {
    std::env::var_os("MUSIC_STORAGE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("var/music-private"))
}

async fn ensure_private_music_storage() -> Result<PathBuf, ApiError> {
    let directory = music_storage_dir();

    tokio::fs::create_dir_all(&directory).await.map_err(|err| {
        tracing::error!("Music storage directory creation failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Private audio storage is unavailable.",
        )
    })?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700))
            .await
            .map_err(|err| {
                tracing::error!("Could not secure music storage directory: {err}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not secure private audio storage.",
                )
            })?;
    }

    Ok(directory)
}

async fn probe_audio(path: &std::path::Path, kind: AudioKind) -> Result<ProbedAudio, ApiError> {
    let output = tokio::time::timeout(
        Duration::from_secs(15),
        Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-protocol_whitelist",
                "file",
                "-probesize",
                "10M",
                "-analyzeduration",
                "10M",
                "-show_entries",
                "format=format_name,duration:stream=codec_type,codec_name",
                "-of",
                "json",
            ])
            .arg(path)
            .kill_on_drop(true)
            .output(),
    )
    .await
    .map_err(|_| error(StatusCode::BAD_REQUEST, "Audio inspection timed out."))?
    .map_err(|err| {
        tracing::error!("Could not run ffprobe: {err}");
        error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Audio inspection is unavailable.",
        )
    })?;

    if !output.status.success() {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "The uploaded file is not valid audio.",
        ));
    }

    let data: Value = serde_json::from_slice(&output.stdout)
        .map_err(|_| error(StatusCode::BAD_REQUEST, "Could not read audio metadata."))?;

    let format_name = data["format"]["format_name"].as_str().unwrap_or("");

    let duration = data["format"]["duration"]
        .as_str()
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value > 0.0)
        .ok_or_else(|| {
            error(
                StatusCode::BAD_REQUEST,
                "Audio duration could not be verified.",
            )
        })?;

    let streams = data["streams"]
        .as_array()
        .ok_or_else(|| error(StatusCode::BAD_REQUEST, "Audio stream metadata is missing."))?;

    let audio_streams: Vec<&Value> = streams
        .iter()
        .filter(|stream| stream["codec_type"].as_str() == Some("audio"))
        .collect();

    if audio_streams.len() != 1 || streams.len() != 1 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Upload exactly one audio stream without video.",
        ));
    }

    let codec = audio_streams[0]["codec_name"].as_str().unwrap_or("");

    let formats: Vec<&str> = format_name.split(',').collect();

    let accepted_format = match kind {
        AudioKind::Master => {
            if formats.contains(&"flac") && codec == "flac" {
                Some("flac")
            } else if formats.contains(&"wav") && codec.starts_with("pcm_") {
                Some("wav")
            } else {
                None
            }
        }
        AudioKind::Demo => {
            if formats.contains(&"mp3") && codec == "mp3" {
                Some("mp3")
            } else if formats.contains(&"aac") && codec == "aac" {
                Some("aac")
            } else if formats.contains(&"ogg") && (codec == "vorbis" || codec == "opus") {
                Some("ogg")
            } else {
                None
            }
        }
    }
    .ok_or_else(|| match kind {
        AudioKind::Master => error(
            StatusCode::BAD_REQUEST,
            "Full tracks must contain FLAC or PCM WAV audio.",
        ),
        AudioKind::Demo => error(
            StatusCode::BAD_REQUEST,
            "Demos must contain MP3, AAC or OGG audio.",
        ),
    })?;

    let duration_ms = (duration * 1000.0).round() as i64;

    if let AudioKind::Demo = kind {
        if !(7000..=10000).contains(&duration_ms) {
            return Err(error(
                StatusCode::BAD_REQUEST,
                "Demo audio must be between 7 and 10 seconds long.",
            ));
        }
    }

    Ok(ProbedAudio {
        format: accepted_format.to_owned(),
        duration_ms,
    })
}

struct TempAudio {
    path: PathBuf,
    file: Option<tokio::fs::File>,
    size: usize,
}

impl TempAudio {
    async fn create(directory: &std::path::Path) -> Result<Self, ApiError> {
        let mut random = [0u8; 32];
        OsRng.fill_bytes(&mut random);

        let path = directory.join(format!(".upload-{}.part", URL_SAFE_NO_PAD.encode(random)));

        let mut options = tokio::fs::OpenOptions::new();
        options.write(true).create_new(true);

        #[cfg(unix)]
        {
            options.mode(0o600);
        }

        let file = options.open(&path).await.map_err(|err| {
            tracing::error!("Could not create private upload file: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not create private upload.",
            )
        })?;

        Ok(Self {
            path,
            file: Some(file),
            size: 0,
        })
    }

    async fn write_chunk(&mut self, chunk: &[u8], max_bytes: usize) -> Result<(), ApiError> {
        let new_size = self.size.checked_add(chunk.len()).ok_or_else(|| {
            error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "Audio upload exceeds the size limit.",
            )
        })?;

        if new_size > max_bytes {
            return Err(error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "Audio upload exceeds the size limit.",
            ));
        }

        let file = self.file.as_mut().ok_or_else(|| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Upload file is unavailable.",
            )
        })?;

        file.write_all(chunk).await.map_err(|err| {
            tracing::error!("Streaming audio write failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not store uploaded audio.",
            )
        })?;

        self.size = new_size;
        Ok(())
    }

    async fn finish(&mut self) -> Result<(), ApiError> {
        let file = self.file.as_mut().ok_or_else(|| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Upload file is unavailable.",
            )
        })?;

        file.flush().await.map_err(|err| {
            tracing::error!("Audio upload flush failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not finish uploaded audio.",
            )
        })?;

        file.sync_all().await.map_err(|err| {
            tracing::error!("Audio upload sync failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not finish uploaded audio.",
            )
        })?;

        self.file.take();
        Ok(())
    }

    fn path(&self) -> &std::path::Path {
        &self.path
    }

    fn size(&self) -> usize {
        self.size
    }

    async fn promote(self, extension: &str) -> Result<(String, PathBuf), ApiError> {
        if self.file.is_some() {
            return Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Upload file was not finalized.",
            ));
        }

        let directory = self.path.parent().ok_or_else(|| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Invalid upload storage path.",
            )
        })?;

        let mut random = [0u8; 32];
        OsRng.fill_bytes(&mut random);
        let key = format!("{}.{}", URL_SAFE_NO_PAD.encode(random), extension);
        let final_path = directory.join(&key);

        tokio::fs::rename(&self.path, &final_path)
            .await
            .map_err(|err| {
                tracing::error!("Could not finalize private audio upload: {err}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not finalize audio storage.",
                )
            })?;

        Ok((key, final_path))
    }
}

impl Drop for TempAudio {
    fn drop(&mut self) {
        // Best-effort cleanup for rejected, interrupted, or failed uploads.
        let _ = std::fs::remove_file(&self.path);
    }
}

async fn receive_audio(
    mut multipart: Multipart,
    max_bytes: usize,
    allowed_fields: &[&str],
    require_title: bool,
) -> Result<(String, i32, TempAudio), ApiError> {
    let directory = ensure_private_music_storage().await?;
    let mut title: Option<String> = None;
    let mut track_number: Option<i32> = None;
    let mut audio: Option<TempAudio> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid multipart upload."))?
    {
        let name = field.name().unwrap_or("").to_owned();

        if !allowed_fields.contains(&name.as_str()) {
            return Err(error(StatusCode::BAD_REQUEST, "Unexpected upload field."));
        }

        match name.as_str() {
            "title" => {
                if title.is_some() {
                    return Err(error(StatusCode::BAD_REQUEST, "Duplicate title field."));
                }

                let value = field
                    .text()
                    .await
                    .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid title field."))?;

                if value.len() > 640 {
                    return Err(error(StatusCode::BAD_REQUEST, "Track title is too long."));
                }

                title = Some(value);
            }
            "track_number" => {
                if track_number.is_some() {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "Duplicate track number field.",
                    ));
                }

                let value = field
                    .text()
                    .await
                    .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid track number field."))?;

                track_number = Some(value.parse::<i32>().map_err(|_| {
                    error(
                        StatusCode::BAD_REQUEST,
                        "Track number must be a positive integer.",
                    )
                })?);
            }
            "file" => {
                if audio.is_some() {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "Upload exactly one audio file.",
                    ));
                }

                let mut upload = TempAudio::create(&directory).await?;

                let mut field = field;
                while let Some(chunk) = field
                    .chunk()
                    .await
                    .map_err(|_| error(StatusCode::BAD_REQUEST, "Could not read uploaded audio."))?
                {
                    upload.write_chunk(&chunk, max_bytes).await?;
                }

                if upload.size() == 0 {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "The uploaded audio file is empty.",
                    ));
                }

                upload.finish().await?;
                audio = Some(upload);
            }
            _ => return Err(error(StatusCode::BAD_REQUEST, "Unexpected upload field.")),
        }
    }

    let title = title.unwrap_or_default().trim().to_owned();

    if require_title && (title.is_empty() || title.chars().count() > 160) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Track title must contain 1–160 characters.",
        ));
    }

    let track_number = track_number.unwrap_or(1);

    if track_number <= 0 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Track number must be positive.",
        ));
    }

    let audio =
        audio.ok_or_else(|| error(StatusCode::BAD_REQUEST, "An audio file is required."))?;

    Ok((title, track_number, audio))
}

const MAX_COVER_BYTES: usize = 8 * 1024 * 1024;

fn cover_format(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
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

async fn upload_cover(
    State(db): State<PgPool>,
    Path(release_id): Path<i64>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    if release_id <= 0 {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid release ID."));
    }

    let owns_draft: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM music_releases WHERE id = $1 AND artist_id = $2 AND status = 'draft')"
    )
    .bind(release_id)
    .bind(user_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Cover ownership check failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not verify release ownership.")
    })?;

    if !owns_draft {
        return Err(error(StatusCode::NOT_FOUND, "Draft release not found."));
    }

    let directory = ensure_private_music_storage().await?;
    let mut upload: Option<TempAudio> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid cover upload."))?
    {
        if field.name() != Some("file") || upload.is_some() {
            return Err(error(
                StatusCode::BAD_REQUEST,
                "Upload exactly one cover file in the file field.",
            ));
        }

        let mut temp = TempAudio::create(&directory).await?;
        let mut field = field;

        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|_| error(StatusCode::BAD_REQUEST, "Could not read cover image."))?
        {
            temp.write_chunk(&chunk, MAX_COVER_BYTES).await?;
        }

        if temp.size() == 0 {
            return Err(error(StatusCode::BAD_REQUEST, "The cover image is empty."));
        }

        temp.finish().await?;
        upload = Some(temp);
    }

    let upload =
        upload.ok_or_else(|| error(StatusCode::BAD_REQUEST, "A cover image is required."))?;

    let bytes = tokio::fs::read(upload.path()).await.map_err(|err| {
        tracing::error!("Cover image read failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not inspect cover image.",
        )
    })?;

    let (extension, _) = cover_format(&bytes).ok_or_else(|| {
        error(
            StatusCode::BAD_REQUEST,
            "Cover must be a valid JPEG, PNG, or WebP image.",
        )
    })?;

    let (key, stored_path) = upload.promote(extension).await?;

    let result: Result<Option<String>, sqlx::Error> = async {
        let mut tx = db.begin().await?;

        let old_key = sqlx::query_scalar::<_, Option<String>>(
            "SELECT cover_storage_key FROM music_releases WHERE id = $1 AND artist_id = $2 AND status = 'draft' FOR UPDATE"
        )
        .bind(release_id)
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(sqlx::Error::RowNotFound)?;

        sqlx::query(
            "UPDATE music_releases SET cover_storage_key = $3, updated_at = NOW() WHERE id = $1 AND artist_id = $2 AND status = 'draft'"
        )
        .bind(release_id)
        .bind(user_id)
        .bind(&key)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(old_key)
    }.await;

    match result {
        Ok(old_key) => {
            if let Some(old_key) = old_key {
                if !old_key.is_empty()
                    && old_key != key
                    && std::path::Path::new(&old_key)
                        .file_name()
                        .and_then(|v| v.to_str())
                        == Some(&old_key)
                {
                    let _ = tokio::fs::remove_file(directory.join(old_key)).await;
                }
            }

            Ok((
                StatusCode::OK,
                Json(json!({
                    "release_id": release_id,
                    "cover_url": format!("/v1/music/releases/{}/cover", release_id)
                })),
            ))
        }
        Err(err) => {
            let _ = tokio::fs::remove_file(&stored_path).await;
            if matches!(err, sqlx::Error::RowNotFound) {
                return Err(error(
                    StatusCode::CONFLICT,
                    "The release is no longer a draft.",
                ));
            }
            tracing::error!("Cover metadata update failed: {err}");
            Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not save release cover.",
            ))
        }
    }
}

async fn get_release_cover(
    State(db): State<PgPool>,
    Path(release_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    if release_id <= 0 {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid release ID."));
    }

    let release = sqlx::query_as::<_, (i64, String, String, Option<String>)>(
        "SELECT artist_id, status, visibility, cover_storage_key FROM music_releases WHERE id = $1",
    )
    .bind(release_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Cover lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load release cover.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Cover not found."))?;

    let viewer = match session_user(&db, &headers).await {
        Ok(user) => user.map(|(id, _)| id),
        Err(err) => {
            tracing::error!("Cover viewer session lookup failed: {err}");
            return Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify viewer session.",
            ));
        }
    };

    let owner = viewer == Some(release.0);
    let public = release.1 == "published" && (release.2 == "public" || release.2 == "unlisted");

    if !owner && !public {
        return Err(error(StatusCode::NOT_FOUND, "Cover not found."));
    }

    let key = release
        .3
        .ok_or_else(|| error(StatusCode::NOT_FOUND, "Cover not found."))?;
    if key.is_empty()
        || std::path::Path::new(&key)
            .file_name()
            .and_then(|v| v.to_str())
            != Some(&key)
    {
        return Err(error(StatusCode::NOT_FOUND, "Cover not found."));
    }

    let extension = std::path::Path::new(&key)
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("");

    let content_type = match extension {
        "jpg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        _ => return Err(error(StatusCode::NOT_FOUND, "Cover not found.")),
    };

    let bytes = tokio::fs::read(music_storage_dir().join(&key))
        .await
        .map_err(|err| {
            if err.kind() != std::io::ErrorKind::NotFound {
                tracing::error!("Cover file read failed: {err}");
            }
            error(StatusCode::NOT_FOUND, "Cover not found.")
        })?;

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CACHE_CONTROL, "private, no-store")
        .header("X-Content-Type-Options", "nosniff")
        .body(Body::from(bytes))
        .map_err(|_| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not serve cover image.",
            )
        })
}

async fn upload_track(
    State(db): State<PgPool>,
    Path(release_id): Path<i64>,
    headers: HeaderMap,
    multipart: Multipart,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    if release_id <= 0 {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid release ID."));
    }

    let owns_release: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM music_releases WHERE id = $1 AND artist_id = $2 AND status = 'draft')"
    )
    .bind(release_id)
    .bind(user_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Music release ownership check failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not verify release ownership.")
    })?;

    if !owns_release {
        return Err(error(StatusCode::NOT_FOUND, "Draft release not found."));
    }

    let (title, track_number, audio) = receive_audio(
        multipart,
        MAX_TRACK_BYTES,
        &["title", "track_number", "file"],
        true,
    )
    .await?;

    let source_bytes = audio.size() as i64;
    let probe = probe_audio(audio.path(), AudioKind::Master).await?;
    let (key, stored_path) = audio.promote(&probe.format).await?;

    let result: Result<(i64, String), sqlx::Error> = async {
        let mut tx = db.begin().await?;

        // Serialize the final insert against release publication.
        let release_status = sqlx::query_scalar::<_, String>(
            "SELECT status FROM music_releases WHERE id = $1 AND artist_id = $2 FOR UPDATE",
        )
        .bind(release_id)
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(sqlx::Error::RowNotFound)?;

        if release_status != "draft" {
            return Err(sqlx::Error::RowNotFound);
        }

        let inserted = sqlx::query_as::<_, (i64, String)>(
            r#"
            INSERT INTO music_tracks (
                release_id, artist_id, title, track_number,
                source_format, source_storage_key, duration_ms, source_bytes
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            RETURNING id, status
            "#,
        )
        .bind(release_id)
        .bind(user_id)
        .bind(title)
        .bind(track_number)
        .bind(&probe.format)
        .bind(&key)
        .bind(probe.duration_ms)
        .bind(source_bytes)
        .fetch_one(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(inserted)
    }
    .await;

    match result {
        Ok((id, status)) => Ok((
            StatusCode::CREATED,
            Json(json!({
                "id": id,
                "release_id": release_id,
                "status": status,
                "source_format": probe.format,
                "duration_ms": probe.duration_ms,
                "source_bytes": source_bytes
            })),
        )),
        Err(sqlx::Error::RowNotFound) => {
            let _ = tokio::fs::remove_file(&stored_path).await;
            Err(error(
                StatusCode::CONFLICT,
                "The release is no longer a draft and cannot accept tracks.",
            ))
        }
        Err(err) => {
            let _ = tokio::fs::remove_file(&stored_path).await;
            tracing::error!("Music track database insert failed: {err}");
            Err(error(
                StatusCode::CONFLICT,
                "Could not add track. Check the track number and release.",
            ))
        }
    }
}

async fn upload_demo(
    State(db): State<PgPool>,
    Path(track_id): Path<i64>,
    headers: HeaderMap,
    multipart: Multipart,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    if track_id <= 0 {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid track ID."));
    }

    let owns_track: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM music_tracks WHERE id = $1 AND artist_id = $2 AND status <> 'removed')"
    )
    .bind(track_id)
    .bind(user_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Music track ownership check failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not verify track ownership.")
    })?;

    if !owns_track {
        return Err(error(StatusCode::NOT_FOUND, "Track not found."));
    }

    let (_, _, audio) = receive_audio(multipart, MAX_DEMO_BYTES, &["file"], false).await?;

    let source_bytes = audio.size() as i64;
    let probe = probe_audio(audio.path(), AudioKind::Demo).await?;
    let (key, stored_path) = audio.promote(&probe.format).await?;

    let replacement_result: Result<Option<String>, sqlx::Error> = async {
        let mut tx = db.begin().await?;

        // Serialize replacements for this track, including the first upload.
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(track_id)
            .execute(&mut *tx)
            .await?;

        let old_key: Option<String> = sqlx::query_scalar(
            "SELECT demo_storage_key FROM music_track_demos WHERE track_id = $1 FOR UPDATE",
        )
        .bind(track_id)
        .fetch_optional(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO music_track_demos (
                track_id, demo_storage_key, demo_format, duration_ms, source_bytes
            )
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (track_id) DO UPDATE SET
                demo_storage_key = EXCLUDED.demo_storage_key,
                demo_format = EXCLUDED.demo_format,
                duration_ms = EXCLUDED.duration_ms,
                source_bytes = EXCLUDED.source_bytes,
                created_at = NOW()
            "#,
        )
        .bind(track_id)
        .bind(&key)
        .bind(&probe.format)
        .bind(probe.duration_ms as i32)
        .bind(source_bytes)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(old_key)
    }
    .await;

    match replacement_result {
        Ok(old_key) => {
            if let Some(old_key) = old_key {
                // Only remove a single generated filename from the private store.
                let old_relative = std::path::Path::new(&old_key);
                let is_safe_key = old_relative.components().count() == 1
                    && old_relative.file_name().and_then(|name| name.to_str())
                        == Some(old_key.as_str());

                if is_safe_key {
                    let old_path = music_storage_dir().join(old_relative);
                    if old_path != stored_path {
                        if let Err(err) = tokio::fs::remove_file(&old_path).await {
                            if err.kind() != std::io::ErrorKind::NotFound {
                                tracing::warn!("Could not remove replaced music demo file: {err}");
                            }
                        }
                    }
                } else {
                    tracing::warn!("Skipped cleanup of an invalid previous demo storage key.");
                }
            }

            Ok((
                StatusCode::CREATED,
                Json(json!({
                    "track_id": track_id,
                    "status": "demo_uploaded",
                    "demo_format": probe.format,
                    "duration_ms": probe.duration_ms,
                    "source_bytes": source_bytes
                })),
            ))
        }
        Err(err) => {
            let _ = tokio::fs::remove_file(&stored_path).await;
            tracing::error!("Music demo database replacement failed: {err}");
            Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not save demo.",
            ))
        }
    }
}

// Public artist profile and public discography.
// The username is resolved through the account table; storage keys are never exposed.
async fn public_artist(
    State(db): State<PgPool>,
    Path(username): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let artist = sqlx::query_as::<_, (i64, String, String)>(
        r#"
        SELECT a.user_id, a.artist_name, a.bio
        FROM music_artists a
        JOIN users u ON u.id = a.user_id
        WHERE u.username = $1
        "#,
    )
    .bind(username.trim())
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Public music artist lookup failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load artist.")
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Artist not found."))?;

    let releases = sqlx::query_as::<_, (i64, String, String, String, String)>(
        r#"
        SELECT id, title, description, release_type,
               created_at::text AS created_at
        FROM music_releases
        WHERE artist_id = $1
          AND visibility = 'public'
          AND status = 'published'
        ORDER BY COALESCE(release_date, created_at::date) DESC, id DESC
        "#,
    )
    .bind(artist.0)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Public music discography lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load discography.",
        )
    })?;

    let release_values: Vec<Value> = releases
        .into_iter()
        .map(|release| {
            json!({
                "id": release.0,
                "title": release.1,
                "description": release.2,
                "release_type": release.3,
                "created_at": release.4
            })
        })
        .collect();

    Ok(Json(json!({
        "user_id": artist.0,
        "artist_name": artist.1,
        "bio": artist.2,
        "releases": release_values
    })))
}

// A public release can be opened directly when public or unlisted.
// Private releases and unpublished drafts always return 404.
async fn public_release(
    State(db): State<PgPool>,
    Path(release_id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if release_id <= 0 {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid release ID."));
    }

    let release = sqlx::query_as::<_, (i64, i64, String, String, String, String)>(
        r#"
        SELECT r.id, r.artist_id, a.artist_name, r.title,
               r.description, r.release_type
        FROM music_releases r
        JOIN music_artists a ON a.user_id = r.artist_id
        WHERE r.id = $1
          AND r.status = 'published'
          AND r.visibility IN ('public', 'unlisted')
        "#,
    )
    .bind(release_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Public music release lookup failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load release.")
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Release not found."))?;

    let tracks = sqlx::query_as::<_, (i64, String, i32, i32, i64)>(
        r#"
        SELECT id, title, disc_number, track_number, duration_ms
        FROM music_tracks
        WHERE release_id = $1
          AND artist_id = $2
          AND status = 'ready'
        ORDER BY disc_number, track_number, id
        "#,
    )
    .bind(release.0)
    .bind(release.1)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Public music tracklist lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load tracklist.",
        )
    })?;

    let track_values: Vec<Value> = tracks
        .into_iter()
        .map(|track| {
            json!({
                "id": track.0,
                "title": track.1,
                "disc_number": track.2,
                "track_number": track.3,
                "duration_ms": track.4
            })
        })
        .collect();

    Ok(Json(json!({
        "id": release.0,
        "artist_id": release.1,
        "artist_name": release.2,
        "title": release.3,
        "description": release.4,
        "release_type": release.5,
        "tracks": track_values
    })))
}

// The owner can inspect draft/private releases and track-processing state.
// No source storage paths or private storage keys are returned.
async fn manage_release(
    State(db): State<PgPool>,
    Path(release_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    if release_id <= 0 {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid release ID."));
    }

    let release = sqlx::query_as::<_, (i64, String, String, String, String, String)>(
        r#"
        SELECT id, title, description, release_type, visibility, status
        FROM music_releases
        WHERE id = $1 AND artist_id = $2
        "#,
    )
    .bind(release_id)
    .bind(user_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Music release management lookup failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load release.")
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Release not found."))?;

    let tracks = sqlx::query_as::<_, (i64, String, i32, i32, String, i64, String)>(
        r#"
        SELECT id, title, disc_number, track_number,
               source_format, duration_ms, status
        FROM music_tracks
        WHERE release_id = $1 AND artist_id = $2
        ORDER BY disc_number, track_number, id
        "#,
    )
    .bind(release_id)
    .bind(user_id)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Music release management track lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load release tracks.",
        )
    })?;

    let track_values: Vec<Value> = tracks
        .into_iter()
        .map(|track| {
            json!({
                "id": track.0,
                "title": track.1,
                "disc_number": track.2,
                "track_number": track.3,
                "source_format": track.4,
                "duration_ms": track.5,
                "status": track.6
            })
        })
        .collect();

    Ok(Json(json!({
        "id": release.0,
        "title": release.1,
        "description": release.2,
        "release_type": release.3,
        "visibility": release.4,
        "status": release.5,
        "cover_url": sqlx::query_scalar::<_, Option<String>>("SELECT cover_storage_key FROM music_releases WHERE id = $1 AND artist_id = $2")
            .bind(release.0).bind(user_id).fetch_optional(&db).await.ok().flatten().flatten()
            .map(|_| format!("/v1/music/releases/{}/cover", release.0)),
        "tracks": track_values
    })))
}

#[derive(Debug, Deserialize)]
struct LyricLineInput {
    text: String,
    start_ms: Option<i64>,
    end_ms: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct SaveLyricsInput {
    lyrics_text: String,
    #[serde(default = "draft_lyrics_status")]
    status: String,
    #[serde(default)]
    lines: Vec<LyricLineInput>,
}

fn draft_lyrics_status() -> String {
    "draft".to_owned()
}

fn valid_language_code(value: &str) -> bool {
    let parts: Vec<&str> = value.split('-').collect();
    !parts.is_empty()
        && parts.iter().all(|part| {
            !part.is_empty() && part.len() <= 8 && part.bytes().all(|b| b.is_ascii_alphanumeric())
        })
        && (2..=16).contains(&value.len())
}

async fn save_track_lyrics(
    State(db): State<PgPool>,
    Path((track_id, language_code)): Path<(i64, String)>,
    headers: HeaderMap,
    Json(input): Json<SaveLyricsInput>,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    if track_id <= 0 || !valid_language_code(&language_code) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Invalid track or language code.",
        ));
    }

    if input.lyrics_text.chars().count() > 100_000 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Lyrics cannot exceed 100,000 characters.",
        ));
    }

    if !["draft", "published"].contains(&input.status.as_str()) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Lyrics status must be draft or published.",
        ));
    }

    if input.lines.len() > 1000 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "A lyric document cannot contain more than 1,000 lines.",
        ));
    }

    for line in &input.lines {
        if line.text.chars().count() > 2000 {
            return Err(error(
                StatusCode::BAD_REQUEST,
                "A lyric line cannot exceed 2,000 characters.",
            ));
        }

        match (line.start_ms, line.end_ms) {
            (None, None) => {}
            (Some(start), Some(end)) if start >= 0 && end > start => {}
            _ => {
                return Err(error(
                    StatusCode::BAD_REQUEST,
                    "Each timed line needs a valid start and end timestamp.",
                ))
            }
        }
    }

    let owns_track: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM music_tracks WHERE id = $1 AND artist_id = $2 AND status <> 'removed')"
    )
    .bind(track_id)
    .bind(user_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Lyrics ownership check failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not verify track ownership.")
    })?;

    if !owns_track {
        return Err(error(StatusCode::NOT_FOUND, "Track not found."));
    }

    let result: Result<i64, sqlx::Error> = async {
        let mut tx = db.begin().await?;

        let lyrics_id: i64 = sqlx::query_scalar(
            r#"
            INSERT INTO music_lyrics (
                track_id, language_code, lyrics_text, status, submitted_by
            )
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (track_id, language_code) DO UPDATE SET
                lyrics_text = EXCLUDED.lyrics_text,
                status = EXCLUDED.status,
                submitted_by = EXCLUDED.submitted_by,
                updated_at = NOW()
            RETURNING id
            "#,
        )
        .bind(track_id)
        .bind(&language_code)
        .bind(&input.lyrics_text)
        .bind(&input.status)
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query("DELETE FROM music_lyric_lines WHERE lyrics_id = $1")
            .bind(lyrics_id)
            .execute(&mut *tx)
            .await?;

        for (index, line) in input.lines.iter().enumerate() {
            sqlx::query(
                r#"
                INSERT INTO music_lyric_lines (
                    lyrics_id, line_number, start_ms, end_ms, text
                )
                VALUES ($1, $2, $3, $4, $5)
                "#,
            )
            .bind(lyrics_id)
            .bind((index + 1) as i32)
            .bind(line.start_ms)
            .bind(line.end_ms)
            .bind(line.text.trim())
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(lyrics_id)
    }
    .await;

    let lyrics_id = result.map_err(|err| {
        tracing::error!("Saving track lyrics failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not save lyrics.")
    })?;

    Ok(Json(json!({
        "id": lyrics_id,
        "track_id": track_id,
        "language_code": language_code,
        "status": input.status,
        "line_count": input.lines.len()
    })))
}

async fn get_track_lyrics(
    State(db): State<PgPool>,
    Path((track_id, language_code)): Path<(i64, String)>,
) -> Result<Json<Value>, ApiError> {
    if track_id <= 0 || !valid_language_code(&language_code) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Invalid track or language code.",
        ));
    }

    let lyrics = sqlx::query_as::<_, (i64, String, String, String)>(
        r#"
        SELECT l.id, l.language_code, l.lyrics_text, l.status
        FROM music_lyrics l
        JOIN music_tracks t ON t.id = l.track_id
        JOIN music_releases r ON r.id = t.release_id
        WHERE l.track_id = $1
          AND l.language_code = $2
          AND l.status = 'published'
          AND t.status = 'ready'
          AND r.status = 'published'
          AND r.visibility IN ('public', 'unlisted')
        "#,
    )
    .bind(track_id)
    .bind(&language_code)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Public lyrics lookup failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load lyrics.")
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Published lyrics not found."))?;

    let lines = sqlx::query_as::<_, (i32, Option<i64>, Option<i64>, String)>(
        r#"
        SELECT line_number, start_ms, end_ms, text
        FROM music_lyric_lines
        WHERE lyrics_id = $1
        ORDER BY line_number
        "#,
    )
    .bind(lyrics.0)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Timed lyric line lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load lyric lines.",
        )
    })?;

    let line_values: Vec<Value> = lines
        .into_iter()
        .map(|line| {
            json!({
                "line_number": line.0,
                "start_ms": line.1,
                "end_ms": line.2,
                "text": line.3
            })
        })
        .collect();

    Ok(Json(json!({
        "id": lyrics.0,
        "language_code": lyrics.1,
        "lyrics_text": lyrics.2,
        "status": lyrics.3,
        "lines": line_values
    })))
}

#[derive(Debug, Deserialize)]
struct GenreAssignment {
    genre_ids: Vec<i64>,
}

async fn list_music_genres(State(db): State<PgPool>) -> Result<Json<Vec<Value>>, ApiError> {
    let genres = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT id, name, slug FROM music_genres ORDER BY name",
    )
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Music genre listing failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load genres.")
    })?;

    Ok(Json(
        genres
            .into_iter()
            .map(|g| {
                json!({
                    "id": g.0, "name": g.1, "slug": g.2
                })
            })
            .collect(),
    ))
}

async fn assign_release_genres(
    State(db): State<PgPool>,
    Path(release_id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<GenreAssignment>,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    if release_id <= 0 || input.genre_ids.len() > 20 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Invalid release or too many genres.",
        ));
    }

    let mut ids = input.genre_ids.clone();
    ids.sort_unstable();
    ids.dedup();

    if ids.len() != input.genre_ids.len() || ids.iter().any(|id| *id <= 0) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Genre IDs must be unique positive integers.",
        ));
    }

    let result: Result<(), sqlx::Error> = async {
        let mut tx = db.begin().await?;

        let owns: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM music_releases WHERE id = $1 AND artist_id = $2)",
        )
        .bind(release_id)
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;

        if !owns {
            return Err(sqlx::Error::RowNotFound);
        }

        let found: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM music_genres WHERE id = ANY($1)")
            .bind(&ids)
            .fetch_one(&mut *tx)
            .await?;

        if found != ids.len() as i64 {
            return Err(sqlx::Error::RowNotFound);
        }

        sqlx::query("DELETE FROM music_release_genres WHERE release_id = $1")
            .bind(release_id)
            .execute(&mut *tx)
            .await?;

        for genre_id in &ids {
            sqlx::query("INSERT INTO music_release_genres (release_id, genre_id) VALUES ($1, $2)")
                .bind(release_id)
                .bind(genre_id)
                .execute(&mut *tx)
                .await?;
        }

        tx.commit().await?;
        Ok(())
    }
    .await;

    result.map_err(|err| {
        if matches!(err, sqlx::Error::RowNotFound) {
            error(
                StatusCode::NOT_FOUND,
                "Release or one of the genres was not found.",
            )
        } else {
            tracing::error!("Release genre assignment failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not assign release genres.",
            )
        }
    })?;

    Ok(Json(json!({"release_id": release_id, "genre_ids": ids})))
}

async fn assign_track_genres(
    State(db): State<PgPool>,
    Path(track_id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<GenreAssignment>,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    if track_id <= 0 || input.genre_ids.len() > 20 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Invalid track or too many genres.",
        ));
    }

    let mut ids = input.genre_ids.clone();
    ids.sort_unstable();
    ids.dedup();

    if ids.len() != input.genre_ids.len() || ids.iter().any(|id| *id <= 0) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Genre IDs must be unique positive integers.",
        ));
    }

    let result: Result<(), sqlx::Error> = async {
        let mut tx = db.begin().await?;

        let owns: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM music_tracks WHERE id = $1 AND artist_id = $2)",
        )
        .bind(track_id)
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;

        if !owns {
            return Err(sqlx::Error::RowNotFound);
        }

        let found: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM music_genres WHERE id = ANY($1)")
            .bind(&ids)
            .fetch_one(&mut *tx)
            .await?;

        if found != ids.len() as i64 {
            return Err(sqlx::Error::RowNotFound);
        }

        sqlx::query("DELETE FROM music_track_genres WHERE track_id = $1")
            .bind(track_id)
            .execute(&mut *tx)
            .await?;

        for genre_id in &ids {
            sqlx::query("INSERT INTO music_track_genres (track_id, genre_id) VALUES ($1, $2)")
                .bind(track_id)
                .bind(genre_id)
                .execute(&mut *tx)
                .await?;
        }

        tx.commit().await?;
        Ok(())
    }
    .await;

    result.map_err(|err| {
        if matches!(err, sqlx::Error::RowNotFound) {
            error(
                StatusCode::NOT_FOUND,
                "Track or one of the genres was not found.",
            )
        } else {
            tracing::error!("Track genre assignment failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not assign track genres.",
            )
        }
    })?;

    Ok(Json(json!({"track_id": track_id, "genre_ids": ids})))
}

#[derive(Debug, Deserialize)]
struct CreateMusicCredit {
    artist_id: Option<i64>,
    credited_name: Option<String>,
    role: String,
    #[serde(default)]
    display_order: i32,
}

async fn add_release_credit(
    State(db): State<PgPool>,
    Path(release_id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<CreateMusicCredit>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;
    let role = input.role.trim();
    let name = input
        .credited_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if release_id <= 0
        || role.is_empty()
        || role.chars().count() > 80
        || input.display_order < 0
        || (input.artist_id.is_none() && name.is_none())
        || name.is_some_and(|s| s.chars().count() > 160)
        || input.artist_id.is_some_and(|id| id <= 0)
    {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid music credit."));
    }

    let owns: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM music_releases WHERE id = $1 AND artist_id = $2)",
    )
    .bind(release_id)
    .bind(user_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Release credit ownership check failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not verify release ownership.",
        )
    })?;

    if !owns {
        return Err(error(StatusCode::NOT_FOUND, "Release not found."));
    }

    let id: i64 = sqlx::query_scalar(
        r#"
        INSERT INTO music_credits (release_id, artist_id, credited_name, role, display_order)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id
        "#,
    )
    .bind(release_id)
    .bind(input.artist_id)
    .bind(name)
    .bind(role)
    .bind(input.display_order)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Release credit insert failed: {err}");
        error(
            StatusCode::BAD_REQUEST,
            "Could not add release credit. Check the credited artist.",
        )
    })?;

    Ok((
        StatusCode::CREATED,
        Json(json!({"id": id, "release_id": release_id})),
    ))
}

async fn add_track_credit(
    State(db): State<PgPool>,
    Path(track_id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<CreateMusicCredit>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;
    let role = input.role.trim();
    let name = input
        .credited_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if track_id <= 0
        || role.is_empty()
        || role.chars().count() > 80
        || input.display_order < 0
        || (input.artist_id.is_none() && name.is_none())
        || name.is_some_and(|s| s.chars().count() > 160)
        || input.artist_id.is_some_and(|id| id <= 0)
    {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid music credit."));
    }

    let owns: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM music_tracks WHERE id = $1 AND artist_id = $2)",
    )
    .bind(track_id)
    .bind(user_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Track credit ownership check failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not verify track ownership.",
        )
    })?;

    if !owns {
        return Err(error(StatusCode::NOT_FOUND, "Track not found."));
    }

    let id: i64 = sqlx::query_scalar(
        r#"
        INSERT INTO music_credits (track_id, artist_id, credited_name, role, display_order)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id
        "#,
    )
    .bind(track_id)
    .bind(input.artist_id)
    .bind(name)
    .bind(role)
    .bind(input.display_order)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Track credit insert failed: {err}");
        error(
            StatusCode::BAD_REQUEST,
            "Could not add track credit. Check the credited artist.",
        )
    })?;

    Ok((
        StatusCode::CREATED,
        Json(json!({"id": id, "track_id": track_id})),
    ))
}

async fn list_release_credits(
    State(db): State<PgPool>,
    Path(release_id): Path<i64>,
) -> Result<Json<Vec<Value>>, ApiError> {
    let credits = sqlx::query_as::<
        _,
        (
            i64,
            Option<i64>,
            Option<String>,
            Option<String>,
            String,
            i32,
        ),
    >(
        r#"
        SELECT c.id, c.artist_id, a.artist_name, c.credited_name, c.role, c.display_order
        FROM music_credits c
        JOIN music_releases r ON r.id = c.release_id
        LEFT JOIN music_artists a ON a.user_id = c.artist_id
        WHERE c.release_id = $1
          AND r.status = 'published'
          AND r.visibility IN ('public', 'unlisted')
        ORDER BY c.display_order, c.id
        "#,
    )
    .bind(release_id)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Release credits lookup failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load credits.")
    })?;

    Ok(Json(
        credits
            .into_iter()
            .map(|c| {
                json!({
                    "id": c.0, "artist_id": c.1, "artist_name": c.2,
                    "credited_name": c.3, "role": c.4, "display_order": c.5
                })
            })
            .collect(),
    ))
}

async fn list_track_credits(
    State(db): State<PgPool>,
    Path(track_id): Path<i64>,
) -> Result<Json<Vec<Value>>, ApiError> {
    let credits = sqlx::query_as::<
        _,
        (
            i64,
            Option<i64>,
            Option<String>,
            Option<String>,
            String,
            i32,
        ),
    >(
        r#"
        SELECT c.id, c.artist_id, a.artist_name, c.credited_name, c.role, c.display_order
        FROM music_credits c
        JOIN music_tracks t ON t.id = c.track_id
        JOIN music_releases r ON r.id = t.release_id
        LEFT JOIN music_artists a ON a.user_id = c.artist_id
        WHERE c.track_id = $1
          AND t.status = 'ready'
          AND r.status = 'published'
          AND r.visibility IN ('public', 'unlisted')
        ORDER BY c.display_order, c.id
        "#,
    )
    .bind(track_id)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Track credits lookup failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load credits.")
    })?;

    Ok(Json(
        credits
            .into_iter()
            .map(|c| {
                json!({
                    "id": c.0, "artist_id": c.1, "artist_name": c.2,
                    "credited_name": c.3, "role": c.4, "display_order": c.5
                })
            })
            .collect(),
    ))
}

async fn delete_music_credit(
    State(db): State<PgPool>,
    Path(credit_id): Path<i64>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    if credit_id <= 0 {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid credit ID."));
    }

    let deleted = sqlx::query(
        r#"
        DELETE FROM music_credits c
        WHERE c.id = $1
          AND (
            EXISTS (SELECT 1 FROM music_releases r WHERE r.id = c.release_id AND r.artist_id = $2)
            OR EXISTS (SELECT 1 FROM music_tracks t WHERE t.id = c.track_id AND t.artist_id = $2)
          )
        "#,
    )
    .bind(credit_id)
    .bind(user_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Music credit deletion failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not remove credit.",
        )
    })?;

    if deleted.rows_affected() == 0 {
        return Err(error(StatusCode::NOT_FOUND, "Credit not found."));
    }

    Ok(StatusCode::NO_CONTENT)
}

async fn stream_track(
    State(db): State<PgPool>,
    Path(track_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    if track_id <= 0 {
        return Err(error(StatusCode::NOT_FOUND, "Track not found."));
    }

    let track = sqlx::query_as::<_, (i64, String, String, String, Option<String>)>(
        r#"
        SELECT r.artist_id, t.status, r.status, r.visibility,
               t.playback_storage_key
        FROM music_tracks t
        JOIN music_releases r ON r.id = t.release_id
        WHERE t.id = $1
        "#,
    )
    .bind(track_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Music playback lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load this track.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Track not found."))?;

    let (artist_id, track_status, release_status, visibility, key) = track;

    if track_status != "ready" {
        return Err(error(StatusCode::NOT_FOUND, "Track is not ready."));
    }

    let viewer_id = session_user(&db, &headers)
        .await
        .map_err(|err| {
            tracing::error!("Music playback session lookup failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify access.",
            )
        })?
        .map(|user| user.0);

    let is_public = release_status == "published" && visibility == "public";
    if !is_public && viewer_id != Some(artist_id) {
        return Err(error(StatusCode::NOT_FOUND, "Track not found."));
    }

    let key = key.ok_or_else(|| error(StatusCode::NOT_FOUND, "Audio file not found."))?;
    let key_path = std::path::Path::new(&key);
    if key_path.file_name().and_then(|v| v.to_str()) != Some(key.as_str())
        || key_path.components().count() != 1
    {
        return Err(error(StatusCode::NOT_FOUND, "Audio file not found."));
    }

    let file_path = music_storage_dir().join(&key);
    let metadata = tokio::fs::symlink_metadata(&file_path)
        .await
        .map_err(|_| error(StatusCode::NOT_FOUND, "Audio file not found."))?;

    if !metadata.file_type().is_file() || metadata.len() == 0 {
        return Err(error(StatusCode::NOT_FOUND, "Audio file not found."));
    }

    let total = metadata.len();
    let range = headers.get(header::RANGE).and_then(|v| v.to_str().ok());

    let (start, end, partial) = if let Some(range) = range {
        let invalid = || error(StatusCode::RANGE_NOT_SATISFIABLE, "Invalid audio range.");
        let value = range.strip_prefix("bytes=").ok_or_else(invalid)?;

        if value.contains(',') {
            return Err(invalid());
        }

        let (first, last) = value.split_once('-').ok_or_else(invalid)?;
        let (start, end) = if first.is_empty() {
            let suffix: u64 = last.parse().map_err(|_| invalid())?;
            if suffix == 0 {
                return Err(invalid());
            }
            (total.saturating_sub(suffix), total - 1)
        } else {
            let start: u64 = first.parse().map_err(|_| invalid())?;
            let end: u64 = if last.is_empty() {
                total - 1
            } else {
                last.parse().map_err(|_| invalid())?
            };
            (start, end.min(total - 1))
        };

        if start >= total || end < start {
            return Err(invalid());
        }
        (start, end, true)
    } else {
        (0, total - 1, false)
    };

    let length = end - start + 1;
    let mut file = tokio::fs::File::open(&file_path)
        .await
        .map_err(|_| error(StatusCode::NOT_FOUND, "Audio file not found."))?;

    file.seek(SeekFrom::Start(start)).await.map_err(|_| {
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not seek audio file.",
        )
    })?;

    let stream = ReaderStream::new(file.take(length));
    let status = if partial {
        StatusCode::PARTIAL_CONTENT
    } else {
        StatusCode::OK
    };

    let mut response = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "audio/mp4")
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, length.to_string())
        .header(
            header::CACHE_CONTROL,
            if is_public {
                "public, max-age=3600"
            } else {
                "private, no-store"
            },
        )
        .header("X-Content-Type-Options", "nosniff");

    if partial {
        response = response.header(
            header::CONTENT_RANGE,
            format!("bytes {start}-{end}/{total}"),
        );
    }

    response
        .body(Body::from_stream(stream))
        .map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "Could not stream audio."))
}

pub fn router(db: PgPool) -> Router {
    Router::new()
        .route("/v1/music/tracks/:track_id/stream", get(stream_track))
        .route("/v1/music/artist", axum::routing::post(save_artist))
        .route("/v1/music/artist/me", get(get_artist))
        .route(
            "/v1/music/releases",
            get(list_releases).post(create_release),
        )
        .route(
            "/v1/music/releases/:release_id",
            get(public_release).put(update_release),
        )
        .route(
            "/v1/music/releases/:release_id/publish",
            axum::routing::post(publish_release),
        )
        .route(
            "/v1/music/tracks/:track_id/lyrics/:language_code",
            get(get_track_lyrics).put(save_track_lyrics),
        )
        .route("/v1/music/genres", get(list_music_genres))
        .route(
            "/v1/music/releases/:release_id/genres",
            axum::routing::put(assign_release_genres),
        )
        .route(
            "/v1/music/tracks/:track_id/genres",
            axum::routing::put(assign_track_genres),
        )
        .route(
            "/v1/music/releases/:release_id/credits",
            get(list_release_credits).post(add_release_credit),
        )
        .route(
            "/v1/music/tracks/:track_id/credits",
            get(list_track_credits).post(add_track_credit),
        )
        .route(
            "/v1/music/credits/:credit_id",
            axum::routing::delete(delete_music_credit),
        )
        .route("/v1/music/artists/:username", get(public_artist))
        .route("/v1/music/releases/:release_id/manage", get(manage_release))
        .route(
            "/v1/music/releases/:release_id/cover",
            get(get_release_cover)
                .post(upload_cover)
                .layer(DefaultBodyLimit::max(9 * 1024 * 1024)),
        )
        .route(
            "/v1/music/releases/:release_id/tracks",
            axum::routing::post(upload_track),
        )
        .route(
            "/v1/music/tracks/:track_id/demo",
            axum::routing::post(upload_demo).layer(DefaultBodyLimit::max(11 * 1024 * 1024)),
        )
        .layer(DefaultBodyLimit::max(105 * 1024 * 1024))
        .with_state(db)
}

#[cfg(test)]
mod upload_validation_tests {
    use super::*;
    use std::process::Command as StdCommand;

    fn fixture_dir() -> PathBuf {
        let mut random = [0u8; 16];
        OsRng.fill_bytes(&mut random);
        std::env::temp_dir().join(format!(
            "katz-music-test-{}",
            URL_SAFE_NO_PAD.encode(random)
        ))
    }

    fn generate_audio(path: &std::path::Path, seconds: &str, codec: &str) {
        let output = StdCommand::new("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "anullsrc=r=44100:cl=mono",
                "-t",
                seconds,
                "-c:a",
                codec,
                "-y",
            ])
            .arg(path)
            .output()
            .expect("FFmpeg must be installed for audio validation tests");

        assert!(
            output.status.success(),
            "FFmpeg fixture generation failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[tokio::test]
    async fn validates_master_formats_and_demo_duration() {
        let dir = fixture_dir();
        std::fs::create_dir_all(&dir).unwrap();

        let flac = dir.join("master.flac");
        let wav = dir.join("master.wav");
        let mp3 = dir.join("demo.mp3");
        let short = dir.join("short.mp3");
        let long = dir.join("long.mp3");

        generate_audio(&flac, "7", "flac");
        generate_audio(&wav, "7", "pcm_s16le");
        generate_audio(&mp3, "7", "libmp3lame");
        generate_audio(&short, "6", "libmp3lame");
        generate_audio(&long, "11", "libmp3lame");

        assert_eq!(
            probe_audio(&flac, AudioKind::Master).await.unwrap().format,
            "flac"
        );
        assert_eq!(
            probe_audio(&wav, AudioKind::Master).await.unwrap().format,
            "wav"
        );

        assert!(probe_audio(&mp3, AudioKind::Master).await.is_err());

        let demo = probe_audio(&mp3, AudioKind::Demo).await.unwrap();
        assert_eq!(demo.format, "mp3");
        assert!((7000..=10000).contains(&demo.duration_ms));

        assert!(probe_audio(&short, AudioKind::Demo).await.is_err());
        assert!(probe_audio(&long, AudioKind::Demo).await.is_err());
        assert!(probe_audio(&flac, AudioKind::Demo).await.is_err());

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn temporary_upload_is_private_and_removed_on_drop() {
        let dir = fixture_dir();
        std::fs::create_dir_all(&dir).unwrap();

        let mut upload = TempAudio::create(&dir).await.unwrap();
        let temp_path = upload.path().to_path_buf();

        assert!(temp_path.exists());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&temp_path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "temporary upload must be owner-only");
        }

        upload.write_chunk(b"audio-data", 100).await.unwrap();
        assert_eq!(upload.size(), 10);

        drop(upload);

        assert!(!temp_path.exists(), "dropped upload should be removed");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn oversized_chunk_is_rejected_without_being_written() {
        let dir = fixture_dir();
        std::fs::create_dir_all(&dir).unwrap();

        let mut upload = TempAudio::create(&dir).await.unwrap();
        upload.write_chunk(b"1234", 5).await.unwrap();

        let result = upload.write_chunk(b"56", 5).await;
        assert!(result.is_err());
        assert_eq!(upload.size(), 4);

        upload.file.as_mut().unwrap().flush().await.unwrap();
        assert_eq!(std::fs::metadata(upload.path()).unwrap().len(), 4);

        let temp_path = upload.path().to_path_buf();
        drop(upload);

        assert!(!temp_path.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn promotion_moves_upload_to_generated_storage_key() {
        let dir = fixture_dir();
        std::fs::create_dir_all(&dir).unwrap();

        let mut upload = TempAudio::create(&dir).await.unwrap();
        upload.write_chunk(b"validated-audio", 100).await.unwrap();
        upload.finish().await.unwrap();

        let temp_path = upload.path().to_path_buf();
        let (key, final_path) = upload.promote("flac").await.unwrap();

        assert!(key.ends_with(".flac"));
        assert_eq!(final_path.parent(), Some(dir.as_path()));
        assert!(final_path.is_file());
        assert!(!temp_path.exists());
        assert_eq!(std::fs::read(&final_path).unwrap(), b"validated-audio");

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
