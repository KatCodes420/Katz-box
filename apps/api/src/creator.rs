use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, PgPool};

use crate::auth::session_user;

#[derive(Debug, Serialize, FromRow)]
struct ChannelProfile {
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
}

#[derive(Debug, Serialize, FromRow)]
struct ChannelPost {
    id: i64,
    name: String,
    handle: String,
    time: String,
    avatar: String,
    avatar_url: Option<String>,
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

#[derive(Debug, Deserialize)]
struct CreatorAnalyticsQuery {
    days: Option<i32>,
}

#[derive(Debug, Serialize, FromRow)]
struct CreatorAnalyticsVideo {
    id: i64,
    title: String,
    view_count: i64,
    is_short: bool,
    live_broadcast_id: Option<i64>,
    visibility: String,
}

#[derive(Debug, Serialize, FromRow)]
struct CreatorAnalyticsMusicTrack {
    id: i64,
    title: String,
    release_title: String,
    play_count: i64,
    unique_listeners: i64,
}

async fn get_creator_analytics(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Query(query): Query<CreatorAnalyticsQuery>,
) -> Result<Json<serde_json::Value>, Response> {
    let days = query.days.unwrap_or(30);

    if ![7, 30, 90].contains(&days) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Choose an analytics period of 7, 30, or 90 days.",
        ));
    }

    let (user_id, _) = match session_user(&db, &headers).await {
        Ok(Some(user)) => user,
        Ok(None) => {
            return Err(api_error(
                StatusCode::UNAUTHORIZED,
                "Sign in to view creator analytics.",
            ));
        }
        Err(err) => {
            tracing::error!("Creator analytics authentication failed: {err}");
            return Err(api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify your session.",
            ));
        }
    };

    let audience = sqlx::query_as::<_, (i64, i64)>(
        r#"
        SELECT
            (SELECT COUNT(*)::BIGINT
             FROM user_follows
             WHERE followed_id = $1),
            (SELECT COUNT(*)::BIGINT
             FROM user_follows
             WHERE followed_id = $1
               AND created_at >=
                   date_trunc('day', NOW()) - (($2 - 1) * INTERVAL '1 day'))
        "#,
    )
    .bind(user_id)
    .bind(days)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Creator audience analytics failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load audience analytics.",
        )
    })?;

    let daily_followers = sqlx::query_as::<_, (String, i64)>(
        r#"
        SELECT
            to_char(days.day_start, 'YYYY-MM-DD'),
            COUNT(f.follower_id)::BIGINT
        FROM generate_series(
            date_trunc('day', NOW()) - (($2 - 1) * INTERVAL '1 day'),
            date_trunc('day', NOW()),
            INTERVAL '1 day'
        ) AS days(day_start)
        LEFT JOIN user_follows f
          ON f.followed_id = $1
         AND f.created_at >= days.day_start
         AND f.created_at < days.day_start + INTERVAL '1 day'
        GROUP BY days.day_start
        ORDER BY days.day_start
        "#,
    )
    .bind(user_id)
    .bind(days)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Creator follower history failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load follower history.",
        )
    })?
    .into_iter()
    .map(|(date, count)| json!({"date": date, "count": count}))
    .collect::<Vec<_>>();

    let video_summary = sqlx::query_as::<_, (i64, i64, i64)>(
        r#"
        SELECT
            (COUNT(*) FILTER (WHERE status = 'ready'))::BIGINT,
            (COUNT(*) FILTER (
                WHERE status = 'ready' AND is_short = TRUE
            ))::BIGINT,
            COALESCE(
                SUM(view_count) FILTER (WHERE status = 'ready'),
                0
            )::BIGINT
        FROM videos
        WHERE user_id = $1
          AND status NOT IN ('removed', 'hidden')
        "#,
    )
    .bind(user_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Creator video analytics failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load video analytics.",
        )
    })?;

    let top_videos = sqlx::query_as::<_, CreatorAnalyticsVideo>(
        r#"
        SELECT id, title, view_count, is_short, live_broadcast_id, visibility
        FROM videos
        WHERE user_id = $1 AND status = 'ready'
        ORDER BY view_count DESC, created_at DESC, id DESC
        LIMIT 10
        "#,
    )
    .bind(user_id)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Creator top videos query failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load top videos.",
        )
    })?;

    let livestream = sqlx::query_as::<_, (i64, i64, i64, i64, i64, i64, i64)>(
        r#"
        SELECT
            (
                SELECT COUNT(*)::BIGINT
                FROM live_broadcasts b
                WHERE b.user_id = $1
                  AND b.started_at >=
                      date_trunc('day', NOW()) - (($2 - 1) * INTERVAL '1 day')
            ),
            (
                SELECT COUNT(*)::BIGINT
                FROM live_chat_messages m
                JOIN live_broadcasts b ON b.id = m.broadcast_id
                WHERE b.user_id = $1
                  AND m.deleted_at IS NULL
                  AND m.created_at >=
                      date_trunc('day', NOW()) - (($2 - 1) * INTERVAL '1 day')
            ),
            (
                SELECT COUNT(DISTINCT m.user_id)::BIGINT
                FROM live_chat_messages m
                JOIN live_broadcasts b ON b.id = m.broadcast_id
                WHERE b.user_id = $1
                  AND m.deleted_at IS NULL
                  AND m.created_at >=
                      date_trunc('day', NOW()) - (($2 - 1) * INTERVAL '1 day')
            ),
            (
                SELECT COUNT(*)::BIGINT
                FROM live_hype_events h
                JOIN live_broadcasts b ON b.id = h.broadcast_id
                WHERE b.user_id = $1
                  AND h.created_at >=
                      date_trunc('day', NOW()) - (($2 - 1) * INTERVAL '1 day')
            ),
            (
                SELECT COUNT(DISTINCT h.user_id)::BIGINT
                FROM live_hype_events h
                JOIN live_broadcasts b ON b.id = h.broadcast_id
                WHERE b.user_id = $1
                  AND h.created_at >=
                      date_trunc('day', NOW()) - (($2 - 1) * INTERVAL '1 day')
            ),
            (
                SELECT COUNT(DISTINCT l.user_id)::BIGINT
                FROM live_activity_point_ledger l
                JOIN live_broadcasts b ON b.id = l.broadcast_id
                WHERE b.user_id = $1
                  AND l.reason = 'watch_time'
                  AND l.created_at >=
                      date_trunc('day', NOW()) - (($2 - 1) * INTERVAL '1 day')
            ),
            (
                SELECT COALESCE(SUM(l.amount) * 5, 0)::BIGINT
                FROM live_activity_point_ledger l
                JOIN live_broadcasts b ON b.id = l.broadcast_id
                WHERE b.user_id = $1
                  AND l.reason = 'watch_time'
                  AND l.created_at >=
                      date_trunc('day', NOW()) - (($2 - 1) * INTERVAL '1 day')
            )
        "#,
    )
    .bind(user_id)
    .bind(days)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Creator livestream analytics failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load livestream analytics.",
        )
    })?;

    let music = sqlx::query_as::<_, (i64, i64, i64, i64)>(
        r#"
        SELECT
            (
                SELECT COUNT(*)::BIGINT
                FROM music_releases
                WHERE artist_id = $1 AND status = 'published'
            ),
            (
                SELECT COUNT(*)::BIGINT
                FROM music_tracks
                WHERE artist_id = $1 AND status = 'ready'
            ),
            (
                SELECT COUNT(*)::BIGINT
                FROM music_videos mv
                JOIN videos v ON v.id = mv.video_id
                WHERE mv.artist_id = $1
                  AND mv.status = 'ready'
                  AND v.status = 'ready'
            ),
            (
                SELECT COALESCE(SUM(v.view_count), 0)::BIGINT
                FROM music_videos mv
                JOIN videos v ON v.id = mv.video_id
                WHERE mv.artist_id = $1
                  AND mv.status = 'ready'
                  AND v.status = 'ready'
            )
        "#,
    )
    .bind(user_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Creator music analytics failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load music analytics.",
        )
    })?;

    let music_plays = sqlx::query_as::<_, (i64, i64, i64)>(
        r#"
        SELECT
            COUNT(*) FILTER (
                WHERE qualified_at >=
                    date_trunc('day', NOW()) - (($2 - 1) * INTERVAL '1 day')
            )::BIGINT,
            COUNT(DISTINCT listener_id) FILTER (
                WHERE qualified_at >=
                    date_trunc('day', NOW()) - (($2 - 1) * INTERVAL '1 day')
            )::BIGINT,
            COUNT(*)::BIGINT
        FROM music_track_play_events
        WHERE artist_id = $1
        "#,
    )
    .bind(user_id)
    .bind(days)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Creator qualified music play analytics failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load music play analytics.",
        )
    })?;

    let daily_music_plays = sqlx::query_as::<_, (String, i64)>(
        r#"
        SELECT
            to_char(days.day_start, 'YYYY-MM-DD'),
            COUNT(p.id)::BIGINT
        FROM generate_series(
            date_trunc('day', NOW()) - (($2 - 1) * INTERVAL '1 day'),
            date_trunc('day', NOW()),
            INTERVAL '1 day'
        ) AS days(day_start)
        LEFT JOIN music_track_play_events p
          ON p.artist_id = $1
         AND p.qualified_at >= days.day_start
         AND p.qualified_at < days.day_start + INTERVAL '1 day'
        GROUP BY days.day_start
        ORDER BY days.day_start
        "#,
    )
    .bind(user_id)
    .bind(days)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Creator daily music play analytics failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load daily music play history.",
        )
    })?
    .into_iter()
    .map(|(date, count)| json!({"date": date, "count": count}))
    .collect::<Vec<_>>();

    let top_music_tracks = sqlx::query_as::<_, CreatorAnalyticsMusicTrack>(
        r#"
        SELECT
            t.id,
            t.title,
            r.title AS release_title,
            COUNT(p.id)::BIGINT AS play_count,
            COUNT(DISTINCT p.listener_id)::BIGINT AS unique_listeners
        FROM music_tracks t
        JOIN music_releases r ON r.id = t.release_id
        LEFT JOIN music_track_play_events p
          ON p.track_id = t.id
         AND p.artist_id = $1
         AND p.qualified_at >=
             date_trunc('day', NOW()) - (($2 - 1) * INTERVAL '1 day')
        WHERE t.artist_id = $1
          AND t.status = 'ready'
        GROUP BY t.id, t.title, r.title, t.created_at
        HAVING COUNT(p.id) > 0
        ORDER BY play_count DESC, unique_listeners DESC, t.created_at DESC, t.id DESC
        LIMIT 10
        "#,
    )
    .bind(user_id)
    .bind(days)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Creator top music tracks query failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load top music tracks.",
        )
    })?;

    Ok(Json(json!({
        "period_days": days,
        "audience": {
            "followers_total": audience.0,
            "new_followers": audience.1,
            "daily_new_followers": daily_followers
        },
        "videos": {
            "ready_count": video_summary.0,
            "shorts_count": video_summary.1,
            "lifetime_views": video_summary.2,
            "top": top_videos
        },
        "livestream": {
            "broadcasts_started": livestream.0,
            "chat_messages": livestream.1,
            "unique_chatters": livestream.2,
            "reactions": livestream.3,
            "unique_reactors": livestream.4,
            "qualified_viewers": livestream.5,
            "qualified_watch_minutes": livestream.6
        },
        "music": {
            "published_releases": music.0,
            "ready_tracks": music.1,
            "ready_music_videos": music.2,
            "music_video_lifetime_views": music.3,
            "qualified_plays": music_plays.0,
            "unique_listeners": music_plays.1,
            "lifetime_qualified_plays": music_plays.2,
            "daily_plays": daily_music_plays,
            "top_tracks": top_music_tracks
        },
        "metric_notes": {
            "video_views": "Lifetime totals; historical daily view events are not currently stored.",
            "qualified_watch_minutes": "Estimated from awarded watch-time points at five minutes per point.",
            "new_followers": "Counts current followers whose follow relationship began during this period; users who later unfollowed are not retained.",
            "music_plays": "A qualified play requires 30 seconds of listening, or half of a track shorter than 60 seconds. A signed-in listener is counted once per track per 30 minutes. Anonymous qualified plays count toward plays but not unique listeners."
        }
    })))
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
        LEFT JOIN profile_cosmetic_public_identity ci ON ci.user_id=u.id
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
(SELECT ci.avatar_frame_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id=p.author_id) AS avatar_frame_style,
(SELECT ci.profile_banner_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id=p.author_id) AS profile_banner_style,
(SELECT ci.nameplate_name FROM profile_cosmetic_public_identity ci WHERE ci.user_id=p.author_id) AS nameplate_name,
(SELECT ci.nameplate_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id=p.author_id) AS nameplate_style,
(SELECT ci.profile_badge_icons FROM profile_cosmetic_public_identity ci WHERE ci.user_id=p.author_id) AS profile_badge_icons,
(SELECT ci.display_name_font FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS display_name_font,
(SELECT ci.display_name_effect FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS display_name_effect,
(SELECT ci.name_color FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS name_color,
(SELECT ci.gradient_start FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS gradient_start,
(SELECT ci.gradient_end FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS gradient_end,
(SELECT ci.prism_color_1 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS prism_color_1,
(SELECT ci.prism_color_2 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS prism_color_2,
(SELECT ci.prism_color_3 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS prism_color_3,
(SELECT ci.prism_color_4 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS prism_color_4,
(SELECT ci.prism_color_5 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS prism_color_5,
(SELECT ci.profile_theme FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS profile_theme,
(SELECT ci.profile_effect FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS profile_effect,
(SELECT ci.avatar_decoration_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS avatar_decoration_style,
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
        .route("/v1/creator/analytics", get(get_creator_analytics))
        .with_state(db)
}
