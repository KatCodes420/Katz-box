use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::{rngs::OsRng, RngCore};
use serde_json::Value;
use sqlx::{FromRow, PgPool};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::process::Command;

// EBU R128 loudness targets for generated web-video audio.
const AUDIO_LOUDNESS_TARGET_I: i32 = -16;
const AUDIO_TRUE_PEAK_TARGET_DB: f32 = -1.5;
const AUDIO_LOUDNESS_RANGE_TARGET: i32 = 11;

fn audio_loudnorm_filter() -> String {
    format!(
        "loudnorm=I={}:TP={}:LRA={}",
        AUDIO_LOUDNESS_TARGET_I, AUDIO_TRUE_PEAK_TARGET_DB, AUDIO_LOUDNESS_RANGE_TARGET
    )
}

#[derive(FromRow)]
struct Job {
    id: i64,
    source_storage_key: String,
}

fn storage_dir() -> PathBuf {
    std::env::var_os("VIDEO_STORAGE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("var/video-private"))
}

fn random_key(extension: &str) -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    format!("{}.{}", URL_SAFE_NO_PAD.encode(bytes), extension)
}

fn safe_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 128
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

async fn claim_job(db: &PgPool) -> Result<Option<(Job, String)>, sqlx::Error> {
    sqlx::query(
        "UPDATE videos
         SET status = 'failed',
             processing_error = COALESCE(
                 processing_error,
                 'Processing stopped after five attempts.'
             ),
             processing_claimed_at = NULL,
             processing_claim_token = NULL,
             updated_at = NOW()
         WHERE status = 'processing'
           AND live_broadcast_id IS NOT NULL
           AND processing_attempts >= 5
           AND (
               processing_claimed_at IS NULL
               OR processing_claimed_at < NOW() - INTERVAL '30 minutes'
           )",
    )
    .execute(db)
    .await?;

    let token = random_key("claim");

    let job = sqlx::query_as::<_, Job>(
        r#"
        WITH candidate AS (
            SELECT id
            FROM videos
            WHERE status = 'processing'
              AND (
                processing_claimed_at IS NULL
                OR processing_claimed_at < NOW() - INTERVAL '30 minutes'
              )
              AND (
                live_broadcast_id IS NULL
                OR (
                    processing_attempts < 5
                    AND (
                        processing_attempts = 0
                        OR updated_at < NOW() - INTERVAL '1 minute'
                    )
                )
              )
            ORDER BY created_at, id
            FOR UPDATE SKIP LOCKED
            LIMIT 1
        )
        UPDATE videos AS v
        SET processing_claimed_at = NOW(),
            processing_claim_token = $1,
            processing_attempts = CASE
                WHEN v.live_broadcast_id IS NOT NULL
                THEN v.processing_attempts + 1
                ELSE v.processing_attempts
            END,
            processing_error = CASE
                WHEN v.live_broadcast_id IS NOT NULL THEN NULL
                ELSE v.processing_error
            END,
            updated_at = NOW()
        FROM candidate
        WHERE v.id = candidate.id
        RETURNING v.id, v.source_storage_key
        "#,
    )
    .bind(&token)
    .fetch_optional(db)
    .await?;

    Ok(job.map(|job| (job, token)))
}

async fn run_command(program: &str, args: &[&str], timeout: Duration) -> Result<(), String> {
    let result = tokio::time::timeout(
        timeout,
        Command::new(program).args(args).kill_on_drop(true).output(),
    )
    .await
    .map_err(|_| format!("{program} timed out"))?
    .map_err(|err| format!("Could not start {program}: {err}"))?;

    if !result.status.success() {
        let detail = String::from_utf8_lossy(&result.stderr);
        return Err(format!(
            "{program} failed: {}",
            detail.chars().take(1200).collect::<String>()
        ));
    }

    Ok(())
}

async fn probe_dimensions(path: &Path) -> Result<(i32, i32), String> {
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
    .map_err(|_| "Video dimension probe timed out".to_owned())?
    .map_err(|e| format!("Could not start ffprobe: {e}"))?;

    if !output.status.success() {
        return Err("Could not read video dimensions".to_owned());
    }

    let value = String::from_utf8_lossy(&output.stdout);
    let mut parts = value.trim().split('x');
    let width = parts
        .next()
        .and_then(|v| v.parse::<i32>().ok())
        .ok_or("Invalid video width")?;
    let height = parts
        .next()
        .and_then(|v| v.parse::<i32>().ok())
        .ok_or("Invalid video height")?;

    if width <= 0 || height <= 0 || width > 20000 || height > 20000 {
        return Err("Video dimensions are outside supported limits".to_owned());
    }

    Ok((width, height))
}

struct HlsRendition {
    width: i32,
    height: i32,
    bandwidth: i64,
    playlist_key: String,
    segment_prefix: String,
}

async fn cleanup_paths(paths: &[PathBuf]) {
    for path in paths {
        let _ = tokio::fs::remove_file(path).await;
    }
}

async fn cleanup_segment_prefix(dir: &Path, prefix: &str) {
    let Ok(mut entries) = tokio::fs::read_dir(dir).await else {
        return;
    };

    while let Ok(Some(entry)) = entries.next_entry().await {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with(prefix) {
            let _ = tokio::fs::remove_file(entry.path()).await;
        }
    }
}

#[derive(Clone)]
struct SourceAudioTrack {
    source_stream_index: i32,
    language_code: String,
    label: String,
    is_default: bool,
}

struct HlsAudioTrack {
    source_stream_index: i32,
    language_code: String,
    label: String,
    is_default: bool,
    playlist_key: String,
    segment_prefix: String,
}

fn normalize_audio_language(raw: &str) -> String {
    let value = raw.trim().to_ascii_lowercase();

    let mapped = match value.as_str() {
        "eng" => "en",
        "deu" | "ger" => "de",
        "fra" | "fre" => "fr",
        "spa" => "es",
        "ita" => "it",
        "por" => "pt",
        "nld" | "dut" => "nl",
        "jpn" => "ja",
        "zho" | "chi" => "zh",
        "rus" => "ru",
        "kor" => "ko",
        "ara" => "ar",
        "und" | "" => "und",
        _ => value.as_str(),
    };

    if (2..=35).contains(&mapped.len())
        && mapped
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        mapped.to_owned()
    } else {
        "und".to_owned()
    }
}

fn safe_audio_label(raw: Option<&str>, language: &str, number: usize) -> String {
    let title = raw
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(100)
        .collect::<String>()
        .trim()
        .to_owned();

    if !title.is_empty() {
        return title;
    }

    match language {
        "en" => "English".to_owned(),
        "de" => "Deutsch".to_owned(),
        "fr" => "Français".to_owned(),
        "es" => "Español".to_owned(),
        "it" => "Italiano".to_owned(),
        "pt" => "Português".to_owned(),
        "nl" => "Nederlands".to_owned(),
        "ja" => "日本語".to_owned(),
        "zh" => "中文".to_owned(),
        "ru" => "Русский".to_owned(),
        "ko" => "한국어".to_owned(),
        _ => format!("Audio track {number}"),
    }
}

fn hls_quote(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\r', " ")
        .replace('\n', " ")
}

async fn probe_source_audio_tracks(source: &Path) -> Result<Vec<SourceAudioTrack>, String> {
    let output = tokio::time::timeout(
        Duration::from_secs(30),
        Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-protocol_whitelist",
                "file",
                "-select_streams",
                "a",
                "-show_entries",
                "stream=index:stream_tags=language,title:stream_disposition=default",
                "-of",
                "json",
            ])
            .arg(source)
            .kill_on_drop(true)
            .output(),
    )
    .await
    .map_err(|_| "Audio metadata probe timed out".to_owned())?
    .map_err(|err| format!("Could not start ffprobe: {err}"))?;

    if !output.status.success() {
        return Err("Could not inspect source audio tracks".to_owned());
    }

    let document: Value = serde_json::from_slice(&output.stdout)
        .map_err(|err| format!("Invalid ffprobe audio metadata: {err}"))?;

    let streams = document
        .get("streams")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    if streams.len() > 8 {
        return Err("Videos with more than 8 audio tracks are not supported.".to_owned());
    }

    let mut tracks = Vec::new();
    let mut default_found = false;

    for (ordinal, stream) in streams.iter().enumerate() {
        let Some(index) = stream
            .get("index")
            .and_then(Value::as_i64)
            .and_then(|value| i32::try_from(value).ok())
        else {
            continue;
        };

        if index < 0 {
            continue;
        }

        let tags = stream.get("tags");
        let language = normalize_audio_language(
            tags.and_then(|value| value.get("language"))
                .and_then(Value::as_str)
                .unwrap_or("und"),
        );

        let title = tags
            .and_then(|value| value.get("title"))
            .and_then(Value::as_str);

        let label = safe_audio_label(title, &language, ordinal + 1);

        let source_default = stream
            .get("disposition")
            .and_then(|value| value.get("default"))
            .map(|value| value.as_i64() == Some(1) || value.as_bool() == Some(true))
            .unwrap_or(false);

        let is_default = source_default && !default_found;
        default_found |= is_default;

        tracks.push(SourceAudioTrack {
            source_stream_index: index,
            language_code: language,
            label,
            is_default,
        });
    }

    if !tracks.is_empty() && !default_found {
        tracks[0].is_default = true;
    }

    Ok(tracks)
}

async fn generate_hls_audio_tracks(
    source: &Path,
    dir: &Path,
) -> Result<(Vec<HlsAudioTrack>, Vec<PathBuf>), String> {
    let source_arg = source.to_str().ok_or("Invalid audio source path")?;
    let sources = probe_source_audio_tracks(source).await?;

    let mut tracks = Vec::new();
    let mut generated_files = Vec::new();

    for source_track in sources {
        let segment_prefix = random_key("audio");
        let playlist_key = random_key("m3u8");
        let temp_playlist = dir.join(format!(".{}.part.m3u8", random_key("tmp")));
        let final_playlist = dir.join(&playlist_key);
        let segment_template = dir.join(format!("{segment_prefix}_%05d.ts"));

        let temp_playlist_arg = temp_playlist
            .to_str()
            .ok_or("Invalid temporary audio playlist path")?;
        let segment_template_arg = segment_template
            .to_str()
            .ok_or("Invalid audio segment path")?;

        let args = vec![
            "-nostdin".to_owned(),
            "-hide_banner".to_owned(),
            "-loglevel".to_owned(),
            "error".to_owned(),
            "-y".to_owned(),
            "-protocol_whitelist".to_owned(),
            "file".to_owned(),
            "-i".to_owned(),
            source_arg.to_owned(),
            "-map".to_owned(),
            format!("0:{}", source_track.source_stream_index),
            "-vn".to_owned(),
            "-af".to_owned(),
            audio_loudnorm_filter(),
            "-c:a".to_owned(),
            "aac".to_owned(),
            "-b:a".to_owned(),
            "128k".to_owned(),
            "-threads".to_owned(),
            "2".to_owned(),
            "-f".to_owned(),
            "hls".to_owned(),
            "-hls_time".to_owned(),
            "6".to_owned(),
            "-hls_playlist_type".to_owned(),
            "vod".to_owned(),
            "-hls_flags".to_owned(),
            "independent_segments".to_owned(),
            "-hls_segment_filename".to_owned(),
            segment_template_arg.to_owned(),
            temp_playlist_arg.to_owned(),
        ];

        let args_ref: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut iteration_files = Vec::new();

        let result: Result<(), String> = async {
            run_command("ffmpeg", &args_ref, Duration::from_secs(4 * 60 * 60)).await?;

            let raw = tokio::fs::read_to_string(&temp_playlist)
                .await
                .map_err(|err| format!("Could not read audio playlist: {err}"))?;

            let mut rewritten = String::new();
            let mut count = 0usize;

            for line in raw.lines() {
                let value = line.trim();

                if value.is_empty() || value.starts_with('#') {
                    if !value.is_empty() {
                        rewritten.push_str(value);
                    }
                    rewritten.push('\n');
                    continue;
                }

                let segment_name = Path::new(value)
                    .file_name()
                    .and_then(|name| name.to_str())
                    .ok_or("Invalid generated audio segment name")?;

                let expected_prefix = format!("{segment_prefix}_");
                let valid = segment_name
                    .strip_prefix(&expected_prefix)
                    .and_then(|value| value.strip_suffix(".ts"))
                    .map(|number| {
                        !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
                    })
                    .unwrap_or(false);

                if !valid {
                    return Err("Generated audio segment failed validation".to_owned());
                }

                iteration_files.push(dir.join(segment_name));
                rewritten.push_str("segments/");
                rewritten.push_str(segment_name);
                rewritten.push('\n');
                count += 1;
            }

            if count == 0 {
                return Err("FFmpeg produced no audio segments".to_owned());
            }

            tokio::fs::write(&final_playlist, rewritten)
                .await
                .map_err(|err| format!("Could not save audio playlist: {err}"))?;

            iteration_files.push(final_playlist.clone());
            Ok(())
        }
        .await;

        let _ = tokio::fs::remove_file(&temp_playlist).await;

        if let Err(reason) = result {
            cleanup_segment_prefix(dir, &segment_prefix).await;
            cleanup_paths(&iteration_files).await;
            cleanup_paths(&generated_files).await;
            return Err(format!(
                "Audio track '{}' HLS generation failed: {reason}",
                source_track.label
            ));
        }

        generated_files.extend(iteration_files);

        println!("Generated HLS audio track: {}", source_track.label);

        tracks.push(HlsAudioTrack {
            source_stream_index: source_track.source_stream_index,
            language_code: source_track.language_code,
            label: source_track.label,
            is_default: source_track.is_default,
            playlist_key,
            segment_prefix,
        });
    }

    Ok((tracks, generated_files))
}

async fn generate_hls_package(
    source: &Path,
    dir: &Path,
    source_width: i32,
    source_height: i32,
) -> Result<(Vec<HlsRendition>, Vec<HlsAudioTrack>, Vec<PathBuf>), String> {
    let (renditions, mut generated_files) =
        generate_hls_renditions(source, dir, source_width, source_height).await?;

    match generate_hls_audio_tracks(source, dir).await {
        Ok((audio_tracks, audio_files)) => {
            generated_files.extend(audio_files);
            Ok((renditions, audio_tracks, generated_files))
        }
        Err(reason) => {
            cleanup_paths(&generated_files).await;
            Err(reason)
        }
    }
}

async fn generate_hls_renditions(
    source: &Path,
    dir: &Path,
    source_width: i32,
    source_height: i32,
) -> Result<(Vec<HlsRendition>, Vec<PathBuf>), String> {
    let source_arg = source.to_str().ok_or("Invalid HLS source path")?;

    let mut heights: Vec<i32> = [360, 480, 720, 1080]
        .into_iter()
        .filter(|height| *height <= source_height)
        .collect();

    if heights.is_empty() {
        heights.push((source_height.max(2) / 2) * 2);
    }

    let mut renditions = Vec::new();
    let mut generated_files = Vec::new();

    for target_height in heights {
        let (bitrate, max_rate, buffer_size, bandwidth) = match target_height {
            360 => ("800k", "1000k", "1600k", 928_000),
            480 => ("1400k", "1700k", "2800k", 1_528_000),
            720 => ("2800k", "3500k", "5600k", 2_928_000),
            1080 => ("5000k", "6000k", "10000k", 5_128_000),
            _ => ("400k", "500k", "800k", 528_000),
        };

        let output_width = ((i64::from(source_width.max(2)) * i64::from(target_height)
            / i64::from(source_height.max(1)))
            / 2
            * 2)
        .max(2) as i32;

        let scale_filter = format!("scale={output_width}:{target_height}");
        let segment_prefix = random_key("seg");
        let playlist_key = random_key("m3u8");
        let temp_playlist = dir.join(format!(".{}.part.m3u8", random_key("tmp")));
        let final_playlist = dir.join(&playlist_key);
        let segment_template = dir.join(format!("{segment_prefix}_%05d.ts"));

        let temp_playlist_arg = temp_playlist
            .to_str()
            .ok_or("Invalid temporary HLS playlist path")?;
        let segment_template_arg = segment_template
            .to_str()
            .ok_or("Invalid HLS segment path")?;

        let args = vec![
            "-nostdin".to_owned(),
            "-hide_banner".to_owned(),
            "-loglevel".to_owned(),
            "error".to_owned(),
            "-y".to_owned(),
            "-protocol_whitelist".to_owned(),
            "file".to_owned(),
            "-i".to_owned(),
            source_arg.to_owned(),
            "-map".to_owned(),
            "0:v:0".to_owned(),
            "-vf".to_owned(),
            scale_filter,
            "-c:v".to_owned(),
            "libx264".to_owned(),
            "-preset".to_owned(),
            "veryfast".to_owned(),
            "-b:v".to_owned(),
            bitrate.to_owned(),
            "-maxrate".to_owned(),
            max_rate.to_owned(),
            "-bufsize".to_owned(),
            buffer_size.to_owned(),
            "-pix_fmt".to_owned(),
            "yuv420p".to_owned(),
            "-g".to_owned(),
            "180".to_owned(),
            "-keyint_min".to_owned(),
            "180".to_owned(),
            "-sc_threshold".to_owned(),
            "0".to_owned(),
            "-force_key_frames".to_owned(),
            "expr:gte(t,n_forced*6)".to_owned(),
            "-threads".to_owned(),
            "2".to_owned(),
            "-f".to_owned(),
            "hls".to_owned(),
            "-hls_time".to_owned(),
            "6".to_owned(),
            "-hls_playlist_type".to_owned(),
            "vod".to_owned(),
            "-hls_flags".to_owned(),
            "independent_segments".to_owned(),
            "-hls_segment_filename".to_owned(),
            segment_template_arg.to_owned(),
            temp_playlist_arg.to_owned(),
        ];

        let args_ref: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut iteration_files = Vec::new();

        let result: Result<(), String> = async {
            run_command("ffmpeg", &args_ref, Duration::from_secs(4 * 60 * 60)).await?;

            let raw_playlist = tokio::fs::read_to_string(&temp_playlist)
                .await
                .map_err(|err| format!("Could not read HLS playlist: {err}"))?;

            let mut rewritten = String::new();
            let mut segment_count = 0usize;

            for line in raw_playlist.lines() {
                let trimmed = line.trim();

                if trimmed.is_empty() {
                    rewritten.push('\n');
                } else if trimmed.starts_with('#') {
                    rewritten.push_str(trimmed);
                    rewritten.push('\n');
                } else {
                    let segment_name = Path::new(trimmed)
                        .file_name()
                        .and_then(|name| name.to_str())
                        .ok_or("Invalid generated HLS segment name")?;

                    let expected_prefix = format!("{segment_prefix}_");
                    let valid = segment_name
                        .strip_prefix(&expected_prefix)
                        .and_then(|value| value.strip_suffix(".ts"))
                        .map(|number| {
                            !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
                        })
                        .unwrap_or(false);

                    if !valid {
                        return Err("Generated HLS segment name failed validation".to_owned());
                    }

                    iteration_files.push(dir.join(segment_name));
                    rewritten.push_str("segments/");
                    rewritten.push_str(segment_name);
                    rewritten.push('\n');
                    segment_count += 1;
                }
            }

            if segment_count == 0 {
                return Err("FFmpeg produced no HLS segments".to_owned());
            }

            tokio::fs::write(&final_playlist, rewritten)
                .await
                .map_err(|err| format!("Could not save HLS playlist: {err}"))?;

            iteration_files.push(final_playlist.clone());
            Ok(())
        }
        .await;

        let _ = tokio::fs::remove_file(&temp_playlist).await;

        if let Err(reason) = result {
            cleanup_segment_prefix(dir, &segment_prefix).await;
            cleanup_paths(&iteration_files).await;
            cleanup_paths(&generated_files).await;
            return Err(format!("{target_height}p HLS generation failed: {reason}"));
        }

        generated_files.extend(iteration_files);

        renditions.push(HlsRendition {
            width: output_width,
            height: target_height,
            bandwidth,
            playlist_key,
            segment_prefix,
        });

        println!("Generated {target_height}p HLS rendition.");
    }

    Ok((renditions, generated_files))
}

async fn finalize_video(
    db: &PgPool,
    dir: &Path,
    video_id: i64,
    token: &str,
    playback_key: &str,
    poster_key: &str,
    video_width: i32,
    video_height: i32,
    renditions: &[HlsRendition],
    audio_tracks: &[HlsAudioTrack],
) -> Result<Option<PathBuf>, String> {
    let mut master_path: Option<PathBuf> = None;

    let result: Result<(), String> = async {
        let mut tx = db
            .begin()
            .await
            .map_err(|err| format!("Could not begin video finalization: {err}"))?;

        sqlx::query("DELETE FROM video_renditions WHERE video_id=$1")
            .bind(video_id)
            .execute(&mut *tx)
            .await
            .map_err(|err| format!("Could not clear old video renditions: {err}"))?;

        sqlx::query("DELETE FROM video_audio_tracks WHERE video_id=$1")
            .bind(video_id)
            .execute(&mut *tx)
            .await
            .map_err(|err| format!("Could not clear old audio tracks: {err}"))?;

        let mut master = String::from("#EXTM3U\n#EXT-X-VERSION:4\n#EXT-X-INDEPENDENT-SEGMENTS\n");

        for track in audio_tracks {
            let audio_id = sqlx::query_scalar::<_, i64>(
                r#"
                INSERT INTO video_audio_tracks (
                    video_id, source_stream_index, language_code, label,
                    is_default, playlist_storage_key, segment_prefix
                )
                VALUES ($1,$2,$3,$4,$5,$6,$7)
                RETURNING id
                "#,
            )
            .bind(video_id)
            .bind(track.source_stream_index)
            .bind(&track.language_code)
            .bind(&track.label)
            .bind(track.is_default)
            .bind(&track.playlist_key)
            .bind(&track.segment_prefix)
            .fetch_one(&mut *tx)
            .await
            .map_err(|err| format!("Could not save audio track: {err}"))?;

            master.push_str(&format!(
                "#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"audio\",NAME=\"{}\",LANGUAGE=\"{}\",DEFAULT={},AUTOSELECT=YES,URI=\"/v1/videos/{video_id}/hls/audio/{audio_id}/index.m3u8\"\n",
                hls_quote(&track.label),
                hls_quote(&track.language_code),
                if track.is_default { "YES" } else { "NO" }
            ));
        }

        for rendition in renditions {
            let rendition_id = sqlx::query_scalar::<_, i64>(
                r#"
                INSERT INTO video_renditions (
                    video_id, width, height, bandwidth,
                    playlist_storage_key, segment_prefix
                )
                VALUES ($1,$2,$3,$4,$5,$6)
                RETURNING id
                "#,
            )
            .bind(video_id)
            .bind(rendition.width)
            .bind(rendition.height)
            .bind(rendition.bandwidth)
            .bind(&rendition.playlist_key)
            .bind(&rendition.segment_prefix)
            .fetch_one(&mut *tx)
            .await
            .map_err(|err| format!("Could not save HLS rendition: {err}"))?;

            if audio_tracks.is_empty() {
                master.push_str(&format!(
                    "#EXT-X-STREAM-INF:BANDWIDTH={},RESOLUTION={}x{}\n",
                    rendition.bandwidth, rendition.width, rendition.height
                ));
            } else {
                master.push_str(&format!(
                    "#EXT-X-STREAM-INF:BANDWIDTH={},RESOLUTION={}x{},AUDIO=\"audio\"\n",
                    rendition.bandwidth, rendition.width, rendition.height
                ));
            }
            master.push_str(&format!(
                "/v1/videos/{video_id}/hls/renditions/{rendition_id}/index.m3u8\n"
            ));
        }

        let master_key = if renditions.is_empty() {
            None
        } else {
            Some(random_key("m3u8"))
        };

        if let Some(key) = master_key.as_deref() {
            let path = dir.join(key);
            master_path = Some(path.clone());

            tokio::fs::write(&path, master)
                .await
                .map_err(|err| format!("Could not save HLS master playlist: {err}"))?;
        }

        let updated = sqlx::query(
            r#"
            UPDATE videos
            SET status = 'ready',
                playback_storage_key = $2,
                poster_storage_key = $3,
                video_width = $4,
                video_height = $5,
                hls_master_storage_key = $6,
                processing_claimed_at = NULL,
                processing_claim_token = NULL,
                processing_error = NULL,
                updated_at = NOW()
            WHERE id = $1
              AND status = 'processing'
              AND processing_claim_token = $7
            "#,
        )
        .bind(video_id)
        .bind(playback_key)
        .bind(poster_key)
        .bind(video_width)
        .bind(video_height)
        .bind(master_key.as_deref())
        .bind(token)
        .execute(&mut *tx)
        .await
        .map_err(|err| format!("Could not update video record: {err}"))?;

        if updated.rows_affected() != 1 {
            return Err("Video processing claim was lost".to_owned());
        }

        sqlx::query(
            r#"
            UPDATE music_videos
            SET status='ready',
                poster_storage_key=$2,
                updated_at=NOW()
            WHERE video_id=$1 AND status='processing'
            "#,
        )
        .bind(video_id)
        .bind(poster_key)
        .execute(&mut *tx)
        .await
        .map_err(|err| format!("Could not synchronize music-video record: {err}"))?;

        tx.commit()
            .await
            .map_err(|err| format!("Could not commit video processing: {err}"))?;

        Ok(())
    }
    .await;

    if result.is_err() {
        if let Some(path) = &master_path {
            let _ = tokio::fs::remove_file(path).await;
        }
    }

    result.map(|_| master_path)
}

async fn mark_failed(db: &PgPool, id: i64, token: &str, reason: &str) {
    eprintln!("Video {id} failed: {reason}");

    if let Err(err) = sqlx::query(
        r#"
        UPDATE videos
        SET status = CASE
                WHEN live_broadcast_id IS NOT NULL
                     AND processing_attempts < 5
                THEN 'processing'
                ELSE 'failed'
            END,
            processing_error = CASE
                WHEN live_broadcast_id IS NOT NULL THEN $3
                ELSE processing_error
            END,
            processing_claimed_at = NULL,
            processing_claim_token = NULL,
            updated_at = NOW()
        WHERE id = $1 AND processing_claim_token = $2
        "#,
    )
    .bind(id)
    .bind(token)
    .bind(reason.chars().take(4000).collect::<String>())
    .execute(db)
    .await
    {
        eprintln!("Could not mark video {id} failed: {err}");
    }

    if let Err(err) = sqlx::query(
        "UPDATE music_videos SET status='failed', updated_at=NOW() WHERE video_id=$1 AND status='processing'"
    )
    .bind(id)
    .execute(db)
    .await
    {
        eprintln!("Could not synchronize failed music video {id}: {err}");
    }
}

async fn process_job(db: &PgPool, dir: &Path, job: Job, token: &str) {
    if !safe_key(&job.source_storage_key) {
        mark_failed(db, job.id, token, "Invalid source storage key").await;
        return;
    }

    let heartbeat_db = db.clone();
    let heartbeat_id = job.id;
    let heartbeat_token = token.to_owned();

    let heartbeat = tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        loop {
            interval.tick().await;

            match sqlx::query(
                "UPDATE videos
                 SET processing_claimed_at = NOW()
                 WHERE id = $1
                   AND status = 'processing'
                   AND processing_claim_token = $2",
            )
            .bind(heartbeat_id)
            .bind(&heartbeat_token)
            .execute(&heartbeat_db)
            .await
            {
                Ok(result) if result.rows_affected() == 1 => {}
                Ok(_) => break,
                Err(err) => {
                    eprintln!("Could not renew processing claim for video {heartbeat_id}: {err}")
                }
            }
        }
    });

    let source = dir.join(&job.source_storage_key);
    let playback_key = random_key("mp4");
    let poster_key = random_key("jpg");

    let temp_playback = dir.join(format!(".{}.part.mp4", random_key("tmp")));
    let temp_poster = dir.join(format!(".{}.part.jpg", random_key("tmp")));
    let playback = dir.join(&playback_key);
    let poster = dir.join(&poster_key);

    let mut hls_files: Vec<PathBuf> = Vec::new();

    let result = async {
        if !tokio::fs::try_exists(&source)
            .await
            .map_err(|e| e.to_string())?
        {
            return Err("Source upload is missing".to_owned());
        }

        let (video_width, video_height) = probe_dimensions(&source).await?;

        let source_arg = source.to_str().ok_or("Invalid source path")?;
        let output_arg = temp_playback.to_str().ok_or("Invalid output path")?;

        let loudnorm_filter = audio_loudnorm_filter();

        run_command(
            "ffmpeg",
            &[
                "-nostdin",
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-protocol_whitelist",
                "file",
                "-i",
                source_arg,
                "-map",
                "0:v:0",
                "-map",
                "0:a:0?",
                "-af",
                loudnorm_filter.as_str(),
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-crf",
                "23",
                "-pix_fmt",
                "yuv420p",
                "-vf",
                "scale=w='min(1920,iw)':h=-2",
                "-c:a",
                "aac",
                "-b:a",
                "192k",
                "-movflags",
                "+faststart",
                "-threads",
                "2",
                output_arg,
            ],
            Duration::from_secs(4 * 60 * 60),
        )
        .await?;

        let metadata = tokio::fs::metadata(&temp_playback)
            .await
            .map_err(|e| format!("Could not read converted video: {e}"))?;

        if metadata.len() == 0 {
            return Err("Converted video is empty".to_owned());
        }

        let converted_arg = temp_playback.to_str().ok_or("Invalid converted path")?;
        let poster_arg = temp_poster.to_str().ok_or("Invalid poster path")?;

        run_command(
            "ffmpeg",
            &[
                "-nostdin",
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-ss",
                "0.1",
                "-protocol_whitelist",
                "file",
                "-i",
                converted_arg,
                "-frames:v",
                "1",
                "-vf",
                "scale=w='min(640,iw)':h=-2",
                "-q:v",
                "3",
                poster_arg,
            ],
            Duration::from_secs(120),
        )
        .await?;

        let poster_metadata = tokio::fs::metadata(&temp_poster)
            .await
            .map_err(|e| format!("Could not read generated poster: {e}"))?;

        if poster_metadata.len() == 0 {
            return Err("Generated poster is empty".to_owned());
        }

        let (renditions, audio_tracks, generated_files) =
            match generate_hls_package(&source, dir, video_width, video_height).await {
                Ok(result) => result,
                Err(reason) => {
                    eprintln!(
                        "Video {} HLS unavailable; retaining MP4 fallback: {}",
                        job.id, reason
                    );
                    (Vec::new(), Vec::new(), Vec::new())
                }
            };

        hls_files.extend(generated_files);

        tokio::fs::rename(&temp_playback, &playback)
            .await
            .map_err(|e| format!("Could not finalize playback file: {e}"))?;

        tokio::fs::rename(&temp_poster, &poster)
            .await
            .map_err(|e| format!("Could not finalize poster file: {e}"))?;

        let master_path = match finalize_video(
            db,
            dir,
            job.id,
            token,
            &playback_key,
            &poster_key,
            video_width,
            video_height,
            &renditions,
            &audio_tracks,
        )
        .await
        {
            Ok(path) => path,
            Err(hls_error) if !renditions.is_empty() => {
                eprintln!(
                    "Video {} HLS metadata unavailable; falling back to MP4: {}",
                    job.id, hls_error
                );
                cleanup_paths(&hls_files).await;
                hls_files.clear();

                finalize_video(
                    db,
                    dir,
                    job.id,
                    token,
                    &playback_key,
                    &poster_key,
                    video_width,
                    video_height,
                    &[],
                    &[],
                )
                .await?
            }
            Err(reason) => return Err(reason),
        };

        if let Some(path) = master_path {
            hls_files.push(path);
        }

        Ok::<(), String>(())
    }
    .await;

    let _ = tokio::fs::remove_file(&temp_playback).await;
    let _ = tokio::fs::remove_file(&temp_poster).await;

    if let Err(reason) = result {
        cleanup_paths(&hls_files).await;
        let _ = tokio::fs::remove_file(&playback).await;
        let _ = tokio::fs::remove_file(&poster).await;
        mark_failed(db, job.id, token, &reason).await;
    } else {
        println!("Video {} processed successfully.", job.id);
    }

    heartbeat.abort();
}

#[derive(Debug, FromRow)]
struct HlsBackfillJob {
    id: i64,
    source_storage_key: String,
    video_width: i32,
    video_height: i32,
}

async fn ensure_hls_backfill_table(db: &PgPool) -> Result<(), String> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS video_hls_backfill (
            video_id BIGINT PRIMARY KEY REFERENCES videos(id) ON DELETE CASCADE,
            status TEXT NOT NULL DEFAULT 'pending'
                CHECK (status IN ('pending', 'processing', 'complete', 'failed')),
            attempts INTEGER NOT NULL DEFAULT 0,
            claim_token TEXT,
            claimed_at TIMESTAMPTZ,
            last_error TEXT,
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(db)
    .await
    .map_err(|err| format!("Could not create HLS backfill tracking table: {err}"))?;

    sqlx::query(
        "CREATE INDEX IF NOT EXISTS video_hls_backfill_status_idx ON video_hls_backfill (status, updated_at)"
    )
    .execute(db)
    .await
    .map_err(|err| format!("Could not create HLS backfill index: {err}"))?;

    Ok(())
}

async fn claim_hls_backfill(db: &PgPool) -> Result<Option<(HlsBackfillJob, String)>, sqlx::Error> {
    let token = random_key("backfill");
    let mut tx = db.begin().await?;

    let job = sqlx::query_as::<_, HlsBackfillJob>(
        r#"
        SELECT
            v.id,
            v.source_storage_key,
            COALESCE(v.video_width, 0) AS video_width,
            COALESCE(v.video_height, 0) AS video_height
        FROM videos v
        JOIN video_hls_backfill b ON b.video_id = v.id
        WHERE v.status = 'ready'
          AND v.hls_master_storage_key IS NULL
          AND v.playback_storage_key IS NOT NULL
          AND b.status = 'pending'
        ORDER BY v.created_at, v.id
        FOR UPDATE OF v SKIP LOCKED
        LIMIT 1
        "#,
    )
    .fetch_optional(&mut *tx)
    .await?;

    if let Some(job) = job {
        sqlx::query(
            r#"
            UPDATE video_hls_backfill
            SET status = 'processing',
                attempts = attempts + 1,
                claim_token = $2,
                claimed_at = NOW(),
                last_error = NULL,
                updated_at = NOW()
            WHERE video_id = $1 AND status = 'pending'
            "#,
        )
        .bind(job.id)
        .bind(&token)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(Some((job, token)))
    } else {
        tx.commit().await?;
        Ok(None)
    }
}

async fn mark_hls_backfill_failed(db: &PgPool, video_id: i64, token: &str, reason: &str) {
    let reason: String = reason.chars().take(4000).collect();

    if let Err(err) = sqlx::query(
        r#"
        UPDATE video_hls_backfill
        SET status = 'failed',
            claim_token = NULL,
            claimed_at = NULL,
            last_error = $3,
            updated_at = NOW()
        WHERE video_id = $1
          AND status = 'processing'
          AND claim_token = $2
        "#,
    )
    .bind(video_id)
    .bind(token)
    .bind(reason)
    .execute(db)
    .await
    {
        eprintln!("Could not record HLS backfill failure for {video_id}: {err}");
    }
}

async fn finalize_hls_backfill(
    db: &PgPool,
    dir: &Path,
    video_id: i64,
    token: &str,
    renditions: &[HlsRendition],
    audio_tracks: &[HlsAudioTrack],
) -> Result<Option<PathBuf>, String> {
    if renditions.is_empty() {
        return Err("No HLS video renditions were generated.".to_owned());
    }

    let mut master_path: Option<PathBuf> = None;

    let result: Result<Option<PathBuf>, String> = async {
        let mut tx = db
            .begin()
            .await
            .map_err(|err| format!("Could not begin HLS backfill transaction: {err}"))?;

        let video = sqlx::query_as::<_, (String, Option<String>)>(
            "SELECT status, hls_master_storage_key FROM videos WHERE id=$1 FOR UPDATE",
        )
        .bind(video_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|err| format!("Could not lock video for HLS backfill: {err}"))?
        .ok_or_else(|| "Video no longer exists.".to_owned())?;

        let (status, existing_master) = video;

        if status != "ready" {
            return Err("Video is no longer ready.".to_owned());
        }

        let claim_valid = sqlx::query_scalar::<_, bool>(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM video_hls_backfill
                WHERE video_id=$1
                  AND status='processing'
                  AND claim_token=$2
            )
            "#,
        )
        .bind(video_id)
        .bind(token)
        .fetch_one(&mut *tx)
        .await
        .map_err(|err| format!("Could not verify HLS backfill claim: {err}"))?;

        if !claim_valid {
            return Err("HLS backfill claim was lost.".to_owned());
        }

        // Another process may already have completed this video.
        if existing_master.is_some() {
            sqlx::query(
                r#"
                UPDATE video_hls_backfill
                SET status='complete', claim_token=NULL,
                    claimed_at=NULL, last_error=NULL, updated_at=NOW()
                WHERE video_id=$1 AND claim_token=$2
                "#,
            )
            .bind(video_id)
            .bind(token)
            .execute(&mut *tx)
            .await
            .map_err(|err| format!("Could not complete existing HLS record: {err}"))?;

            tx.commit()
                .await
                .map_err(|err| format!("Could not commit existing HLS record: {err}"))?;

            return Ok(None);
        }

        // These are only HLS metadata records. Existing MP4 and poster
        // files are never deleted or replaced by this backfill.
        sqlx::query("DELETE FROM video_renditions WHERE video_id=$1")
            .bind(video_id)
            .execute(&mut *tx)
            .await
            .map_err(|err| format!("Could not clear old HLS renditions: {err}"))?;

        sqlx::query("DELETE FROM video_audio_tracks WHERE video_id=$1")
            .bind(video_id)
            .execute(&mut *tx)
            .await
            .map_err(|err| format!("Could not clear old HLS audio tracks: {err}"))?;

        let mut master =
            String::from("#EXTM3U\n#EXT-X-VERSION:4\n#EXT-X-INDEPENDENT-SEGMENTS\n");

        for track in audio_tracks {
            let audio_id = sqlx::query_scalar::<_, i64>(
                r#"
                INSERT INTO video_audio_tracks (
                    video_id, source_stream_index, language_code, label,
                    is_default, playlist_storage_key, segment_prefix
                )
                VALUES ($1,$2,$3,$4,$5,$6,$7)
                RETURNING id
                "#,
            )
            .bind(video_id)
            .bind(track.source_stream_index)
            .bind(&track.language_code)
            .bind(&track.label)
            .bind(track.is_default)
            .bind(&track.playlist_key)
            .bind(&track.segment_prefix)
            .fetch_one(&mut *tx)
            .await
            .map_err(|err| format!("Could not save backfilled audio track: {err}"))?;

            master.push_str(&format!(
                "#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"audio\",NAME=\"{}\",LANGUAGE=\"{}\",DEFAULT={},AUTOSELECT=YES,URI=\"/v1/videos/{video_id}/hls/audio/{audio_id}/index.m3u8\"\n",
                hls_quote(&track.label),
                hls_quote(&track.language_code),
                if track.is_default { "YES" } else { "NO" }
            ));
        }

        for rendition in renditions {
            let rendition_id = sqlx::query_scalar::<_, i64>(
                r#"
                INSERT INTO video_renditions (
                    video_id, width, height, bandwidth,
                    playlist_storage_key, segment_prefix
                )
                VALUES ($1,$2,$3,$4,$5,$6)
                RETURNING id
                "#,
            )
            .bind(video_id)
            .bind(rendition.width)
            .bind(rendition.height)
            .bind(rendition.bandwidth)
            .bind(&rendition.playlist_key)
            .bind(&rendition.segment_prefix)
            .fetch_one(&mut *tx)
            .await
            .map_err(|err| format!("Could not save backfilled rendition: {err}"))?;

            if audio_tracks.is_empty() {
                master.push_str(&format!(
                    "#EXT-X-STREAM-INF:BANDWIDTH={},RESOLUTION={}x{}\n",
                    rendition.bandwidth, rendition.width, rendition.height
                ));
            } else {
                master.push_str(&format!(
                    "#EXT-X-STREAM-INF:BANDWIDTH={},RESOLUTION={}x{},AUDIO=\"audio\"\n",
                    rendition.bandwidth, rendition.width, rendition.height
                ));
            }

            master.push_str(&format!(
                "/v1/videos/{video_id}/hls/renditions/{rendition_id}/index.m3u8\n"
            ));
        }

        let master_key = random_key("m3u8");
        let path = dir.join(&master_key);
        master_path = Some(path.clone());

        tokio::fs::write(&path, master)
            .await
            .map_err(|err| format!("Could not save backfilled master playlist: {err}"))?;

        // Deliberately update only the HLS master key on the video.
        let updated = sqlx::query(
            r#"
            UPDATE videos
            SET hls_master_storage_key=$2, updated_at=NOW()
            WHERE id=$1
              AND status='ready'
              AND hls_master_storage_key IS NULL
            "#,
        )
        .bind(video_id)
        .bind(&master_key)
        .execute(&mut *tx)
        .await
        .map_err(|err| format!("Could not attach HLS master playlist: {err}"))?;

        if updated.rows_affected() != 1 {
            return Err("Video changed while HLS backfill was running.".to_owned());
        }

        let tracked = sqlx::query(
            r#"
            UPDATE video_hls_backfill
            SET status='complete',
                claim_token=NULL,
                claimed_at=NULL,
                last_error=NULL,
                updated_at=NOW()
            WHERE video_id=$1
              AND status='processing'
              AND claim_token=$2
            "#,
        )
        .bind(video_id)
        .bind(token)
        .execute(&mut *tx)
        .await
        .map_err(|err| format!("Could not mark HLS backfill complete: {err}"))?;

        if tracked.rows_affected() != 1 {
            return Err("HLS backfill tracking claim was lost.".to_owned());
        }

        tx.commit()
            .await
            .map_err(|err| format!("Could not commit HLS backfill: {err}"))?;

        Ok(Some(path))
    }
    .await;

    if result.is_err() {
        if let Some(path) = &master_path {
            let _ = tokio::fs::remove_file(path).await;
        }
    }

    result
}

async fn process_hls_backfill_job(db: &PgPool, dir: &Path, job: HlsBackfillJob, token: &str) {
    // Refresh the lease while FFmpeg is processing a large source video.
    let heartbeat_db = (*db).clone();
    let heartbeat_token = token.to_owned();
    let heartbeat_video_id = job.id;

    let heartbeat = tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(5 * 60)).await;

            if let Err(err) = sqlx::query(
                r#"
                UPDATE video_hls_backfill
                SET claimed_at=NOW(), updated_at=NOW()
                WHERE video_id=$1
                  AND status='processing'
                  AND claim_token=$2
                "#,
            )
            .bind(heartbeat_video_id)
            .bind(&heartbeat_token)
            .execute(&heartbeat_db)
            .await
            {
                eprintln!("HLS backfill heartbeat failed for {heartbeat_video_id}: {err}");
            }
        }
    });

    let mut generated_files: Vec<PathBuf> = Vec::new();

    let result: Result<(), String> = async {
        if !safe_key(&job.source_storage_key) {
            return Err("Invalid source storage key.".to_owned());
        }

        let source = dir.join(&job.source_storage_key);

        if !tokio::fs::try_exists(&source)
            .await
            .map_err(|err| format!("Could not check original source: {err}"))?
        {
            return Err("Original source file is missing.".to_owned());
        }

        let (width, height) = if job.video_width > 0 && job.video_height > 0 {
            (job.video_width, job.video_height)
        } else {
            probe_dimensions(&source).await?
        };

        let (renditions, audio_tracks, files) =
            generate_hls_package(&source, dir, width, height).await?;

        generated_files = files;

        if renditions.is_empty() {
            return Err("No HLS renditions were generated.".to_owned());
        }

        match finalize_hls_backfill(db, dir, job.id, token, &renditions, &audio_tracks).await? {
            Some(master_path) => {
                generated_files.push(master_path);

                println!(
                    "HLS backfill completed for video {}: {} video renditions, {} audio tracks.",
                    job.id,
                    renditions.len(),
                    audio_tracks.len()
                );
            }
            None => {
                cleanup_paths(&generated_files).await;
                generated_files.clear();
                println!("Video {} already had HLS; skipped.", job.id);
            }
        }

        Ok(())
    }
    .await;

    heartbeat.abort();

    if let Err(reason) = result {
        cleanup_paths(&generated_files).await;
        mark_hls_backfill_failed(db, job.id, token, &reason).await;
        eprintln!("HLS backfill failed for video {}: {}", job.id, reason);
    }
}

async fn run_hls_backfill(
    db: &PgPool,
    dir: &Path,
    limit: usize,
    retry_failed: bool,
) -> Result<(), String> {
    ensure_hls_backfill_table(db).await?;

    // Recover jobs abandoned by a stopped worker.
    sqlx::query(
        r#"
        UPDATE video_hls_backfill
        SET status='pending',
            claim_token=NULL,
            claimed_at=NULL,
            updated_at=NOW()
        WHERE status='processing'
          AND (
            claimed_at IS NULL
            OR claimed_at < NOW() - INTERVAL '30 minutes'
          )
        "#,
    )
    .execute(db)
    .await
    .map_err(|err| format!("Could not recover stale backfill jobs: {err}"))?;

    if retry_failed {
        let retried = sqlx::query(
            r#"
            UPDATE video_hls_backfill b
            SET status='pending',
                claim_token=NULL,
                claimed_at=NULL,
                last_error=NULL,
                updated_at=NOW()
            FROM videos v
            WHERE v.id=b.video_id
              AND v.status='ready'
              AND v.hls_master_storage_key IS NULL
              AND b.status='failed'
            "#,
        )
        .execute(db)
        .await
        .map_err(|err| format!("Could not reset failed backfill jobs: {err}"))?;

        println!("Reset {} failed videos for retry.", retried.rows_affected());
    }

    // Add all ready videos that do not yet have an HLS master.
    let enqueued = sqlx::query(
        r#"
        INSERT INTO video_hls_backfill (video_id, status)
        SELECT id, 'pending'
        FROM videos
        WHERE status='ready'
          AND playback_storage_key IS NOT NULL
          AND hls_master_storage_key IS NULL
        ON CONFLICT (video_id) DO NOTHING
        "#,
    )
    .execute(db)
    .await
    .map_err(|err| format!("Could not enqueue older videos: {err}"))?;

    println!(
        "HLS backfill started. New candidates: {}. Batch limit: {}.",
        enqueued.rows_affected(),
        limit
    );

    let mut processed = 0usize;

    while processed < limit {
        match claim_hls_backfill(db).await {
            Ok(Some((job, token))) => {
                process_hls_backfill_job(db, dir, job, &token).await;
                processed += 1;
            }
            Ok(None) => break,
            Err(err) => return Err(format!("Could not claim HLS backfill job: {err}")),
        }
    }

    let completed = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*)::BIGINT FROM video_hls_backfill WHERE status='complete'",
    )
    .fetch_one(db)
    .await
    .map_err(|err| format!("Could not count completed backfills: {err}"))?;

    let failed = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*)::BIGINT FROM video_hls_backfill WHERE status='failed'",
    )
    .fetch_one(db)
    .await
    .map_err(|err| format!("Could not count failed backfills: {err}"))?;

    let remaining = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COUNT(*)::BIGINT
        FROM videos
        WHERE status='ready'
          AND playback_storage_key IS NOT NULL
          AND hls_master_storage_key IS NULL
        "#,
    )
    .fetch_one(db)
    .await
    .map_err(|err| format!("Could not count remaining videos: {err}"))?;

    println!("HLS backfill batch finished.");
    println!("Processed this run: {processed}");
    println!("Completed overall: {completed}");
    println!("Failed: {failed}");
    println!("Videos still missing HLS: {remaining}");

    if remaining > 0 {
        println!("Run the backfill command again to process the next batch.");
        if failed > 0 {
            println!("Use --retry-failed to retry recorded failures.");
        }
    }

    Ok(())
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be configured");

    let db = sqlx::postgres::PgPoolOptions::new()
        .max_connections(3)
        .connect(&database_url)
        .await
        .expect("Could not connect to PostgreSQL");

    let dir = storage_dir();
    tokio::fs::create_dir_all(&dir)
        .await
        .expect("Could not create video storage directory");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))
            .await
            .expect("Could not secure video storage directory");
    }

    let arguments: Vec<String> = std::env::args().skip(1).collect();

    if arguments.iter().any(|arg| arg == "--backfill-hls") {
        let retry_failed = arguments.iter().any(|arg| arg == "--retry-failed");

        let limit = arguments
            .windows(2)
            .find(|pair| pair[0] == "--limit")
            .and_then(|pair| pair[1].parse::<usize>().ok())
            .unwrap_or(5)
            .clamp(1, 50);

        println!("Katz-box HLS backfill mode.");

        if let Err(err) = run_hls_backfill(&db, &dir, limit, retry_failed).await {
            eprintln!("HLS backfill stopped: {err}");
            std::process::exit(1);
        }

        return;
    }

    println!("Katz-box video worker started.");

    loop {
        match claim_job(&db).await {
            Ok(Some((job, token))) => {
                process_job(&db, &dir, job, &token).await;
            }
            Ok(None) => tokio::time::sleep(Duration::from_secs(3)).await,
            Err(err) => {
                eprintln!("Video queue error: {err}");
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }
    }
}

#[cfg(test)]
mod worker_audio_metadata_tests {
    use super::*;

    #[test]
    fn uses_consistent_web_video_loudness_targets() {
        assert_eq!(audio_loudnorm_filter(), "loudnorm=I=-16:TP=-1.5:LRA=11");
    }

    #[test]
    fn normalizes_common_iso_audio_languages() {
        for (input, expected) in [
            ("eng", "en"),
            ("deu", "de"),
            ("ger", "de"),
            ("fra", "fr"),
            ("fre", "fr"),
            ("spa", "es"),
            ("ita", "it"),
            ("por", "pt"),
            ("nld", "nl"),
            ("dut", "nl"),
            ("jpn", "ja"),
            ("zho", "zh"),
            ("chi", "zh"),
            ("rus", "ru"),
            ("kor", "ko"),
            ("ara", "ar"),
        ] {
            assert_eq!(normalize_audio_language(input), expected, "{input}");
        }
    }

    #[test]
    fn normalizes_language_case_and_whitespace() {
        assert_eq!(normalize_audio_language(" ENG "), "en");
        assert_eq!(normalize_audio_language("EN-us"), "en-us");
        assert_eq!(normalize_audio_language("  DE  "), "de");
    }

    #[test]
    fn unknown_or_invalid_audio_languages_fall_back_to_und() {
        for input in [
            "",
            "und",
            "x",
            "a".repeat(36).as_str(),
            "en_US",
            "en US",
            "éé",
        ] {
            assert_eq!(normalize_audio_language(input), "und", "{input}");
        }
    }

    #[test]
    fn preserves_valid_language_tags() {
        assert_eq!(normalize_audio_language("en-US"), "en-us");
        assert_eq!(normalize_audio_language("zh-Hans"), "zh-hans");
        assert_eq!(normalize_audio_language("pt-BR"), "pt-br");
    }

    #[test]
    fn uses_supplied_audio_title() {
        assert_eq!(
            safe_audio_label(Some(" Director's Mix "), "en", 1),
            "Director's Mix"
        );
    }

    #[test]
    fn removes_control_characters_from_audio_title() {
        assert_eq!(
            safe_audio_label(Some("Stereo\nEnglish\tTrack"), "en", 1),
            "StereoEnglishTrack"
        );
    }

    #[test]
    fn limits_audio_title_to_one_hundred_characters() {
        let title = "A".repeat(150);
        assert_eq!(safe_audio_label(Some(&title), "en", 1).len(), 100);
    }

    #[test]
    fn uses_language_names_when_title_is_missing() {
        for (language, expected) in [
            ("en", "English"),
            ("de", "Deutsch"),
            ("fr", "Français"),
            ("es", "Español"),
            ("it", "Italiano"),
            ("pt", "Português"),
            ("nl", "Nederlands"),
            ("ja", "日本語"),
            ("zh", "中文"),
            ("ru", "Русский"),
            ("ko", "한국어"),
        ] {
            assert_eq!(safe_audio_label(None, language, 1), expected);
        }
    }

    #[test]
    fn falls_back_to_numbered_audio_label() {
        assert_eq!(safe_audio_label(None, "und", 3), "Audio track 3");
        assert_eq!(safe_audio_label(Some("  "), "xx", 2), "Audio track 2");
    }

    #[test]
    fn escapes_hls_attribute_values() {
        assert_eq!(hls_quote("Director's Mix"), "Director's Mix");
        assert_eq!(hls_quote("A\"B"), "A\\\"B");
        assert_eq!(hls_quote("A\\B"), "A\\\\B");
        assert_eq!(hls_quote("A\nB"), "A B");
        assert_eq!(hls_quote("A\rB"), "A B");
    }

    struct HlsTestDirectory(PathBuf);

    impl Drop for HlsTestDirectory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    async fn playlist_segments(dir: &Path, playlist_key: &str) -> Vec<PathBuf> {
        let playlist = tokio::fs::read_to_string(dir.join(playlist_key))
            .await
            .expect("read generated HLS playlist");

        assert!(playlist.lines().any(|line| line == "#EXTM3U"));

        let segments = playlist
            .lines()
            .filter_map(|line| line.strip_prefix("segments/"))
            .map(|name| dir.join(name))
            .collect::<Vec<_>>();

        assert!(!segments.is_empty(), "playlist must reference segments");

        for segment in &segments {
            assert!(
                segment.is_file(),
                "missing HLS segment: {}",
                segment.display()
            );
        }

        segments
    }

    async fn assert_ffmpeg_decodes(path: &Path) {
        let args = vec![
            "-nostdin".to_owned(),
            "-hide_banner".to_owned(),
            "-loglevel".to_owned(),
            "error".to_owned(),
            "-i".to_owned(),
            path.to_string_lossy().into_owned(),
            "-f".to_owned(),
            "null".to_owned(),
            "-".to_owned(),
        ];

        let args_ref = args.iter().map(String::as_str).collect::<Vec<_>>();

        run_command("ffmpeg", &args_ref, Duration::from_secs(30))
            .await
            .unwrap_or_else(|err| panic!("FFmpeg could not decode generated segment: {err}"));
    }

    #[tokio::test]
    async fn generates_multitrack_hls_with_playable_segments() {
        let dir = std::env::temp_dir().join(random_key("hls-regression"));
        tokio::fs::create_dir_all(&dir)
            .await
            .expect("create isolated test directory");

        let _cleanup = HlsTestDirectory(dir.clone());
        let source = dir.join("fixture.mp4");

        let mut fixture_args = [
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x180:rate=24:duration=4",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=48000:duration=4",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=880:sample_rate=48000:duration=4",
            "-map",
            "0:v:0",
            "-map",
            "1:a:0",
            "-map",
            "2:a:0",
            "-metadata:s:a:0",
            "language=eng",
            "-metadata:s:a:0",
            "title=English",
            "-metadata:s:a:1",
            "language=deu",
            "-metadata:s:a:1",
            "title=Deutsch",
            "-disposition:a:0",
            "default",
            "-disposition:a:1",
            "0",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "96k",
            "-shortest",
            "-movflags",
            "+faststart",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();

        fixture_args.push(source.to_string_lossy().into_owned());

        let fixture_args_ref = fixture_args.iter().map(String::as_str).collect::<Vec<_>>();

        run_command("ffmpeg", &fixture_args_ref, Duration::from_secs(60))
            .await
            .expect("create synthetic multi-audio video");

        let (width, height) = probe_dimensions(&source)
            .await
            .expect("probe synthetic video dimensions");

        let (renditions, audio_tracks, generated_files) =
            generate_hls_package(&source, &dir, width, height)
                .await
                .expect("generate HLS package");

        assert_eq!(renditions.len(), 1);
        assert_eq!(renditions[0].width, 320);
        assert_eq!(renditions[0].height, 180);

        assert_eq!(audio_tracks.len(), 2);
        assert_eq!(
            audio_tracks
                .iter()
                .map(|t| t.language_code.as_str())
                .collect::<Vec<_>>(),
            vec!["en", "de"]
        );
        assert_eq!(
            audio_tracks
                .iter()
                .map(|t| t.label.as_str())
                .collect::<Vec<_>>(),
            vec!["English", "Deutsch"]
        );
        assert_eq!(
            audio_tracks
                .iter()
                .map(|t| t.is_default)
                .collect::<Vec<_>>(),
            vec![true, false]
        );

        assert!(!generated_files.is_empty());

        for file in &generated_files {
            let metadata = tokio::fs::metadata(file)
                .await
                .unwrap_or_else(|err| panic!("missing generated file {}: {err}", file.display()));

            assert!(metadata.len() > 0, "generated file is empty");
        }

        let video_segments = playlist_segments(&dir, &renditions[0].playlist_key).await;
        assert_ffmpeg_decodes(&video_segments[0]).await;

        for track in &audio_tracks {
            let segments = playlist_segments(&dir, &track.playlist_key).await;
            assert_ffmpeg_decodes(&segments[0]).await;
        }
    }
}
