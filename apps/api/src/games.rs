use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::Response,
    routing::get,
    Json, Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgPool};
use std::{path::PathBuf, time::Duration};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio_util::io::ReaderStream;

use crate::auth::session_user;

type ApiError = (StatusCode, Json<Value>);

fn error(status: StatusCode, message: &str) -> ApiError {
    (status, Json(json!({"error": message})))
}

async fn optional_user(db: &PgPool, headers: &HeaderMap) -> Result<Option<i64>, ApiError> {
    session_user(db, headers)
        .await
        .map(|user| user.map(|u| u.0))
        .map_err(|err| {
            tracing::error!("Games session lookup failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify session.",
            )
        })
}

async fn require_user(db: &PgPool, headers: &HeaderMap) -> Result<i64, ApiError> {
    optional_user(db, headers).await?.ok_or_else(|| {
        error(
            StatusCode::UNAUTHORIZED,
            "Sign in with a verified account first.",
        )
    })
}

const GAME_SELECT: &str = r#"
    SELECT
        g.id,
        g.developer_id,
        u.username AS developer_username,
        COALESCE(NULLIF(u.display_name, ''), u.username) AS developer_name,
        g.title,
        g.summary,
        g.description,
        g.genre,
        g.game_type,
        g.ai_content_level,
        g.ai_features,
        g.visibility,
        g.status,
        g.published_at::text AS published_at,
        g.created_at::text AS created_at,
        g.updated_at::text AS updated_at,
        (SELECT COUNT(*) FROM game_ownerships o
         WHERE o.game_id = g.id) AS owner_count,
        COALESCE((
            SELECT AVG(r.rating)::DOUBLE PRECISION
            FROM game_reviews r WHERE r.game_id = g.id
        ), 0::DOUBLE PRECISION) AS average_rating,
        (SELECT COUNT(*) FROM game_reviews r
         WHERE r.game_id = g.id)::BIGINT AS review_count,
        COALESCE((
            SELECT SUM(ps.played_seconds)
            FROM game_play_sessions ps
            WHERE ps.game_id = g.id AND ps.user_id = $1
        ), 0)::BIGINT AS total_play_seconds,
        (SELECT MAX(ps.last_heartbeat_at)::text
         FROM game_play_sessions ps
         WHERE ps.game_id = g.id AND ps.user_id = $1) AS last_played_at,
        ($1::BIGINT IS NOT NULL AND EXISTS (
            SELECT 1 FROM game_ownerships o
            WHERE o.game_id = g.id AND o.user_id = $1
        )) AS is_owned,
        ($1::BIGINT IS NOT NULL AND EXISTS (
            SELECT 1 FROM user_game_completions c
            WHERE c.game_id = g.id AND c.user_id = $1 AND c.is_completed = TRUE
        )) AS is_completed,
        ($1::BIGINT IS NOT NULL AND EXISTS (
            SELECT 1 FROM games_wishlists w
            WHERE w.game_id = g.id AND w.user_id = $1
        )) AS is_wishlisted,
        ($1::BIGINT IS NOT NULL AND g.developer_id = $1) AS is_developer
    FROM games g
    JOIN users u ON u.id = g.developer_id
"#;

#[derive(Debug, Serialize, FromRow)]
struct Game {
    id: i64,
    developer_id: i64,
    developer_username: String,
    developer_name: String,
    title: String,
    summary: String,
    description: String,
    genre: String,
    game_type: String,
    ai_content_level: String,
    ai_features: bool,
    visibility: String,
    status: String,
    published_at: Option<String>,
    created_at: String,
    updated_at: String,
    owner_count: i64,
    average_rating: f64,
    review_count: i64,
    total_play_seconds: i64,
    last_played_at: Option<String>,
    is_owned: bool,
    is_completed: bool,
    is_wishlisted: bool,
    is_developer: bool,
}

#[derive(Debug, Deserialize)]
struct DiscoverQuery {
    q: Option<String>,
    genre: Option<String>,
    ai: Option<String>,
    ai_features: Option<bool>,
    page: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct GameInput {
    title: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    description: String,
    #[serde(default = "default_genre")]
    genre: String,
    #[serde(default = "default_game_type")]
    game_type: String,
    #[serde(default = "default_ai_level")]
    ai_content_level: String,
    #[serde(default)]
    ai_features: bool,
    #[serde(default = "default_visibility")]
    visibility: String,
}

fn default_genre() -> String {
    "Other".to_owned()
}

fn default_game_type() -> String {
    "native".to_owned()
}

fn default_ai_level() -> String {
    "none".to_owned()
}

fn default_visibility() -> String {
    "private".to_owned()
}

fn validate_game(mut input: GameInput) -> Result<GameInput, ApiError> {
    input.title = input.title.trim().to_owned();
    input.summary = input.summary.trim().to_owned();
    input.description = input.description.trim().to_owned();
    input.genre = input.genre.trim().to_owned();
    input.game_type = input.game_type.trim().to_owned();
    input.ai_content_level = input.ai_content_level.trim().to_owned();
    input.visibility = input.visibility.trim().to_owned();

    if input.title.is_empty() || input.title.chars().count() > 160 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Game title must contain 1–160 characters.",
        ));
    }
    if input.summary.chars().count() > 300 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Game summary cannot exceed 300 characters.",
        ));
    }
    if input.description.chars().count() > 10_000 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Game description cannot exceed 10,000 characters.",
        ));
    }

    const GENRES: &[&str] = &[
        "Action",
        "Adventure",
        "Arcade",
        "Casual",
        "Educational",
        "Fighting",
        "Horror",
        "Indie",
        "MMO",
        "Music",
        "Platformer",
        "Puzzle",
        "Racing",
        "RPG",
        "Simulation",
        "Sports",
        "Strategy",
        "Other",
    ];

    if !GENRES.contains(&input.genre.as_str()) {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid game genre."));
    }
    if !["native", "browser"].contains(&input.game_type.as_str()) {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid game type."));
    }
    if !["none", "some", "mostly", "generated"].contains(&input.ai_content_level.as_str()) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Invalid AI content disclosure.",
        ));
    }
    if !["private", "unlisted", "public"].contains(&input.visibility.as_str()) {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid game visibility."));
    }

    Ok(input)
}

async fn discover(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Query(query): Query<DiscoverQuery>,
) -> Result<Json<Vec<Game>>, ApiError> {
    let viewer = optional_user(&db, &headers).await?;

    let search = query
        .q
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());

    if search
        .as_ref()
        .is_some_and(|value| value.chars().count() > 120)
    {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Search query cannot exceed 120 characters.",
        ));
    }

    let genre = query
        .genre
        .filter(|value| !value.is_empty() && value != "all");

    let ai = query.ai.unwrap_or_else(|| "all".to_owned());
    if !["all", "none", "any", "some", "mostly", "generated"].contains(&ai.as_str()) {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid AI filter."));
    }

    let page = query.page.unwrap_or(1).clamp(1, 10_000);
    let offset = (page - 1) * 48;

    let sql = format!(
        "{GAME_SELECT}
        WHERE g.status = 'published'
          AND g.visibility = 'public'
          AND ($2::TEXT IS NULL OR
               LOWER(g.title || ' ' || g.summary || ' ' || g.description)
               LIKE '%' || LOWER($2) || '%')
          AND ($3::TEXT IS NULL OR g.genre = $3)
          AND (
              $4 = 'all'
              OR ($4 = 'none' AND g.ai_content_level = 'none')
              OR ($4 = 'any' AND g.ai_content_level <> 'none')
              OR g.ai_content_level = $4
          )
          AND ($5::BOOLEAN IS NULL OR g.ai_features = $5)
        ORDER BY g.published_at DESC NULLS LAST, g.id DESC
        LIMIT $6 OFFSET $7"
    );

    let games = sqlx::query_as::<_, Game>(&sql)
        .bind(viewer)
        .bind(search)
        .bind(genre)
        .bind(ai)
        .bind(query.ai_features)
        .bind(48_i64)
        .bind(offset)
        .fetch_all(&db)
        .await
        .map_err(|err| {
            tracing::error!("Games discovery query failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not discover games.",
            )
        })?;

    Ok(Json(games))
}

async fn list_mine(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<Game>>, ApiError> {
    let user_id = require_user(&db, &headers).await?;
    let sql = format!("{GAME_SELECT} WHERE g.developer_id = $1 ORDER BY g.updated_at DESC");

    let games = sqlx::query_as::<_, Game>(&sql)
        .bind(user_id)
        .fetch_all(&db)
        .await
        .map_err(|err| {
            tracing::error!("Developer game listing failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load your games.",
            )
        })?;

    Ok(Json(games))
}

async fn list_library(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<Game>>, ApiError> {
    let user_id = require_user(&db, &headers).await?;
    let sql = format!(
        "{GAME_SELECT}
         JOIN game_ownerships library
           ON library.game_id = g.id AND library.user_id = $1
         ORDER BY library.acquired_at DESC"
    );

    let games = sqlx::query_as::<_, Game>(&sql)
        .bind(user_id)
        .fetch_all(&db)
        .await
        .map_err(|err| {
            tracing::error!("Game library query failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load your library.",
            )
        })?;

    Ok(Json(games))
}

#[derive(Debug, Deserialize)]
struct StartPlaySessionInput {
    build_id: i64,
}

async fn list_recently_played(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<Game>>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    let sql = format!(
        "{GAME_SELECT}
         JOIN (
             SELECT game_id, MAX(last_heartbeat_at) AS last_played_at
             FROM game_play_sessions
             WHERE user_id = $1
             GROUP BY game_id
         ) recent ON recent.game_id = g.id
         ORDER BY recent.last_played_at DESC
         LIMIT 20"
    );

    let games = sqlx::query_as::<_, Game>(&sql)
        .bind(user_id)
        .fetch_all(&db)
        .await
        .map_err(|err| {
            tracing::error!("Recently played games query failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load recently played games.",
            )
        })?;

    Ok(Json(games))
}

async fn refresh_eligible_season_badges(db: &PgPool, user_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        WITH season_play_metrics AS (
            SELECT s.id AS season_id,
                   COUNT(DISTINCT ps.game_id)::BIGINT AS unique_games,
                   COALESCE(
                       FLOOR(COALESCE(SUM(ps.played_seconds), 0)::NUMERIC / 3600),
                       0
                   )::BIGINT AS play_hours
            FROM game_seasons s
            LEFT JOIN game_play_sessions ps
              ON ps.user_id=$1
             AND ps.started_at >= s.starts_at
             AND ps.started_at < s.ends_at
            GROUP BY s.id
        ),
        season_completion_metrics AS (
            SELECT s.id AS season_id,
                   COUNT(c.game_id)::BIGINT AS completed_games
            FROM game_seasons s
            LEFT JOIN user_game_completions c
              ON c.user_id=$1
             AND c.is_completed=TRUE
             AND c.completed_at >= s.starts_at
             AND c.completed_at < s.ends_at
            GROUP BY s.id
        ),
        season_achievement_metrics AS (
            SELECT s.id AS season_id,
                   COUNT(ua.achievement_id)::BIGINT AS achievements
            FROM game_seasons s
            LEFT JOIN game_user_achievements ua
              ON ua.user_id=$1
             AND ua.unlocked_at >= s.starts_at
             AND ua.unlocked_at < s.ends_at
            GROUP BY s.id
        ),
        season_ownership_metrics AS (
            SELECT s.id AS season_id,
                   COUNT(o.game_id)::BIGINT AS owned_games
            FROM game_seasons s
            LEFT JOIN game_ownerships o
              ON o.user_id=$1
             AND o.acquired_via <> 'developer'
             AND o.acquired_at >= s.starts_at
             AND o.acquired_at < s.ends_at
            GROUP BY s.id
        )
        INSERT INTO game_user_season_badges (user_id, badge_id)
        SELECT $1, b.id
        FROM game_season_badges b
        JOIN season_play_metrics pm ON pm.season_id=b.season_id
        JOIN season_completion_metrics cm ON cm.season_id=b.season_id
        JOIN season_achievement_metrics am ON am.season_id=b.season_id
        JOIN season_ownership_metrics om ON om.season_id=b.season_id
        WHERE CASE b.metric
            WHEN 'unique_games' THEN pm.unique_games
            WHEN 'play_hours' THEN pm.play_hours
            WHEN 'completed_games' THEN cm.completed_games
            WHEN 'achievements' THEN am.achievements
            WHEN 'owned_games' THEN om.owned_games
            ELSE 0
        END >= b.threshold_value
        ON CONFLICT (user_id, badge_id) DO NOTHING
        "#,
    )
    .bind(user_id)
    .execute(db)
    .await?;

    // Grant permanent cosmetics for every seasonal badge the user owns.
    sqlx::query(
        r#"
        INSERT INTO profile_cosmetic_ownership
            (user_id, cosmetic_id, source_type, source_key)
        SELECT DISTINCT ON (ub.user_id, rewards.cosmetic_id)
               ub.user_id,
               rewards.cosmetic_id,
               'season_badge',
               badges.badge_key
        FROM game_user_season_badges ub
        JOIN game_season_badges badges ON badges.id=ub.badge_id
        JOIN profile_cosmetic_season_rewards rewards
          ON rewards.badge_key=badges.badge_key
        WHERE ub.user_id=$1
        ORDER BY ub.user_id, rewards.cosmetic_id, ub.unlocked_at ASC
        ON CONFLICT (user_id, cosmetic_id) DO NOTHING
        "#,
    )
    .bind(user_id)
    .execute(db)
    .await?;

    Ok(())
}

async fn unlock_eligible_game_achievements(
    db: &PgPool,
    user_id: i64,
    game_id: Option<i64>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        WITH account_stats AS (
            SELECT COUNT(*)::BIGINT AS launches,
                   COALESCE(SUM(played_seconds), 0)::BIGINT AS total_seconds,
                   COUNT(DISTINCT game_id)::BIGINT AS unique_games
            FROM game_play_sessions
            WHERE user_id=$1
        ),
        game_stats AS (
            SELECT COUNT(*)::BIGINT AS launches,
                   COALESCE(SUM(played_seconds), 0)::BIGINT AS total_seconds
            FROM game_play_sessions
            WHERE user_id=$1 AND game_id=$2
        )
        INSERT INTO game_user_achievements (user_id, achievement_id)
        SELECT $1, a.id
        FROM game_achievements a
        CROSS JOIN account_stats acc
        CROSS JOIN game_stats gs
        WHERE (
            a.game_id IS NULL AND (
                (a.metric='launches' AND acc.launches >= a.threshold_value)
                OR (a.metric='total_seconds' AND acc.total_seconds >= a.threshold_value)
                OR (a.metric='unique_games' AND acc.unique_games >= a.threshold_value)
            )
        )
        OR (
            a.game_id=$2 AND (
                (a.metric='launches' AND gs.launches >= a.threshold_value)
                OR (a.metric='total_seconds' AND gs.total_seconds >= a.threshold_value)
            )
        )
        ON CONFLICT (user_id, achievement_id) DO NOTHING
        "#,
    )
    .bind(user_id)
    .bind(game_id)
    .execute(db)
    .await?;

    refresh_eligible_season_badges(db, user_id).await?;

    Ok(())
}

#[derive(Debug, Serialize, FromRow)]
struct GameAchievementProgress {
    id: i64,
    game_id: Option<i64>,
    game_title: Option<String>,
    achievement_key: String,
    title: String,
    description: String,
    icon: String,
    metric: String,
    threshold_value: i64,
    current_value: i64,
    unlocked_at: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
struct EarnedGameAchievement {
    achievement_key: String,
    title: String,
    description: String,
    icon: String,
    game_id: Option<i64>,
    game_title: Option<String>,
    unlocked_at: String,
}

async fn list_account_game_achievements(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<GameAchievementProgress>>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    unlock_eligible_game_achievements(&db, user_id, None)
        .await
        .map_err(|err| {
            tracing::error!("Account achievement refresh failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not update achievements.",
            )
        })?;

    let achievements = sqlx::query_as::<_, GameAchievementProgress>(
        r#"
        SELECT a.id,
               a.game_id,
               NULL::TEXT AS game_title,
               a.achievement_key,
               a.title,
               a.description,
               a.icon,
               a.metric,
               a.threshold_value,
               CASE a.metric
                   WHEN 'launches' THEN stats.launches
                   WHEN 'total_seconds' THEN stats.total_seconds
                   WHEN 'unique_games' THEN stats.unique_games
                   ELSE 0
               END AS current_value,
               ua.unlocked_at::text AS unlocked_at
        FROM game_achievements a
        CROSS JOIN (
            SELECT COUNT(*)::BIGINT AS launches,
                   COALESCE(SUM(played_seconds), 0)::BIGINT AS total_seconds,
                   COUNT(DISTINCT game_id)::BIGINT AS unique_games
            FROM game_play_sessions
            WHERE user_id=$1
        ) stats
        LEFT JOIN game_user_achievements ua
          ON ua.achievement_id=a.id AND ua.user_id=$1
        WHERE a.game_id IS NULL
        ORDER BY a.display_order
        "#,
    )
    .bind(user_id)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Account achievements listing failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load achievements.",
        )
    })?;

    Ok(Json(achievements))
}

async fn list_game_achievements(
    Path(game_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<GameAchievementProgress>>, ApiError> {
    let viewer = optional_user(&db, &headers).await?;

    let available = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM games g
            WHERE g.id=$1
              AND (
                (g.status='published' AND g.visibility IN ('public','unlisted'))
                OR g.developer_id=$2
                OR EXISTS (
                    SELECT 1 FROM game_ownerships o
                    WHERE o.game_id=g.id AND o.user_id=$2
                )
              )
        )
        "#,
    )
    .bind(game_id)
    .bind(viewer)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game achievement visibility check failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load game achievements.",
        )
    })?;

    if !available {
        return Err(error(StatusCode::NOT_FOUND, "Game not found."));
    }

    if let Some(user_id) = viewer {
        unlock_eligible_game_achievements(&db, user_id, Some(game_id))
            .await
            .map_err(|err| {
                tracing::error!("Game achievement refresh failed: {err}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not update achievements.",
                )
            })?;
    }

    let achievements = sqlx::query_as::<_, GameAchievementProgress>(
        r#"
        SELECT a.id,
               a.game_id,
               g.title AS game_title,
               a.achievement_key,
               a.title,
               a.description,
               a.icon,
               a.metric,
               a.threshold_value,
               CASE a.metric
                   WHEN 'launches' THEN stats.launches
                   WHEN 'total_seconds' THEN stats.total_seconds
                   ELSE 0
               END AS current_value,
               ua.unlocked_at::text AS unlocked_at
        FROM game_achievements a
        JOIN games g ON g.id=a.game_id
        CROSS JOIN LATERAL (
            SELECT COUNT(*)::BIGINT AS launches,
                   COALESCE(SUM(played_seconds), 0)::BIGINT AS total_seconds
            FROM game_play_sessions
            WHERE user_id=$2 AND game_id=a.game_id
        ) stats
        LEFT JOIN game_user_achievements ua
          ON ua.achievement_id=a.id AND ua.user_id=$2
        WHERE a.game_id=$1
        ORDER BY a.display_order
        "#,
    )
    .bind(game_id)
    .bind(viewer)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game achievements listing failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load game achievements.",
        )
    })?;

    Ok(Json(achievements))
}

#[derive(Debug, Serialize)]
struct GamerProgress {
    total_xp: i64,
    level: i64,
    level_xp: i64,
    level_xp_required: i64,
    progress_percent: i64,
    owned_games: i64,
    played_hours: i64,
    completed_games: i64,
    achievements_earned: i64,
    games_played: i64,
    seasonal_xp: i64,
}

async fn calculate_gamer_progress(db: &PgPool, user_id: i64) -> Result<GamerProgress, ApiError> {
    let stats = sqlx::query_as::<_, (i64, i64, i64, i64, i64, i64)>(
        r#"
        SELECT
            (SELECT COUNT(*) FROM game_ownerships
             WHERE user_id=$1 AND acquired_via <> 'developer')::BIGINT,
            (SELECT COALESCE(SUM(played_seconds), 0)
             FROM game_play_sessions WHERE user_id=$1)::BIGINT,
            (SELECT COUNT(*) FROM user_game_completions
             WHERE user_id=$1 AND is_completed=TRUE)::BIGINT,
            (SELECT COUNT(*) FROM game_user_achievements
             WHERE user_id=$1)::BIGINT,
            (SELECT COUNT(DISTINCT game_id) FROM game_play_sessions
             WHERE user_id=$1)::BIGINT,
            (SELECT COALESCE(SUM(b.reward_points), 0)::BIGINT
             FROM game_user_season_badges ub
             JOIN game_season_badges b ON b.id=ub.badge_id
             WHERE ub.user_id=$1)
        "#,
    )
    .bind(user_id)
    .fetch_one(db)
    .await
    .map_err(|err| {
        tracing::error!("Gamer progression query failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load gamer progression.",
        )
    })?;

    let owned_games = stats.0;
    let played_hours = stats.1 / 3600;
    let completed_games = stats.2;
    let achievements_earned = stats.3;
    let games_played = stats.4;
    let seasonal_xp = stats.5;

    let total_xp = owned_games
        .saturating_mul(20)
        .saturating_add(played_hours.saturating_mul(10))
        .saturating_add(completed_games.saturating_mul(100))
        .saturating_add(achievements_earned.saturating_mul(15))
        .saturating_add(games_played.saturating_mul(10))
        .saturating_add(seasonal_xp);

    // Level thresholds: 100 XP for level 2, 300 for level 3,
    // 600 for level 4, 1,000 for level 5, and so on.
    let mut level = 1_i64;
    while total_xp >= 50_i64.saturating_mul(level).saturating_mul(level + 1) {
        level = level.saturating_add(1);
    }

    let current_threshold = 50_i64
        .saturating_mul(level)
        .saturating_mul(level.saturating_sub(1));
    let next_threshold = 50_i64
        .saturating_mul(level)
        .saturating_mul(level.saturating_add(1));
    let level_xp = total_xp.saturating_sub(current_threshold);
    let level_xp_required = next_threshold.saturating_sub(current_threshold);
    let progress_percent = if level_xp_required > 0 {
        (level_xp.saturating_mul(100) / level_xp_required).clamp(0, 100)
    } else {
        100
    };

    Ok(GamerProgress {
        total_xp,
        level,
        level_xp,
        level_xp_required,
        progress_percent,
        owned_games,
        played_hours,
        completed_games,
        achievements_earned,
        games_played,
        seasonal_xp,
    })
}

#[derive(Debug, Serialize)]
struct GamerLeaderboardEntry {
    rank: i64,
    username: String,
    display_name: String,
    total_xp: i64,
    level: i64,
    level_xp: i64,
    level_xp_required: i64,
    progress_percent: i64,
    owned_games: i64,
    played_hours: i64,
    completed_games: i64,
    achievements_earned: i64,
    games_played: i64,
    seasonal_xp: i64,
}

async fn get_gamer_leaderboard(
    State(db): State<PgPool>,
) -> Result<Json<Vec<GamerLeaderboardEntry>>, ApiError> {
    let rows = sqlx::query_as::<_, (String, String, i64, i64, i64, i64, i64, i64, i64)>(
        r#"
        WITH public_players AS (
            SELECT id, username,
                   COALESCE(NULLIF(display_name, ''), username) AS display_name
            FROM users
            WHERE email_verified=TRUE
              AND games_activity_public=TRUE
        ),
        ownership_stats AS (
            SELECT user_id,
                   COUNT(*) FILTER (
                       WHERE acquired_via <> 'developer'
                   )::BIGINT AS owned_games
            FROM game_ownerships
            GROUP BY user_id
        ),
        play_stats AS (
            SELECT user_id,
                   (COALESCE(SUM(played_seconds), 0) / 3600)::BIGINT AS played_hours,
                   COUNT(DISTINCT game_id)::BIGINT AS games_played
            FROM game_play_sessions
            GROUP BY user_id
        ),
        completion_stats AS (
            SELECT user_id, COUNT(*)::BIGINT AS completed_games
            FROM user_game_completions
            WHERE is_completed=TRUE
            GROUP BY user_id
        ),
        achievement_stats AS (
            SELECT user_id, COUNT(*)::BIGINT AS achievements_earned
            FROM game_user_achievements
            GROUP BY user_id
        ),
        seasonal_badge_stats AS (
            SELECT ub.user_id, COALESCE(SUM(b.reward_points), 0)::BIGINT AS seasonal_xp
            FROM game_user_season_badges ub
            JOIN game_season_badges b ON b.id=ub.badge_id
            GROUP BY ub.user_id
        ),
        player_stats AS (
            SELECT p.username, p.display_name,
                   COALESCE(o.owned_games, 0)::BIGINT AS owned_games,
                   COALESCE(ps.played_hours, 0)::BIGINT AS played_hours,
                   COALESCE(c.completed_games, 0)::BIGINT AS completed_games,
                   COALESCE(a.achievements_earned, 0)::BIGINT AS achievements_earned,
                   COALESCE(ps.games_played, 0)::BIGINT AS games_played,
                   COALESCE(sbs.seasonal_xp, 0)::BIGINT AS seasonal_xp
            FROM public_players p
            LEFT JOIN ownership_stats o ON o.user_id=p.id
            LEFT JOIN play_stats ps ON ps.user_id=p.id
            LEFT JOIN completion_stats c ON c.user_id=p.id
            LEFT JOIN achievement_stats a ON a.user_id=p.id
            LEFT JOIN seasonal_badge_stats sbs ON sbs.user_id=p.id
        ),
        scored_players AS (
            SELECT *,
                (
                    owned_games * 20
                    + played_hours * 10
                    + completed_games * 100
                    + achievements_earned * 15
                    + games_played * 10
                    + seasonal_xp
                )::BIGINT AS total_xp
            FROM player_stats
        )
        SELECT username, display_name, owned_games, played_hours,
               completed_games, achievements_earned, games_played,
               seasonal_xp, total_xp
        FROM scored_players
        ORDER BY total_xp DESC, LOWER(username) ASC
        LIMIT 100
        "#,
    )
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Gamer leaderboard query failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load the gamer leaderboard.",
        )
    })?;

    let mut entries = Vec::with_capacity(rows.len());

    for (index, row) in rows.into_iter().enumerate() {
        let seasonal_xp = row.7.max(0);
        let total_xp = row.8.max(0);
        let mut level = 1_i64;

        while total_xp >= 50_i64.saturating_mul(level).saturating_mul(level + 1) {
            level = level.saturating_add(1);
        }

        let current_threshold = 50_i64
            .saturating_mul(level)
            .saturating_mul(level.saturating_sub(1));
        let next_threshold = 50_i64
            .saturating_mul(level)
            .saturating_mul(level.saturating_add(1));
        let level_xp = total_xp.saturating_sub(current_threshold);
        let level_xp_required = next_threshold.saturating_sub(current_threshold);
        let progress_percent = if level_xp_required > 0 {
            (level_xp.saturating_mul(100) / level_xp_required).clamp(0, 100)
        } else {
            100
        };

        entries.push(GamerLeaderboardEntry {
            rank: index as i64 + 1,
            username: row.0,
            display_name: row.1,
            owned_games: row.2,
            played_hours: row.3,
            completed_games: row.4,
            achievements_earned: row.5,
            games_played: row.6,
            seasonal_xp,
            total_xp,
            level,
            level_xp,
            level_xp_required,
            progress_percent,
        });
    }

    Ok(Json(entries))
}

#[derive(Debug, Serialize, FromRow)]
struct SeasonBadgeProgress {
    id: i64,
    badge_key: String,
    title: String,
    description: String,
    icon: String,
    metric: String,
    threshold_value: i64,
    reward_points: i64,
    current_value: i64,
    unlocked_at: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
struct EarnedSeasonBadge {
    season_key: String,
    season_name: String,
    badge_key: String,
    title: String,
    description: String,
    icon: String,
    reward_points: i64,
    unlocked_at: String,
}

#[derive(Debug, Serialize, FromRow)]
struct SeasonLeaderboardRow {
    username: String,
    display_name: String,
    unique_games: i64,
    played_hours: i64,
    completed_games: i64,
    achievements_earned: i64,
    owned_games: i64,
    badges_earned: i64,
    badge_points: i64,
    season_points: i64,
}

#[derive(Debug, Serialize)]
struct SeasonLeaderboardEntry {
    rank: i64,
    username: String,
    display_name: String,
    unique_games: i64,
    played_hours: i64,
    completed_games: i64,
    achievements_earned: i64,
    owned_games: i64,
    badges_earned: i64,
    badge_points: i64,
    season_points: i64,
}

async fn get_current_game_season(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let viewer = optional_user(&db, &headers).await?;

    let season = sqlx::query_as::<_, (i64, String, String, String, String)>(
        r#"
        SELECT id, season_key, name,
               starts_at::text, ends_at::text
        FROM game_seasons
        WHERE NOW() >= starts_at AND NOW() < ends_at
        ORDER BY starts_at DESC
        LIMIT 1
        "#,
    )
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Current game season lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load the current season.",
        )
    })?;

    let Some((season_id, season_key, season_name, starts_at, ends_at)) = season else {
        return Ok(Json(json!({
            "season": null,
            "badges": [],
            "earned_badges": []
        })));
    };

    if let Some(user_id) = viewer {
        refresh_eligible_season_badges(&db, user_id)
            .await
            .map_err(|err| {
                tracing::error!("Seasonal badge refresh failed: {err}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not refresh seasonal badges.",
                )
            })?;
    }

    let badges = sqlx::query_as::<_, SeasonBadgeProgress>(
        r#"
        SELECT b.id,
               b.badge_key,
               b.title,
               b.description,
               b.icon,
               b.metric,
               b.threshold_value,
               b.reward_points,
               CASE b.metric
                 WHEN 'unique_games' THEN (
                    SELECT COUNT(DISTINCT ps.game_id)::BIGINT
                    FROM game_play_sessions ps
                    WHERE ps.user_id=$2
                      AND ps.started_at >= s.starts_at
                      AND ps.started_at < s.ends_at
                 )
                 WHEN 'play_hours' THEN (
                    SELECT FLOOR(
                        COALESCE(SUM(ps.played_seconds), 0)::NUMERIC / 3600
                    )::BIGINT
                    FROM game_play_sessions ps
                    WHERE ps.user_id=$2
                      AND ps.started_at >= s.starts_at
                      AND ps.started_at < s.ends_at
                 )
                 WHEN 'completed_games' THEN (
                    SELECT COUNT(*)::BIGINT
                    FROM user_game_completions c
                    WHERE c.user_id=$2
                      AND c.is_completed=TRUE
                      AND c.completed_at >= s.starts_at
                      AND c.completed_at < s.ends_at
                 )
                 WHEN 'achievements' THEN (
                    SELECT COUNT(*)::BIGINT
                    FROM game_user_achievements ua
                    WHERE ua.user_id=$2
                      AND ua.unlocked_at >= s.starts_at
                      AND ua.unlocked_at < s.ends_at
                 )
                 WHEN 'owned_games' THEN (
                    SELECT COUNT(*)::BIGINT
                    FROM game_ownerships o
                    WHERE o.user_id=$2
                      AND o.acquired_via <> 'developer'
                      AND o.acquired_at >= s.starts_at
                      AND o.acquired_at < s.ends_at
                 )
                 ELSE 0
               END AS current_value,
               ub.unlocked_at::text AS unlocked_at
        FROM game_season_badges b
        JOIN game_seasons s ON s.id=b.season_id
        LEFT JOIN game_user_season_badges ub
          ON ub.badge_id=b.id AND ub.user_id=$2
        WHERE b.season_id=$1
        ORDER BY b.display_order, b.id
        "#,
    )
    .bind(season_id)
    .bind(viewer)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Seasonal badge progress query failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load seasonal badge progress.",
        )
    })?;

    let earned_badges = if let Some(user_id) = viewer {
        sqlx::query_as::<_, EarnedSeasonBadge>(
            r#"
            SELECT s.season_key,
                   s.name AS season_name,
                   b.badge_key,
                   b.title,
                   b.description,
                   b.icon,
                   b.reward_points,
                   ub.unlocked_at::text AS unlocked_at
            FROM game_user_season_badges ub
            JOIN game_season_badges b ON b.id=ub.badge_id
            JOIN game_seasons s ON s.id=b.season_id
            WHERE ub.user_id=$1
            ORDER BY ub.unlocked_at DESC
            LIMIT 200
            "#,
        )
        .bind(user_id)
        .fetch_all(&db)
        .await
        .map_err(|err| {
            tracing::error!("Seasonal badge collection query failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load your seasonal badge collection.",
            )
        })?
    } else {
        Vec::new()
    };

    Ok(Json(json!({
        "season": {
            "id": season_id,
            "key": season_key,
            "name": season_name,
            "starts_at": starts_at,
            "ends_at": ends_at
        },
        "badges": badges,
        "earned_badges": earned_badges
    })))
}

#[derive(Debug, Serialize, FromRow)]
struct SeasonArchiveSnapshotEntry {
    rank: i64,
    username: Option<String>,
    display_name: Option<String>,
    unique_games: i64,
    played_hours: i64,
    completed_games: i64,
    achievements_earned: i64,
    owned_games: i64,
    badges_earned: i64,
    badge_points: i64,
    season_points: i64,
}

async fn finalize_expired_game_seasons(db: &PgPool) -> Result<(), ApiError> {
    let pending = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM game_seasons
         WHERE ends_at <= NOW() AND finalized_at IS NULL
         ORDER BY ends_at",
    )
    .fetch_all(db)
    .await
    .map_err(|err| {
        tracing::error!("Expired season lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not finalize expired seasons.",
        )
    })?;

    if pending.is_empty() {
        return Ok(());
    }

    // Refresh historical badge eligibility before taking final snapshots.
    let users = sqlx::query_scalar::<_, i64>("SELECT id FROM users WHERE email_verified=TRUE")
        .fetch_all(db)
        .await
        .map_err(|err| {
            tracing::error!("Season finalization user lookup failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not finalize expired seasons.",
            )
        })?;

    for user_id in users {
        refresh_eligible_season_badges(db, user_id)
            .await
            .map_err(|err| {
                tracing::error!("Season badge refresh before finalization failed: {err}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not finalize seasonal badges.",
                )
            })?;
    }

    for season_id in pending {
        let mut tx = db.begin().await.map_err(|err| {
            tracing::error!("Season finalization transaction failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not finalize expired seasons.",
            )
        })?;

        let locked = sqlx::query_scalar::<_, i64>(
            "SELECT id FROM game_seasons
             WHERE id=$1 AND ends_at <= NOW() AND finalized_at IS NULL
             FOR UPDATE",
        )
        .bind(season_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Season finalization lock failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not finalize expired seasons.",
            )
        })?;

        if locked.is_none() {
            let _ = tx.rollback().await;
            continue;
        }

        sqlx::query(
            r#"
            WITH season_window AS (
                SELECT id, starts_at, ends_at
                FROM game_seasons
                WHERE id=$1
            ),
            public_players AS (
                SELECT id, username,
                       COALESCE(NULLIF(display_name, ''), username) AS display_name
                FROM users
                WHERE email_verified=TRUE
                  AND games_activity_public=TRUE
            ),
            session_stats AS (
                SELECT ps.user_id,
                       COUNT(DISTINCT ps.game_id)::BIGINT AS unique_games,
                       FLOOR(
                           COALESCE(SUM(ps.played_seconds), 0)::NUMERIC / 3600
                       )::BIGINT AS played_hours
                FROM game_play_sessions ps
                CROSS JOIN season_window sw
                WHERE ps.started_at >= sw.starts_at
                  AND ps.started_at < sw.ends_at
                GROUP BY ps.user_id
            ),
            completion_stats AS (
                SELECT c.user_id, COUNT(*)::BIGINT AS completed_games
                FROM user_game_completions c
                CROSS JOIN season_window sw
                WHERE c.is_completed=TRUE
                  AND c.completed_at >= sw.starts_at
                  AND c.completed_at < sw.ends_at
                GROUP BY c.user_id
            ),
            achievement_stats AS (
                SELECT ua.user_id, COUNT(*)::BIGINT AS achievements_earned
                FROM game_user_achievements ua
                CROSS JOIN season_window sw
                WHERE ua.unlocked_at >= sw.starts_at
                  AND ua.unlocked_at < sw.ends_at
                GROUP BY ua.user_id
            ),
            ownership_stats AS (
                SELECT o.user_id, COUNT(*)::BIGINT AS owned_games
                FROM game_ownerships o
                CROSS JOIN season_window sw
                WHERE o.acquired_via <> 'developer'
                  AND o.acquired_at >= sw.starts_at
                  AND o.acquired_at < sw.ends_at
                GROUP BY o.user_id
            ),
            badge_stats AS (
                SELECT ub.user_id,
                       COUNT(*)::BIGINT AS badges_earned,
                       COALESCE(SUM(b.reward_points), 0)::BIGINT AS badge_points
                FROM game_user_season_badges ub
                JOIN game_season_badges b ON b.id=ub.badge_id
                WHERE b.season_id=$1
                GROUP BY ub.user_id
            ),
            scored AS (
                SELECT p.id AS user_id,
                       p.username,
                       p.display_name,
                       COALESCE(ss.unique_games, 0)::BIGINT AS unique_games,
                       COALESCE(ss.played_hours, 0)::BIGINT AS played_hours,
                       COALESCE(cs.completed_games, 0)::BIGINT AS completed_games,
                       COALESCE(ags.achievements_earned, 0)::BIGINT AS achievements_earned,
                       COALESCE(os.owned_games, 0)::BIGINT AS owned_games,
                       COALESCE(bs.badges_earned, 0)::BIGINT AS badges_earned,
                       COALESCE(bs.badge_points, 0)::BIGINT AS badge_points
                FROM public_players p
                LEFT JOIN session_stats ss ON ss.user_id=p.id
                LEFT JOIN completion_stats cs ON cs.user_id=p.id
                LEFT JOIN achievement_stats ags ON ags.user_id=p.id
                LEFT JOIN ownership_stats os ON os.user_id=p.id
                LEFT JOIN badge_stats bs ON bs.user_id=p.id
            ),
            ranked AS (
                SELECT *,
                       (
                           unique_games * 10
                           + played_hours * 10
                           + completed_games * 100
                           + achievements_earned * 15
                           + owned_games * 20
                           + badge_points
                       )::BIGINT AS season_points
                FROM scored
            ),
            ordered AS (
                SELECT *,
                       ROW_NUMBER() OVER (
                           ORDER BY season_points DESC,
                                    badges_earned DESC,
                                    LOWER(username) ASC
                       )::BIGINT AS final_rank
                FROM ranked
            )
            INSERT INTO game_season_leaderboard_snapshots (
                season_id, user_id, rank,
                username_snapshot, display_name_snapshot,
                unique_games, played_hours, completed_games,
                achievements_earned, owned_games, badges_earned,
                badge_points, season_points
            )
            SELECT $1, user_id, final_rank,
                   username, display_name,
                   unique_games, played_hours, completed_games,
                   achievements_earned, owned_games, badges_earned,
                   badge_points, season_points
            FROM ordered
            WHERE final_rank <= 100
            ON CONFLICT (season_id, rank) DO NOTHING
            "#,
        )
        .bind(season_id)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Season snapshot insert failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not save final season rankings.",
            )
        })?;

        sqlx::query(
            "UPDATE game_seasons SET finalized_at=NOW()
             WHERE id=$1 AND finalized_at IS NULL",
        )
        .bind(season_id)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Season finalization update failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not finalize expired seasons.",
            )
        })?;

        tx.commit().await.map_err(|err| {
            tracing::error!("Season finalization commit failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not finalize expired seasons.",
            )
        })?;
    }

    Ok(())
}

async fn list_game_season_archive(State(db): State<PgPool>) -> Result<Json<Value>, ApiError> {
    finalize_expired_game_seasons(&db).await?;

    let seasons = sqlx::query_as::<_, (i64, String, String, String, String, Option<String>, i64)>(
        r#"
        SELECT s.id, s.season_key, s.name,
               s.starts_at::text, s.ends_at::text,
               s.finalized_at::text,
               COUNT(snap.rank)::BIGINT AS snapshot_count
        FROM game_seasons s
        LEFT JOIN game_season_leaderboard_snapshots snap
          ON snap.season_id=s.id
        WHERE s.ends_at <= NOW()
        GROUP BY s.id
        ORDER BY s.starts_at DESC
        "#,
    )
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Season archive list failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load the season archive.",
        )
    })?;

    let seasons: Vec<Value> = seasons
        .into_iter()
        .map(|row| {
            json!({
                "id": row.0,
                "key": row.1,
                "name": row.2,
                "starts_at": row.3,
                "ends_at": row.4,
                "finalized_at": row.5,
                "snapshot_count": row.6
            })
        })
        .collect();

    Ok(Json(json!({"seasons": seasons})))
}

async fn get_archived_game_season_leaderboard(
    Path(season_id): Path<i64>,
    State(db): State<PgPool>,
) -> Result<Json<Value>, ApiError> {
    finalize_expired_game_seasons(&db).await?;

    let season = sqlx::query_as::<_, (String, String, String, String, Option<String>)>(
        r#"
        SELECT season_key, name, starts_at::text,
               ends_at::text, finalized_at::text
        FROM game_seasons
        WHERE id=$1 AND ends_at <= NOW()
        "#,
    )
    .bind(season_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Archived season lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load archived season.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Completed season not found."))?;

    if season.4.is_none() {
        return Err(error(
            StatusCode::CONFLICT,
            "This season has not been finalized yet.",
        ));
    }

    let entries = sqlx::query_as::<_, SeasonArchiveSnapshotEntry>(
        r#"
        SELECT snap.rank,
               CASE WHEN u.games_activity_public=TRUE
                         AND u.email_verified=TRUE
                    THEN snap.username_snapshot
                    ELSE NULL
               END AS username,
               CASE WHEN u.games_activity_public=TRUE
                         AND u.email_verified=TRUE
                    THEN snap.display_name_snapshot
                    ELSE NULL
               END AS display_name,
               snap.unique_games,
               snap.played_hours,
               snap.completed_games,
               snap.achievements_earned,
               snap.owned_games,
               snap.badges_earned,
               snap.badge_points,
               snap.season_points
        FROM game_season_leaderboard_snapshots snap
        LEFT JOIN users u ON u.id=snap.user_id
        WHERE snap.season_id=$1
        ORDER BY snap.rank
        "#,
    )
    .bind(season_id)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Archived season ranking query failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load archived rankings.",
        )
    })?;

    Ok(Json(json!({
        "season": {
            "id": season_id,
            "key": season.0,
            "name": season.1,
            "starts_at": season.2,
            "ends_at": season.3,
            "finalized_at": season.4
        },
        "entries": entries
    })))
}

async fn get_game_season_leaderboard(State(db): State<PgPool>) -> Result<Json<Value>, ApiError> {
    let season = sqlx::query_as::<_, (i64, String, String, String, String)>(
        r#"
        SELECT id, season_key, name,
               starts_at::text, ends_at::text
        FROM game_seasons
        WHERE NOW() >= starts_at AND NOW() < ends_at
        ORDER BY starts_at DESC
        LIMIT 1
        "#,
    )
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Seasonal leaderboard season lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load the seasonal leaderboard.",
        )
    })?;

    let Some((season_id, season_key, season_name, starts_at, ends_at)) = season else {
        return Ok(Json(json!({
            "season": null,
            "entries": []
        })));
    };

    let rows = sqlx::query_as::<_, SeasonLeaderboardRow>(
        r#"
        WITH season_window AS (
            SELECT id, starts_at, ends_at
            FROM game_seasons
            WHERE id=$1
        ),
        public_players AS (
            SELECT id, username,
                   COALESCE(NULLIF(display_name, ''), username) AS display_name
            FROM users
            WHERE email_verified=TRUE
              AND games_activity_public=TRUE
        ),
        session_stats AS (
            SELECT ps.user_id,
                   COUNT(DISTINCT ps.game_id)::BIGINT AS unique_games,
                   FLOOR(
                       COALESCE(SUM(ps.played_seconds), 0)::NUMERIC / 3600
                   )::BIGINT AS played_hours
            FROM game_play_sessions ps
            CROSS JOIN season_window sw
            WHERE ps.started_at >= sw.starts_at
              AND ps.started_at < sw.ends_at
            GROUP BY ps.user_id
        ),
        completion_stats AS (
            SELECT c.user_id, COUNT(*)::BIGINT AS completed_games
            FROM user_game_completions c
            CROSS JOIN season_window sw
            WHERE c.is_completed=TRUE
              AND c.completed_at >= sw.starts_at
              AND c.completed_at < sw.ends_at
            GROUP BY c.user_id
        ),
        achievement_stats AS (
            SELECT ua.user_id, COUNT(*)::BIGINT AS achievements_earned
            FROM game_user_achievements ua
            CROSS JOIN season_window sw
            WHERE ua.unlocked_at >= sw.starts_at
              AND ua.unlocked_at < sw.ends_at
            GROUP BY ua.user_id
        ),
        ownership_stats AS (
            SELECT o.user_id, COUNT(*)::BIGINT AS owned_games
            FROM game_ownerships o
            CROSS JOIN season_window sw
            WHERE o.acquired_via <> 'developer'
              AND o.acquired_at >= sw.starts_at
              AND o.acquired_at < sw.ends_at
            GROUP BY o.user_id
        ),
        badge_stats AS (
            SELECT ub.user_id,
                   COUNT(*)::BIGINT AS badges_earned,
                   COALESCE(SUM(b.reward_points), 0)::BIGINT AS badge_points
            FROM game_user_season_badges ub
            JOIN game_season_badges b ON b.id=ub.badge_id
            WHERE b.season_id=$1
            GROUP BY ub.user_id
        ),
        scored AS (
            SELECT p.username,
                   p.display_name,
                   COALESCE(ss.unique_games, 0)::BIGINT AS unique_games,
                   COALESCE(ss.played_hours, 0)::BIGINT AS played_hours,
                   COALESCE(cs.completed_games, 0)::BIGINT AS completed_games,
                   COALESCE(ags.achievements_earned, 0)::BIGINT AS achievements_earned,
                   COALESCE(os.owned_games, 0)::BIGINT AS owned_games,
                   COALESCE(bs.badges_earned, 0)::BIGINT AS badges_earned,
                   COALESCE(bs.badge_points, 0)::BIGINT AS badge_points
            FROM public_players p
            LEFT JOIN session_stats ss ON ss.user_id=p.id
            LEFT JOIN completion_stats cs ON cs.user_id=p.id
            LEFT JOIN achievement_stats ags ON ags.user_id=p.id
            LEFT JOIN ownership_stats os ON os.user_id=p.id
            LEFT JOIN badge_stats bs ON bs.user_id=p.id
        )
        SELECT username,
               display_name,
               unique_games,
               played_hours,
               completed_games,
               achievements_earned,
               owned_games,
               badges_earned,
               badge_points,
               (
                   unique_games * 10
                   + played_hours * 10
                   + completed_games * 100
                   + achievements_earned * 15
                   + owned_games * 20
                   + badge_points
               )::BIGINT AS season_points
        FROM scored
        ORDER BY season_points DESC, badges_earned DESC, LOWER(username) ASC
        LIMIT 100
        "#,
    )
    .bind(season_id)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Seasonal leaderboard query failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load the seasonal leaderboard.",
        )
    })?;

    let entries: Vec<SeasonLeaderboardEntry> = rows
        .into_iter()
        .enumerate()
        .map(|(index, row)| SeasonLeaderboardEntry {
            rank: index as i64 + 1,
            username: row.username,
            display_name: row.display_name,
            unique_games: row.unique_games,
            played_hours: row.played_hours,
            completed_games: row.completed_games,
            achievements_earned: row.achievements_earned,
            owned_games: row.owned_games,
            badges_earned: row.badges_earned,
            badge_points: row.badge_points,
            season_points: row.season_points,
        })
        .collect();

    Ok(Json(json!({
        "season": {
            "id": season_id,
            "key": season_key,
            "name": season_name,
            "starts_at": starts_at,
            "ends_at": ends_at
        },
        "entries": entries
    })))
}

async fn get_my_gamer_progress(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<GamerProgress>, ApiError> {
    let user_id = require_user(&db, &headers).await?;
    Ok(Json(calculate_gamer_progress(&db, user_id).await?))
}

async fn list_profile_game_season_badges(
    Path(username): Path<String>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<EarnedSeasonBadge>>, ApiError> {
    let viewer = optional_user(&db, &headers).await?;

    let target = sqlx::query_as::<_, (i64, bool)>(
        "SELECT id, games_activity_public FROM users
         WHERE LOWER(username)=LOWER($1) AND email_verified=TRUE",
    )
    .bind(&username)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Profile seasonal badge lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load profile seasonal badges.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Profile not found."))?;

    if viewer != Some(target.0) && !target.1 {
        return Err(error(
            StatusCode::FORBIDDEN,
            "This user keeps their gaming activity private.",
        ));
    }

    let badges = sqlx::query_as::<_, EarnedSeasonBadge>(
        r#"
        SELECT s.season_key,
               s.name AS season_name,
               b.badge_key,
               b.title,
               b.description,
               b.icon,
               b.reward_points,
               ub.unlocked_at::text AS unlocked_at
        FROM game_user_season_badges ub
        JOIN game_season_badges b ON b.id=ub.badge_id
        JOIN game_seasons s ON s.id=b.season_id
        WHERE ub.user_id=$1
        ORDER BY s.starts_at DESC, b.display_order, ub.unlocked_at
        LIMIT 300
        "#,
    )
    .bind(target.0)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Profile seasonal badge query failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load profile seasonal badges.",
        )
    })?;

    Ok(Json(badges))
}

async fn get_profile_gamer_progress(
    Path(username): Path<String>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<GamerProgress>, ApiError> {
    let viewer = optional_user(&db, &headers).await?;

    let target = sqlx::query_as::<_, (i64, bool)>(
        "SELECT id, games_activity_public FROM users
         WHERE LOWER(username)=LOWER($1) AND email_verified=TRUE",
    )
    .bind(&username)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Profile gamer progression lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load profile progression.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Profile not found."))?;

    if viewer != Some(target.0) && !target.1 {
        return Err(error(
            StatusCode::FORBIDDEN,
            "This user keeps their gaming activity private.",
        ));
    }

    Ok(Json(calculate_gamer_progress(&db, target.0).await?))
}

async fn mark_game_completed(
    Path(game_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    let owned = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM game_ownerships
            WHERE user_id=$1 AND game_id=$2
              AND acquired_via <> 'developer'
        )
        "#,
    )
    .bind(user_id)
    .bind(game_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game completion ownership check failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not mark game completed.",
        )
    })?;

    if !owned {
        return Err(error(
            StatusCode::FORBIDDEN,
            "You must own this game in your library before marking it completed.",
        ));
    }

    let completed_at = sqlx::query_scalar::<_, String>(
        r#"
        INSERT INTO user_game_completions (user_id, game_id)
        VALUES ($1, $2)
        ON CONFLICT (user_id, game_id) DO UPDATE
        SET is_completed = TRUE,
            completed_at = CASE
                WHEN user_game_completions.is_completed
                    THEN user_game_completions.completed_at
                ELSE now()
            END
        RETURNING completed_at::text
        "#,
    )
    .bind(user_id)
    .bind(game_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game completion insert failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not mark game completed.",
        )
    })?;

    if let Err(err) = refresh_eligible_season_badges(&db, user_id).await {
        tracing::error!("Seasonal badge refresh after completion failed: {err}");
    }

    Ok(Json(json!({
        "completed": true,
        "completed_at": completed_at
    })))
}

async fn unmark_game_completed(
    Path(game_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    let result = sqlx::query(
        "UPDATE user_game_completions
         SET is_completed=FALSE
         WHERE user_id=$1 AND game_id=$2 AND is_completed=TRUE",
    )
    .bind(user_id)
    .bind(game_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game completion removal failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update game completion.",
        )
    })?;

    Ok(Json(json!({
        "completed": false,
        "removed": result.rows_affected() > 0
    })))
}

async fn list_profile_game_achievements(
    Path(username): Path<String>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<EarnedGameAchievement>>, ApiError> {
    let viewer = optional_user(&db, &headers).await?;

    let target = sqlx::query_as::<_, (i64, bool)>(
        "SELECT id, games_activity_public FROM users
         WHERE LOWER(username)=LOWER($1) AND email_verified=TRUE",
    )
    .bind(&username)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Profile achievement lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load profile achievements.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Profile not found."))?;

    if viewer != Some(target.0) && !target.1 {
        return Err(error(
            StatusCode::FORBIDDEN,
            "This user keeps their gaming activity private.",
        ));
    }

    let achievements = sqlx::query_as::<_, EarnedGameAchievement>(
        r#"
        SELECT a.achievement_key,
               a.title,
               a.description,
               a.icon,
               a.game_id,
               g.title AS game_title,
               ua.unlocked_at::text AS unlocked_at
        FROM game_user_achievements ua
        JOIN game_achievements a ON a.id=ua.achievement_id
        LEFT JOIN games g ON g.id=a.game_id
        WHERE ua.user_id=$1
          AND (
            a.game_id IS NULL
            OR (g.status='published' AND g.visibility='public')
          )
        ORDER BY ua.unlocked_at DESC
        "#,
    )
    .bind(target.0)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Profile achievements query failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load profile achievements.",
        )
    })?;

    Ok(Json(achievements))
}

async fn start_play_session(
    Path(game_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<StartPlaySessionInput>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let user_id = require_user(&db, &headers).await?;

    if game_id <= 0 || input.build_id <= 0 {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid game or build."));
    }

    let eligible = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM games g
            JOIN game_builds b ON b.game_id = g.id
            WHERE g.id = $1
              AND g.status = 'published'
              AND g.visibility IN ('public', 'unlisted')
              AND b.id = $2
              AND b.status = 'published'
              AND b.platform = 'web'
        )
        "#,
    )
    .bind(game_id)
    .bind(input.build_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Play session validation failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not start game session.",
        )
    })?;

    if !eligible {
        return Err(error(
            StatusCode::NOT_FOUND,
            "This published game build is not available.",
        ));
    }

    let session_id = sqlx::query_scalar::<_, i64>(
        r#"
        INSERT INTO game_play_sessions (user_id, game_id, build_id)
        VALUES ($1, $2, $3)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(game_id)
    .bind(input.build_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Play session insert failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not start game session.",
        )
    })?;

    if let Err(err) = unlock_eligible_game_achievements(&db, user_id, Some(game_id)).await {
        tracing::error!("Achievement unlock after game launch failed: {err}");
    }

    Ok((
        StatusCode::CREATED,
        Json(json!({"session_id": session_id, "started": true})),
    ))
}

async fn heartbeat_play_session(
    Path(session_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    let (played_seconds, game_id) = sqlx::query_as::<_, (i64, i64)>(
        r#"
        UPDATE game_play_sessions
        SET played_seconds = played_seconds +
                LEAST(
                    180::BIGINT,
                    GREATEST(
                        0::BIGINT,
                        FLOOR(EXTRACT(EPOCH FROM (NOW() - last_heartbeat_at)))::BIGINT
                    )
                ),
            last_heartbeat_at = NOW()
        WHERE id = $1
          AND user_id = $2
          AND ended_at IS NULL
        RETURNING played_seconds, game_id
        "#,
    )
    .bind(session_id)
    .bind(user_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Play session heartbeat failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update play session.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Active play session not found."))?;

    if let Err(err) = unlock_eligible_game_achievements(&db, user_id, Some(game_id)).await {
        tracing::error!("Achievement unlock after heartbeat failed: {err}");
    }

    Ok(Json(
        json!({"active": true, "played_seconds": played_seconds}),
    ))
}

async fn stop_play_session(
    Path(session_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    let stopped = sqlx::query_as::<_, (i64, i64)>(
        r#"
        UPDATE game_play_sessions
        SET played_seconds = played_seconds +
                LEAST(
                    180::BIGINT,
                    GREATEST(
                        0::BIGINT,
                        FLOOR(EXTRACT(EPOCH FROM (NOW() - last_heartbeat_at)))::BIGINT
                    )
                ),
            last_heartbeat_at = NOW(),
            ended_at = NOW()
        WHERE id = $1
          AND user_id = $2
          AND ended_at IS NULL
        RETURNING played_seconds, game_id
        "#,
    )
    .bind(session_id)
    .bind(user_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Play session stop failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not stop play session.",
        )
    })?;

    if let Some((_, game_id)) = stopped {
        if let Err(err) = unlock_eligible_game_achievements(&db, user_id, Some(game_id)).await {
            tracing::error!("Achievement unlock after session stop failed: {err}");
        }
    }

    Ok(Json(json!({
        "stopped": stopped.is_some(),
        "played_seconds": stopped.map(|row| row.0).unwrap_or(0)
    })))
}

#[derive(Debug, Deserialize)]
struct GameReviewInput {
    rating: i16,
    body: String,
}

#[derive(Debug, Serialize, FromRow)]
struct GameReview {
    id: i64,
    username: String,
    display_name: String,
    avatar_url: Option<String>,
    rating: i16,
    body: String,
    created_at: String,
    updated_at: String,
    is_mine: bool,
}

async fn list_game_reviews(
    Path(game_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let viewer = optional_user(&db, &headers).await?;

    let can_view = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM games g
            WHERE g.id=$1
              AND (
                (g.status='published' AND g.visibility IN ('public','unlisted'))
                OR g.developer_id=$2
                OR EXISTS (
                    SELECT 1 FROM game_ownerships o
                    WHERE o.game_id=g.id AND o.user_id=$2
                )
              )
        )
        "#,
    )
    .bind(game_id)
    .bind(viewer)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game review visibility check failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load game reviews.",
        )
    })?;

    if !can_view {
        return Err(error(StatusCode::NOT_FOUND, "Game not found."));
    }

    let summary = sqlx::query_as::<_, (f64, i64)>(
        r#"
        SELECT COALESCE(AVG(rating)::DOUBLE PRECISION, 0::DOUBLE PRECISION),
               COUNT(*)::BIGINT
        FROM game_reviews
        WHERE game_id=$1
        "#,
    )
    .bind(game_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game review summary query failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load game reviews.",
        )
    })?;

    let reviews = sqlx::query_as::<_, GameReview>(
        r#"
        SELECT r.id,
               u.username,
               COALESCE(NULLIF(u.display_name,''),u.username) AS display_name,
               u.avatar_url,
               r.rating,
               r.body,
               r.created_at::text AS created_at,
               r.updated_at::text AS updated_at,
               ($2::BIGINT IS NOT NULL AND r.user_id=$2) AS is_mine
        FROM game_reviews r
        JOIN users u ON u.id=r.user_id
        WHERE r.game_id=$1 AND u.email_verified=TRUE
        ORDER BY (r.user_id=$2) DESC, r.updated_at DESC, r.id DESC
        LIMIT 50
        "#,
    )
    .bind(game_id)
    .bind(viewer)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game reviews listing failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load game reviews.",
        )
    })?;

    Ok(Json(json!({
        "average_rating": summary.0,
        "review_count": summary.1,
        "reviews": reviews
    })))
}

async fn upsert_game_review(
    Path(game_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<GameReviewInput>,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;
    let body = input.body.trim();

    if !(1..=5).contains(&input.rating) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Rating must be between 1 and 5 stars.",
        ));
    }

    if body.is_empty() || body.chars().count() > 3000 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Review must contain between 1 and 3000 characters.",
        ));
    }

    let game = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT developer_id, status, visibility FROM games WHERE id=$1",
    )
    .bind(game_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game review eligibility lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not submit review.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Game not found."))?;

    if game.0 == user_id {
        return Err(error(
            StatusCode::FORBIDDEN,
            "Developers cannot review their own games.",
        ));
    }

    if game.1 != "published" || !["public", "unlisted"].contains(&game.2.as_str()) {
        return Err(error(
            StatusCode::CONFLICT,
            "This game is not available for reviews.",
        ));
    }

    let is_owner = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (
            SELECT 1 FROM game_ownerships
            WHERE game_id=$1 AND user_id=$2
        )",
    )
    .bind(game_id)
    .bind(user_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game review ownership check failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not verify game ownership.",
        )
    })?;

    if !is_owner {
        return Err(error(
            StatusCode::FORBIDDEN,
            "Only players who own this game can review it.",
        ));
    }

    let review_id = sqlx::query_scalar::<_, i64>(
        r#"
        INSERT INTO game_reviews (game_id,user_id,rating,body)
        VALUES ($1,$2,$3,$4)
        ON CONFLICT (game_id,user_id)
        DO UPDATE SET
            rating=EXCLUDED.rating,
            body=EXCLUDED.body,
            updated_at=NOW()
        RETURNING id
        "#,
    )
    .bind(game_id)
    .bind(user_id)
    .bind(input.rating)
    .bind(body)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game review save failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not save your review.",
        )
    })?;

    Ok(Json(json!({
        "saved": true,
        "review_id": review_id,
        "game_id": game_id
    })))
}

async fn delete_game_review(
    Path(game_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    let result = sqlx::query("DELETE FROM game_reviews WHERE game_id=$1 AND user_id=$2")
        .bind(game_id)
        .bind(user_id)
        .execute(&db)
        .await
        .map_err(|err| {
            tracing::error!("Game review deletion failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not delete your review.",
            )
        })?;

    Ok(Json(json!({
        "deleted": result.rows_affected() > 0,
        "game_id": game_id
    })))
}

async fn get_game(
    Path(game_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Game>, ApiError> {
    let viewer = optional_user(&db, &headers).await?;
    let sql = format!(
        "{GAME_SELECT}
         WHERE g.id = $2
           AND (
               (g.status = 'published' AND g.visibility IN ('public', 'unlisted'))
               OR g.developer_id = $1
               OR EXISTS (
                   SELECT 1 FROM game_ownerships o
                   WHERE o.game_id = g.id AND o.user_id = $1
               )
           )"
    );

    let game = sqlx::query_as::<_, Game>(&sql)
        .bind(viewer)
        .bind(game_id)
        .fetch_optional(&db)
        .await
        .map_err(|err| {
            tracing::error!("Game detail query failed: {err}");
            error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load game.")
        })?
        .ok_or_else(|| error(StatusCode::NOT_FOUND, "Game not found."))?;

    Ok(Json(game))
}

async fn create_game(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<GameInput>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let user_id = require_user(&db, &headers).await?;
    let input = validate_game(input)?;

    let mut tx = db.begin().await.map_err(|err| {
        tracing::error!("Game creation transaction failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not create game.")
    })?;

    let game_id = sqlx::query_scalar::<_, i64>(
        r#"
        INSERT INTO games (
            developer_id, title, summary, description, genre,
            game_type, ai_content_level, ai_features, visibility
        )
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(&input.title)
    .bind(&input.summary)
    .bind(&input.description)
    .bind(&input.genre)
    .bind(&input.game_type)
    .bind(&input.ai_content_level)
    .bind(input.ai_features)
    .bind(&input.visibility)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Game insert failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not create game.")
    })?;

    sqlx::query(
        "INSERT INTO game_ownerships (user_id, game_id, acquired_via) VALUES ($1,$2,'developer')",
    )
    .bind(user_id)
    .bind(game_id)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Developer game ownership insert failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not create game.")
    })?;

    tx.commit().await.map_err(|err| {
        tracing::error!("Game creation commit failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not create game.")
    })?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": game_id,
            "status": "draft",
            "message": "Game page created. Add a build before publishing."
        })),
    ))
}

async fn update_game(
    Path(game_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<GameInput>,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;
    let input = validate_game(input)?;

    let mut tx = db.begin().await.map_err(|err| {
        tracing::error!("Game update transaction failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not update game.")
    })?;

    let existing = sqlx::query_as::<_, (String, String)>(
        "SELECT game_type, status FROM games
         WHERE id=$1 AND developer_id=$2 AND status <> 'removed'
         FOR UPDATE",
    )
    .bind(game_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Game update ownership lookup failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not update game.")
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Game not found or not owned by you."))?;

    let (old_game_type, status) = existing;

    if old_game_type != input.game_type {
        let has_builds = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM game_builds WHERE game_id=$1)",
        )
        .bind(game_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Game type validation failed: {err}");
            error(StatusCode::INTERNAL_SERVER_ERROR, "Could not update game.")
        })?;

        if has_builds || status == "published" {
            return Err(error(
                StatusCode::CONFLICT,
                "Game type cannot change after builds have been uploaded or the game published.",
            ));
        }
    }

    let browser_builds = if status == "published" {
        sqlx::query_as::<_, (i64, String)>(
            "SELECT id, sha256 FROM game_builds
             WHERE game_id=$1 AND platform='web' AND status='published'",
        )
        .bind(game_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Browser visibility build lookup failed: {err}");
            error(StatusCode::INTERNAL_SERVER_ERROR, "Could not update game.")
        })?
    } else {
        Vec::new()
    };

    sqlx::query(
        r#"
        UPDATE games
        SET title=$3,
            summary=$4,
            description=$5,
            genre=$6,
            game_type=$7,
            ai_content_level=$8,
            ai_features=$9,
            visibility=$10,
            updated_at=NOW()
        WHERE id=$1 AND developer_id=$2
        "#,
    )
    .bind(game_id)
    .bind(user_id)
    .bind(&input.title)
    .bind(&input.summary)
    .bind(&input.description)
    .bind(&input.genre)
    .bind(&input.game_type)
    .bind(&input.ai_content_level)
    .bind(input.ai_features)
    .bind(&input.visibility)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Game update failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not update game.")
    })?;

    // Revoke public access before committing a private visibility change.
    if input.visibility == "private" {
        for (build_id, _) in &browser_builds {
            unpublish_browser_build(game_id, *build_id).await?;
        }
    }

    tx.commit().await.map_err(|err| {
        tracing::error!("Game update commit failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not update game.")
    })?;

    // Enable public browser files only after the database commit.
    if input.visibility != "private" {
        for (build_id, sha256) in &browser_builds {
            mark_browser_build_public(game_id, *build_id, sha256).await?;
        }
    }

    Ok(Json(json!({
        "updated": true,
        "visibility": input.visibility
    })))
}

async fn claim_game(
    Path(game_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    let eligible = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM games
            WHERE id = $1
              AND status = 'published'
              AND visibility = 'public'
        )
        "#,
    )
    .bind(game_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game claim eligibility check failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not claim game.")
    })?;

    if !eligible {
        return Err(error(
            StatusCode::NOT_FOUND,
            "This public game is not available to claim.",
        ));
    }

    sqlx::query(
        r#"
        INSERT INTO game_ownerships (user_id, game_id, acquired_via)
        VALUES ($1, $2, 'free_claim')
        ON CONFLICT (user_id, game_id) DO NOTHING
        "#,
    )
    .bind(user_id)
    .bind(game_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game ownership claim failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not claim game.")
    })?;

    if let Err(err) = refresh_eligible_season_badges(&db, user_id).await {
        tracing::error!("Seasonal badge refresh after game claim failed: {err}");
    }

    Ok(Json(json!({"owned": true, "game_id": game_id})))
}

async fn list_game_builds(
    Path(game_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<GameBuild>>, ApiError> {
    let viewer = optional_user(&db, &headers).await?;

    let builds = sqlx::query_as::<_, GameBuild>(
        r#"
        SELECT b.id, b.version, b.platform, b.original_filename,
               b.file_size, b.sha256, b.status, b.release_notes,
               b.created_at::text AS created_at
        FROM game_builds b
        JOIN games g ON g.id = b.game_id
        WHERE b.game_id = $1
          AND (
              (g.developer_id = $2 AND b.status IN ('uploaded','published'))
              OR (
                  b.status = 'published'
                  AND (
                      (g.status = 'published' AND g.visibility IN ('public','unlisted'))
                      OR EXISTS (
                          SELECT 1 FROM game_ownerships o
                          WHERE o.game_id = g.id AND o.user_id = $2
                      )
                  )
              )
          )
        ORDER BY b.created_at DESC, b.id DESC
        "#,
    )
    .bind(game_id)
    .bind(viewer)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game-build listing failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load game builds.",
        )
    })?;

    Ok(Json(builds))
}

fn valid_game_storage_key(key: &str) -> bool {
    let Some(stem) = key.strip_suffix(".zip") else {
        return false;
    };

    !stem.is_empty()
        && key.len() <= 80
        && stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

async fn download_game_build(
    Path((game_id, build_id)): Path<(i64, i64)>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let viewer = optional_user(&db, &headers).await?;

    let build = sqlx::query_as::<_, (String, String, i64, String, bool)>(
        r#"
        SELECT b.storage_key, b.original_filename, b.file_size, b.platform,
               (g.status = 'published' AND g.visibility = 'public')
                   AS is_public
        FROM game_builds b
        JOIN games g ON g.id = b.game_id
        WHERE b.id = $1 AND b.game_id = $2
          AND (
              (g.developer_id = $3 AND b.status IN ('uploaded','published'))
              OR (
                  b.status = 'published'
                  AND (
                      (g.status = 'published' AND g.visibility IN ('public','unlisted'))
                      OR EXISTS (
                          SELECT 1 FROM game_ownerships o
                          WHERE o.game_id = g.id AND o.user_id = $3
                      )
                  )
              )
          )
        "#,
    )
    .bind(build_id)
    .bind(game_id)
    .bind(viewer)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game-build authorization query failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not authorize download.",
        )
    })?
    .ok_or_else(|| {
        error(
            StatusCode::NOT_FOUND,
            "Game build not found or unavailable.",
        )
    })?;

    let (storage_key, original_filename, file_size, platform, is_public) = build;

    if !valid_game_storage_key(&storage_key) || file_size <= 0 {
        tracing::error!("Invalid game-build storage metadata: {build_id}");
        return Err(error(StatusCode::NOT_FOUND, "Game build is unavailable."));
    }

    let directory = ensure_game_storage().await?;
    let path = directory.join(&storage_key);

    let file = tokio::fs::File::open(&path).await.map_err(|err| {
        tracing::error!("Game-build file open failed: {err}");
        error(StatusCode::NOT_FOUND, "Game build file is unavailable.")
    })?;

    let metadata = file.metadata().await.map_err(|err| {
        tracing::error!("Game-build metadata lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not read game build.",
        )
    })?;

    if !metadata.is_file() || metadata.len() != file_size as u64 {
        tracing::error!("Game-build size mismatch: {build_id}");
        return Err(error(StatusCode::NOT_FOUND, "Game build is unavailable."));
    }

    let safe_filename: String = original_filename
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' '))
        .take(255)
        .collect();

    let extension = safe_filename
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();

    let (filename, content_type) = match platform.as_str() {
        "android" if extension == "apk" => {
            (safe_filename, "application/vnd.android.package-archive")
        }
        "android" if extension == "aab" => (safe_filename, "application/octet-stream"),
        "ios" if extension == "ipa" => (safe_filename, "application/octet-stream"),
        "windows" | "linux" | "macos" | "web" if extension == "zip" => {
            (safe_filename, "application/zip")
        }
        _ => ("game-build.zip".to_owned(), "application/zip"),
    };

    let response = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CONTENT_LENGTH, file_size.to_string())
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{filename}\""),
        )
        .header(
            header::CACHE_CONTROL,
            if is_public {
                "public, max-age=3600"
            } else {
                "private, no-store"
            },
        )
        .header("X-Content-Type-Options", "nosniff")
        .body(Body::from_stream(ReaderStream::new(file)))
        .map_err(|_| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not stream game build.",
            )
        })?;

    Ok(response)
}

async fn list_developer_games(
    Path(username): Path<String>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<Game>>, ApiError> {
    let viewer = optional_user(&db, &headers).await?;

    let sql = format!(
        "{GAME_SELECT}
         WHERE LOWER(u.username) = LOWER($2)
           AND u.email_verified = TRUE
           AND g.status = 'published'
           AND g.visibility = 'public'
         ORDER BY g.published_at DESC NULLS LAST, g.id DESC"
    );

    let games = sqlx::query_as::<_, Game>(&sql)
        .bind(viewer)
        .bind(username.trim())
        .fetch_all(&db)
        .await
        .map_err(|err| {
            tracing::error!("Creator games query failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load creator games.",
            )
        })?;

    Ok(Json(games))
}

async fn list_wishlist(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<Game>>, ApiError> {
    let user_id = require_user(&db, &headers).await?;
    let sql = format!(
        "{GAME_SELECT}
         JOIN games_wishlists w
           ON w.game_id = g.id AND w.user_id = $1
         WHERE g.status = 'published'
           AND g.visibility = 'public'
         ORDER BY w.created_at DESC"
    );

    let games = sqlx::query_as::<_, Game>(&sql)
        .bind(user_id)
        .fetch_all(&db)
        .await
        .map_err(|err| {
            tracing::error!("Game wishlist query failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load your wishlist.",
            )
        })?;

    Ok(Json(games))
}

async fn add_to_wishlist(
    Path(game_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    if game_id <= 0 {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid game."));
    }

    let eligible = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM games g
            WHERE g.id = $1
              AND g.status = 'published'
              AND g.visibility = 'public'
              AND g.developer_id <> $2
              AND NOT EXISTS (
                  SELECT 1 FROM game_ownerships o
                  WHERE o.game_id = g.id AND o.user_id = $2
              )
        )
        "#,
    )
    .bind(game_id)
    .bind(user_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game wishlist eligibility check failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update wishlist.",
        )
    })?;

    if !eligible {
        return Err(error(
            StatusCode::NOT_FOUND,
            "Only published public games you do not own can be wishlisted.",
        ));
    }

    sqlx::query(
        "INSERT INTO games_wishlists (user_id, game_id)
         VALUES ($1, $2)
         ON CONFLICT (user_id, game_id) DO NOTHING",
    )
    .bind(user_id)
    .bind(game_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game wishlist insert failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update wishlist.",
        )
    })?;

    Ok(Json(json!({"wishlisted": true, "game_id": game_id})))
}

async fn remove_from_wishlist(
    Path(game_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    let result = sqlx::query(
        "DELETE FROM games_wishlists
         WHERE user_id = $1 AND game_id = $2",
    )
    .bind(user_id)
    .bind(game_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game wishlist removal failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update wishlist.",
        )
    })?;

    Ok(Json(json!({
        "wishlisted": false,
        "removed": result.rows_affected() > 0,
        "game_id": game_id
    })))
}

pub fn router(db: PgPool) -> Router {
    let season_archive_db = db.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(300));
        loop {
            interval.tick().await;
            if let Err(err) = finalize_expired_game_seasons(&season_archive_db).await {
                tracing::error!("Scheduled game season finalization failed: {:?}", err);
            }
        }
    });

    Router::new()
        .route("/v1/games", get(discover).post(create_game))
        .route("/v1/games/mine", get(list_mine))
        .route("/v1/games/developer/:username", get(list_developer_games))
        .route("/v1/games/library", get(list_library))
        .route("/v1/games/recently-played", get(list_recently_played))
        .route("/v1/games/progression", get(get_my_gamer_progress))
        .route("/v1/games/leaderboard", get(get_gamer_leaderboard))
        .route("/v1/games/seasons/current", get(get_current_game_season))
        .route("/v1/games/seasons/archive", get(list_game_season_archive))
        .route(
            "/v1/games/seasons/archive/:season_id",
            get(get_archived_game_season_leaderboard),
        )
        .route(
            "/v1/games/seasons/leaderboard",
            get(get_game_season_leaderboard),
        )
        .route(
            "/v1/games/achievements",
            get(list_account_game_achievements),
        )
        .route(
            "/v1/games/:game_id/achievements",
            get(list_game_achievements),
        )
        .route(
            "/v1/profiles/:username/games-achievements",
            get(list_profile_game_achievements),
        )
        .route(
            "/v1/profiles/:username/games-season-badges",
            get(list_profile_game_season_badges),
        )
        .route(
            "/v1/profiles/:username/games-progression",
            get(get_profile_gamer_progress),
        )
        .route(
            "/v1/games/:game_id/complete",
            axum::routing::post(mark_game_completed).delete(unmark_game_completed),
        )
        .route(
            "/v1/games/:game_id/play-sessions",
            axum::routing::post(start_play_session),
        )
        .route(
            "/v1/games/play-sessions/:session_id/heartbeat",
            axum::routing::post(heartbeat_play_session),
        )
        .route(
            "/v1/games/play-sessions/:session_id/stop",
            axum::routing::post(stop_play_session),
        )
        .route("/v1/games/wishlist", get(list_wishlist))
        .route(
            "/v1/games/:game_id/wishlist",
            axum::routing::post(add_to_wishlist).delete(remove_from_wishlist),
        )
        .route(
            "/v1/games/:game_id/reviews",
            get(list_game_reviews)
                .post(upsert_game_review)
                .delete(delete_game_review),
        )
        .route(
            "/v1/games/:game_id",
            get(get_game).put(update_game).delete(delete_game),
        )
        .route("/v1/games/:game_id/claim", axum::routing::post(claim_game))
        .route(
            "/v1/games/:game_id/builds",
            get(list_game_builds)
                .post(upload_game_build)
                .layer(DefaultBodyLimit::max(MAX_GAME_BUILD_BYTES + 1024 * 1024)),
        )
        .route(
            "/v1/games/:game_id/builds/:build_id",
            axum::routing::delete(delete_game_build),
        )
        .route(
            "/v1/games/:game_id/builds/:build_id/download",
            get(download_game_build),
        )
        .route(
            "/v1/games/:game_id/publish",
            axum::routing::post(publish_game),
        )
        .with_state(db)
}

const MAX_GAME_BUILD_BYTES: usize = 2 * 1024 * 1024 * 1024;

#[derive(Debug, Serialize, FromRow)]
struct GameBuild {
    id: i64,
    version: String,
    platform: String,
    original_filename: String,
    file_size: i64,
    sha256: String,
    status: String,
    release_notes: String,
    created_at: String,
}

fn game_storage_dir() -> PathBuf {
    std::env::var_os("GAMES_STORAGE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("var/games-private"))
}

async fn ensure_game_storage() -> Result<PathBuf, ApiError> {
    let dir = game_storage_dir();

    tokio::fs::create_dir_all(&dir).await.map_err(|err| {
        tracing::error!("Game storage creation failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Game storage is unavailable.",
        )
    })?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))
            .await
            .map_err(|err| {
                tracing::error!("Game storage permissions failed: {err}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not secure game storage.",
                )
            })?;
    }

    Ok(dir)
}

struct TempGameBuild {
    path: PathBuf,
    file: Option<tokio::fs::File>,
    remove_on_drop: bool,
}

impl TempGameBuild {
    async fn create(dir: &std::path::Path) -> Result<Self, ApiError> {
        let mut random = [0u8; 32];
        OsRng.fill_bytes(&mut random);

        let path = dir.join(format!(
            ".game-upload-{}.part",
            URL_SAFE_NO_PAD.encode(random)
        ));

        let mut options = tokio::fs::OpenOptions::new();
        options.write(true).create_new(true);

        #[cfg(unix)]
        {
            options.mode(0o600);
        }

        let file = options.open(&path).await.map_err(|err| {
            tracing::error!("Game temporary upload creation failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not create game upload.",
            )
        })?;

        Ok(Self {
            path,
            file: Some(file),
            remove_on_drop: true,
        })
    }

    async fn write_chunk(&mut self, chunk: &[u8]) -> Result<(), ApiError> {
        let file = self.file.as_mut().ok_or_else(|| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Game upload is already closed.",
            )
        })?;

        file.write_all(chunk).await.map_err(|err| {
            tracing::error!("Game upload write failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not save game upload.",
            )
        })
    }

    async fn promote(&mut self, dir: &std::path::Path, key: &str) -> Result<PathBuf, ApiError> {
        let mut file = self.file.take().ok_or_else(|| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Game upload is already closed.",
            )
        })?;

        file.flush().await.map_err(|err| {
            tracing::error!("Game upload flush failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not finish game upload.",
            )
        })?;

        file.sync_all().await.map_err(|err| {
            tracing::error!("Game upload sync failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not finish game upload.",
            )
        })?;

        drop(file);

        let destination = dir.join(key);
        tokio::fs::rename(&self.path, &destination)
            .await
            .map_err(|err| {
                tracing::error!("Game upload promotion failed: {err}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not store game build.",
                )
            })?;

        self.remove_on_drop = false;
        Ok(destination)
    }
}

impl Drop for TempGameBuild {
    fn drop(&mut self) {
        if self.remove_on_drop {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

async fn upload_game_build(
    Path(game_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let user_id = require_user(&db, &headers).await?;

    let game_type = sqlx::query_scalar::<_, String>(
        "SELECT game_type FROM games WHERE id=$1 AND developer_id=$2 AND status <> 'removed'",
    )
    .bind(game_id)
    .bind(user_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game build ownership lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not verify game ownership.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Game not found or not owned by you."))?;

    let dir = ensure_game_storage().await?;
    let mut version: Option<String> = None;
    let mut platform: Option<String> = None;
    let mut release_notes = String::new();
    let mut upload: Option<TempGameBuild> = None;
    let mut file_size: usize = 0;
    let mut checksum = Sha256::new();
    let mut prefix = Vec::new();
    let mut original_filename = String::new();

    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid game-build upload."))?
    {
        let name = field.name().unwrap_or("").to_owned();

        match name.as_str() {
            "version" | "platform" | "release_notes" => {
                let value = field
                    .text()
                    .await
                    .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid game-build metadata."))?;

                match name.as_str() {
                    "version" => {
                        if version.replace(value).is_some() {
                            return Err(error(StatusCode::BAD_REQUEST, "Duplicate version field."));
                        }
                    }
                    "platform" => {
                        if platform.replace(value).is_some() {
                            return Err(error(
                                StatusCode::BAD_REQUEST,
                                "Duplicate platform field.",
                            ));
                        }
                    }
                    _ => {
                        if !release_notes.is_empty() {
                            return Err(error(
                                StatusCode::BAD_REQUEST,
                                "Duplicate release-notes field.",
                            ));
                        }
                        release_notes = value;
                    }
                }
            }
            "file" => {
                if upload.is_some() {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "Upload exactly one game package.",
                    ));
                }

                let supplied_name = field.file_name().unwrap_or("").replace('\\', "/");
                let leaf = supplied_name.rsplit('/').next().unwrap_or("");
                let safe_name: String = leaf
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' '))
                    .take(255)
                    .collect();

                original_filename = safe_name.trim().to_owned();
                let supplied_extension = original_filename
                    .rsplit('.')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();

                if !["zip", "apk", "aab", "ipa"].contains(&supplied_extension.as_str()) {
                    return Err(error(
                        StatusCode::BAD_REQUEST,
                        "Supported packages are ZIP, APK, AAB and IPA files.",
                    ));
                }

                let mut temp = TempGameBuild::create(&dir).await?;

                while let Some(chunk) = field
                    .chunk()
                    .await
                    .map_err(|_| error(StatusCode::BAD_REQUEST, "Could not read game build."))?
                {
                    file_size = file_size.checked_add(chunk.len()).ok_or_else(|| {
                        error(StatusCode::PAYLOAD_TOO_LARGE, "Game build is too large.")
                    })?;

                    if file_size > MAX_GAME_BUILD_BYTES {
                        return Err(error(
                            StatusCode::PAYLOAD_TOO_LARGE,
                            "Game build exceeds the 2 GB upload limit.",
                        ));
                    }

                    if prefix.len() < 4 {
                        let needed = 4 - prefix.len();
                        prefix.extend_from_slice(&chunk[..chunk.len().min(needed)]);
                    }

                    checksum.update(&chunk);
                    temp.write_chunk(&chunk).await?;
                }

                upload = Some(temp);
            }
            _ => {
                return Err(error(
                    StatusCode::BAD_REQUEST,
                    "Unexpected game-build field.",
                ));
            }
        }
    }

    let version = version.unwrap_or_default().trim().to_owned();
    let platform = platform.unwrap_or_default().trim().to_owned();

    if version.is_empty() || version.chars().count() > 40 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Version must contain 1–40 characters.",
        ));
    }
    if release_notes.chars().count() > 3000 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Release notes cannot exceed 3,000 characters.",
        ));
    }
    if !["windows", "linux", "macos", "web", "android", "ios"].contains(&platform.as_str()) {
        return Err(error(StatusCode::BAD_REQUEST, "Unsupported game platform."));
    }
    if game_type == "browser" && platform != "web" {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Browser-only games require the web platform.",
        ));
    }

    let package_extension = original_filename
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();

    let extension_matches = match platform.as_str() {
        "windows" | "linux" | "macos" | "web" => package_extension == "zip",
        "android" => ["apk", "aab"].contains(&package_extension.as_str()),
        "ios" => package_extension == "ipa",
        _ => false,
    };

    if !extension_matches {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "The package extension does not match the selected platform.",
        ));
    }

    if file_size == 0 {
        return Err(error(StatusCode::BAD_REQUEST, "The game package is empty."));
    }

    let valid_zip = prefix.starts_with(b"PK\x03\x04")
        || prefix.starts_with(b"PK\x05\x06")
        || prefix.starts_with(b"PK\x07\x08");

    if !valid_zip {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "The upload is not a valid ZIP-based game package.",
        ));
    }

    let file_size_i64 = i64::try_from(file_size)
        .map_err(|_| error(StatusCode::PAYLOAD_TOO_LARGE, "Game build is too large."))?;

    let sha256 = format!("{:x}", checksum.finalize());

    let mut random = [0u8; 32];
    OsRng.fill_bytes(&mut random);
    let storage_key = format!("{}.zip", URL_SAFE_NO_PAD.encode(random));

    let mut upload =
        upload.ok_or_else(|| error(StatusCode::BAD_REQUEST, "A ZIP file is required."))?;

    let final_path = upload.promote(&dir, &storage_key).await?;

    let inserted = sqlx::query_scalar::<_, i64>(
        r#"
        INSERT INTO game_builds (
            game_id, uploaded_by, version, platform, original_filename,
            storage_key, file_size, sha256, release_notes
        )
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)
        RETURNING id
        "#,
    )
    .bind(game_id)
    .bind(user_id)
    .bind(&version)
    .bind(&platform)
    .bind(&original_filename)
    .bind(&storage_key)
    .bind(file_size_i64)
    .bind(&sha256)
    .bind(&release_notes)
    .fetch_one(&db)
    .await;

    let build_id = match inserted {
        Ok(id) => id,
        Err(err) => {
            let _ = tokio::fs::remove_file(&final_path).await;
            tracing::error!("Game build database insert failed: {err}");
            return Err(error(
                StatusCode::CONFLICT,
                "Could not register this build. Check whether this version already exists.",
            ));
        }
    };

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": build_id,
            "version": version,
            "platform": platform,
            "file_size": file_size_i64,
            "sha256": sha256,
            "status": "uploaded"
        })),
    ))
}

fn game_public_dir() -> PathBuf {
    std::env::var_os("GAMES_PUBLIC_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("var/games-public"))
}

async fn extract_browser_build(
    game_id: i64,
    build_id: i64,
    storage_key: &str,
    expected_size: i64,
    expected_sha256: &str,
) -> Result<(), ApiError> {
    if !valid_game_storage_key(storage_key)
        || expected_size <= 0
        || expected_sha256.len() != 64
        || !expected_sha256.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Invalid game-build metadata.",
        ));
    }

    let archive = game_storage_dir().join(storage_key);
    let metadata = tokio::fs::symlink_metadata(&archive).await.map_err(|err| {
        tracing::error!("Browser build archive lookup failed: {err}");
        error(StatusCode::NOT_FOUND, "Browser game build is unavailable.")
    })?;

    if !metadata.file_type().is_file() || metadata.len() != expected_size as u64 {
        return Err(error(
            StatusCode::CONFLICT,
            "Browser build file does not match its registered size.",
        ));
    }

    let public_root = game_public_dir();
    let script =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scripts/publish-game-build.py");

    if !script.is_file() {
        tracing::error!("Browser game publisher script is missing.");
        return Err(error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Browser publisher is unavailable.",
        ));
    }

    let mut command = Command::new("python3");
    command
        .arg(&script)
        .arg("--archive")
        .arg(&archive)
        .arg("--root")
        .arg(&public_root)
        .arg("--game-id")
        .arg(game_id.to_string())
        .arg("--build-id")
        .arg(build_id.to_string())
        .arg("--expected-sha256")
        .arg(expected_sha256)
        .kill_on_drop(true);

    let output = tokio::time::timeout(Duration::from_secs(300), command.output())
        .await
        .map_err(|_| {
            error(
                StatusCode::REQUEST_TIMEOUT,
                "Browser build extraction timed out.",
            )
        })?
        .map_err(|err| {
            tracing::error!("Browser build publisher could not start: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not start browser build publisher.",
            )
        })?;

    if !output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        tracing::warn!(
            "Browser build extraction failed for game {game_id}, build {build_id}: stdout: {}; stderr: {}",
            stdout.chars().take(600).collect::<String>(),
            stderr.chars().take(600).collect::<String>()
        );
        return Err(error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Browser ZIP failed safe extraction. Check its files and try again.",
        ));
    }

    Ok(())
}

async fn mark_browser_build_public(
    game_id: i64,
    build_id: i64,
    expected_sha256: &str,
) -> Result<(), ApiError> {
    let directory = game_public_dir()
        .join(game_id.to_string())
        .join(build_id.to_string());

    let metadata = tokio::fs::symlink_metadata(&directory)
        .await
        .map_err(|err| {
            tracing::error!("Published browser build directory unavailable: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Published browser build is unavailable.",
            )
        })?;

    if !metadata.file_type().is_dir() {
        return Err(error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Invalid browser build directory.",
        ));
    }

    let marker = directory.join(".published");

    match tokio::fs::symlink_metadata(&marker).await {
        Ok(info) => {
            if !info.file_type().is_file() {
                return Err(error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Invalid publication marker.",
                ));
            }

            let value = tokio::fs::read_to_string(&marker).await.map_err(|err| {
                tracing::error!("Browser publication marker read failed: {err}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not verify publication.",
                )
            })?;

            if value.trim() != expected_sha256 {
                return Err(error(
                    StatusCode::CONFLICT,
                    "Publication marker checksum mismatch.",
                ));
            }

            return Ok(());
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => {
            tracing::error!("Browser publication marker lookup failed: {err}");
            return Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify publication.",
            ));
        }
    }

    let mut options = tokio::fs::OpenOptions::new();
    options.write(true).create_new(true);

    #[cfg(unix)]
    {
        options.mode(0o600);
    }

    let mut file = options.open(&marker).await.map_err(|err| {
        tracing::error!("Browser publication marker creation failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not enable browser game.",
        )
    })?;

    use tokio::io::AsyncWriteExt;
    file.write_all(expected_sha256.as_bytes())
        .await
        .map_err(|err| {
            tracing::error!("Browser publication marker write failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not enable browser game.",
            )
        })?;

    file.sync_all().await.map_err(|err| {
        tracing::error!("Browser publication marker sync failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not enable browser game.",
        )
    })?;

    Ok(())
}

async fn unpublish_browser_build(game_id: i64, build_id: i64) -> Result<(), ApiError> {
    let root = game_public_dir();
    let game_dir = root.join(game_id.to_string());
    let build_dir = game_dir.join(build_id.to_string());

    for directory in [&game_dir, &build_dir] {
        match tokio::fs::symlink_metadata(directory).await {
            Ok(info) if info.file_type().is_dir() => {}
            Ok(_) => {
                return Err(error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Invalid published game directory.",
                ));
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Ok(());
            }
            Err(err) => {
                tracing::error!("Game directory lookup failed: {err}");
                return Err(error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not revoke game access.",
                ));
            }
        }
    }

    let marker = build_dir.join(".published");

    match tokio::fs::symlink_metadata(&marker).await {
        Ok(info) if info.file_type().is_file() => {
            tokio::fs::remove_file(&marker).await.map_err(|err| {
                tracing::error!("Game publication marker removal failed: {err}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not revoke public game access.",
                )
            })?;
        }
        Ok(_) => {
            return Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Invalid game publication marker.",
            ));
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => {
            tracing::error!("Game publication marker lookup failed: {err}");
            return Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not revoke public game access.",
            ));
        }
    }

    Ok(())
}

const GAME_DELETE_CONFIRMATION: &str = "i am sure and want to delete it";

fn verify_game_delete_confirmation(body: &Value) -> Result<(), ApiError> {
    if body.get("confirmation").and_then(Value::as_str) == Some(GAME_DELETE_CONFIRMATION) {
        Ok(())
    } else {
        Err(error(
            StatusCode::BAD_REQUEST,
            "The exact deletion confirmation phrase is required.",
        ))
    }
}

async fn remove_managed_file(path: &std::path::Path) -> Result<(), ApiError> {
    match tokio::fs::symlink_metadata(path).await {
        Ok(info) if info.file_type().is_file() => {
            tokio::fs::remove_file(path).await.map_err(|err| {
                tracing::error!("Game file cleanup failed: {err}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not remove game file.",
                )
            })?;
        }
        Ok(_) => {
            return Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Invalid game file.",
            ));
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => {
            tracing::error!("Game file lookup failed: {err}");
            return Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not access game file.",
            ));
        }
    }
    Ok(())
}

async fn remove_managed_dir(path: &std::path::Path) -> Result<(), ApiError> {
    match tokio::fs::symlink_metadata(path).await {
        Ok(info) if info.file_type().is_dir() => {
            tokio::fs::remove_dir_all(path).await.map_err(|err| {
                tracing::error!("Game directory cleanup failed: {err}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not remove game directory.",
                )
            })?;
        }
        Ok(_) => {
            return Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Invalid game directory.",
            ));
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => {
            tracing::error!("Game directory lookup failed: {err}");
            return Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not access game directory.",
            ));
        }
    }
    Ok(())
}

async fn delete_game(
    Path(game_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;
    verify_game_delete_confirmation(&body)?;

    let mut tx = db.begin().await.map_err(|err| {
        tracing::error!("Game deletion transaction failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not delete game.")
    })?;

    sqlx::query_scalar::<_, i64>("SELECT id FROM games WHERE id=$1 AND developer_id=$2 FOR UPDATE")
        .bind(game_id)
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Game deletion ownership lookup failed: {err}");
            error(StatusCode::INTERNAL_SERVER_ERROR, "Could not delete game.")
        })?
        .ok_or_else(|| error(StatusCode::NOT_FOUND, "Game not found or not owned by you."))?;

    let builds = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT id, storage_key, platform FROM game_builds
         WHERE game_id=$1 ORDER BY id FOR UPDATE",
    )
    .bind(game_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Game deletion build lookup failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not delete game.")
    })?;

    for (build_id, _, platform) in &builds {
        if platform == "web" {
            unpublish_browser_build(game_id, *build_id).await?;
        }
    }

    sqlx::query("DELETE FROM games WHERE id=$1 AND developer_id=$2")
        .bind(game_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Game database deletion failed: {err}");
            error(StatusCode::INTERNAL_SERVER_ERROR, "Could not delete game.")
        })?;

    tx.commit().await.map_err(|err| {
        tracing::error!("Game deletion commit failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not delete game.")
    })?;

    let mut cleanup_pending = false;
    for (_, storage_key, _) in &builds {
        if remove_managed_file(&game_storage_dir().join(storage_key))
            .await
            .is_err()
        {
            cleanup_pending = true;
        }
    }
    if remove_managed_dir(&game_public_dir().join(game_id.to_string()))
        .await
        .is_err()
    {
        cleanup_pending = true;
    }

    Ok(Json(json!({
        "deleted": true,
        "builds_deleted": builds.len(),
        "cleanup_pending": cleanup_pending
    })))
}

async fn delete_game_build(
    Path((game_id, build_id)): Path<(i64, i64)>,
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;
    verify_game_delete_confirmation(&body)?;

    let mut tx = db.begin().await.map_err(|err| {
        tracing::error!("Build deletion transaction failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not delete build.")
    })?;

    sqlx::query_scalar::<_, i64>("SELECT id FROM games WHERE id=$1 AND developer_id=$2 FOR UPDATE")
        .bind(game_id)
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Build deletion ownership lookup failed: {err}");
            error(StatusCode::INTERNAL_SERVER_ERROR, "Could not delete build.")
        })?
        .ok_or_else(|| error(StatusCode::NOT_FOUND, "Game not found or not owned by you."))?;

    let (storage_key, platform) = sqlx::query_as::<_, (String, String)>(
        "SELECT storage_key, platform FROM game_builds
         WHERE id=$1 AND game_id=$2 FOR UPDATE",
    )
    .bind(build_id)
    .bind(game_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Build deletion lookup failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not delete build.")
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Build not found."))?;

    if platform == "web" {
        unpublish_browser_build(game_id, build_id).await?;
    }

    sqlx::query("DELETE FROM game_builds WHERE id=$1 AND game_id=$2")
        .bind(build_id)
        .bind(game_id)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Build database deletion failed: {err}");
            error(StatusCode::INTERNAL_SERVER_ERROR, "Could not delete build.")
        })?;

    tx.commit().await.map_err(|err| {
        tracing::error!("Build deletion commit failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not delete build.")
    })?;

    let mut cleanup_pending = false;
    if remove_managed_file(&game_storage_dir().join(&storage_key))
        .await
        .is_err()
    {
        cleanup_pending = true;
    }
    if platform == "web"
        && remove_managed_dir(
            &game_public_dir()
                .join(game_id.to_string())
                .join(build_id.to_string()),
        )
        .await
        .is_err()
    {
        cleanup_pending = true;
    }

    Ok(Json(json!({
        "deleted": true,
        "build_id": build_id,
        "cleanup_pending": cleanup_pending
    })))
}

async fn publish_game(
    Path(game_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    let mut tx = db.begin().await.map_err(|err| {
        tracing::error!("Game publish transaction failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not publish game.")
    })?;

    let game = sqlx::query_as::<_, (String, String)>(
        "SELECT game_type, visibility FROM games
         WHERE id=$1 AND developer_id=$2 AND status <> 'removed'
         FOR UPDATE",
    )
    .bind(game_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Game publish ownership lookup failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not publish game.")
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Game not found or not owned by you."))?;

    let (game_type, visibility) = game;

    let has_build = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM game_builds
            WHERE game_id=$1 AND status IN ('uploaded','published')
              AND (($2='browser' AND platform='web')
                OR ($2='native' AND platform IN ('windows','linux','macos','android','ios','web')))
        )
        "#,
    )
    .bind(game_id)
    .bind(&game_type)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Game publish build check failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not publish game.")
    })?;

    if !has_build {
        return Err(error(
            StatusCode::CONFLICT,
            "Upload at least one compatible game build before publishing.",
        ));
    }

    let browser_builds = sqlx::query_as::<_, (i64, String, String, i64)>(
        r#"
            SELECT id, storage_key, sha256, file_size
            FROM game_builds
            WHERE game_id=$1 AND platform='web'
              AND status IN ('uploaded','published')
            ORDER BY id
            "#,
    )
    .bind(game_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Browser build listing failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load browser builds.",
        )
    })?;

    for (build_id, storage_key, sha256, file_size) in &browser_builds {
        extract_browser_build(game_id, *build_id, storage_key, *file_size, sha256).await?;
    }

    sqlx::query(
        "UPDATE game_builds SET status='published'
         WHERE game_id=$1 AND status='uploaded'",
    )
    .bind(game_id)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Game build publication failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not publish game.")
    })?;

    sqlx::query(
        r#"
        UPDATE games
        SET status='published',
            published_at=COALESCE(published_at,NOW()),
            updated_at=NOW()
        WHERE id=$1 AND developer_id=$2
        "#,
    )
    .bind(game_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Game publication update failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not publish game.")
    })?;

    tx.commit().await.map_err(|err| {
        tracing::error!("Game publication commit failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not publish game.")
    })?;

    if visibility != "private" {
        for (build_id, _, sha256, _) in &browser_builds {
            mark_browser_build_public(game_id, *build_id, sha256).await?;
        }
    }

    Ok(Json(json!({
        "published": true,
        "game_id": game_id,
        "browser_builds": browser_builds.len()
    })))
}
