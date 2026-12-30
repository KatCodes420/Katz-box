use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};

fn error(status: StatusCode, message: &'static str) -> axum::response::Response {
    (status, Json(serde_json::json!({"error": message}))).into_response()
}

async fn require_user(
    db: &PgPool,
    headers: &HeaderMap,
) -> Result<(i64, String), axum::response::Response> {
    match crate::auth::session_user(db, headers).await {
        Ok(Some(user)) => Ok(user),
        Ok(None) => Err(error(StatusCode::UNAUTHORIZED, "Please sign in first.")),
        Err(err) => {
            tracing::error!("Social interaction session lookup failed: {err}");
            Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify your session.",
            ))
        }
    }
}

async fn social_state(State(db): State<PgPool>, headers: HeaderMap) -> axum::response::Response {
    let (user_id, _) = match require_user(&db, &headers).await {
        Ok(user) => user,
        Err(response) => return response,
    };

    let liked = sqlx::query_scalar::<_, i64>("SELECT post_id FROM post_likes WHERE user_id = $1")
        .bind(user_id)
        .fetch_all(&db)
        .await;

    let saved = sqlx::query_scalar::<_, i64>("SELECT post_id FROM post_saves WHERE user_id = $1")
        .bind(user_id)
        .fetch_all(&db)
        .await;

    let reposted =
        sqlx::query_scalar::<_, i64>("SELECT post_id FROM post_reposts WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(&db)
            .await;

    match (liked, saved, reposted) {
        (Ok(liked), Ok(saved), Ok(reposted)) => {
            Json(serde_json::json!({"liked": liked, "saved": saved, "reposted": reposted}))
                .into_response()
        }
        (Err(err), _, _) | (_, Err(err), _) | (_, _, Err(err)) => {
            tracing::error!("Social state lookup failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load your interaction state.",
            )
        }
    }
}

async fn repost_post(
    Path(post_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> axum::response::Response {
    let (user_id, _) = match require_user(&db, &headers).await {
        Ok(user) => user,
        Err(response) => return response,
    };

    let result = sqlx::query(
        "INSERT INTO post_reposts (post_id, user_id)
         VALUES ($1, $2)
         ON CONFLICT (post_id, user_id) DO NOTHING",
    )
    .bind(post_id)
    .bind(user_id)
    .execute(&db)
    .await;

    let inserted = match result {
        Ok(done) => done.rows_affected() > 0,
        Err(err) => {
            tracing::error!("Repost creation failed: {err}");
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not repost this post.",
            );
        }
    };

    if inserted {
        if let Err(err) = sqlx::query(
            "INSERT INTO notifications (recipient_id, actor_id, kind, post_id)
             SELECT author_id, $2, 'repost', id
             FROM posts WHERE id = $1 AND author_id <> $2",
        )
        .bind(post_id)
        .bind(user_id)
        .execute(&db)
        .await
        {
            tracing::error!("Repost notification insert failed: {err}");
        }
    }

    match sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM post_reposts WHERE post_id = $1")
        .bind(post_id)
        .fetch_one(&db)
        .await
    {
        Ok(reposts) => {
            Json(serde_json::json!({"reposted": true, "reposts": reposts})).into_response()
        }
        Err(err) => {
            tracing::error!("Repost count lookup failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load repost count.",
            )
        }
    }
}

async fn unrepost_post(
    Path(post_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> axum::response::Response {
    let (user_id, _) = match require_user(&db, &headers).await {
        Ok(user) => user,
        Err(response) => return response,
    };

    if let Err(err) = sqlx::query("DELETE FROM post_reposts WHERE post_id = $1 AND user_id = $2")
        .bind(post_id)
        .bind(user_id)
        .execute(&db)
        .await
    {
        tracing::error!("Repost removal failed: {err}");
        return error(StatusCode::INTERNAL_SERVER_ERROR, "Could not undo repost.");
    }

    match sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM post_reposts WHERE post_id = $1")
        .bind(post_id)
        .fetch_one(&db)
        .await
    {
        Ok(reposts) => {
            Json(serde_json::json!({"reposted": false, "reposts": reposts})).into_response()
        }
        Err(err) => {
            tracing::error!("Repost count lookup failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load repost count.",
            )
        }
    }
}

async fn like_post(
    Path(post_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> axum::response::Response {
    let (user_id, _) = match require_user(&db, &headers).await {
        Ok(user) => user,
        Err(response) => return response,
    };

    let result = sqlx::query(
        "INSERT INTO post_likes (post_id, user_id)
         SELECT id, $2 FROM posts WHERE id = $1
         ON CONFLICT (post_id, user_id) DO NOTHING",
    )
    .bind(post_id)
    .bind(user_id)
    .execute(&db)
    .await;

    let inserted = match result {
        Ok(done) => done.rows_affected() > 0,
        Err(err) => {
            tracing::error!("Like insert failed: {err}");
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not like this post.",
            );
        }
    };

    if inserted {
        if let Err(err) = sqlx::query(
            "INSERT INTO notifications (recipient_id, actor_id, kind, post_id)
             SELECT author_id, $2, 'like', id
             FROM posts WHERE id = $1 AND author_id <> $2",
        )
        .bind(post_id)
        .bind(user_id)
        .execute(&db)
        .await
        {
            tracing::error!("Like notification insert failed: {err}");
        }
    }

    let count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM post_likes WHERE post_id = $1")
        .bind(post_id)
        .fetch_one(&db)
        .await;

    match count {
        Ok(count) => Json(serde_json::json!({"liked": true, "likes": count})).into_response(),
        Err(err) => {
            tracing::error!("Like count failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load like count.",
            )
        }
    }
}

async fn unlike_post(
    Path(post_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> axum::response::Response {
    let (user_id, _) = match require_user(&db, &headers).await {
        Ok(user) => user,
        Err(response) => return response,
    };

    if let Err(err) = sqlx::query("DELETE FROM post_likes WHERE post_id = $1 AND user_id = $2")
        .bind(post_id)
        .bind(user_id)
        .execute(&db)
        .await
    {
        tracing::error!("Unlike failed: {err}");
        return error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not remove your like.",
        );
    }

    match sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM post_likes WHERE post_id = $1")
        .bind(post_id)
        .fetch_one(&db)
        .await
    {
        Ok(count) => Json(serde_json::json!({"liked": false, "likes": count})).into_response(),
        Err(err) => {
            tracing::error!("Like count failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load like count.",
            )
        }
    }
}

async fn save_post(
    Path(post_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> axum::response::Response {
    let (user_id, _) = match require_user(&db, &headers).await {
        Ok(user) => user,
        Err(response) => return response,
    };

    match sqlx::query(
        "INSERT INTO post_saves (post_id, user_id)
         SELECT id, $2 FROM posts WHERE id = $1
         ON CONFLICT (post_id, user_id) DO NOTHING",
    )
    .bind(post_id)
    .bind(user_id)
    .execute(&db)
    .await
    {
        Ok(result) if result.rows_affected() == 0 => {
            let exists =
                sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM posts WHERE id = $1)")
                    .bind(post_id)
                    .fetch_one(&db)
                    .await
                    .unwrap_or(false);
            if !exists {
                return error(StatusCode::NOT_FOUND, "Post not found.");
            }
        }
        Ok(_) => {}
        Err(err) => {
            tracing::error!("Save post failed: {err}");
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not save this post.",
            );
        }
    }

    Json(serde_json::json!({"saved": true})).into_response()
}

async fn unsave_post(
    Path(post_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> axum::response::Response {
    let (user_id, _) = match require_user(&db, &headers).await {
        Ok(user) => user,
        Err(response) => return response,
    };

    match sqlx::query("DELETE FROM post_saves WHERE post_id = $1 AND user_id = $2")
        .bind(post_id)
        .bind(user_id)
        .execute(&db)
        .await
    {
        Ok(_) => Json(serde_json::json!({"saved": false})).into_response(),
        Err(err) => {
            tracing::error!("Unsave post failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not remove this saved post.",
            )
        }
    }
}

#[derive(Debug, Serialize, FromRow)]
struct Comment {
    id: i64,
    post_id: i64,
    parent_id: Option<i64>,
    author_id: i64,
    username: String,
    display_name: String,
    avatar_url: Option<String>,
    body: String,
    created_at: String,
}

#[derive(Deserialize)]
struct NewComment {
    body: String,
    parent_id: Option<i64>,
}

async fn list_comments(
    Path(post_id): Path<i64>,
    State(db): State<PgPool>,
) -> axum::response::Response {
    let comments = sqlx::query_as::<_, Comment>(
        "SELECT c.id, c.post_id, c.parent_id, c.author_id,
                u.username,
                COALESCE(NULLIF(u.display_name, ''), u.username) AS display_name,
                u.avatar_url,
                c.body,
                to_char(c.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
         FROM post_comments c
         JOIN users u ON u.id = c.author_id
         WHERE c.post_id = $1
         ORDER BY c.created_at ASC, c.id ASC"
    )
    .bind(post_id)
    .fetch_all(&db)
    .await;

    match comments {
        Ok(comments) => Json(comments).into_response(),
        Err(err) => {
            tracing::error!("Comment list failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load comments.",
            )
        }
    }
}

async fn create_comment(
    Path(post_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<NewComment>,
) -> axum::response::Response {
    let (user_id, _) = match require_user(&db, &headers).await {
        Ok(user) => user,
        Err(response) => return response,
    };

    let body = input.body.trim();
    if body.is_empty() || body.chars().count() > 5000 {
        return error(
            StatusCode::BAD_REQUEST,
            "Comments must contain 1 to 5000 characters.",
        );
    }

    let post_exists =
        sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM posts WHERE id = $1)")
            .bind(post_id)
            .fetch_one(&db)
            .await;

    match post_exists {
        Ok(true) => {}
        Ok(false) => return error(StatusCode::NOT_FOUND, "Post not found."),
        Err(err) => {
            tracing::error!("Post lookup for comment failed: {err}");
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify the post.",
            );
        }
    }

    if let Some(parent_id) = input.parent_id {
        let parent_exists = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM post_comments WHERE id = $1 AND post_id = $2)",
        )
        .bind(parent_id)
        .bind(post_id)
        .fetch_one(&db)
        .await;

        match parent_exists {
            Ok(true) => {}
            Ok(false) => {
                return error(
                    StatusCode::BAD_REQUEST,
                    "Reply target is not in this conversation.",
                )
            }
            Err(err) => {
                tracing::error!("Comment parent lookup failed: {err}");
                return error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not verify the reply target.",
                );
            }
        }
    }

    let result = sqlx::query_as::<_, Comment>(
        "WITH inserted AS (
            INSERT INTO post_comments (post_id, author_id, parent_id, body)
            VALUES ($1, $2, $3, $4)
            RETURNING *
         )
         SELECT c.id, c.post_id, c.parent_id, c.author_id,
                u.username,
                COALESCE(NULLIF(u.display_name, ''), u.username) AS display_name,
                u.avatar_url,
                c.body,
                to_char(c.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
         FROM inserted c JOIN users u ON u.id = c.author_id"
    )
    .bind(post_id)
    .bind(user_id)
    .bind(input.parent_id)
    .bind(body)
    .fetch_one(&db)
    .await;

    match result {
        Ok(comment) => {
            if let Err(err) = sqlx::query(
                "UPDATE posts SET replies = (SELECT COUNT(*) FROM post_comments WHERE post_id = $1) WHERE id = $1"
            )
            .bind(post_id)
            .execute(&db)
            .await
            {
                tracing::error!("Post reply count update failed: {err}");
            }
            if let Err(err) = sqlx::query(
                "INSERT INTO notifications
                    (recipient_id, actor_id, kind, post_id, comment_id)
                 SELECT COALESCE(parent_comment.author_id, p.author_id),
                        $2,
                        CASE WHEN parent_comment.id IS NULL THEN 'comment' ELSE 'reply' END,
                        p.id,
                        $3
                 FROM posts p
                 LEFT JOIN post_comments parent_comment ON parent_comment.id = $4
                 WHERE p.id = $1
                   AND COALESCE(parent_comment.author_id, p.author_id) <> $2",
            )
            .bind(post_id)
            .bind(user_id)
            .bind(comment.id)
            .bind(input.parent_id)
            .execute(&db)
            .await
            {
                tracing::error!("Comment notification insert failed: {err}");
            }

            (StatusCode::CREATED, Json(comment)).into_response()
        }
        Err(err) => {
            tracing::error!("Comment creation failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not publish your comment.",
            )
        }
    }
}

#[derive(Debug, Serialize, FromRow)]
struct SavedPost {
    id: i64,
    name: String,
    handle: String,
    text: String,
    tags: String,
    created_at: String,
}

async fn list_saved(State(db): State<PgPool>, headers: HeaderMap) -> axum::response::Response {
    let (user_id, _) = match require_user(&db, &headers).await {
        Ok(user) => user,
        Err(response) => return response,
    };

    let result = sqlx::query_as::<_, SavedPost>(
        "SELECT p.id, p.name, p.handle, p.text, p.tags,
                to_char(p.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
         FROM post_saves s
         JOIN posts p ON p.id = s.post_id
         WHERE s.user_id = $1
         ORDER BY s.created_at DESC"
    )
    .bind(user_id)
    .fetch_all(&db)
    .await;

    match result {
        Ok(posts) => Json(posts).into_response(),
        Err(err) => {
            tracing::error!("Saved posts lookup failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load saved posts.",
            )
        }
    }
}

#[derive(Debug, Serialize, FromRow)]
struct Notification {
    id: i64,
    kind: String,
    actor_id: i64,
    actor_username: String,
    actor_display_name: String,
    post_id: Option<i64>,
    comment_id: Option<i64>,
    live_broadcast_id: Option<i64>,
    live_title: Option<String>,
    live_scheduled_at: Option<String>,
    game_invitation_id: Option<i64>,
    game_id: Option<i64>,
    game_title: Option<String>,
    game_invitation_status: Option<String>,
    created_at: String,
    read_at: Option<String>,
}

async fn list_notifications(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> axum::response::Response {
    let (user_id, _) = match require_user(&db, &headers).await {
        Ok(user) => user,
        Err(response) => return response,
    };

    let rows = sqlx::query_as::<_, Notification>(
        r#"SELECT n.id, n.kind, n.actor_id,
                  u.username AS actor_username,
                  COALESCE(NULLIF(u.display_name, ''), u.username) AS actor_display_name,
                  n.post_id, n.comment_id,
                  n.live_broadcast_id,
                  b.title AS live_title,
                  n.game_invitation_id,
                  gi.game_id,
                  g.title AS game_title,
                  gi.status AS game_invitation_status,
                  CASE WHEN b.scheduled_at IS NULL THEN NULL
                       ELSE to_char(b.scheduled_at AT TIME ZONE 'UTC',
                                    'YYYY-MM-DD"T"HH24:MI:SS"Z"')
                  END AS live_scheduled_at,
                  to_char(n.created_at AT TIME ZONE 'UTC',
                          'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS created_at,
                  CASE WHEN n.read_at IS NULL THEN NULL
                       ELSE to_char(n.read_at AT TIME ZONE 'UTC',
                                    'YYYY-MM-DD"T"HH24:MI:SS"Z"')
                  END AS read_at
           FROM notifications n
           JOIN users u ON u.id = n.actor_id
           LEFT JOIN live_broadcasts b ON b.id = n.live_broadcast_id
           LEFT JOIN game_invitations gi ON gi.id = n.game_invitation_id
           LEFT JOIN games g ON g.id = gi.game_id
           WHERE n.recipient_id = $1
           ORDER BY n.created_at DESC, n.id DESC
           LIMIT 50"#,
    )
    .bind(user_id)
    .fetch_all(&db)
    .await;

    let unread = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM notifications WHERE recipient_id = $1 AND read_at IS NULL",
    )
    .bind(user_id)
    .fetch_one(&db)
    .await;

    match (rows, unread) {
        (Ok(notifications), Ok(unread_count)) => Json(serde_json::json!({
            "notifications": notifications,
            "unread_count": unread_count
        }))
        .into_response(),
        (Err(err), _) | (_, Err(err)) => {
            tracing::error!("Notification lookup failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load notifications.",
            )
        }
    }
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
struct NotificationPreferences {
    social_follow: bool,
    social_like: bool,
    social_repost: bool,
    social_comment: bool,
    social_reply: bool,
    social_quote: bool,
    live_reminder: bool,
    live_now: bool,
    live_rescheduled: bool,
    live_cancelled: bool,
}

async fn get_notification_preferences(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> axum::response::Response {
    let (user_id, _) = match require_user(&db, &headers).await {
        Ok(user) => user,
        Err(response) => return response,
    };

    let result = sqlx::query(
        "INSERT INTO notification_preferences (user_id)
         VALUES ($1)
         ON CONFLICT (user_id) DO NOTHING",
    )
    .bind(user_id)
    .execute(&db)
    .await;

    if let Err(err) = result {
        tracing::error!("Creating notification preferences failed: {err}");
        return error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load notification preferences.",
        );
    }

    match sqlx::query_as::<_, NotificationPreferences>(
        "SELECT social_follow, social_like, social_repost,
                social_comment, social_reply, social_quote,
                live_reminder, live_now, live_rescheduled, live_cancelled
         FROM notification_preferences
         WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_one(&db)
    .await
    {
        Ok(preferences) => Json(preferences).into_response(),
        Err(err) => {
            tracing::error!("Loading notification preferences failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load notification preferences.",
            )
        }
    }
}

async fn update_notification_preferences(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<NotificationPreferences>,
) -> axum::response::Response {
    let (user_id, _) = match require_user(&db, &headers).await {
        Ok(user) => user,
        Err(response) => return response,
    };

    let result = sqlx::query_as::<_, NotificationPreferences>(
        "INSERT INTO notification_preferences (
            user_id, social_follow, social_like, social_repost,
            social_comment, social_reply, social_quote,
            live_reminder, live_now, live_rescheduled, live_cancelled
         )
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         ON CONFLICT (user_id) DO UPDATE SET
            social_follow = EXCLUDED.social_follow,
            social_like = EXCLUDED.social_like,
            social_repost = EXCLUDED.social_repost,
            social_comment = EXCLUDED.social_comment,
            social_reply = EXCLUDED.social_reply,
            social_quote = EXCLUDED.social_quote,
            live_reminder = EXCLUDED.live_reminder,
            live_now = EXCLUDED.live_now,
            live_rescheduled = EXCLUDED.live_rescheduled,
            live_cancelled = EXCLUDED.live_cancelled,
            updated_at = NOW()
         RETURNING social_follow, social_like, social_repost,
                   social_comment, social_reply, social_quote,
                   live_reminder, live_now, live_rescheduled, live_cancelled",
    )
    .bind(user_id)
    .bind(input.social_follow)
    .bind(input.social_like)
    .bind(input.social_repost)
    .bind(input.social_comment)
    .bind(input.social_reply)
    .bind(input.social_quote)
    .bind(input.live_reminder)
    .bind(input.live_now)
    .bind(input.live_rescheduled)
    .bind(input.live_cancelled)
    .fetch_one(&db)
    .await;

    match result {
        Ok(preferences) => Json(preferences).into_response(),
        Err(err) => {
            tracing::error!("Saving notification preferences failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not save notification preferences.",
            )
        }
    }
}

async fn mark_notifications_read(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> axum::response::Response {
    let (user_id, _) = match require_user(&db, &headers).await {
        Ok(user) => user,
        Err(response) => return response,
    };

    match sqlx::query(
        "UPDATE notifications SET read_at = NOW()
         WHERE recipient_id = $1 AND read_at IS NULL",
    )
    .bind(user_id)
    .execute(&db)
    .await
    {
        Ok(_) => Json(serde_json::json!({"success": true})).into_response(),
        Err(err) => {
            tracing::error!("Mark notifications read failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not update notifications.",
            )
        }
    }
}

pub fn router(db: PgPool) -> Router {
    Router::new()
        .route(
            "/v1/posts/:post_id/like",
            post(like_post).delete(unlike_post),
        )
        .route(
            "/v1/posts/:post_id/repost",
            post(repost_post).delete(unrepost_post),
        )
        .route(
            "/v1/posts/:post_id/save",
            post(save_post).delete(unsave_post),
        )
        .route(
            "/v1/posts/:post_id/comments",
            get(list_comments).post(create_comment),
        )
        .route("/v1/saved", get(list_saved))
        .route("/v1/social/state", get(social_state))
        .route("/v1/notifications", get(list_notifications))
        .route(
            "/v1/notifications/preferences",
            get(get_notification_preferences).put(update_notification_preferences),
        )
        .route("/v1/notifications/read", post(mark_notifications_read))
        .with_state(db)
}
