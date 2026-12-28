use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::{rngs::OsRng, RngCore};
use sqlx::{postgres::PgPoolOptions, PgPool};
use std::{
    path::{Component, Path, PathBuf},
    time::Duration,
};
use tokio::process::Command;

struct Job {
    id: i64,
    source_key: String,
    token: String,
}

fn random_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn storage_dir() -> PathBuf {
    std::env::var_os("MUSIC_STORAGE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("var/music-private"))
}

async fn ensure_storage() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let dir = storage_dir();
    tokio::fs::create_dir_all(&dir).await?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).await?;
    }

    Ok(dir)
}

async fn claim_job(db: &PgPool) -> Result<Option<Job>, sqlx::Error> {
    let token = random_token();

    let row = sqlx::query_as::<_, (i64, String)>(
        r#"
        WITH candidate AS (
            SELECT id
            FROM music_tracks
            WHERE status = 'processing'
              AND (
                  processing_claimed_at IS NULL
                  OR processing_claimed_at < NOW() - INTERVAL '20 minutes'
              )
            ORDER BY created_at, id
            FOR UPDATE SKIP LOCKED
            LIMIT 1
        )
        UPDATE music_tracks AS track
        SET processing_claimed_at = NOW(),
            processing_claim_token = $1,
            updated_at = NOW()
        FROM candidate
        WHERE track.id = candidate.id
        RETURNING track.id, track.source_storage_key
        "#,
    )
    .bind(&token)
    .fetch_optional(db)
    .await?;

    Ok(row.map(|(id, source_key)| Job {
        id,
        source_key,
        token,
    }))
}

async fn run_conversion(
    input: &Path,
    output: &Path,
    codec: &str,
    bitrate: &str,
) -> Result<(), String> {
    let mut command = Command::new("ffmpeg");
    command.args(["-nostdin", "-hide_banner", "-loglevel", "error", "-y", "-i"]);
    command.arg(input);
    command.args([
        "-map",
        "0:a:0",
        "-vn",
        "-map_metadata",
        "-1",
        "-c:a",
        codec,
        "-b:a",
        bitrate,
        "-ar",
        "48000",
    ]);

    if codec == "aac" {
        command.args(["-movflags", "+faststart"]);
    }

    command.arg(output);
    command.kill_on_drop(true);

    let result = tokio::time::timeout(Duration::from_secs(600), command.output())
        .await
        .map_err(|_| "FFmpeg conversion timed out".to_owned())?
        .map_err(|err| format!("Could not start FFmpeg: {err}"))?;

    if !result.status.success() {
        let detail = String::from_utf8_lossy(&result.stderr);
        return Err(format!(
            "FFmpeg exited unsuccessfully: {}",
            detail.chars().take(1200).collect::<String>()
        ));
    }

    Ok(())
}

async fn remove_if_exists(path: &Path) {
    let _ = tokio::fs::remove_file(path).await;
}

async fn mark_failed(db: &PgPool, job: &Job) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE music_tracks
        SET status = 'failed',
            processing_claimed_at = NULL,
            processing_claim_token = NULL,
            updated_at = NOW()
        WHERE id = $1
          AND status = 'processing'
          AND processing_claim_token = $2
        "#,
    )
    .bind(job.id)
    .bind(&job.token)
    .execute(db)
    .await?;

    Ok(())
}

async fn process_job(db: &PgPool, dir: &Path, job: &Job) -> Result<(), Box<dyn std::error::Error>> {
    let source_name = Path::new(&job.source_key)
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Invalid source storage key")?;

    if Path::new(source_name).components().count() != 1
        || !matches!(
            Path::new(source_name).components().next(),
            Some(Component::Normal(_))
        )
    {
        return Err("Unsafe source storage key".into());
    }

    let source = dir.join(source_name);
    let metadata = tokio::fs::symlink_metadata(&source).await?;

    if !metadata.file_type().is_file() {
        return Err("Source audio is not a regular file".into());
    }

    let aac_temp = dir.join(format!(".{}.tmp.m4a", job.token));
    let opus_temp = dir.join(format!(".{}.tmp.ogg", job.token));
    let aac_key = format!("playback-{}.m4a", job.token);
    let opus_key = format!("playback-{}.ogg", job.token);
    let aac_final = dir.join(&aac_key);
    let opus_final = dir.join(&opus_key);

    let conversion = async {
        run_conversion(&source, &aac_temp, "aac", "192k").await?;
        run_conversion(&source, &opus_temp, "libopus", "128k").await?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            tokio::fs::set_permissions(&aac_temp, std::fs::Permissions::from_mode(0o600))
                .await
                .map_err(|e| e.to_string())?;
            tokio::fs::set_permissions(&opus_temp, std::fs::Permissions::from_mode(0o600))
                .await
                .map_err(|e| e.to_string())?;
        }

        tokio::fs::rename(&aac_temp, &aac_final)
            .await
            .map_err(|e| e.to_string())?;
        tokio::fs::rename(&opus_temp, &opus_final)
            .await
            .map_err(|e| e.to_string())?;

        Ok::<(), String>(())
    }
    .await;

    if let Err(reason) = conversion {
        remove_if_exists(&aac_temp).await;
        remove_if_exists(&opus_temp).await;
        remove_if_exists(&aac_final).await;
        remove_if_exists(&opus_final).await;

        tracing::error!(track_id = job.id, "Audio conversion failed: {reason}");
        mark_failed(db, job).await?;
        return Ok(());
    }

    let update = sqlx::query(
        r#"
        UPDATE music_tracks
        SET playback_storage_key = $1,
            playback_opus_storage_key = $2,
            status = 'ready',
            processing_claimed_at = NULL,
            processing_claim_token = NULL,
            updated_at = NOW()
        WHERE id = $3
          AND status = 'processing'
          AND processing_claim_token = $4
        "#,
    )
    .bind(&aac_key)
    .bind(&opus_key)
    .bind(job.id)
    .bind(&job.token)
    .execute(db)
    .await;

    match update {
        Ok(result) if result.rows_affected() == 1 => {
            tracing::info!(track_id = job.id, "Audio playback files generated.");
        }
        Ok(_) => {
            remove_if_exists(&aac_final).await;
            remove_if_exists(&opus_final).await;
            tracing::warn!(track_id = job.id, "Job claim expired before completion.");
        }
        Err(err) => {
            remove_if_exists(&aac_final).await;
            remove_if_exists(&opus_final).await;
            return Err(Box::new(err));
        }
    }

    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt().with_env_filter("info").init();

    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL is missing.");

    let db = PgPoolOptions::new()
        .max_connections(3)
        .connect(&database_url)
        .await?;

    let dir = ensure_storage().await?;
    let poll_ms = std::env::var("MUSIC_WORKER_POLL_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(3000);

    tracing::info!("Katz Music worker started.");

    loop {
        match claim_job(&db).await {
            Ok(Some(job)) => {
                tracing::info!(track_id = job.id, "Claimed audio processing job.");

                if let Err(err) = process_job(&db, &dir, &job).await {
                    tracing::error!(track_id = job.id, "Worker job error: {err}");
                    // Leave the lease in place. Another worker can reclaim it
                    // after the lease expires if the process cannot finish.
                }
            }
            Ok(None) => {
                tokio::time::sleep(Duration::from_millis(poll_ms)).await;
            }
            Err(err) => {
                tracing::error!("Could not claim music job: {err}");
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }
    }
}
