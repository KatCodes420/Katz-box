use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use serde::Serialize;
use serde_json::json;
use sqlx::{FromRow, PgPool};

#[derive(Debug, Serialize, FromRow)]
struct ChannelProfile {
    username: String,
    display_name: String,
    bio: String,
    avatar_url: Option<String>,
    follower_count: i64,
    following_count: i64,
}

#[derive(Debug, Serialize, FromRow)]
struct ChannelPost {
    id: i64,
    name: String,
    handle: String,
    time: String,
    avatar: String,
    avatar_url: Option<String>,
    text: String,
    tags: String,
    likes: i64,
    replies: i64,
    media: Option<String>,
    edited: bool,
    created_at: String,
}

#[derive(Debug, Serialize, FromRow)]
struct ChannelRelease {
    id: i64,
    title: String,
    description: String,
    release_type: String,
    release_date: Option<String>,
    cover_url: Option<String>,
    published_at: Option<String>,
    track_count: i64,
}

#[derive(Debug, Serialize, FromRow)]
struct ChannelTrack {
    id: i64,
    title: String,
    disc_number: i32,
    track_number: i32,
    duration_ms: Option<i64>,
    source_format: String,
    status: String,
}

#[derive(Debug, Serialize, FromRow)]
struct ChannelMusicVideo {
    id: i64,
    video_id: i64,
    artist_id: i64,
    title: String,
    description: String,
    duration_ms: i64,
    visibility: String,
    status: String,
    view_count: i64,
}

#[derive(Debug, Serialize, FromRow)]
struct MusicArtist {
    artist_name: String,
    bio: String,
    website_url: Option<String>,
}

fn api_error(status: StatusCode, message: &'static str) -> Response {
    (status, Json(json!({"error": message}))).into_response()
}

async fn get_channel(Path(username): Path<String>, State(db): State<PgPool>) -> Response {
    let profile = match sqlx::query_as::<_, ChannelProfile>(
        r#"
        SELECT
            u.username,
            COALESCE(NULLIF(u.display_name, ''), u.username) AS display_name,
            u.bio,
            u.avatar_url,
            (
                SELECT COUNT(*)::BIGINT
                FROM user_follows f
                WHERE f.followed_id = u.id
            ) AS follower_count,
            (
                SELECT COUNT(*)::BIGINT
                FROM user_follows f
                WHERE f.follower_id = u.id
            ) AS following_count
        FROM users u
        WHERE LOWER(u.username) = LOWER($1)
          AND u.email_verified = TRUE
        "#,
    )
    .bind(&username)
    .fetch_optional(&db)
    .await
    {
        Ok(Some(profile)) => profile,
        Ok(None) => {
            return api_error(StatusCode::NOT_FOUND, "Channel not found.");
        }
        Err(err) => {
            tracing::error!("Creator channel profile query failed: {err}");
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load creator channel.",
            );
        }
    };

    let user_id: i64 = match sqlx::query_scalar(
        "SELECT id FROM users WHERE LOWER(username) = LOWER($1) AND email_verified = TRUE",
    )
    .bind(&username)
    .fetch_one(&db)
    .await
    {
        Ok(id) => id,
        Err(err) => {
            tracing::error!("Creator channel user lookup failed: {err}");
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load creator channel.",
            );
        }
    };

    let posts = match sqlx::query_as::<_, ChannelPost>(
        r#"
        SELECT
            p.id,
            p.name,
            p.handle,
            p.time,
            p.avatar,
            (SELECT u.avatar_url FROM users u WHERE u.id = p.author_id)
                AS avatar_url,
            p.text,
            p.tags,
            p.likes,
            p.replies,
            p.media,
            p.edited,
            p.created_at::TEXT AS created_at
        FROM posts p
        WHERE p.author_id = $1
        ORDER BY p.created_at DESC, p.id DESC
        LIMIT 20
        "#,
    )
    .bind(user_id)
    .fetch_all(&db)
    .await
    {
        Ok(posts) => posts,
        Err(err) => {
            tracing::error!("Creator channel posts query failed: {err}");
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load channel posts.",
            );
        }
    };

    let releases = match sqlx::query_as::<_, ChannelRelease>(
        r#"
        SELECT
            r.id,
            r.title,
            r.description,
            r.release_type,
            r.release_date::TEXT AS release_date,
            CASE
                WHEN r.cover_storage_key IS NULL THEN NULL
                ELSE '/v1/music/releases/' || r.id::TEXT || '/cover'
            END AS cover_url,
            r.published_at::TEXT AS published_at,
            (
                SELECT COUNT(*)::BIGINT
                FROM music_tracks t
                WHERE t.release_id = r.id
                  AND t.status = 'ready'
            ) AS track_count
        FROM music_releases r
        WHERE r.artist_id = $1
          AND r.status = 'published'
          AND r.visibility = 'public'
        ORDER BY r.published_at DESC NULLS LAST, r.id DESC
        LIMIT 20
        "#,
    )
    .bind(user_id)
    .fetch_all(&db)
    .await
    {
        Ok(releases) => releases,
        Err(err) => {
            tracing::error!("Creator channel releases query failed: {err}");
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load channel music.",
            );
        }
    };

    let mut releases_with_tracks = Vec::new();

    for release in &releases {
        let tracks = match sqlx::query_as::<_, ChannelTrack>(
            r#"
            SELECT id, title, disc_number, track_number,
                   duration_ms, source_format, status
            FROM music_tracks
            WHERE release_id = $1
              AND status = 'ready'
            ORDER BY disc_number, track_number, id
            "#,
        )
        .bind(release.id)
        .fetch_all(&db)
        .await
        {
            Ok(tracks) => tracks,
            Err(err) => {
                tracing::error!("Creator channel release tracks query failed: {err}");
                return api_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not load channel release tracks.",
                );
            }
        };

        releases_with_tracks.push(json!({
            "id": release.id,
            "title": release.title,
            "description": release.description,
            "release_type": release.release_type,
            "release_date": release.release_date,
            "cover_url": release.cover_url,
            "published_at": release.published_at,
            "track_count": release.track_count,
            "tracks": tracks
        }));
    }

    let music_videos = match sqlx::query_as::<_, ChannelMusicVideo>(
        r#"
        SELECT mv.id, mv.video_id, mv.artist_id, mv.title, mv.description,
               mv.duration_ms, mv.visibility, mv.status,
               COALESCE(v.view_count, 0)::BIGINT AS view_count
        FROM music_videos mv
        JOIN videos v ON v.id = mv.video_id
        WHERE mv.artist_id = $1
          AND mv.status = 'ready'
          AND mv.visibility = 'public'
          AND v.status = 'ready'
          AND v.visibility = 'public'
        ORDER BY mv.published_at DESC NULLS LAST, mv.id DESC
        LIMIT 30
        "#,
    )
    .bind(user_id)
    .fetch_all(&db)
    .await
    {
        Ok(videos) => videos,
        Err(err) => {
            tracing::error!("Creator channel music-video query failed: {err}");
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load channel music videos.",
            );
        }
    };

    let music_artist = match sqlx::query_as::<_, MusicArtist>(
        r#"
        SELECT artist_name, bio, website_url
        FROM music_artists
        WHERE user_id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(&db)
    .await
    {
        Ok(artist) => artist,
        Err(err) => {
            tracing::error!("Creator channel artist query failed: {err}");
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load artist information.",
            );
        }
    };

    Json(json!({
        "channel": profile,
        "posts": posts,
        "releases": releases_with_tracks,
        "music_videos": music_videos,
        "music_artist": music_artist
    }))
    .into_response()
}

pub fn router(db: PgPool) -> Router {
    Router::new()
        .route("/v1/channels/:username", get(get_channel))
        .with_state(db)
}
