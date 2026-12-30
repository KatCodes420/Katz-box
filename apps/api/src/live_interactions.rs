use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{delete, get, post},
    Json, Router,
};
use futures_util::{SinkExt, StreamExt};
use rand::{rngs::OsRng, RngCore};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tokio::sync::broadcast;

use crate::auth::session_user;

#[derive(Clone)]
struct LiveState {
    db: PgPool,
    rooms: Arc<Mutex<HashMap<i64, broadcast::Sender<String>>>>,
}

impl LiveState {
    fn room(&self, broadcast_id: i64) -> broadcast::Sender<String> {
        let mut rooms = self.rooms.lock().expect("Live room lock poisoned");
        rooms
            .entry(broadcast_id)
            .or_insert_with(|| broadcast::channel(256).0)
            .clone()
    }
}

fn new_session_id() -> String {
    let mut bytes = [0u8; 24];
    OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn api_error(status: StatusCode, message: &str) -> (StatusCode, Json<Value>) {
    (status, Json(json!({ "error": message })))
}

async fn require_user(
    db: &PgPool,
    headers: &HeaderMap,
) -> Result<(i64, String), (StatusCode, Json<Value>)> {
    match session_user(db, headers).await {
        Ok(Some(user)) => Ok(user),
        Ok(None) => Err(api_error(StatusCode::UNAUTHORIZED, "Sign in required.")),
        Err(err) => {
            tracing::error!("Live interaction session lookup failed: {err}");
            Err(api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify your session.",
            ))
        }
    }
}

async fn is_live(db: &PgPool, broadcast_id: i64) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM live_broadcasts WHERE id = $1 AND status = 'live')",
    )
    .bind(broadcast_id)
    .fetch_one(db)
    .await
}

async fn update_viewer_count(db: &PgPool, broadcast_id: i64) {
    let result = sqlx::query(
        r#"
        UPDATE live_broadcasts
        SET viewer_count = (
            SELECT COUNT(*)
            FROM live_viewer_sessions
            WHERE broadcast_id = $1
              AND last_seen_at > NOW() - INTERVAL '45 seconds'
        ),
        updated_at = NOW()
        WHERE id = $1 AND status = 'live'
        "#,
    )
    .bind(broadcast_id)
    .execute(db)
    .await;

    if let Err(err) = result {
        tracing::error!("Live viewer count update failed: {err}");
    }
}

async fn refresh_all_viewer_counts(db: &PgPool) {
    if let Err(err) = sqlx::query(
        "DELETE FROM live_viewer_sessions WHERE last_seen_at <= NOW() - INTERVAL '45 seconds'",
    )
    .execute(db)
    .await
    {
        tracing::error!("Stale live viewer cleanup failed: {err}");
        return;
    }

    let result = sqlx::query(
        r#"
        UPDATE live_broadcasts AS b
        SET viewer_count = (
            SELECT COUNT(*)
            FROM live_viewer_sessions AS s
            WHERE s.broadcast_id = b.id
              AND s.last_seen_at > NOW() - INTERVAL '45 seconds'
        ),
        updated_at = NOW()
        WHERE b.status = 'live'
          AND b.viewer_count IS DISTINCT FROM (
            SELECT COUNT(*)
            FROM live_viewer_sessions AS s
            WHERE s.broadcast_id = b.id
              AND s.last_seen_at > NOW() - INTERVAL '45 seconds'
          )
        "#,
    )
    .execute(db)
    .await;

    if let Err(err) = result {
        tracing::error!("Periodic live viewer count refresh failed: {err}");
    }
}

async fn chat_history(
    State(state): State<LiveState>,
    Path(broadcast_id): Path<i64>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let live = is_live(&state.db, broadcast_id).await.map_err(|err| {
        tracing::error!("Live status lookup failed: {err}");
        api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load chat.")
    })?;

    if !live {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "Live broadcast not found.",
        ));
    }

    let messages = sqlx::query_as::<_, (i64, String, String, String)>(
        r#"
        SELECT c.id, u.username, c.message, c.created_at::text
        FROM (
            SELECT id, user_id, message, created_at
            FROM live_chat_messages
            WHERE broadcast_id = $1 AND deleted_at IS NULL
            ORDER BY created_at DESC, id DESC
            LIMIT 50
        ) c
        JOIN users u ON u.id = c.user_id
        ORDER BY c.created_at ASC, c.id ASC
        "#,
    )
    .bind(broadcast_id)
    .fetch_all(&state.db)
    .await
    .map_err(|err| {
        tracing::error!("Live chat history failed: {err}");
        api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load chat.")
    })?;

    let items: Vec<Value> = messages
        .into_iter()
        .map(|(id, username, message, created_at)| {
            json!({
                "id": id,
                "username": username,
                "message": message,
                "created_at": created_at
            })
        })
        .collect();

    Ok(Json(json!({ "messages": items })))
}

async fn live_ws(
    ws: WebSocketUpgrade,
    State(state): State<LiveState>,
    Path(broadcast_id): Path<i64>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    let live = is_live(&state.db, broadcast_id).await.map_err(|err| {
        tracing::error!("Live WebSocket status lookup failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not join live chat.",
        )
    })?;

    if !live {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "Live broadcast not found.",
        ));
    }

    let user = session_user(&state.db, &headers).await.map_err(|err| {
        tracing::error!("Live WebSocket session lookup failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not verify session.",
        )
    })?;

    let session_id = new_session_id();
    let room = state.room(broadcast_id);

    Ok(ws.on_upgrade(move |socket| {
        handle_socket(socket, state, broadcast_id, session_id, user, room)
    }))
}

async fn points_update_message(
    db: &PgPool,
    user_id: i64,
    broadcast_id: i64,
    balance: i64,
    earned: i64,
) -> Message {
    let (creator_streak, creator_best_streak) = sqlx::query_as::<_, (i64, i64)>(
        r#"
            SELECT
                COALESCE(s.current_streak, 0),
                COALESCE(s.best_streak, 0)
            FROM live_broadcasts b
            LEFT JOIN live_creator_watch_streaks s
                ON s.creator_id = b.user_id AND s.user_id = $2
            WHERE b.id = $1
            "#,
    )
    .bind(broadcast_id)
    .bind(user_id)
    .fetch_optional(db)
    .await
    .unwrap_or(None)
    .unwrap_or((0, 0));

    Message::Text(
        json!({
            "type": "points.balance",
            "balance": balance,
            "earned": earned,
            "creator_streak": creator_streak,
            "creator_best_streak": creator_best_streak
        })
        .to_string(),
    )
}

async fn accrue_live_watch_points(
    db: &PgPool,
    user_id: i64,
    broadcast_id: i64,
    session_id: &str,
) -> Result<Option<(i64, i64)>, sqlx::Error> {
    let mut tx = db.begin().await?;

    // One active earning session per account, across every broadcast and tab.
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

    let creator_id: Option<i64> =
        sqlx::query_scalar("SELECT user_id FROM live_broadcasts WHERE id = $1 AND status = 'live'")
            .bind(broadcast_id)
            .fetch_optional(&mut *tx)
            .await?;

    if creator_id.is_none() {
        sqlx::query("DELETE FROM live_point_watch_leases WHERE user_id = $1 AND session_id = $2")
            .bind(user_id)
            .bind(session_id)
            .execute(&mut *tx)
            .await?;

        tx.commit().await?;
        return Ok(None);
    }

    let creator_id = creator_id.expect("live broadcast must have an owner");

    let lease = sqlx::query_as::<_, (String, bool, i64)>(
        r#"
        SELECT
            session_id,
            last_seen_at <= NOW() - INTERVAL '45 seconds',
            LEAST(
                25::numeric,
                GREATEST(
                    0::numeric,
                    FLOOR(EXTRACT(EPOCH FROM (NOW() - last_seen_at)))
                )
            )::bigint
        FROM live_point_watch_leases
        WHERE user_id = $1
        FOR UPDATE
        "#,
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;

    let delta_seconds = match lease {
        None => {
            sqlx::query(
                r#"
                INSERT INTO live_point_watch_leases
                    (user_id, broadcast_id, session_id, last_seen_at)
                VALUES ($1, $2, $3, NOW())
                "#,
            )
            .bind(user_id)
            .bind(broadcast_id)
            .bind(session_id)
            .execute(&mut *tx)
            .await?;

            0_i64
        }
        Some((owner, _expired, elapsed)) if owner == session_id => {
            sqlx::query(
                "UPDATE live_point_watch_leases SET last_seen_at = NOW() WHERE user_id = $1",
            )
            .bind(user_id)
            .execute(&mut *tx)
            .await?;

            elapsed
        }
        Some((_owner, true, _elapsed)) => {
            // Recover a lease abandoned by a disconnected browser.
            // Do not award the inactive time gap.
            sqlx::query(
                r#"
                UPDATE live_point_watch_leases
                SET broadcast_id = $2, session_id = $3, last_seen_at = NOW()
                WHERE user_id = $1
                "#,
            )
            .bind(user_id)
            .bind(broadcast_id)
            .bind(session_id)
            .execute(&mut *tx)
            .await?;

            0_i64
        }
        Some((_owner, false, _elapsed)) => {
            // Another active tab or device owns this account's earning lease.
            tx.commit().await?;
            return Ok(None);
        }
    };

    sqlx::query(
        r#"
        INSERT INTO live_point_watch_progress (user_id, broadcast_id)
        VALUES ($1, $2)
        ON CONFLICT (user_id, broadcast_id) DO NOTHING
        "#,
    )
    .bind(user_id)
    .bind(broadcast_id)
    .execute(&mut *tx)
    .await?;

    let watched_seconds: i32 = sqlx::query_scalar(
        r#"
        SELECT watched_seconds
        FROM live_point_watch_progress
        WHERE user_id = $1 AND broadcast_id = $2
        FOR UPDATE
        "#,
    )
    .bind(user_id)
    .bind(broadcast_id)
    .fetch_one(&mut *tx)
    .await?;

    let accumulated = i64::from(watched_seconds) + delta_seconds;
    let points_awarded = accumulated / 300;
    let remainder = (accumulated % 300) as i32;

    sqlx::query(
        r#"
        UPDATE live_point_watch_progress
        SET watched_seconds = $3, updated_at = NOW()
        WHERE user_id = $1 AND broadcast_id = $2
        "#,
    )
    .bind(user_id)
    .bind(broadcast_id)
    .bind(remainder)
    .execute(&mut *tx)
    .await?;

    let balance: i64 = if points_awarded > 0 {
        let new_balance: i64 = sqlx::query_scalar(
            r#"
            INSERT INTO live_point_balances (user_id, balance)
            VALUES ($1, $2)
            ON CONFLICT (user_id)
            DO UPDATE SET
                balance = live_point_balances.balance + EXCLUDED.balance,
                updated_at = NOW()
            RETURNING balance
            "#,
        )
        .bind(user_id)
        .bind(points_awarded)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO live_activity_point_ledger
                (user_id, broadcast_id, amount, reason)
            VALUES ($1, $2, $3, 'watch_time')
            "#,
        )
        .bind(user_id)
        .bind(broadcast_id)
        .bind(points_awarded)
        .execute(&mut *tx)
        .await?;

        let newly_qualified: Option<i64> = sqlx::query_scalar(
            r#"
            INSERT INTO live_creator_watch_qualifications
                (user_id, creator_id, broadcast_id)
            VALUES ($1, $2, $3)
            ON CONFLICT (user_id, broadcast_id) DO NOTHING
            RETURNING broadcast_id
            "#,
        )
        .bind(user_id)
        .bind(creator_id)
        .bind(broadcast_id)
        .fetch_optional(&mut *tx)
        .await?;

        if newly_qualified.is_some() {
            sqlx::query(
                r#"
                INSERT INTO live_creator_watch_streaks
                    (user_id, creator_id, current_streak, best_streak, last_qualified_at)
                VALUES ($1, $2, 1, 1, NOW())
                ON CONFLICT (user_id, creator_id)
                DO UPDATE SET
                    current_streak = CASE
                        WHEN live_creator_watch_streaks.last_qualified_at
                             >= NOW() - INTERVAL '7 days'
                        THEN live_creator_watch_streaks.current_streak + 1
                        ELSE 1
                    END,
                    best_streak = GREATEST(
                        live_creator_watch_streaks.best_streak,
                        CASE
                            WHEN live_creator_watch_streaks.last_qualified_at
                                 >= NOW() - INTERVAL '7 days'
                            THEN live_creator_watch_streaks.current_streak + 1
                            ELSE 1
                        END
                    ),
                    last_qualified_at = NOW()
                "#,
            )
            .bind(user_id)
            .bind(creator_id)
            .execute(&mut *tx)
            .await?;
        }

        new_balance
    } else {
        sqlx::query_scalar(
            "SELECT COALESCE((SELECT balance FROM live_point_balances WHERE user_id = $1), 0)",
        )
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?
    };

    tx.commit().await?;
    Ok(Some((balance, points_awarded)))
}

async fn release_live_watch_lease(
    db: &PgPool,
    user_id: i64,
    session_id: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM live_point_watch_leases WHERE user_id = $1 AND session_id = $2")
        .bind(user_id)
        .bind(session_id)
        .execute(db)
        .await?;

    Ok(())
}

async fn check_live_chat_slow_mode(
    db: &PgPool,
    broadcast_id: i64,
    user_id: i64,
) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar(
        r#"
        WITH settings AS (
            SELECT chat_slow_mode_seconds AS seconds
            FROM live_broadcasts
            WHERE id = $1 AND status = 'live'
        ),
        accepted AS (
            INSERT INTO live_chat_cooldowns
                (broadcast_id, user_id, last_message_at)
            SELECT $1, $2, NOW()
            FROM settings
            WHERE seconds > 0
            ON CONFLICT (broadcast_id, user_id) DO UPDATE
            SET last_message_at = NOW()
            WHERE live_chat_cooldowns.last_message_at
                <= NOW() - make_interval(
                    secs => (SELECT seconds::double precision FROM settings)
                )
            RETURNING 1
        )
        SELECT CASE
            WHEN settings.seconds = 0 THEN 0::bigint
            WHEN EXISTS (SELECT 1 FROM accepted) THEN 0::bigint
            ELSE GREATEST(
                1::bigint,
                CEIL(EXTRACT(EPOCH FROM (
                    cooldown.last_message_at
                    + make_interval(secs => settings.seconds::double precision)
                    - NOW()
                )))::bigint
            )
        END
        FROM settings
        LEFT JOIN live_chat_cooldowns AS cooldown
            ON cooldown.broadcast_id = $1 AND cooldown.user_id = $2
        "#,
    )
    .bind(broadcast_id)
    .bind(user_id)
    .fetch_optional(db)
    .await
}

async fn handle_socket(
    socket: WebSocket,
    state: LiveState,
    broadcast_id: i64,
    session_id: String,
    user: Option<(i64, String)>,
    room: broadcast::Sender<String>,
) {
    let user_id = user.as_ref().map(|u| u.0);

    let chat_restriction: Option<(String, Option<String>)> = if let Some(viewer_id) = user_id {
        match sqlx::query_as(
            r#"
                SELECT restriction_type, expires_at::text
                FROM live_chat_restrictions
                WHERE broadcast_id = $1 AND user_id = $2
                  AND (expires_at IS NULL OR expires_at > NOW())
                "#,
        )
        .bind(broadcast_id)
        .bind(viewer_id)
        .fetch_optional(&state.db)
        .await
        {
            Ok(value) => value,
            Err(err) => {
                tracing::error!("Live chat restriction lookup failed: {err}");
                Some(("unavailable".to_owned(), None))
            }
        }
    } else {
        None
    };

    let moderation_role = sqlx::query_as::<_, (i64, bool)>(
        r#"
        SELECT b.user_id,
               EXISTS (
                   SELECT 1 FROM live_chat_moderators m
                   WHERE m.broadcast_id = b.id AND m.user_id = $2
               )
        FROM live_broadcasts b
        WHERE b.id = $1
        "#,
    )
    .bind(broadcast_id)
    .bind(user_id.unwrap_or(0))
    .fetch_optional(&state.db)
    .await;

    let (owner_user_id, is_moderator) = match moderation_role {
        Ok(Some(role)) => role,
        Ok(None) => (0, false),
        Err(err) => {
            tracing::error!("Live chat moderation role lookup failed: {err}");
            (0, false)
        }
    };

    let is_broadcast_owner = user_id == Some(owner_user_id);
    let can_moderate = is_broadcast_owner || is_moderator;

    let mut protected_user_ids = if owner_user_id > 0 {
        vec![owner_user_id]
    } else {
        Vec::new()
    };

    if can_moderate && !is_broadcast_owner {
        match sqlx::query_scalar::<_, i64>(
            "SELECT user_id FROM live_chat_moderators WHERE broadcast_id = $1",
        )
        .bind(broadcast_id)
        .fetch_all(&state.db)
        .await
        {
            Ok(ids) => protected_user_ids.extend(ids),
            Err(err) => tracing::error!("Live moderator list lookup failed: {err}"),
        }
    }

    let inserted = sqlx::query(
        r#"
        INSERT INTO live_viewer_sessions
            (session_id, broadcast_id, user_id)
        VALUES ($1, $2, $3)
        "#,
    )
    .bind(&session_id)
    .bind(broadcast_id)
    .bind(user_id)
    .execute(&state.db)
    .await;

    if let Err(err) = inserted {
        tracing::error!("Could not register live viewer: {err}");
        return;
    }

    update_viewer_count(&state.db, broadcast_id).await;

    let mut receiver = room.subscribe();
    let (mut sender, mut stream) = socket.split();

    let history = sqlx::query_as::<_, (i64, i64, String, String, String)>(
        r#"
        SELECT c.id, c.user_id, u.username, c.message, c.created_at::text
        FROM (
            SELECT id, user_id, message, created_at
            FROM live_chat_messages
            WHERE broadcast_id = $1 AND deleted_at IS NULL
            ORDER BY created_at DESC, id DESC
            LIMIT 50
        ) c
        JOIN users u ON u.id = c.user_id
        ORDER BY c.created_at ASC, c.id ASC
        "#,
    )
    .bind(broadcast_id)
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let history_items: Vec<Value> = history
        .into_iter()
        .map(|(id, user_id, username, message, created_at)| {
            json!({
                "id": id,
                "user_id": user_id,
                "username": username,
                "message": message,
                "created_at": created_at
            })
        })
        .collect();

    let total_hype: i64 =
        sqlx::query_scalar("SELECT COUNT(*)::bigint FROM live_hype_events WHERE broadcast_id = $1")
            .bind(broadcast_id)
            .fetch_one(&state.db)
            .await
            .unwrap_or(0);

    let (creator_streak, creator_best_streak) = if let Some((viewer_id, _)) = user.as_ref() {
        sqlx::query_as::<_, (i64, i64)>(
            r#"
                SELECT
                    COALESCE(s.current_streak, 0),
                    COALESCE(s.best_streak, 0)
                FROM live_broadcasts b
                LEFT JOIN live_creator_watch_streaks s
                    ON s.creator_id = b.user_id AND s.user_id = $2
                WHERE b.id = $1
                "#,
        )
        .bind(broadcast_id)
        .bind(*viewer_id)
        .fetch_optional(&state.db)
        .await
        .unwrap_or(None)
        .unwrap_or((0, 0))
    } else {
        (0, 0)
    };

    let chat_slow_mode_seconds = sqlx::query_scalar::<_, i32>(
        "SELECT chat_slow_mode_seconds FROM live_broadcasts WHERE id = $1",
    )
    .bind(broadcast_id)
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);

    let initial_poll = match load_live_poll(&state.db, broadcast_id, user_id).await {
        Ok(poll) => poll,
        Err(err) => {
            tracing::error!("Initial live poll lookup failed: {err}");
            None
        }
    };

    let initial = json!({
        "type": "chat.history",
        "chat_slow_mode_seconds": chat_slow_mode_seconds,
        "poll": initial_poll,
        "messages": history_items,
        "total_hype": total_hype,
        "creator_streak": creator_streak,
        "creator_best_streak": creator_best_streak,
        "current_user_id": user_id,
        "can_moderate": can_moderate,
        "is_broadcast_owner": is_broadcast_owner,
        "owner_user_id": owner_user_id,
        "protected_user_ids": protected_user_ids,
        "chat_restriction": chat_restriction.as_ref().map(|(kind, expires_at)| json!({
            "restriction_type": kind,
            "expires_at": expires_at
        }))
    });

    if sender
        .send(Message::Text(initial.to_string()))
        .await
        .is_err()
    {
        cleanup_viewer(&state, broadcast_id, &session_id).await;
        return;
    }

    let mut heartbeat = tokio::time::interval(std::time::Duration::from_secs(20));
    let mut watch_active = false;

    loop {
        tokio::select! {
            incoming = stream.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        let parsed: Result<Value, _> = serde_json::from_str(&text);
                        let Ok(payload) = parsed else {
                            continue;
                        };

                        let message_type = payload.get("type").and_then(Value::as_str);

                        if message_type == Some("watch.state") {
                            if let Some((watch_user_id, _)) = user.as_ref() {
                                let active = payload
                                    .get("active")
                                    .and_then(Value::as_bool)
                                    .unwrap_or(false);

                                if active {
                                    watch_active = true;

                                    match accrue_live_watch_points(
                                        &state.db, *watch_user_id, broadcast_id, &session_id
                                    ).await {
                                        Ok(Some((balance, earned))) if earned > 0 => {
                                            if sender.send(points_update_message(&state.db, *watch_user_id, broadcast_id, balance, earned).await).await.is_err() {
                                                break;
                                            }
                                        }
                                        Ok(_) => {}
                                        Err(err) => tracing::error!("Live watch-time accrual failed: {err}"),
                                    }
                                } else {
                                    // Capture the final short interval before releasing the lease.
                                    if watch_active {
                                        match accrue_live_watch_points(
                                            &state.db, *watch_user_id, broadcast_id, &session_id
                                        ).await {
                                            Ok(Some((balance, earned))) if earned > 0 => {
                                                if sender.send(points_update_message(&state.db, *watch_user_id, broadcast_id, balance, earned).await).await.is_err() {
                                                    break;
                                                }
                                            }
                                            Ok(_) => {}
                                            Err(err) => tracing::error!("Final live watch-time accrual failed: {err}"),
                                        }
                                    }

                                    watch_active = false;

                                    if let Err(err) = release_live_watch_lease(
                                        &state.db, *watch_user_id, &session_id
                                    ).await {
                                        tracing::error!("Live watch lease release failed: {err}");
                                    }
                                }
                            }

                            continue;
                        }

                        let Some((user_id, username)) = user.as_ref() else {
                            let notice = json!({
                                "type": "chat.error",
                                "message": "Sign in to send chat messages."
                            });
                            if sender.send(Message::Text(notice.to_string())).await.is_err() {
                                break;
                            }
                            continue;
                        };

                        if message_type != Some("chat.send") {
                            continue;
                        }

                        let restriction = sqlx::query_as::<_, (String, Option<String>)>(
                            r#"
                            SELECT restriction_type, expires_at::text
                            FROM live_chat_restrictions
                            WHERE broadcast_id = $1 AND user_id = $2
                              AND (expires_at IS NULL OR expires_at > NOW())
                            "#,
                        )
                        .bind(broadcast_id)
                        .bind(*user_id)
                        .fetch_optional(&state.db)
                        .await;

                        match restriction {
                            Ok(Some((kind, expires_at))) => {
                                let notice = json!({
                                    "type": "chat.error",
                                    "message": if kind == "ban" {
                                        "You are banned from this live chat."
                                    } else {
                                        "You are temporarily timed out from this live chat."
                                    },
                                    "restriction_type": kind,
                                    "expires_at": expires_at
                                });
                                if sender.send(Message::Text(notice.to_string())).await.is_err() {
                                    break;
                                }
                                continue;
                            }
                            Ok(None) => {}
                            Err(err) => {
                                tracing::error!("Live chat send restriction check failed: {err}");
                                let notice = json!({
                                    "type": "chat.error",
                                    "message": "Chat is temporarily unavailable. Please try again."
                                });
                                if sender.send(Message::Text(notice.to_string())).await.is_err() {
                                    break;
                                }
                                continue;
                            }
                        }

                        let message = payload
                            .get("message")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .trim();

                        if message.is_empty() || message.chars().count() > 500 {
                            let notice = json!({
                                "type": "chat.error",
                                "message": "Messages must contain 1 to 500 characters."
                            });
                            if sender.send(Message::Text(notice.to_string())).await.is_err() {
                                break;
                            }
                            continue;
                        }

                        match check_live_chat_slow_mode(
                            &state.db, broadcast_id, *user_id
                        ).await {
                            Ok(Some(remaining)) if remaining > 0 => {
                                let notice = json!({
                                    "type": "chat.error",
                                    "message": format!(
                                        "Slow mode is enabled. Wait {remaining} more seconds."
                                    ),
                                    "slow_mode_remaining": remaining
                                });
                                if sender.send(Message::Text(notice.to_string())).await.is_err() {
                                    break;
                                }
                                continue;
                            }
                            Ok(Some(_)) => {}
                            Ok(None) => break,
                            Err(err) => {
                                tracing::error!("Live chat slow-mode check failed: {err}");
                                let notice = json!({
                                    "type": "chat.error",
                                    "message": "Chat is temporarily unavailable. Please try again."
                                });
                                if sender.send(Message::Text(notice.to_string())).await.is_err() {
                                    break;
                                }
                                continue;
                            }
                        }

                        let saved = sqlx::query_as::<_, (i64, String)>(
                            r#"
                            INSERT INTO live_chat_messages
                                (broadcast_id, user_id, message)
                            SELECT $1, $2, $3
                            WHERE EXISTS (
                                SELECT 1 FROM live_broadcasts
                                WHERE id = $1 AND status = 'live'
                            )
                            RETURNING id, created_at::text
                            "#,
                        )
                        .bind(broadcast_id)
                        .bind(*user_id)
                        .bind(message)
                        .fetch_optional(&state.db)
                        .await;

                        match saved {
                            Ok(Some((id, created_at))) => {
                                let event = json!({
                                    "type": "chat.message",
                                    "message": {
                                        "id": id,
                                        "user_id": *user_id,
                                        "username": username,
                                        "message": message,
                                        "created_at": created_at
                                    }
                                }).to_string();
                                let _ = room.send(event);
                            }
                            Ok(None) => break,
                            Err(err) => {
                                tracing::error!("Live chat message insert failed: {err}");
                                let notice = json!({
                                    "type": "chat.error",
                                    "message": "Could not send your message."
                                });
                                if sender.send(Message::Text(notice.to_string())).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                    Some(Ok(Message::Ping(data))) => {
                        if sender.send(Message::Pong(data)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                }
            }

            event = receiver.recv() => {
                match event {
                    Ok(text) => {
                        if sender.send(Message::Text(text)).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }

            _ = heartbeat.tick() => {
                let updated = sqlx::query(
                    r#"
                    UPDATE live_viewer_sessions
                    SET last_seen_at = NOW()
                    WHERE session_id = $1 AND broadcast_id = $2
                    "#,
                )
                .bind(&session_id)
                .bind(broadcast_id)
                .execute(&state.db)
                .await;

                if updated.is_err() {
                    break;
                }

                if watch_active {
                    if let Some((watch_user_id, _)) = user.as_ref() {
                        match accrue_live_watch_points(
                            &state.db, *watch_user_id, broadcast_id, &session_id
                        ).await {
                            Ok(Some((balance, earned))) if earned > 0 => {
                                if sender.send(points_update_message(&state.db, *watch_user_id, broadcast_id, balance, earned).await).await.is_err() {
                                    break;
                                }
                            }
                            Ok(_) => {}
                            Err(err) => tracing::error!("Live watch-time heartbeat failed: {err}"),
                        }
                    }
                }

                update_viewer_count(&state.db, broadcast_id).await;
            }
        }
    }

    // Capture the final short interval when a viewer disconnects.
    if watch_active {
        if let Some((watch_user_id, _)) = user.as_ref() {
            if let Err(err) =
                accrue_live_watch_points(&state.db, *watch_user_id, broadcast_id, &session_id).await
            {
                tracing::error!("Final live watch-time accrual failed: {err}");
            }
        }
    }

    cleanup_viewer(&state, broadcast_id, &session_id).await;
}

async fn cleanup_viewer(state: &LiveState, broadcast_id: i64, session_id: &str) {
    if let Err(err) = sqlx::query(
        "DELETE FROM live_point_watch_leases WHERE session_id = $1 AND broadcast_id = $2",
    )
    .bind(session_id)
    .bind(broadcast_id)
    .execute(&state.db)
    .await
    {
        tracing::error!("Live watch lease cleanup failed: {err}");
    }

    if let Err(err) =
        sqlx::query("DELETE FROM live_viewer_sessions WHERE session_id = $1 AND broadcast_id = $2")
            .bind(session_id)
            .bind(broadcast_id)
            .execute(&state.db)
            .await
    {
        tracing::error!("Live viewer cleanup failed: {err}");
    }

    update_viewer_count(&state.db, broadcast_id).await;
}

#[derive(Deserialize)]
struct ReactionInput {
    reaction: String,
}

async fn send_reaction(
    State(state): State<LiveState>,
    headers: HeaderMap,
    Path(broadcast_id): Path<i64>,
    Json(input): Json<ReactionInput>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let (user_id, username) = require_user(&state.db, &headers).await?;

    const ALLOWED: &[&str] = &["clap", "love", "wow", "angry", "laugh"];
    if !ALLOWED.contains(&input.reaction.as_str()) {
        return Err(api_error(StatusCode::BAD_REQUEST, "Invalid reaction."));
    }

    let mut tx = state.db.begin().await.map_err(|err| {
        tracing::error!("Reaction transaction start failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not send reaction.",
        )
    })?;

    let lock_key = format!("{broadcast_id}:{user_id}");
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(lock_key)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Reaction cooldown lock failed: {err}");
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not send reaction.",
            )
        })?;

    let live: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM live_broadcasts WHERE id = $1 AND status = 'live')",
    )
    .bind(broadcast_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Reaction live check failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not send reaction.",
        )
    })?;

    if !live {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "Live broadcast not found.",
        ));
    }

    // A continuous burst allows 20 reactions. Six seconds of inactivity
    // resets the burst. The advisory transaction lock serializes requests
    // from the same user and broadcast across tabs and devices.
    let burst_count: i64 = sqlx::query_scalar(
        r#"
        WITH recent AS (
            SELECT id, created_at
            FROM live_hype_events
            WHERE broadcast_id = $1 AND user_id = $2
            ORDER BY created_at DESC, id DESC
            LIMIT 20
        ),
        ordered AS (
            SELECT
                id,
                created_at,
                LAG(created_at) OVER (
                    ORDER BY created_at DESC, id DESC
                ) AS newer_at
            FROM recent
        ),
        grouped AS (
            SELECT
                id,
                created_at,
                SUM(
                    CASE
                        WHEN newer_at IS NOT NULL
                         AND newer_at - created_at >= INTERVAL '6 seconds'
                        THEN 1
                        ELSE 0
                    END
                ) OVER (
                    ORDER BY created_at DESC, id DESC
                    ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW
                ) AS burst_group
            FROM ordered
        )
        SELECT CASE
            WHEN COALESCE(
                NOW() - MAX(created_at) >= INTERVAL '6 seconds',
                TRUE
            ) THEN 0::bigint
            ELSE COUNT(*)::bigint
        END
        FROM grouped
        WHERE burst_group = 0
        "#,
    )
    .bind(broadcast_id)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Reaction burst lookup failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not check reaction limit.",
        )
    })?;

    if burst_count >= 20 {
        return Err(api_error(
            StatusCode::TOO_MANY_REQUESTS,
            "You've sent 20 reactions. Wait 6 seconds before your next burst.",
        ));
    }

    let event_id: i64 = sqlx::query_scalar(
        r#"
        INSERT INTO live_hype_events (broadcast_id, user_id, reaction)
        VALUES ($1, $2, $3)
        RETURNING id
        "#,
    )
    .bind(broadcast_id)
    .bind(user_id)
    .bind(&input.reaction)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Reaction insert failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not send reaction.",
        )
    })?;

    tx.commit().await.map_err(|err| {
        tracing::error!("Reaction transaction commit failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not send reaction.",
        )
    })?;

    let totals = sqlx::query_as::<_, (String, i64)>(
        r#"
        SELECT reaction, COUNT(*)::bigint
        FROM live_hype_events
        WHERE broadcast_id = $1
          AND created_at > NOW() - INTERVAL '60 seconds'
        GROUP BY reaction
        "#,
    )
    .bind(broadcast_id)
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let counts: serde_json::Map<String, Value> = totals
        .into_iter()
        .map(|(name, count)| (name, json!(count)))
        .collect();

    let total_hype: i64 =
        sqlx::query_scalar("SELECT COUNT(*)::bigint FROM live_hype_events WHERE broadcast_id = $1")
            .bind(broadcast_id)
            .fetch_one(&state.db)
            .await
            .unwrap_or(0);

    // Broadcast the accepted reaction and lifetime total to every viewer.
    let reaction = input.reaction.clone();
    let event = json!({
        "type": "live.reaction",
        "id": event_id,
        "reaction": reaction,
        "username": username,
        "counts": counts.clone(),
        "total_hype": total_hype
    })
    .to_string();

    let _ = state.room(broadcast_id).send(event);

    Ok(Json(json!({
        "id": event_id,
        "reaction": reaction,
        "counts": counts,
        "burst_count": burst_count + 1,
        "burst_limit": 20,
        "cooldown_seconds": 6,
        "total_hype": total_hype
    })))
}

#[derive(Deserialize)]
struct RewardInput {
    title: String,
    #[serde(default)]
    description: String,
    cost: i64,
    #[serde(default)]
    cooldown_seconds: i32,
}

async fn require_broadcast_owner(
    db: &PgPool,
    headers: &HeaderMap,
    broadcast_id: i64,
) -> Result<(i64, String), (StatusCode, Json<Value>)> {
    let (user_id, username) = require_user(db, headers).await?;

    let owns: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM live_broadcasts WHERE id = $1 AND user_id = $2)",
    )
    .bind(broadcast_id)
    .bind(user_id)
    .fetch_one(db)
    .await
    .map_err(|err| {
        tracing::error!("Reward ownership check failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not verify ownership.",
        )
    })?;

    if !owns {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only the broadcast owner can manage rewards.",
        ));
    }

    Ok((user_id, username))
}

async fn list_rewards(
    State(state): State<LiveState>,
    Path(broadcast_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let creator_id: Option<i64> =
        sqlx::query_scalar("SELECT user_id FROM live_broadcasts WHERE id = $1 AND status = 'live'")
            .bind(broadcast_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|err| {
                tracing::error!("Reward broadcast lookup failed: {err}");
                api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load rewards.")
            })?;

    let Some(creator_id) = creator_id else {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "Live broadcast not found.",
        ));
    };

    let viewer = crate::auth::session_user(&state.db, &headers)
        .await
        .map_err(|err| {
            tracing::error!("Reward session lookup failed: {err}");
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify your session.",
            )
        })?;

    let is_owner = viewer.as_ref().map(|u| u.0 == creator_id).unwrap_or(false);

    let rewards = sqlx::query_as::<_, (i64, String, String, i64, i32, bool)>(
        r#"
        SELECT id, title, description, point_cost, cooldown_seconds, enabled
        FROM live_rewards
        WHERE broadcast_id = $1
          AND (enabled = TRUE OR $2 = TRUE)
        ORDER BY enabled DESC, point_cost ASC, id ASC
        "#,
    )
    .bind(broadcast_id)
    .bind(is_owner)
    .fetch_all(&state.db)
    .await
    .map_err(|err| {
        tracing::error!("Reward list failed: {err}");
        api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load rewards.")
    })?;

    let items: Vec<Value> = rewards
        .into_iter()
        .map(
            |(id, title, description, cost, cooldown_seconds, enabled)| {
                json!({
                    "id": id,
                    "title": title,
                    "description": description,
                    "cost": cost,
                    "cooldown_seconds": cooldown_seconds,
                    "enabled": enabled
                })
            },
        )
        .collect();

    Ok(Json(json!({
        "rewards": items,
        "is_owner": is_owner
    })))
}

async fn create_reward(
    State(state): State<LiveState>,
    headers: HeaderMap,
    Path(broadcast_id): Path<i64>,
    Json(input): Json<RewardInput>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let (creator_id, _) = require_broadcast_owner(&state.db, &headers, broadcast_id).await?;

    let title = input.title.trim();
    let description = input.description.trim();

    if title.is_empty() || title.chars().count() > 100 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Reward title must contain 1 to 100 characters.",
        ));
    }
    if description.chars().count() > 240 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Reward description cannot exceed 240 characters.",
        ));
    }
    if !(1..=1_000_000).contains(&input.cost) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Reward cost must be between 1 and 1,000,000 points.",
        ));
    }
    if !(0..=86400).contains(&input.cooldown_seconds) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Cooldown must be between 0 and 86,400 seconds.",
        ));
    }

    let result = sqlx::query_as::<_, (i64, String, String, i64, i32)>(
        r#"
        INSERT INTO live_rewards
            (broadcast_id, title, description, point_cost, cooldown_seconds, enabled)
        SELECT $1, $2, $3, $4, $5, TRUE
        WHERE EXISTS (
            SELECT 1 FROM live_broadcasts
            WHERE id = $1 AND user_id = $6 AND status = 'live'
        )
        RETURNING id, title, description, point_cost, cooldown_seconds
        "#,
    )
    .bind(broadcast_id)
    .bind(title)
    .bind(description)
    .bind(input.cost)
    .bind(input.cooldown_seconds)
    .bind(creator_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|err| {
        tracing::error!("Reward creation failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not create reward.",
        )
    })?;

    let Some((id, title, description, cost, cooldown)) = result else {
        return Err(api_error(
            StatusCode::CONFLICT,
            "Broadcast is no longer live.",
        ));
    };

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": id,
            "title": title,
            "description": description,
            "cost": cost,
            "cooldown_seconds": cooldown,
            "enabled": true
        })),
    ))
}

async fn deactivate_reward(
    State(state): State<LiveState>,
    headers: HeaderMap,
    Path((broadcast_id, reward_id)): Path<(i64, i64)>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let (creator_id, _) = require_broadcast_owner(&state.db, &headers, broadcast_id).await?;

    let result =
        sqlx::query("UPDATE live_rewards SET enabled = FALSE WHERE id = $1 AND broadcast_id = $2")
            .bind(reward_id)
            .bind(broadcast_id)
            .execute(&state.db)
            .await
            .map_err(|err| {
                tracing::error!("Reward deactivation failed: {err}");
                api_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not deactivate reward.",
                )
            })?;

    let _ = creator_id;

    if result.rows_affected() == 0 {
        return Err(api_error(StatusCode::NOT_FOUND, "Reward not found."));
    }

    Ok(Json(json!({"success": true})))
}

async fn redeem_reward(
    State(state): State<LiveState>,
    headers: HeaderMap,
    Path((broadcast_id, reward_id)): Path<(i64, i64)>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let (viewer_id, username) = require_user(&state.db, &headers).await?;

    let mut tx = state.db.begin().await.map_err(|err| {
        tracing::error!("Reward transaction failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not redeem reward.",
        )
    })?;

    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(viewer_id)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Reward spending lock failed: {err}");
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not redeem reward.",
            )
        })?;

    let reward = sqlx::query_as::<_, (i64, String, i64, i32)>(
        r#"
        SELECT b.user_id, r.title, r.point_cost, r.cooldown_seconds
        FROM live_rewards r
        JOIN live_broadcasts b ON b.id = r.broadcast_id
        WHERE r.id = $1
          AND r.broadcast_id = $2
          AND r.enabled = TRUE
          AND b.status = 'live'
        FOR UPDATE OF r
        "#,
    )
    .bind(reward_id)
    .bind(broadcast_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Reward lookup failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not redeem reward.",
        )
    })?;

    let Some((creator_id, title, cost, cooldown_seconds)) = reward else {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "Reward is no longer available.",
        ));
    };

    if creator_id == viewer_id {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "You cannot redeem your own reward.",
        ));
    }

    if cooldown_seconds > 0 {
        let cooling_down: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS (
                SELECT 1 FROM live_reward_redemptions
                WHERE reward_id = $1
                  AND user_id = $2
                  AND status <> 'rejected'
                  AND created_at > NOW() - make_interval(secs => $3::double precision)
            )
            "#,
        )
        .bind(reward_id)
        .bind(viewer_id)
        .bind(cooldown_seconds)
        .fetch_one(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Reward cooldown lookup failed: {err}");
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not redeem reward.",
            )
        })?;

        if cooling_down {
            return Err(api_error(
                StatusCode::TOO_MANY_REQUESTS,
                "This reward is on cooldown.",
            ));
        }
    }

    sqlx::query(
        "INSERT INTO live_point_balances (user_id, balance) VALUES ($1, 0) ON CONFLICT DO NOTHING",
    )
    .bind(viewer_id)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Balance initialization failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not redeem reward.",
        )
    })?;

    let balance: i64 =
        sqlx::query_scalar("SELECT balance FROM live_point_balances WHERE user_id = $1 FOR UPDATE")
            .bind(viewer_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|err| {
                tracing::error!("Balance lookup failed: {err}");
                api_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not redeem reward.",
                )
            })?;

    if balance < cost {
        return Err(api_error(
            StatusCode::PAYMENT_REQUIRED,
            "You do not have enough activity points.",
        ));
    }

    let new_balance: i64 = sqlx::query_scalar(
        "UPDATE live_point_balances SET balance = balance - $2, updated_at = NOW() WHERE user_id = $1 RETURNING balance"
    )
    .bind(viewer_id)
    .bind(cost)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Balance deduction failed: {err}");
        api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not redeem reward.")
    })?;

    sqlx::query(
        r#"
        INSERT INTO live_activity_point_ledger
            (user_id, broadcast_id, amount, reason)
        VALUES ($1, $2, $3, 'reward_redemption')
        "#,
    )
    .bind(viewer_id)
    .bind(broadcast_id)
    .bind(-cost)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Reward ledger insert failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not redeem reward.",
        )
    })?;

    let redemption_id: i64 = sqlx::query_scalar(
        r#"
        INSERT INTO live_reward_redemptions
            (reward_id, user_id, status, points_spent)
        VALUES ($1, $2, 'pending', $3)
        RETURNING id
        "#,
    )
    .bind(reward_id)
    .bind(viewer_id)
    .bind(cost)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Redemption insert failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not redeem reward.",
        )
    })?;

    tx.commit().await.map_err(|err| {
        tracing::error!("Reward transaction commit failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not redeem reward.",
        )
    })?;

    let _ = state.room(broadcast_id).send(
        json!({
            "type": "live.reward.redeemed",
            "redemption_id": redemption_id,
            "reward_title": title,
            "username": username,
            "points_spent": cost
        })
        .to_string(),
    );

    Ok(Json(json!({
        "success": true,
        "redemption_id": redemption_id,
        "balance": new_balance,
        "points_spent": cost,
        "message": "Reward redeemed. Your request is pending."
    })))
}

async fn list_redemptions(
    State(state): State<LiveState>,
    headers: HeaderMap,
    Path(broadcast_id): Path<i64>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_broadcast_owner(&state.db, &headers, broadcast_id).await?;

    let rows = sqlx::query_as::<_, (i64, String, String, i64, String, String)>(
        r#"
        SELECT r.id, rw.title, u.username, r.points_spent,
               r.status, r.created_at::text
        FROM live_reward_redemptions r
        JOIN live_rewards rw ON rw.id = r.reward_id
        JOIN users u ON u.id = r.user_id
        WHERE rw.broadcast_id = $1
        ORDER BY
            CASE r.status WHEN 'pending' THEN 0 WHEN 'accepted' THEN 1 ELSE 2 END,
            r.created_at DESC
        LIMIT 100
        "#,
    )
    .bind(broadcast_id)
    .fetch_all(&state.db)
    .await
    .map_err(|err| {
        tracing::error!("Redemption list failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load redemption requests.",
        )
    })?;

    let items: Vec<Value> = rows
        .into_iter()
        .map(|(id, title, username, points, status, created_at)| {
            json!({
                "id": id,
                "title": title,
                "username": username,
                "points_spent": points,
                "status": status,
                "created_at": created_at
            })
        })
        .collect();

    Ok(Json(json!({"redemptions": items})))
}

async fn fulfill_redemption(
    State(state): State<LiveState>,
    headers: HeaderMap,
    Path((broadcast_id, redemption_id)): Path<(i64, i64)>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_broadcast_owner(&state.db, &headers, broadcast_id).await?;

    let result = sqlx::query(
        r#"
        UPDATE live_reward_redemptions r
        SET status = 'completed', updated_at = NOW()
        FROM live_rewards rw
        WHERE rw.id = r.reward_id
          AND r.id = $1
          AND rw.broadcast_id = $2
          AND r.status IN ('pending', 'accepted')
        "#,
    )
    .bind(redemption_id)
    .bind(broadcast_id)
    .execute(&state.db)
    .await
    .map_err(|err| {
        tracing::error!("Reward fulfillment failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not fulfill reward.",
        )
    })?;

    if result.rows_affected() == 0 {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "Pending redemption not found.",
        ));
    }

    Ok(Json(json!({"success": true})))
}

async fn point_balance(
    State(state): State<LiveState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let (user_id, _) = require_user(&state.db, &headers).await?;

    let balance: i64 = sqlx::query_scalar(
        "SELECT COALESCE((SELECT balance FROM live_point_balances WHERE user_id = $1), 0)",
    )
    .bind(user_id)
    .fetch_one(&state.db)
    .await
    .map_err(|err| {
        tracing::error!("Live point balance lookup failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load your points.",
        )
    })?;

    Ok(Json(json!({ "balance": balance })))
}

#[derive(Deserialize)]
struct AddLiveModeratorInput {
    username: String,
}

#[derive(Deserialize)]
struct LiveChatActionInput {
    #[serde(default)]
    seconds: Option<i64>,
    #[serde(default)]
    reason: String,
}

async fn require_live_moderator(
    db: &PgPool,
    headers: &HeaderMap,
    broadcast_id: i64,
) -> Result<(i64, String, bool), (StatusCode, Json<Value>)> {
    let (user_id, username) = require_user(db, headers).await?;

    let role = sqlx::query_as::<_, (bool, bool)>(
        r#"
        SELECT
            b.user_id = $2,
            EXISTS (
                SELECT 1 FROM live_chat_moderators m
                WHERE m.broadcast_id = b.id AND m.user_id = $2
            )
        FROM live_broadcasts b
        WHERE b.id = $1
        "#,
    )
    .bind(broadcast_id)
    .bind(user_id)
    .fetch_optional(db)
    .await
    .map_err(|err| {
        tracing::error!("Live chat moderator lookup failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not verify moderation permissions.",
        )
    })?;

    let Some((is_owner, is_moderator)) = role else {
        return Err(api_error(StatusCode::NOT_FOUND, "Broadcast not found."));
    };

    if !is_owner && !is_moderator {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Live chat moderation permission required.",
        ));
    }

    let restricted: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM live_chat_restrictions
            WHERE broadcast_id = $1 AND user_id = $2
              AND (expires_at IS NULL OR expires_at > NOW())
        )
        "#,
    )
    .bind(broadcast_id)
    .bind(user_id)
    .fetch_one(db)
    .await
    .map_err(|err| {
        tracing::error!("Moderator restriction lookup failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not verify moderation access.",
        )
    })?;

    if restricted {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Your chat restriction suspends your moderation permissions.",
        ));
    }

    Ok((user_id, username, is_owner))
}

async fn validate_moderation_target(
    db: &PgPool,
    broadcast_id: i64,
    actor_id: i64,
    actor_is_owner: bool,
    target_id: i64,
) -> Result<(), (StatusCode, Json<Value>)> {
    if actor_id == target_id {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "You cannot moderate yourself.",
        ));
    }

    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id = $1)")
        .bind(target_id)
        .fetch_one(db)
        .await
        .map_err(|err| {
            tracing::error!("Moderation target lookup failed: {err}");
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify the target user.",
            )
        })?;

    if !exists {
        return Err(api_error(StatusCode::NOT_FOUND, "User not found."));
    }

    let is_owner: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM live_broadcasts WHERE id = $1 AND user_id = $2)",
    )
    .bind(broadcast_id)
    .bind(target_id)
    .fetch_one(db)
    .await
    .map_err(|err| {
        tracing::error!("Moderation owner lookup failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not verify the target user.",
        )
    })?;

    if is_owner {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "The broadcaster cannot be moderated.",
        ));
    }

    if !actor_is_owner {
        let is_moderator: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM live_chat_moderators WHERE broadcast_id = $1 AND user_id = $2)",
        )
        .bind(broadcast_id)
        .bind(target_id)
        .fetch_one(db)
        .await
        .map_err(|err| {
            tracing::error!("Moderation role lookup failed: {err}");
            api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not verify the target user's role.")
        })?;

        if is_moderator {
            return Err(api_error(
                StatusCode::FORBIDDEN,
                "Moderators cannot moderate other moderators.",
            ));
        }
    }

    Ok(())
}

async fn list_live_moderators(
    State(state): State<LiveState>,
    Path(broadcast_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_broadcast_owner(&state.db, &headers, broadcast_id).await?;

    let moderators = sqlx::query_as::<_, (i64, String, String)>(
        r#"
        SELECT u.id, u.username, m.created_at::text
        FROM live_chat_moderators m
        JOIN users u ON u.id = m.user_id
        WHERE m.broadcast_id = $1
        ORDER BY u.username
        "#,
    )
    .bind(broadcast_id)
    .fetch_all(&state.db)
    .await
    .map_err(|err| {
        tracing::error!("Live moderator list failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load moderators.",
        )
    })?;

    let items: Vec<Value> = moderators
        .into_iter()
        .map(|(id, username, created_at)| {
            json!({"user_id": id, "username": username, "created_at": created_at})
        })
        .collect();

    Ok(Json(json!({"moderators": items})))
}

async fn add_live_moderator(
    State(state): State<LiveState>,
    Path(broadcast_id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<AddLiveModeratorInput>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let (owner_id, _) = require_broadcast_owner(&state.db, &headers, broadcast_id).await?;

    let username = input.username.trim();
    if username.is_empty() || username.chars().count() > 32 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Enter a valid username.",
        ));
    }

    let target = sqlx::query_as::<_, (i64, String)>(
        "SELECT id, username FROM users WHERE LOWER(username) = LOWER($1)",
    )
    .bind(username)
    .fetch_optional(&state.db)
    .await
    .map_err(|err| {
        tracing::error!("Moderator account lookup failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not find that account.",
        )
    })?;

    let Some((user_id, canonical_username)) = target else {
        return Err(api_error(StatusCode::NOT_FOUND, "User not found."));
    };

    if user_id == owner_id {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "The broadcaster is already the owner.",
        ));
    }

    let inserted = sqlx::query(
        r#"
        INSERT INTO live_chat_moderators (broadcast_id, user_id, added_by)
        VALUES ($1, $2, $3)
        ON CONFLICT (broadcast_id, user_id) DO NOTHING
        "#,
    )
    .bind(broadcast_id)
    .bind(user_id)
    .bind(owner_id)
    .execute(&state.db)
    .await
    .map_err(|err| {
        tracing::error!("Live moderator creation failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not add moderator.",
        )
    })?;

    if inserted.rows_affected() == 0 {
        return Err(api_error(
            StatusCode::CONFLICT,
            "That user is already a moderator.",
        ));
    }

    let _ = state.room(broadcast_id).send(
        json!({
            "type": "chat.moderator.updated",
            "user_id": user_id,
            "is_moderator": true
        })
        .to_string(),
    );

    Ok(Json(json!({
        "user_id": user_id,
        "username": canonical_username,
        "message": "Moderator added."
    })))
}

async fn remove_live_moderator(
    State(state): State<LiveState>,
    Path((broadcast_id, user_id)): Path<(i64, i64)>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_broadcast_owner(&state.db, &headers, broadcast_id).await?;

    let result =
        sqlx::query("DELETE FROM live_chat_moderators WHERE broadcast_id = $1 AND user_id = $2")
            .bind(broadcast_id)
            .bind(user_id)
            .execute(&state.db)
            .await
            .map_err(|err| {
                tracing::error!("Live moderator removal failed: {err}");
                api_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not remove moderator.",
                )
            })?;

    if result.rows_affected() == 0 {
        return Err(api_error(StatusCode::NOT_FOUND, "Moderator not found."));
    }

    let _ = state.room(broadcast_id).send(
        json!({
            "type": "chat.moderator.updated",
            "user_id": user_id,
            "is_moderator": false
        })
        .to_string(),
    );

    Ok(Json(json!({"message": "Moderator removed."})))
}

async fn delete_live_chat_message(
    State(state): State<LiveState>,
    Path((broadcast_id, message_id)): Path<(i64, i64)>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let (actor_id, _, is_owner) = require_live_moderator(&state.db, &headers, broadcast_id).await?;

    let target_id = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT user_id FROM live_chat_messages
        WHERE id = $1 AND broadcast_id = $2 AND deleted_at IS NULL
        "#,
    )
    .bind(message_id)
    .bind(broadcast_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|err| {
        tracing::error!("Live chat message lookup failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load that message.",
        )
    })?
    .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "Message not found."))?;

    validate_moderation_target(&state.db, broadcast_id, actor_id, is_owner, target_id).await?;

    let result = sqlx::query(
        r#"
        UPDATE live_chat_messages
        SET deleted_at = NOW(), deleted_by = $3,
            deletion_reason = 'Removed by moderator'
        WHERE id = $1 AND broadcast_id = $2 AND deleted_at IS NULL
        "#,
    )
    .bind(message_id)
    .bind(broadcast_id)
    .bind(actor_id)
    .execute(&state.db)
    .await
    .map_err(|err| {
        tracing::error!("Live chat message deletion failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not remove that message.",
        )
    })?;

    if result.rows_affected() == 0 {
        return Err(api_error(StatusCode::NOT_FOUND, "Message not found."));
    }

    let _ = state
        .room(broadcast_id)
        .send(json!({"type": "chat.message.deleted", "message_id": message_id}).to_string());

    Ok(Json(json!({"message": "Chat message removed."})))
}

async fn apply_live_chat_restriction(
    state: &LiveState,
    headers: &HeaderMap,
    broadcast_id: i64,
    target_id: i64,
    input: LiveChatActionInput,
    kind: &'static str,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let (actor_id, _, is_owner) = require_live_moderator(&state.db, headers, broadcast_id).await?;

    validate_moderation_target(&state.db, broadcast_id, actor_id, is_owner, target_id).await?;

    let seconds = if kind == "timeout" {
        let seconds = input.seconds.unwrap_or(0);
        if !(60..=86400).contains(&seconds) {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "Timeout duration must be between 60 seconds and 24 hours.",
            ));
        }
        seconds
    } else {
        0
    };

    let reason = input.reason.trim();
    if reason.chars().count() > 300 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Reason cannot exceed 300 characters.",
        ));
    }

    let expires_at = sqlx::query_scalar::<_, Option<String>>(
        r#"
        INSERT INTO live_chat_restrictions
            (broadcast_id, user_id, restriction_type, expires_at, reason, created_by)
        VALUES (
            $1, $2, $3,
            CASE WHEN $3 = 'ban' THEN NULL
                 ELSE NOW() + ($4::double precision * INTERVAL '1 second')
            END,
            $5, $6
        )
        ON CONFLICT (broadcast_id, user_id) DO UPDATE SET
            restriction_type = EXCLUDED.restriction_type,
            expires_at = EXCLUDED.expires_at,
            reason = EXCLUDED.reason,
            created_by = EXCLUDED.created_by,
            updated_at = NOW()
        RETURNING expires_at::text
        "#,
    )
    .bind(broadcast_id)
    .bind(target_id)
    .bind(kind)
    .bind(seconds)
    .bind(reason)
    .bind(actor_id)
    .fetch_one(&state.db)
    .await
    .map_err(|err| {
        tracing::error!("Live chat restriction failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not restrict that user.",
        )
    })?;

    let _ = state.room(broadcast_id).send(
        json!({
            "type": "chat.user.restricted",
            "user_id": target_id,
            "restriction_type": kind,
            "expires_at": expires_at
        })
        .to_string(),
    );

    Ok(Json(json!({
        "user_id": target_id,
        "restriction_type": kind,
        "expires_at": expires_at,
        "message": if kind == "ban" { "User banned from this live chat." } else { "User timed out." }
    })))
}

async fn timeout_live_chat_user(
    State(state): State<LiveState>,
    Path((broadcast_id, user_id)): Path<(i64, i64)>,
    headers: HeaderMap,
    Json(input): Json<LiveChatActionInput>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    apply_live_chat_restriction(&state, &headers, broadcast_id, user_id, input, "timeout").await
}

async fn ban_live_chat_user(
    State(state): State<LiveState>,
    Path((broadcast_id, user_id)): Path<(i64, i64)>,
    headers: HeaderMap,
    Json(input): Json<LiveChatActionInput>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    apply_live_chat_restriction(&state, &headers, broadcast_id, user_id, input, "ban").await
}

async fn clear_live_chat_restriction(
    State(state): State<LiveState>,
    Path((broadcast_id, user_id)): Path<(i64, i64)>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let (actor_id, _, is_owner) = require_live_moderator(&state.db, &headers, broadcast_id).await?;

    validate_moderation_target(&state.db, broadcast_id, actor_id, is_owner, user_id).await?;

    let result =
        sqlx::query("DELETE FROM live_chat_restrictions WHERE broadcast_id = $1 AND user_id = $2")
            .bind(broadcast_id)
            .bind(user_id)
            .execute(&state.db)
            .await
            .map_err(|err| {
                tracing::error!("Live chat restriction removal failed: {err}");
                api_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not remove that restriction.",
                )
            })?;

    if result.rows_affected() == 0 {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "No active restriction found.",
        ));
    }

    let _ = state
        .room(broadcast_id)
        .send(json!({"type": "chat.user.unrestricted", "user_id": user_id}).to_string());

    Ok(Json(json!({"message": "Chat restriction removed."})))
}

async fn list_live_restrictions(
    State(state): State<LiveState>,
    Path(broadcast_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_live_moderator(&state.db, &headers, broadcast_id).await?;

    let restrictions = sqlx::query_as::<_, (i64, String, String, Option<String>, String)>(
        r#"
        SELECT r.user_id, u.username, r.restriction_type,
               r.expires_at::text, r.reason
        FROM live_chat_restrictions r
        JOIN users u ON u.id = r.user_id
        WHERE r.broadcast_id = $1
          AND (r.expires_at IS NULL OR r.expires_at > NOW())
        ORDER BY r.created_at DESC
        "#,
    )
    .bind(broadcast_id)
    .fetch_all(&state.db)
    .await
    .map_err(|err| {
        tracing::error!("Live chat restriction list failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load chat restrictions.",
        )
    })?;

    let items: Vec<Value> = restrictions
        .into_iter()
        .map(
            |(user_id, username, restriction_type, expires_at, reason)| {
                json!({
                    "user_id": user_id,
                    "username": username,
                    "restriction_type": restriction_type,
                    "expires_at": expires_at,
                    "reason": reason
                })
            },
        )
        .collect();

    Ok(Json(json!({"restrictions": items})))
}

async fn load_live_poll(
    db: &PgPool,
    broadcast_id: i64,
    user_id: Option<i64>,
) -> Result<Option<Value>, sqlx::Error> {
    let poll = sqlx::query_as::<_, (i64, String, String, String, Option<String>)>(
        r#"
        SELECT id, question, status, created_at::text, closed_at::text
        FROM live_polls
        WHERE broadcast_id = $1
        ORDER BY CASE WHEN status = 'active' THEN 0 ELSE 1 END,
                 created_at DESC, id DESC
        LIMIT 1
        "#,
    )
    .bind(broadcast_id)
    .fetch_optional(db)
    .await?;

    let Some((id, question, status, created_at, closed_at)) = poll else {
        return Ok(None);
    };

    let options = sqlx::query_as::<_, (i64, String, i64)>(
        r#"
        SELECT o.id, o.option_text, COUNT(v.user_id)::bigint
        FROM live_poll_options o
        LEFT JOIN live_poll_votes v
            ON v.poll_id = o.poll_id AND v.option_id = o.id
        WHERE o.poll_id = $1
        GROUP BY o.id, o.option_text, o.position
        ORDER BY o.position
        "#,
    )
    .bind(id)
    .fetch_all(db)
    .await?;

    let total_votes: i64 = options.iter().map(|(_, _, count)| *count).sum();

    let has_voted = if let Some(viewer_id) = user_id {
        sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM live_poll_votes WHERE poll_id = $1 AND user_id = $2)",
        )
        .bind(id)
        .bind(viewer_id)
        .fetch_one(db)
        .await?
    } else {
        false
    };

    let option_items: Vec<Value> = options
        .into_iter()
        .map(|(option_id, option_text, votes)| {
            json!({
                "id": option_id,
                "text": option_text,
                "votes": votes
            })
        })
        .collect();

    Ok(Some(json!({
        "id": id,
        "question": question,
        "status": status,
        "created_at": created_at,
        "closed_at": closed_at,
        "options": option_items,
        "total_votes": total_votes,
        "has_voted": has_voted
    })))
}

async fn get_live_poll(
    State(state): State<LiveState>,
    Path(broadcast_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if !is_live(&state.db, broadcast_id).await.map_err(|err| {
        tracing::error!("Live poll status lookup failed: {err}");
        api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load poll.")
    })? {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "Live broadcast not found.",
        ));
    }

    let viewer_id = session_user(&state.db, &headers)
        .await
        .map_err(|err| {
            tracing::error!("Live poll session lookup failed: {err}");
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify session.",
            )
        })?
        .map(|(id, _)| id);

    let poll = load_live_poll(&state.db, broadcast_id, viewer_id)
        .await
        .map_err(|err| {
            tracing::error!("Live poll lookup failed: {err}");
            api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load poll.")
        })?;

    Ok(Json(json!({ "poll": poll })))
}

#[derive(Deserialize)]
struct CreateLivePollInput {
    question: String,
    options: Vec<String>,
}

async fn create_live_poll(
    State(state): State<LiveState>,
    Path(broadcast_id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<CreateLivePollInput>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let (creator_id, _, _) = require_live_moderator(&state.db, &headers, broadcast_id).await?;

    let question = input.question.trim();
    if question.is_empty() || question.chars().count() > 200 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "The poll question must contain 1–200 characters.",
        ));
    }

    if !(2..=6).contains(&input.options.len()) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "A poll must have between 2 and 6 options.",
        ));
    }

    let options: Vec<String> = input
        .options
        .iter()
        .map(|option| option.trim().to_owned())
        .collect();

    for (index, option) in options.iter().enumerate() {
        if option.is_empty() || option.chars().count() > 100 {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "Each poll option must contain 1–100 characters.",
            ));
        }

        if options[..index]
            .iter()
            .any(|previous| previous.eq_ignore_ascii_case(option))
        {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "Poll options must be unique.",
            ));
        }
    }

    let mut tx = state.db.begin().await.map_err(|err| {
        tracing::error!("Live poll transaction failed: {err}");
        api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not create poll.")
    })?;

    let live_broadcast = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM live_broadcasts WHERE id = $1 AND status = 'live' FOR UPDATE",
    )
    .bind(broadcast_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Live poll broadcast lookup failed: {err}");
        api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not create poll.")
    })?;

    if live_broadcast.is_none() {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "Live broadcast not found.",
        ));
    }

    let active_exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM live_polls WHERE broadcast_id = $1 AND status = 'active')",
    )
    .bind(broadcast_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Active live poll lookup failed: {err}");
        api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not create poll.")
    })?;

    if active_exists {
        return Err(api_error(
            StatusCode::CONFLICT,
            "A poll is already active. Close it before creating another.",
        ));
    }

    let poll_id = sqlx::query_scalar::<_, i64>(
        r#"
        INSERT INTO live_polls (broadcast_id, created_by, question)
        VALUES ($1, $2, $3)
        RETURNING id
        "#,
    )
    .bind(broadcast_id)
    .bind(creator_id)
    .bind(question)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Live poll creation failed: {err}");
        api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not create poll.")
    })?;

    for (index, option) in options.iter().enumerate() {
        sqlx::query(
            "INSERT INTO live_poll_options (poll_id, option_text, position) VALUES ($1, $2, $3)",
        )
        .bind(poll_id)
        .bind(option)
        .bind((index + 1) as i16)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Live poll option creation failed: {err}");
            api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not create poll.")
        })?;
    }

    tx.commit().await.map_err(|err| {
        tracing::error!("Live poll transaction commit failed: {err}");
        api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not create poll.")
    })?;

    let poll = load_live_poll(&state.db, broadcast_id, None)
        .await
        .map_err(|err| {
            tracing::error!("Created live poll lookup failed: {err}");
            api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load poll.")
        })?
        .unwrap_or(Value::Null);

    let _ = state.room(broadcast_id).send(
        json!({
            "type": "live.poll.updated",
            "poll": poll
        })
        .to_string(),
    );

    Ok(Json(json!({ "poll": poll })))
}

#[derive(Deserialize)]
struct VoteLivePollInput {
    option_id: i64,
}

async fn vote_live_poll(
    State(state): State<LiveState>,
    Path((broadcast_id, poll_id)): Path<(i64, i64)>,
    headers: HeaderMap,
    Json(input): Json<VoteLivePollInput>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let (user_id, _) = require_user(&state.db, &headers).await?;

    let mut tx = state.db.begin().await.map_err(|err| {
        tracing::error!("Live poll vote transaction failed: {err}");
        api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not submit vote.")
    })?;

    let active_poll = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT p.id
        FROM live_polls p
        JOIN live_broadcasts b ON b.id = p.broadcast_id
        WHERE p.id = $1
          AND p.broadcast_id = $2
          AND p.status = 'active'
          AND b.status = 'live'
        FOR UPDATE OF p
        "#,
    )
    .bind(poll_id)
    .bind(broadcast_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Live poll vote lookup failed: {err}");
        api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not submit vote.")
    })?;

    if active_poll.is_none() {
        return Err(api_error(
            StatusCode::CONFLICT,
            "This poll is no longer active.",
        ));
    }

    let option_exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM live_poll_options WHERE poll_id = $1 AND id = $2)",
    )
    .bind(poll_id)
    .bind(input.option_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Live poll option lookup failed: {err}");
        api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not submit vote.")
    })?;

    if !option_exists {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "That option does not belong to this poll.",
        ));
    }

    let inserted = sqlx::query_scalar::<_, i64>(
        r#"
        INSERT INTO live_poll_votes (poll_id, option_id, user_id)
        VALUES ($1, $2, $3)
        ON CONFLICT (poll_id, user_id) DO NOTHING
        RETURNING user_id
        "#,
    )
    .bind(poll_id)
    .bind(input.option_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Live poll vote insert failed: {err}");
        api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not submit vote.")
    })?;

    if inserted.is_none() {
        return Err(api_error(
            StatusCode::CONFLICT,
            "You have already voted in this poll.",
        ));
    }

    tx.commit().await.map_err(|err| {
        tracing::error!("Live poll vote commit failed: {err}");
        api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not submit vote.")
    })?;

    let poll = load_live_poll(&state.db, broadcast_id, Some(user_id))
        .await
        .map_err(|err| {
            tracing::error!("Updated live poll lookup failed: {err}");
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load poll results.",
            )
        })?
        .unwrap_or(Value::Null);

    let mut public_poll = poll.clone();
    if let Some(object) = public_poll.as_object_mut() {
        object.insert("has_voted".to_owned(), Value::Bool(false));
    }

    let _ = state.room(broadcast_id).send(
        json!({
            "type": "live.poll.updated",
            "poll": public_poll
        })
        .to_string(),
    );

    Ok(Json(json!({ "poll": poll })))
}

async fn close_live_poll(
    State(state): State<LiveState>,
    Path((broadcast_id, poll_id)): Path<(i64, i64)>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_live_moderator(&state.db, &headers, broadcast_id).await?;

    let closed = sqlx::query_scalar::<_, i64>(
        r#"
        UPDATE live_polls
        SET status = 'closed', closed_at = NOW()
        WHERE id = $1 AND broadcast_id = $2 AND status = 'active'
        RETURNING id
        "#,
    )
    .bind(poll_id)
    .bind(broadcast_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|err| {
        tracing::error!("Live poll close failed: {err}");
        api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not close poll.")
    })?;

    if closed.is_none() {
        return Err(api_error(StatusCode::NOT_FOUND, "Active poll not found."));
    }

    let poll = load_live_poll(&state.db, broadcast_id, None)
        .await
        .map_err(|err| {
            tracing::error!("Closed live poll lookup failed: {err}");
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load poll results.",
            )
        })?
        .unwrap_or(Value::Null);

    let _ = state.room(broadcast_id).send(
        json!({
            "type": "live.poll.updated",
            "poll": poll
        })
        .to_string(),
    );

    Ok(Json(json!({ "poll": poll })))
}

#[derive(Deserialize)]
struct SlowModeInput {
    seconds: i32,
}

async fn set_live_chat_slow_mode(
    State(state): State<LiveState>,
    Path(broadcast_id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<SlowModeInput>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_live_moderator(&state.db, &headers, broadcast_id).await?;

    if !matches!(input.seconds, 0 | 3 | 5 | 10 | 30 | 60) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Slow mode must be off or set to 3, 5, 10, 30 or 60 seconds.",
        ));
    }

    let mut tx = state.db.begin().await.map_err(|err| {
        tracing::error!("Slow-mode transaction failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update slow mode.",
        )
    })?;

    let updated = sqlx::query_scalar::<_, i32>(
        r#"
        UPDATE live_broadcasts
        SET chat_slow_mode_seconds = $1, updated_at = NOW()
        WHERE id = $2
        RETURNING chat_slow_mode_seconds
        "#,
    )
    .bind(input.seconds)
    .bind(broadcast_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Slow-mode update failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update slow mode.",
        )
    })?;

    let Some(seconds) = updated else {
        return Err(api_error(StatusCode::NOT_FOUND, "Broadcast not found."));
    };

    sqlx::query("DELETE FROM live_chat_cooldowns WHERE broadcast_id = $1")
        .bind(broadcast_id)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Slow-mode cooldown reset failed: {err}");
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not update slow mode.",
            )
        })?;

    tx.commit().await.map_err(|err| {
        tracing::error!("Slow-mode transaction commit failed: {err}");
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update slow mode.",
        )
    })?;

    let _ = state.room(broadcast_id).send(
        json!({
            "type": "chat.slow_mode.updated",
            "seconds": seconds
        })
        .to_string(),
    );

    Ok(Json(json!({
        "chat_slow_mode_seconds": seconds,
        "message": if seconds == 0 {
            "Slow mode disabled."
        } else {
            "Slow mode updated."
        }
    })))
}

pub fn router(db: PgPool) -> Router {
    let cleanup_db = db.clone();

    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(15));

        loop {
            interval.tick().await;
            refresh_all_viewer_counts(&cleanup_db).await;
        }
    });

    let state = LiveState {
        db,
        rooms: Arc::new(Mutex::new(HashMap::new())),
    };

    Router::new()
        .route("/v1/live/:broadcast_id/chat", get(chat_history))
        .route(
            "/v1/live/:broadcast_id/polls",
            get(get_live_poll).post(create_live_poll),
        )
        .route(
            "/v1/live/:broadcast_id/polls/:poll_id/vote",
            post(vote_live_poll),
        )
        .route(
            "/v1/live/:broadcast_id/polls/:poll_id/close",
            post(close_live_poll),
        )
        .route(
            "/v1/live/:broadcast_id/chat/slow-mode",
            post(set_live_chat_slow_mode),
        )
        .route(
            "/v1/live/:broadcast_id/moderation/restrictions",
            get(list_live_restrictions),
        )
        .route(
            "/v1/live/:broadcast_id/moderators",
            get(list_live_moderators).post(add_live_moderator),
        )
        .route(
            "/v1/live/:broadcast_id/moderators/:user_id",
            delete(remove_live_moderator),
        )
        .route(
            "/v1/live/:broadcast_id/moderation/messages/:message_id",
            delete(delete_live_chat_message),
        )
        .route(
            "/v1/live/:broadcast_id/moderation/users/:user_id/timeout",
            post(timeout_live_chat_user),
        )
        .route(
            "/v1/live/:broadcast_id/moderation/users/:user_id/ban",
            post(ban_live_chat_user),
        )
        .route(
            "/v1/live/:broadcast_id/moderation/users/:user_id/restriction",
            delete(clear_live_chat_restriction),
        )
        .route("/v1/live/:broadcast_id/ws", get(live_ws))
        .route("/v1/live/:broadcast_id/reactions", post(send_reaction))
        .route(
            "/v1/live/:broadcast_id/rewards",
            get(list_rewards).post(create_reward),
        )
        .route(
            "/v1/live/:broadcast_id/rewards/:reward_id/deactivate",
            post(deactivate_reward),
        )
        .route(
            "/v1/live/:broadcast_id/rewards/:reward_id/redeem",
            post(redeem_reward),
        )
        .route(
            "/v1/live/:broadcast_id/rewards/redemptions",
            get(list_redemptions),
        )
        .route(
            "/v1/live/:broadcast_id/rewards/redemptions/:redemption_id/fulfill",
            post(fulfill_redemption),
        )
        .route("/v1/live/points", get(point_balance))
        .with_state(state)
}
