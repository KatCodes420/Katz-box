use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgPool};
use std::{
    collections::HashMap,
    path::{Path as FsPath, PathBuf},
    sync::Arc,
    sync::OnceLock,
    time::{Duration, Instant},
};
use tokio::{process::Command, sync::Mutex};

use crate::auth::session_user;

type ApiError = (StatusCode, Json<Value>);

#[derive(Debug, Serialize, FromRow)]
struct Broadcast {
    id: i64,
    title: String,
    description: String,
    category: String,
    status: String,
    viewer_count: i64,
    hype_score: i64,
    username: String,
    created_at: String,
    scheduled_at: Option<String>,
    started_at: Option<String>,
    ended_at: Option<String>,
}

#[derive(Deserialize)]
struct CreateBroadcast {
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default = "default_live_category")]
    category: String,
    #[serde(default)]
    scheduled_at: Option<String>,
}

#[derive(Deserialize)]
struct RescheduleBroadcast {
    scheduled_at: String,
}

fn default_live_category() -> String {
    "Other".to_owned()
}

fn error(status: StatusCode, message: &str) -> ApiError {
    (status, Json(json!({ "error": message })))
}

async fn require_user(db: &PgPool, headers: &HeaderMap) -> Result<(i64, String), ApiError> {
    match session_user(db, headers).await {
        Ok(Some(user)) => Ok(user),
        Ok(None) => Err(error(
            StatusCode::UNAUTHORIZED,
            "Sign in to manage livestreams.",
        )),
        Err(err) => {
            tracing::error!("Livestream session lookup failed: {err}");
            Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify your login session.",
            ))
        }
    }
}

fn new_recording_source_key() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    format!("live_{}.mp4", URL_SAFE_NO_PAD.encode(bytes))
}

fn new_stream_key() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    format!("kz_live_{}", URL_SAFE_NO_PAD.encode(bytes))
}

fn hash_stream_key(key: &str) -> String {
    let digest = Sha256::digest(key.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn ingest_url() -> String {
    let base =
        std::env::var("MEDIAMTX_RTMP_URL").unwrap_or_else(|_| "rtmp://127.0.0.1:1935".to_owned());
    format!("{}/live", base.trim_end_matches('/'))
}

fn obs_stream_key(broadcast_id: i64, key: &str) -> String {
    format!("{broadcast_id}?user=katzbox&pass={key}")
}

async fn create_broadcast(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<CreateBroadcast>,
) -> Result<impl IntoResponse, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    let title = input.title.trim();
    let description = input.description.trim();

    if title.is_empty() || title.chars().count() > 160 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Title must contain between 1 and 160 characters.",
        ));
    }

    if description.chars().count() > 3000 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Description cannot exceed 3000 characters.",
        ));
    }

    let category = input.category.trim();
    if !matches!(
        category,
        "Gaming"
            | "Just Chatting"
            | "Music"
            | "Art"
            | "Education"
            | "Technology"
            | "Sports"
            | "IRL"
            | "Other"
    ) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Choose a valid broadcast category.",
        ));
    }

    let scheduled_at = input
        .scheduled_at
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());

    if let Some(value) = scheduled_at {
        let valid = sqlx::query_scalar::<_, bool>(
            "SELECT $1::timestamptz > NOW() + INTERVAL '1 minute'
             AND $1::timestamptz <= NOW() + INTERVAL '365 days'",
        )
        .bind(value)
        .fetch_one(&db)
        .await
        .map_err(|err| {
            tracing::warn!("Livestream schedule validation failed: {err}");
            error(
                StatusCode::BAD_REQUEST,
                "Scheduled time must be a valid future ISO 8601 date and time.",
            )
        })?;

        if !valid {
            return Err(error(
                StatusCode::BAD_REQUEST,
                "Choose a start time at least one minute from now and within one year.",
            ));
        }
    }

    let stream_key = new_stream_key();
    let key_hash = hash_stream_key(&stream_key);

    let result = sqlx::query_as::<_, (i64, String)>(
        r#"
        INSERT INTO live_broadcasts
            (user_id, title, description, stream_key_hash, category, status, scheduled_at)
        VALUES (
            $1, $2, $3, $4, $5,
            CASE WHEN $6::timestamptz IS NULL THEN 'created' ELSE 'scheduled' END,
            $6::timestamptz
        )
        RETURNING id, status
        "#,
    )
    .bind(user_id)
    .bind(title)
    .bind(description)
    .bind(&key_hash)
    .bind(category)
    .bind(scheduled_at)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Livestream creation failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not create your broadcast.",
        )
    })?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": result.0,
            "title": title,
            "description": description,
            "category": category,
            "status": result.1,
            "scheduled_at": scheduled_at,
            "stream_key": obs_stream_key(result.0, &stream_key),
            "stream_url": ingest_url(),
            "message": "Save this stream key securely. It will not be shown again."
        })),
    ))
}

const BROADCAST_COLUMNS: &str = r#"
    b.id,
    b.title,
    b.description,
    b.category,
    b.status,
    b.viewer_count,
    (
        SELECT COUNT(*)::bigint
        FROM live_hype_events h
        WHERE h.broadcast_id = b.id
          AND h.created_at > NOW() - INTERVAL '5 minutes'
    ) AS hype_score,
    u.username,
    b.created_at::text AS created_at,
    b.scheduled_at::text AS scheduled_at,
    b.started_at::text AS started_at,
    b.ended_at::text AS ended_at
"#;

async fn list_mine(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<Broadcast>>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    let query = format!(
        "SELECT {BROADCAST_COLUMNS}
         FROM live_broadcasts b
         JOIN users u ON u.id = b.user_id
         WHERE b.user_id = $1
         ORDER BY b.created_at DESC, b.id DESC
         LIMIT 100"
    );

    let broadcasts = sqlx::query_as::<_, Broadcast>(&query)
        .bind(user_id)
        .fetch_all(&db)
        .await
        .map_err(|err| {
            tracing::error!("Livestream list failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load your broadcasts.",
            )
        })?;

    Ok(Json(broadcasts))
}

async fn list_live(State(db): State<PgPool>) -> Result<Json<Vec<Broadcast>>, ApiError> {
    let query = format!(
        "SELECT {BROADCAST_COLUMNS}
         FROM live_broadcasts b
         JOIN users u ON u.id = b.user_id
         WHERE b.status = 'live'
         ORDER BY hype_score DESC,
                  b.viewer_count DESC,
                  b.started_at DESC NULLS LAST,
                  b.id DESC
         LIMIT 100"
    );

    let broadcasts = sqlx::query_as::<_, Broadcast>(&query)
        .fetch_all(&db)
        .await
        .map_err(|err| {
            tracing::error!("Live discovery query failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load live broadcasts.",
            )
        })?;

    Ok(Json(broadcasts))
}

#[derive(Deserialize)]
struct LiveDiscoveryParams {
    q: Option<String>,
    category: Option<String>,
    sort: Option<String>,
    page: Option<i64>,
    per_page: Option<i64>,
}

async fn discover_live(
    State(db): State<PgPool>,
    Query(params): Query<LiveDiscoveryParams>,
) -> Result<Json<Value>, ApiError> {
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

    let category = params
        .category
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());

    if category.is_some_and(|value| {
        !matches!(
            value,
            "Gaming"
                | "Just Chatting"
                | "Music"
                | "Art"
                | "Education"
                | "Technology"
                | "Sports"
                | "IRL"
                | "Other"
        )
    }) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Invalid broadcast category.",
        ));
    }

    let sort = params.sort.as_deref().unwrap_or("trending");
    let order_by = match sort {
        "trending" => {
            "hype_score DESC, b.viewer_count DESC, b.started_at DESC NULLS LAST, b.id DESC"
        }
        "viewers" => "b.viewer_count DESC, b.started_at DESC NULLS LAST, b.id DESC",
        "newest" => "b.started_at DESC NULLS LAST, b.id DESC",
        _ => {
            return Err(error(
                StatusCode::BAD_REQUEST,
                "Sort must be trending, viewers, or newest.",
            ))
        }
    };

    let page = params.page.unwrap_or(1);
    let per_page = params.per_page.unwrap_or(12);

    if page < 1 || !(1..=50).contains(&per_page) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Page must be positive and results per page must be between 1 and 50.",
        ));
    }

    let total = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COUNT(*)::bigint
        FROM live_broadcasts b
        JOIN users u ON u.id = b.user_id
        WHERE b.status = 'live'
          AND ($1::text IS NULL OR b.category = $1)
          AND (
              $2::text IS NULL
              OR b.title ILIKE '%' || $2 || '%'
              OR b.description ILIKE '%' || $2 || '%'
              OR u.username ILIKE '%' || $2 || '%'
          )
        "#,
    )
    .bind(category)
    .bind(query)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Live discovery count failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not search live broadcasts.",
        )
    })?;

    let offset = page.saturating_sub(1).saturating_mul(per_page);
    let sql = format!(
        "SELECT {BROADCAST_COLUMNS}
         FROM live_broadcasts b
         JOIN users u ON u.id = b.user_id
         WHERE b.status = 'live'
           AND ($1::text IS NULL OR b.category = $1)
           AND (
               $2::text IS NULL
               OR b.title ILIKE '%' || $2 || '%'
               OR b.description ILIKE '%' || $2 || '%'
               OR u.username ILIKE '%' || $2 || '%'
           )
         ORDER BY {order_by}
         LIMIT $3 OFFSET $4"
    );

    let items = sqlx::query_as::<_, Broadcast>(&sql)
        .bind(category)
        .bind(query)
        .bind(per_page)
        .bind(offset)
        .fetch_all(&db)
        .await
        .map_err(|err| {
            tracing::error!("Live discovery query failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not search live broadcasts.",
            )
        })?;

    let pages = total.saturating_add(per_page - 1) / per_page;

    Ok(Json(json!({
        "items": items,
        "page": page,
        "per_page": per_page,
        "total": total,
        "pages": pages,
        "sort": sort
    })))
}

async fn list_upcoming(State(db): State<PgPool>) -> Result<Json<Vec<Broadcast>>, ApiError> {
    let query = format!(
        "SELECT {BROADCAST_COLUMNS}
         FROM live_broadcasts b
         JOIN users u ON u.id = b.user_id
         WHERE b.status = 'scheduled'
           AND b.scheduled_at > NOW()
         ORDER BY b.scheduled_at ASC, b.id ASC
         LIMIT 100"
    );

    let broadcasts = sqlx::query_as::<_, Broadcast>(&query)
        .fetch_all(&db)
        .await
        .map_err(|err| {
            tracing::error!("Upcoming livestream query failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load upcoming broadcasts.",
            )
        })?;

    Ok(Json(broadcasts))
}

async fn get_broadcast(
    State(db): State<PgPool>,
    Path(broadcast_id): Path<i64>,
) -> Result<Json<Broadcast>, ApiError> {
    let query = format!(
        "SELECT {BROADCAST_COLUMNS}
         FROM live_broadcasts b
         JOIN users u ON u.id = b.user_id
         WHERE b.id = $1 AND b.status = 'live'"
    );

    let broadcast = sqlx::query_as::<_, Broadcast>(&query)
        .bind(broadcast_id)
        .fetch_optional(&db)
        .await
        .map_err(|err| {
            tracing::error!("Live broadcast lookup failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load this broadcast.",
            )
        })?;

    broadcast
        .map(Json)
        .ok_or_else(|| error(StatusCode::NOT_FOUND, "Live broadcast not found."))
}

async fn end_broadcast(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Path(broadcast_id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    let result = sqlx::query(
        r#"
        UPDATE live_broadcasts
        SET status = 'ended',
            ended_at = COALESCE(ended_at, NOW()),
            updated_at = NOW()
        WHERE id = $1 AND user_id = $2
          AND status IN ('created', 'live')
        "#,
    )
    .bind(broadcast_id)
    .bind(user_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Ending livestream failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not end this broadcast.",
        )
    })?;

    if result.rows_affected() == 0 {
        return Err(error(
            StatusCode::NOT_FOUND,
            "Broadcast not found or already ended.",
        ));
    }

    Ok(Json(json!({
        "id": broadcast_id,
        "status": "ended"
    })))
}

async fn reschedule_broadcast(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Path(broadcast_id): Path<i64>,
    Json(input): Json<RescheduleBroadcast>,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;
    let scheduled_at = input.scheduled_at.trim();

    let valid = sqlx::query_scalar::<_, bool>(
        "SELECT $1::timestamptz > NOW() + INTERVAL '1 minute'
         AND $1::timestamptz <= NOW() + INTERVAL '365 days'",
    )
    .bind(scheduled_at)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::warn!("Livestream reschedule validation failed: {err}");
        error(
            StatusCode::BAD_REQUEST,
            "Scheduled time must be a valid future ISO 8601 date and time.",
        )
    })?;

    if !valid {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Choose a start time at least one minute from now and within one year.",
        ));
    }

    let mut tx = db.begin().await.map_err(|err| {
        tracing::error!("Starting livestream reschedule transaction failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not reschedule this broadcast.",
        )
    })?;

    let existing = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM live_broadcasts
         WHERE id = $1 AND user_id = $2 AND status = 'scheduled'
         FOR UPDATE",
    )
    .bind(broadcast_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Locking scheduled broadcast failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not reschedule this broadcast.",
        )
    })?;

    if existing.is_none() {
        return Err(error(
            StatusCode::NOT_FOUND,
            "Scheduled broadcast not found.",
        ));
    }

    let (_, saved_schedule) = sqlx::query_as::<_, (i64, String)>(
        "UPDATE live_broadcasts
         SET scheduled_at = $1::timestamptz, updated_at = NOW()
         WHERE id = $2 AND user_id = $3 AND status = 'scheduled'
         RETURNING id, scheduled_at::text",
    )
    .bind(scheduled_at)
    .bind(broadcast_id)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Updating livestream schedule failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not reschedule this broadcast.",
        )
    })?;

    sqlx::query(
        "UPDATE live_broadcast_reminders
         SET reminder_sent_at = NULL
         WHERE broadcast_id = $1",
    )
    .bind(broadcast_id)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Resetting livestream reminder delivery failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update viewer reminders.",
        )
    })?;

    sqlx::query(
        "INSERT INTO notifications (recipient_id, actor_id, kind, live_broadcast_id)
         SELECT r.user_id, b.user_id, 'live_rescheduled', b.id
         FROM live_broadcast_reminders r
         JOIN live_broadcasts b ON b.id = r.broadcast_id
         WHERE b.id = $1",
    )
    .bind(broadcast_id)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Creating livestream reschedule notifications failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not notify viewers.",
        )
    })?;

    tx.commit().await.map_err(|err| {
        tracing::error!("Committing livestream reschedule failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not reschedule this broadcast.",
        )
    })?;

    Ok(Json(json!({
        "id": broadcast_id,
        "status": "scheduled",
        "scheduled_at": saved_schedule
    })))
}

async fn cancel_scheduled_broadcast(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Path(broadcast_id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    let mut tx = db.begin().await.map_err(|err| {
        tracing::error!("Starting livestream cancellation transaction failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not cancel this broadcast.",
        )
    })?;

    let existing = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM live_broadcasts
         WHERE id = $1 AND user_id = $2 AND status = 'scheduled'
         FOR UPDATE",
    )
    .bind(broadcast_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Locking scheduled broadcast for cancellation failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not cancel this broadcast.",
        )
    })?;

    if existing.is_none() {
        return Err(error(
            StatusCode::NOT_FOUND,
            "Scheduled broadcast not found.",
        ));
    }

    sqlx::query(
        "UPDATE live_broadcasts
         SET status = 'cancelled', updated_at = NOW()
         WHERE id = $1 AND user_id = $2 AND status = 'scheduled'",
    )
    .bind(broadcast_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Cancelling scheduled broadcast failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not cancel this broadcast.",
        )
    })?;

    sqlx::query(
        "INSERT INTO notifications (recipient_id, actor_id, kind, live_broadcast_id)
         SELECT r.user_id, b.user_id, 'live_cancelled', b.id
         FROM live_broadcast_reminders r
         JOIN live_broadcasts b ON b.id = r.broadcast_id
         WHERE b.id = $1",
    )
    .bind(broadcast_id)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Creating livestream cancellation notifications failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not notify viewers.",
        )
    })?;

    sqlx::query("DELETE FROM live_broadcast_reminders WHERE broadcast_id = $1")
        .bind(broadcast_id)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Removing cancelled livestream reminders failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not update viewer reminders.",
            )
        })?;

    tx.commit().await.map_err(|err| {
        tracing::error!("Committing livestream cancellation failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not cancel this broadcast.",
        )
    })?;

    Ok(Json(json!({
        "id": broadcast_id,
        "status": "cancelled"
    })))
}

async fn list_my_live_reminders(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    let ids = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT r.broadcast_id
        FROM live_broadcast_reminders r
        JOIN live_broadcasts b ON b.id = r.broadcast_id
        WHERE r.user_id = $1
          AND b.status = 'scheduled'
          AND b.scheduled_at > NOW()
        ORDER BY b.scheduled_at
        "#,
    )
    .bind(user_id)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Live reminder list failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load reminders.",
        )
    })?;

    Ok(Json(json!({ "broadcast_ids": ids })))
}

async fn subscribe_live_reminder(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Path(broadcast_id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    let owner_id = sqlx::query_scalar::<_, i64>(
        "SELECT user_id FROM live_broadcasts
         WHERE id = $1 AND status = 'scheduled' AND scheduled_at > NOW()",
    )
    .bind(broadcast_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Reminder broadcast lookup failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not set reminder.")
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Upcoming broadcast not found."))?;

    if owner_id == user_id {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "You cannot set a reminder for your own broadcast.",
        ));
    }

    let inserted = sqlx::query(
        r#"
        INSERT INTO live_broadcast_reminders (broadcast_id, user_id)
        SELECT $1, $2
        WHERE EXISTS (
            SELECT 1 FROM live_broadcasts
            WHERE id = $1 AND status = 'scheduled' AND scheduled_at > NOW()
        )
        ON CONFLICT (broadcast_id, user_id) DO NOTHING
        "#,
    )
    .bind(broadcast_id)
    .bind(user_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Reminder subscription failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not set reminder.")
    })?;

    let subscribed = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (
            SELECT 1 FROM live_broadcast_reminders
            WHERE broadcast_id = $1 AND user_id = $2
        )",
    )
    .bind(broadcast_id)
    .bind(user_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Reminder confirmation failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not confirm reminder.",
        )
    })?;

    if !subscribed {
        return Err(error(
            StatusCode::CONFLICT,
            "This broadcast is no longer upcoming.",
        ));
    }

    Ok(Json(json!({
        "broadcast_id": broadcast_id,
        "reminded": true,
        "already_subscribed": inserted.rows_affected() == 0
    })))
}

async fn unsubscribe_live_reminder(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Path(broadcast_id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    sqlx::query(
        "DELETE FROM live_broadcast_reminders
         WHERE broadcast_id = $1 AND user_id = $2",
    )
    .bind(broadcast_id)
    .bind(user_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Reminder unsubscribe failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not remove reminder.",
        )
    })?;

    Ok(Json(json!({
        "broadcast_id": broadcast_id,
        "reminded": false
    })))
}

async fn deliver_due_live_notifications(db: &PgPool, upcoming: bool) -> Result<u64, sqlx::Error> {
    let mut tx = db.begin().await?;

    let query = if upcoming {
        r#"
        SELECT r.broadcast_id, r.user_id, b.user_id AS actor_id
        FROM live_broadcast_reminders r
        JOIN live_broadcasts b ON b.id = r.broadcast_id
        WHERE b.status = 'scheduled'
          AND b.scheduled_at > NOW()
          AND b.scheduled_at <= NOW() + INTERVAL '10 minutes'
          AND r.reminder_sent_at IS NULL
        ORDER BY b.scheduled_at, r.user_id
        LIMIT 200
        FOR UPDATE OF r SKIP LOCKED
        "#
    } else {
        r#"
        SELECT r.broadcast_id, r.user_id, b.user_id AS actor_id
        FROM live_broadcast_reminders r
        JOIN live_broadcasts b ON b.id = r.broadcast_id
        WHERE b.status = 'live'
          AND r.live_notified_at IS NULL
        ORDER BY r.broadcast_id, r.user_id
        LIMIT 200
        FOR UPDATE OF r SKIP LOCKED
        "#
    };

    let due = sqlx::query_as::<_, (i64, i64, i64)>(query)
        .fetch_all(&mut *tx)
        .await?;

    for (broadcast_id, user_id, actor_id) in &due {
        let kind = if upcoming {
            "live_reminder"
        } else {
            "live_now"
        };

        sqlx::query(
            r#"
            INSERT INTO notifications
                (recipient_id, actor_id, kind, live_broadcast_id)
            VALUES ($1, $2, $3, $4)
            "#,
        )
        .bind(user_id)
        .bind(actor_id)
        .bind(kind)
        .bind(broadcast_id)
        .execute(&mut *tx)
        .await?;

        let update = if upcoming {
            "UPDATE live_broadcast_reminders
             SET reminder_sent_at = NOW()
             WHERE broadcast_id = $1 AND user_id = $2
               AND reminder_sent_at IS NULL"
        } else {
            "UPDATE live_broadcast_reminders
             SET live_notified_at = NOW()
             WHERE broadcast_id = $1 AND user_id = $2
               AND live_notified_at IS NULL"
        };

        sqlx::query(update)
            .bind(broadcast_id)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;
    Ok(due.len() as u64)
}

async fn deliver_live_reminder_notifications(db: &PgPool) {
    for upcoming in [true, false] {
        match deliver_due_live_notifications(db, upcoming).await {
            Ok(count) if count > 0 => {
                let label = if upcoming {
                    "upcoming reminders"
                } else {
                    "live notifications"
                };
                tracing::info!("Delivered {count} livestream {label}");
            }
            Ok(_) => {}
            Err(err) => {
                tracing::error!("Livestream notification delivery failed: {err}");
            }
        }
    }
}

async fn start_scheduled_broadcast(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Path(broadcast_id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    let result = sqlx::query(
        r#"
        UPDATE live_broadcasts
        SET status = 'created',
            scheduled_at = NULL,
            updated_at = NOW()
        WHERE id = $1 AND user_id = $2 AND status = 'scheduled'
        "#,
    )
    .bind(broadcast_id)
    .bind(user_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Starting scheduled livestream failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not start this scheduled broadcast.",
        )
    })?;

    if result.rows_affected() == 0 {
        return Err(error(
            StatusCode::NOT_FOUND,
            "Scheduled broadcast not found.",
        ));
    }

    Ok(Json(json!({
        "id": broadcast_id,
        "status": "created",
        "message": "Broadcast is ready for RTMP publishing."
    })))
}

async fn rotate_stream_key(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Path(broadcast_id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let (user_id, _) = require_user(&db, &headers).await?;

    let stream_key = new_stream_key();
    let key_hash = hash_stream_key(&stream_key);

    let result = sqlx::query(
        r#"
        UPDATE live_broadcasts
        SET stream_key_hash = $1,
            updated_at = NOW()
        WHERE id = $2 AND user_id = $3
          AND status IN ('created', 'scheduled', 'live')
        "#,
    )
    .bind(&key_hash)
    .bind(broadcast_id)
    .bind(user_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Stream-key rotation failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not rotate this stream key.",
        )
    })?;

    if result.rows_affected() == 0 {
        return Err(error(
            StatusCode::NOT_FOUND,
            "Broadcast not found or already ended.",
        ));
    }

    Ok(Json(json!({
        "id": broadcast_id,
        "stream_key": obs_stream_key(broadcast_id, &stream_key),
        "stream_url": ingest_url(),
        "message": "The previous stream key is no longer valid. Save this new key securely."
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MediaMtxAuthRequest {
    #[serde(default)]
    action: String,
    #[serde(default)]
    protocol: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    user: String,
    #[serde(default)]
    password: String,
}

async fn mediamtx_auth(
    State(db): State<PgPool>,
    Json(input): Json<MediaMtxAuthRequest>,
) -> StatusCode {
    // Only accept paths belonging to a Katz-box broadcast.
    let path = input.path.trim_start_matches('/');
    let Some(id_text) = path.strip_prefix("live/") else {
        return StatusCode::UNAUTHORIZED;
    };

    let id_text = id_text.split('/').next().unwrap_or("");
    let Ok(broadcast_id) = id_text.parse::<i64>() else {
        return StatusCode::UNAUTHORIZED;
    };

    let base_path = format!("live/{broadcast_id}");
    let rendition_path = format!("live/{broadcast_id}/480p");
    let internal_secret = std::env::var("KATZBOX_MEDIAMTX_TRANSCODER_SECRET").unwrap_or_default();

    let is_live = || async {
        sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (SELECT 1 FROM live_broadcasts WHERE id = $1 AND status = 'live')",
        )
        .bind(broadcast_id)
        .fetch_one(&db)
        .await
        .unwrap_or(false)
    };

    let internal_auth = !internal_secret.is_empty()
        && input.user == "katzbox-transcoder"
        && input.password == internal_secret;

    let allowed = match input.action.as_str() {
        "publish"
            if input.protocol == "rtmp"
                && input.user == "katzbox"
                && !input.password.is_empty()
                && path == base_path =>
        {
            let key_hash = hash_stream_key(&input.password);
            sqlx::query_scalar::<_, bool>(
                r#"
                SELECT EXISTS (
                    SELECT 1 FROM live_broadcasts
                    WHERE id = $1 AND stream_key_hash = $2
                      AND status IN ('created', 'live')
                )
                "#,
            )
            .bind(broadcast_id)
            .bind(key_hash)
            .fetch_one(&db)
            .await
            .unwrap_or(false)
        }
        "publish" if input.protocol == "rtmp" && internal_auth && path == rendition_path => {
            is_live().await
        }
        "read" | "playback" if input.protocol == "hls" => is_live().await,
        "read" if input.protocol == "rtsp" && internal_auth && path == base_path => is_live().await,
        _ => false,
    };

    if allowed {
        StatusCode::OK
    } else {
        StatusCode::UNAUTHORIZED
    }
}

#[derive(Deserialize)]
struct MediaMtxLifecycleRequest {
    event: String,
    path: String,
}

async fn mediamtx_lifecycle(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<MediaMtxLifecycleRequest>,
) -> StatusCode {
    let Some(secret) = std::env::var("KATZBOX_MEDIAMTX_HOOK_SECRET").ok() else {
        return StatusCode::SERVICE_UNAVAILABLE;
    };

    let expected = format!("Bearer {secret}");
    let supplied = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    if supplied != expected {
        return StatusCode::UNAUTHORIZED;
    }

    let Some(id) = input.path.strip_prefix("live/") else {
        return StatusCode::BAD_REQUEST;
    };

    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return StatusCode::BAD_REQUEST;
    }

    let Ok(broadcast_id) = id.parse::<i64>() else {
        return StatusCode::BAD_REQUEST;
    };

    let result = match input.event.as_str() {
        "ready" => {
            sqlx::query(
                r#"
                UPDATE live_broadcasts
                SET status = 'live',
                    started_at = COALESCE(started_at, NOW()),
                    ended_at = NULL,
                    updated_at = NOW()
                WHERE id = $1 AND status IN ('created', 'live')
                "#,
            )
            .bind(broadcast_id)
            .execute(&db)
            .await
        }
        "ended" => {
            sqlx::query(
                r#"
                UPDATE live_broadcasts
                SET status = 'created',
                    ended_at = NULL,
                    updated_at = NOW()
                WHERE id = $1 AND status = 'live'
                "#,
            )
            .bind(broadcast_id)
            .execute(&db)
            .await
        }
        _ => return StatusCode::BAD_REQUEST,
    };

    match result {
        Ok(_) => StatusCode::NO_CONTENT,
        Err(err) => {
            tracing::error!("MediaMTX lifecycle update failed: {err}");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

#[derive(Deserialize)]
struct MediaMtxRecordingRequest {
    path: String,
    segment_path: String,
    duration_seconds: f64,
}

fn recording_storage_dir() -> PathBuf {
    std::env::var_os("VIDEO_STORAGE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("var/video-private"))
}

async fn inspect_recording_segment(path: &FsPath) -> Result<(i64, i32, i32), String> {
    let output = tokio::time::timeout(
        Duration::from_secs(60),
        Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-show_entries",
                "format=duration:stream=codec_type,width,height",
                "-of",
                "json",
            ])
            .arg(path)
            .kill_on_drop(true)
            .output(),
    )
    .await
    .map_err(|_| "Recording inspection timed out".to_owned())?
    .map_err(|err| format!("Could not start ffprobe: {err}"))?;

    if !output.status.success() {
        return Err("Could not inspect completed recording".to_owned());
    }

    let document: Value = serde_json::from_slice(&output.stdout)
        .map_err(|err| format!("Invalid recording metadata: {err}"))?;

    let duration = document["format"]["duration"]
        .as_str()
        .and_then(|value| value.parse::<f64>().ok())
        .or_else(|| document["format"]["duration"].as_f64())
        .filter(|value| value.is_finite() && *value > 0.0 && *value <= 7200.0)
        .ok_or_else(|| "Recording duration is outside the supported two-hour limit".to_owned())?;

    let streams = document["streams"]
        .as_array()
        .ok_or_else(|| "Recording has no media streams".to_owned())?;

    let video = streams
        .iter()
        .find(|stream| stream["codec_type"].as_str() == Some("video"))
        .ok_or_else(|| "Recording does not contain a video stream".to_owned())?;

    let width = video["width"]
        .as_i64()
        .and_then(|value| i32::try_from(value).ok())
        .filter(|value| *value > 0 && *value <= 20000)
        .ok_or_else(|| "Invalid recording width".to_owned())?;

    let height = video["height"]
        .as_i64()
        .and_then(|value| i32::try_from(value).ok())
        .filter(|value| *value > 0 && *value <= 20000)
        .ok_or_else(|| "Invalid recording height".to_owned())?;

    Ok(((duration * 1000.0).round() as i64, width, height))
}

async fn mediamtx_recording_segment(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<MediaMtxRecordingRequest>,
) -> StatusCode {
    let Some(secret) = std::env::var("KATZBOX_MEDIAMTX_HOOK_SECRET").ok() else {
        return StatusCode::SERVICE_UNAVAILABLE;
    };

    let expected = format!("Bearer {secret}");
    let supplied = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");

    if supplied != expected {
        return StatusCode::UNAUTHORIZED;
    }

    let Some(id_text) = input.path.strip_prefix("live/") else {
        return StatusCode::BAD_REQUEST;
    };

    if id_text.is_empty() || !id_text.bytes().all(|byte| byte.is_ascii_digit()) {
        return StatusCode::BAD_REQUEST;
    }

    let Ok(broadcast_id) = id_text.parse::<i64>() else {
        return StatusCode::BAD_REQUEST;
    };

    if !input.duration_seconds.is_finite()
        || input.duration_seconds <= 0.0
        || input.duration_seconds > 7200.0
    {
        return StatusCode::BAD_REQUEST;
    }

    // Only accept completed MP4 files inside this broadcast's recording folder.
    let root = match tokio::fs::canonicalize(recording_storage_dir()).await {
        Ok(path) => path,
        Err(err) => {
            tracing::error!("Recording storage is unavailable: {err}");
            return StatusCode::SERVICE_UNAVAILABLE;
        }
    };

    let supplied_path = PathBuf::from(&input.segment_path);

    let filename = match supplied_path.file_name().and_then(|value| value.to_str()) {
        Some(value)
            if !value.is_empty()
                && value.bytes().all(|byte| {
                    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.')
                })
                && supplied_path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("mp4")) =>
        {
            value
        }
        _ => return StatusCode::BAD_REQUEST,
    };

    let expected_directory = root
        .join("live-recordings")
        .join("live")
        .join(broadcast_id.to_string());

    let expected_directory = match tokio::fs::canonicalize(&expected_directory).await {
        Ok(path) => path,
        Err(_) => return StatusCode::BAD_REQUEST,
    };

    let supplied_parent = match supplied_path.parent() {
        Some(path) => path,
        None => return StatusCode::BAD_REQUEST,
    };

    let supplied_parent = match tokio::fs::canonicalize(supplied_parent).await {
        Ok(path) => path,
        Err(_) => return StatusCode::BAD_REQUEST,
    };

    if supplied_parent != expected_directory {
        return StatusCode::BAD_REQUEST;
    }

    let expected_segment_path = expected_directory.join(filename);

    let relative_path = match expected_segment_path.strip_prefix(&root) {
        Ok(path) => path,
        Err(_) => return StatusCode::BAD_REQUEST,
    };

    let segment_path_key = relative_path.to_string_lossy().replace('\\', "/");

    // A previous callback may already have moved the completed segment.
    // Check the database before trying to open the original file again.
    let previously_registered = match sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM live_recording_segments WHERE segment_path=$1)",
    )
    .bind(&segment_path_key)
    .fetch_one(&db)
    .await
    {
        Ok(value) => value,
        Err(err) => {
            tracing::error!("Could not check previous recording callback: {err}");
            return StatusCode::INTERNAL_SERVER_ERROR;
        }
    };

    if previously_registered {
        return StatusCode::NO_CONTENT;
    }

    let segment_path = match tokio::fs::canonicalize(&expected_segment_path).await {
        Ok(path) => path,
        Err(err) => {
            tracing::warn!("Completed recording file is unavailable: {err}");
            return StatusCode::NOT_FOUND;
        }
    };

    if segment_path.parent() != Some(expected_directory.as_path()) {
        return StatusCode::BAD_REQUEST;
    }

    let metadata = match tokio::fs::metadata(&segment_path).await {
        Ok(metadata) if metadata.is_file() && metadata.len() > 0 => metadata,
        _ => return StatusCode::BAD_REQUEST,
    };

    let source_bytes = match i64::try_from(metadata.len()) {
        Ok(value) => value,
        Err(_) => return StatusCode::BAD_REQUEST,
    };

    let (duration_ms, width, height) = match inspect_recording_segment(&segment_path).await {
        Ok(result) => result,
        Err(err) => {
            tracing::warn!("Recording validation failed for broadcast {broadcast_id}: {err}");
            return StatusCode::UNPROCESSABLE_ENTITY;
        }
    };

    let storage_key = new_recording_source_key();
    let destination = root.join(&storage_key);

    let mut tx = match db.begin().await {
        Ok(tx) => tx,
        Err(err) => {
            tracing::error!("Could not begin replay registration: {err}");
            return StatusCode::INTERNAL_SERVER_ERROR;
        }
    };

    // Serialize callbacks for the same recording path and make them idempotent.
    if let Err(err) = sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(&segment_path_key)
        .execute(&mut *tx)
        .await
    {
        tracing::error!("Could not lock recording registration: {err}");
        let _ = tx.rollback().await;
        return StatusCode::INTERNAL_SERVER_ERROR;
    }

    let already_registered = match sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM live_recording_segments WHERE segment_path=$1)",
    )
    .bind(&segment_path_key)
    .fetch_one(&mut *tx)
    .await
    {
        Ok(value) => value,
        Err(err) => {
            tracing::error!("Could not check recording registration: {err}");
            let _ = tx.rollback().await;
            return StatusCode::INTERNAL_SERVER_ERROR;
        }
    };

    if already_registered {
        let _ = tx.rollback().await;
        return StatusCode::NO_CONTENT;
    }

    let broadcast = match sqlx::query_as::<_, (i64, String, String)>(
        "SELECT user_id, title, description FROM live_broadcasts WHERE id=$1",
    )
    .bind(broadcast_id)
    .fetch_optional(&mut *tx)
    .await
    {
        Ok(Some(value)) => value,
        Ok(None) => {
            let _ = tx.rollback().await;
            return StatusCode::NOT_FOUND;
        }
        Err(err) => {
            tracing::error!("Could not load recording owner: {err}");
            let _ = tx.rollback().await;
            return StatusCode::INTERNAL_SERVER_ERROR;
        }
    };

    let (owner_id, broadcast_title, broadcast_description) = broadcast;

    if let Err(err) = tokio::fs::rename(&segment_path, &destination).await {
        tracing::error!("Could not move finalized recording into private storage: {err}");
        let _ = tx.rollback().await;
        return StatusCode::INTERNAL_SERVER_ERROR;
    }

    let video_id = match sqlx::query_scalar::<_, i64>(
        r#"
        INSERT INTO videos (
            user_id, title, description, source_storage_key,
            source_format, source_bytes, duration_ms, visibility,
            is_short, video_width, video_height, live_broadcast_id
        )
        VALUES ($1,$2,$3,$4,'mp4',$5,$6,'private',FALSE,$7,$8,$9)
        RETURNING id
        "#,
    )
    .bind(owner_id)
    .bind(&broadcast_title)
    .bind(&broadcast_description)
    .bind(&storage_key)
    .bind(source_bytes)
    .bind(duration_ms)
    .bind(width)
    .bind(height)
    .bind(broadcast_id)
    .fetch_one(&mut *tx)
    .await
    {
        Ok(id) => id,
        Err(err) => {
            tracing::error!("Could not queue livestream replay: {err}");
            let _ = tx.rollback().await;
            let _ = tokio::fs::rename(&destination, &segment_path).await;
            return StatusCode::INTERNAL_SERVER_ERROR;
        }
    };

    if let Err(err) = sqlx::query(
        r#"
        INSERT INTO live_recording_segments (
            broadcast_id, video_id, segment_path, duration_ms
        )
        VALUES ($1,$2,$3,$4)
        "#,
    )
    .bind(broadcast_id)
    .bind(video_id)
    .bind(&segment_path_key)
    .bind(duration_ms)
    .execute(&mut *tx)
    .await
    {
        tracing::error!("Could not link replay to broadcast: {err}");
        let _ = tx.rollback().await;
        let _ = tokio::fs::rename(&destination, &segment_path).await;
        return StatusCode::INTERNAL_SERVER_ERROR;
    }

    if let Err(err) = tx.commit().await {
        tracing::error!("Could not commit livestream replay: {err}");
        let _ = tokio::fs::rename(&destination, &segment_path).await;
        return StatusCode::INTERNAL_SERVER_ERROR;
    }

    tracing::info!(
        "Queued livestream replay video {video_id} for broadcast {broadcast_id} ({filename})"
    );

    StatusCode::NO_CONTENT
}

struct HlsProxySession {
    client: reqwest::Client,
    upstream_cookies: Arc<Mutex<String>>,
    rendition_cookies: Arc<Mutex<String>>,
    handshake_lock: Arc<Mutex<()>>,
    last_used: Instant,
}

static HLS_PROXY_SESSIONS: OnceLock<Mutex<HashMap<String, HlsProxySession>>> = OnceLock::new();

fn hls_proxy_sessions() -> &'static Mutex<HashMap<String, HlsProxySession>> {
    HLS_PROXY_SESSIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

async fn create_hls_proxy_session() -> Result<String, StatusCode> {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    let token = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();

    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let upstream_cookies = Arc::new(Mutex::new(String::new()));
    let rendition_cookies = Arc::new(Mutex::new(String::new()));
    let handshake_lock = Arc::new(Mutex::new(()));

    let mut sessions = hls_proxy_sessions().lock().await;
    sessions.retain(|_, session| session.last_used.elapsed() < Duration::from_secs(1800));

    if sessions.len() >= 10_000 {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }

    sessions.insert(
        token.clone(),
        HlsProxySession {
            client,
            upstream_cookies,
            rendition_cookies,
            handshake_lock,
            last_used: Instant::now(),
        },
    );

    Ok(token)
}

async fn get_hls_proxy_session(
    token: &str,
) -> Option<(
    reqwest::Client,
    Arc<Mutex<String>>,
    Arc<Mutex<String>>,
    Arc<Mutex<()>>,
)> {
    let mut sessions = hls_proxy_sessions().lock().await;
    let session = sessions.get_mut(token)?;

    if session.last_used.elapsed() >= Duration::from_secs(1800) {
        sessions.remove(token);
        return None;
    }

    session.last_used = Instant::now();
    Some((
        session.client.clone(),
        session.upstream_cookies.clone(),
        session.rendition_cookies.clone(),
        session.handshake_lock.clone(),
    ))
}

fn hls_cookie_token(headers: &HeaderMap, broadcast_id: i64) -> Option<String> {
    let cookie_name = format!("katz_live_hls_{broadcast_id}");
    let cookie_header = headers.get(header::COOKIE)?.to_str().ok()?;

    cookie_header.split(';').find_map(|part| {
        let (name, value) = part.trim().split_once('=')?;
        if name == cookie_name && value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
        {
            Some(value.to_owned())
        } else {
            None
        }
    })
}

fn rewrite_hls_uri(uri: &str, broadcast_id: i64, current_path: &str) -> String {
    let (path_part, query) = uri.split_once('?').unwrap_or((uri, ""));
    let relative = if let Some(rest) =
        path_part.strip_prefix(&format!("http://127.0.0.1:8888/live/{broadcast_id}/"))
    {
        rest.to_owned()
    } else if let Some(rest) = path_part.strip_prefix(&format!("/live/{broadcast_id}/")) {
        rest.to_owned()
    } else if path_part.starts_with("http://") || path_part.starts_with("https://") {
        return uri.to_owned();
    } else if path_part.starts_with('/') {
        path_part.trim_start_matches('/').to_owned()
    } else {
        let parent = current_path.rsplit_once('/').map(|v| v.0).unwrap_or("");
        if parent.is_empty() {
            path_part.to_owned()
        } else {
            format!("{parent}/{path_part}")
        }
    };

    let mut parts: Vec<&str> = Vec::new();
    for part in relative.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            value => parts.push(value),
        }
    }

    let normalized = parts.join("/");
    let base = format!("/v1/live/{broadcast_id}/hls/{normalized}");

    if query.is_empty() {
        base
    } else {
        format!("{base}?{query}")
    }
}

fn rewrite_hls_playlist(body: &str, broadcast_id: i64, current_path: &str) -> String {
    let mut output = String::with_capacity(body.len() + 256);

    for line in body.lines() {
        if line.starts_with('#') {
            let mut rewritten = line.to_owned();
            let mut search_from = 0;

            while let Some(relative_start) = rewritten[search_from..].find("URI=\"") {
                let value_start = search_from + relative_start + 5;
                let Some(relative_end) = rewritten[value_start..].find('"') else {
                    break;
                };
                let value_end = value_start + relative_end;
                let original = rewritten[value_start..value_end].to_owned();
                let replacement = rewrite_hls_uri(&original, broadcast_id, current_path);

                rewritten.replace_range(value_start..value_end, &replacement);
                search_from = value_start + replacement.len() + 1;
            }

            output.push_str(&rewritten);
        } else if line.trim().is_empty() {
            output.push_str(line);
        } else {
            output.push_str(&rewrite_hls_uri(line.trim(), broadcast_id, current_path));
        }
        output.push('\n');
    }

    output
}

async fn live_master_playlist(State(db): State<PgPool>, Path(broadcast_id): Path<i64>) -> Response {
    let live = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM live_broadcasts WHERE id = $1 AND status = 'live')",
    )
    .bind(broadcast_id)
    .fetch_one(&db)
    .await
    .unwrap_or(false);

    if !live {
        return StatusCode::NOT_FOUND.into_response();
    }

    let token = match create_hls_proxy_session().await {
        Ok(token) => token,
        Err(status) => return status.into_response(),
    };

    // Initialize MediaMTX's per-viewer HLS session before returning
    // our custom master playlist. This captures its session cookies.
    let Some((client, upstream_cookies, rendition_cookies, handshake_lock)) =
        get_hls_proxy_session(&token).await
    else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };

    // MediaMTX scopes HLS session cookies separately for each rendition.
    for (label, cookies, url) in [
        (
            "original",
            &upstream_cookies,
            format!("http://127.0.0.1:8888/live/{broadcast_id}/index.m3u8"),
        ),
        (
            "480p",
            &rendition_cookies,
            format!("http://127.0.0.1:8888/live/{broadcast_id}/480p/index.m3u8"),
        ),
    ] {
        let result = {
            let _handshake = handshake_lock.lock().await;
            hls_upstream_get(&client, cookies, &url).await
        };

        match result {
            Ok(response) if response.status().is_success() => {
                if response.bytes().await.is_err() {
                    return StatusCode::BAD_GATEWAY.into_response();
                }
            }
            Ok(response) => {
                let status = response.status();
                let body = response.text().await.unwrap_or_default();
                tracing::warn!(
                    "MediaMTX {label} HLS initialization failed: HTTP {}: {}",
                    status,
                    body.chars().take(500).collect::<String>()
                );
                return StatusCode::BAD_GATEWAY.into_response();
            }
            Err(err) => {
                tracing::warn!("MediaMTX {label} HLS initialization failed: {err}");
                return StatusCode::BAD_GATEWAY.into_response();
            }
        }
    }

    // Each variant must point directly to its video media playlist.
    // Audio is declared separately for each rendition.
    let playlist = format!(
        "#EXTM3U\n\
         #EXT-X-VERSION:10\n\
         #EXT-X-INDEPENDENT-SEGMENTS\n\
         #EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"audio480\",NAME=\"audio\",AUTOSELECT=YES,DEFAULT=YES,URI=\"/v1/live/{broadcast_id}/hls/480p/audio2_stream.m3u8\"\n\
         #EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"audio1080\",NAME=\"audio\",AUTOSELECT=YES,DEFAULT=YES,URI=\"/v1/live/{broadcast_id}/hls/audio2_stream.m3u8\"\n\
         #EXT-X-STREAM-INF:BANDWIDTH=1200000,AVERAGE-BANDWIDTH=1000000,CODECS=\"avc1.4d401f,mp4a.40.2\",RESOLUTION=854x480,FRAME-RATE=60.000,AUDIO=\"audio480\"\n\
         /v1/live/{broadcast_id}/hls/480p/video1_stream.m3u8\n\
         #EXT-X-STREAM-INF:BANDWIDTH=8009181,AVERAGE-BANDWIDTH=8008392,CODECS=\"avc1.64002a,mp4a.40.2\",RESOLUTION=1920x1080,FRAME-RATE=60.000,AUDIO=\"audio1080\"\n\
         /v1/live/{broadcast_id}/hls/video1_stream.m3u8\n"
    );

    let secure = std::env::var("COOKIE_SECURE")
        .map(|v| v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    let mut cookie = format!(
        "katz_live_hls_{broadcast_id}={token}; HttpOnly; SameSite=Lax; Path=/v1/live/{broadcast_id}/hls; Max-Age=1800"
    );
    if secure {
        cookie.push_str("; Secure");
    }

    let mut response = (
        [
            (header::CONTENT_TYPE, "application/vnd.apple.mpegurl"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        playlist,
    )
        .into_response();

    if let Ok(value) = HeaderValue::from_str(&cookie) {
        response.headers_mut().insert(header::SET_COOKIE, value);
    }

    response
}

async fn hls_upstream_get(
    client: &reqwest::Client,
    cookies: &Arc<Mutex<String>>,
    initial_url: &str,
) -> Result<reqwest::Response, reqwest::Error> {
    let mut current_url = reqwest::Url::parse(initial_url)
        .expect("the configured MediaMTX upstream URL must be valid");

    for _ in 0..6 {
        let cookie_header = cookies.lock().await.clone();
        let mut request = client.get(current_url.clone());

        if !cookie_header.is_empty() {
            request = request.header(reqwest::header::COOKIE, cookie_header);
        }

        let response = request.send().await?;
        let status = response.status();

        let set_cookies: Vec<String> = response
            .headers()
            .get_all(reqwest::header::SET_COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok().map(str::to_owned))
            .collect();

        let location = response
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);

        if !set_cookies.is_empty() {
            let mut stored = cookies.lock().await;

            for set_cookie in set_cookies {
                if let Some(pair) = set_cookie.split(';').next() {
                    if let Some((name, value)) = pair.trim().split_once('=') {
                        let name = name.trim();

                        let entry = format!("{name}={}", value.trim());

                        let mut pairs: Vec<String> = stored
                            .split(';')
                            .map(str::trim)
                            .filter(|item| {
                                item.split_once('=')
                                    .map(|(existing, _)| existing != name)
                                    .unwrap_or(false)
                            })
                            .map(str::to_owned)
                            .collect();

                        pairs.push(entry);
                        *stored = pairs.join("; ");
                    }
                }
            }
        }

        if status.is_redirection() {
            if let Some(location) = location {
                if let Ok(next_url) = current_url.join(&location) {
                    current_url = next_url;
                    continue;
                }
            }
        }

        return Ok(response);
    }

    let cookie_header = cookies.lock().await.clone();
    let mut request = client.get(current_url);
    if !cookie_header.is_empty() {
        request = request.header(reqwest::header::COOKIE, cookie_header);
    }
    request.send().await
}

async fn proxy_hls(
    State(db): State<PgPool>,
    Path((broadcast_id, path)): Path<(i64, String)>,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    let live = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM live_broadcasts WHERE id = $1 AND status = 'live')",
    )
    .bind(broadcast_id)
    .fetch_one(&db)
    .await
    .unwrap_or(false);

    if !live {
        return StatusCode::NOT_FOUND.into_response();
    }

    if path.is_empty()
        || path.split('/').any(|part| part == "." || part == "..")
        || !path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'_' | b'-'))
    {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let Some(token) = hls_cookie_token(&headers, broadcast_id) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some((client, upstream_cookies, rendition_cookies, handshake_lock)) =
        get_hls_proxy_session(&token).await
    else {
        return StatusCode::UNAUTHORIZED.into_response();
    };

    let upstream_cookies = if path.starts_with("480p/") {
        rendition_cookies
    } else {
        upstream_cookies
    };

    let mut upstream_url = format!("http://127.0.0.1:8888/live/{broadcast_id}/{path}");
    if let Some(query) = uri.query() {
        if !query.is_empty() {
            upstream_url.push('?');
            upstream_url.push_str(query);
        }
    }

    // Serialize the cookie/redirect handshake for this viewer session.
    // The lock is released once response headers arrive; bodies can download concurrently.
    let upstream = {
        let _handshake = handshake_lock.lock().await;
        hls_upstream_get(&client, &upstream_cookies, &upstream_url).await
    };
    let upstream = match upstream {
        Ok(response) => response,
        Err(err) => {
            tracing::warn!("HLS upstream request failed: {err}");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };

    if !upstream.status().is_success() {
        let status = upstream.status();
        let body = upstream.text().await.unwrap_or_default();
        tracing::warn!(
            "MediaMTX HLS upstream returned HTTP {} for {}: {}",
            status,
            path,
            body.chars().take(500).collect::<String>()
        );
        return StatusCode::BAD_GATEWAY.into_response();
    }

    let content_type = upstream
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_owned();

    let body = match upstream.bytes().await {
        Ok(body) => body,
        Err(_) => return StatusCode::BAD_GATEWAY.into_response(),
    };

    let (body, content_type) = if path.ends_with(".m3u8") {
        let text = match std::str::from_utf8(&body) {
            Ok(text) => text,
            Err(_) => return StatusCode::BAD_GATEWAY.into_response(),
        };
        (
            rewrite_hls_playlist(text, broadcast_id, &path).into_bytes(),
            "application/vnd.apple.mpegurl".to_owned(),
        )
    } else {
        (body.to_vec(), content_type)
    };

    let mut response = body.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&content_type)
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

pub fn router(db: PgPool) -> Router {
    let reminder_db = db.clone();

    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(15));
        loop {
            interval.tick().await;
            deliver_live_reminder_notifications(&reminder_db).await;
        }
    });

    Router::new()
        .route("/v1/live", get(list_live).post(create_broadcast))
        .route("/v1/live/discover", get(discover_live))
        .route("/v1/internal/mediamtx/auth", post(mediamtx_auth))
        .route("/v1/internal/mediamtx/lifecycle", post(mediamtx_lifecycle))
        .route(
            "/v1/internal/mediamtx/recording",
            post(mediamtx_recording_segment),
        )
        .route("/v1/live/mine", get(list_mine))
        .route("/v1/live/upcoming", get(list_upcoming))
        .route("/v1/live/reminders/mine", get(list_my_live_reminders))
        .route(
            "/v1/live/:broadcast_id/reminder",
            post(subscribe_live_reminder).delete(unsubscribe_live_reminder),
        )
        .route("/v1/live/:broadcast_id", get(get_broadcast))
        .route(
            "/v1/live/:broadcast_id/master.m3u8",
            get(live_master_playlist),
        )
        .route("/v1/live/:broadcast_id/hls/*path", get(proxy_hls))
        .route("/v1/live/:broadcast_id/end", post(end_broadcast))
        .route(
            "/v1/live/:broadcast_id/start",
            post(start_scheduled_broadcast),
        )
        .route(
            "/v1/live/:broadcast_id/reschedule",
            post(reschedule_broadcast),
        )
        .route(
            "/v1/live/:broadcast_id/cancel",
            post(cancel_scheduled_broadcast),
        )
        .route("/v1/live/:broadcast_id/rotate-key", post(rotate_stream_key))
        .with_state(db)
}
