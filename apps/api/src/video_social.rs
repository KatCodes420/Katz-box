use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{FromRow, PgPool};

use crate::auth::session_user;

type ApiError = (StatusCode, Json<Value>);

fn error(status: StatusCode, message: &str) -> ApiError {
    (status, Json(json!({"error": message})))
}

async fn require_user(db: &PgPool, headers: &HeaderMap) -> Result<(i64, String), ApiError> {
    match session_user(db, headers).await {
        Ok(Some(user)) => Ok(user),
        Ok(None) => Err(error(StatusCode::UNAUTHORIZED, "Sign in first.")),
        Err(err) => {
            tracing::error!("Video interaction session lookup failed: {err}");
            Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify your session.",
            ))
        }
    }
}

async fn visible_video(
    db: &PgPool,
    headers: &HeaderMap,
    video_id: i64,
) -> Result<(i64, bool), ApiError> {
    let row = sqlx::query_as::<_, (i64, String, String, bool)>(
        "SELECT user_id, visibility, status, comments_enabled
         FROM videos WHERE id = $1",
    )
    .bind(video_id)
    .fetch_optional(db)
    .await
    .map_err(|err| {
        tracing::error!("Video visibility lookup failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load video.")
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Video not found."))?;

    let (owner_id, visibility, status, comments_enabled) = row;

    if status != "ready" {
        return Err(error(StatusCode::NOT_FOUND, "Video not found."));
    }

    if visibility == "private" {
        let viewer = session_user(db, headers).await.map_err(|err| {
            tracing::error!("Private video session lookup failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify session.",
            )
        })?;

        if !matches!(viewer, Some((id, _)) if id == owner_id) {
            return Err(error(StatusCode::NOT_FOUND, "Video not found."));
        }
    }

    Ok((owner_id, comments_enabled))
}

#[derive(FromRow, serde::Serialize)]
struct Comment {
    id: i64,
    video_id: i64,
    author_id: i64,
    parent_id: Option<i64>,
    body: String,
    is_deleted: bool,
    created_at: String,
    updated_at: String,
}

async fn list_comments(
    State(db): State<PgPool>,
    Path(video_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Vec<Comment>>, ApiError> {
    visible_video(&db, &headers, video_id).await?;

    let comments = sqlx::query_as::<_, Comment>(
        "SELECT id, video_id, author_id, parent_id,
                CASE WHEN deleted_at IS NULL THEN body ELSE 'Comment removed' END AS body,
                (deleted_at IS NOT NULL) AS is_deleted,
                created_at::text AS created_at,
                updated_at::text AS updated_at
         FROM video_comments
         WHERE video_id = $1
         ORDER BY created_at ASC, id ASC
         LIMIT 500",
    )
    .bind(video_id)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Video comments query failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load comments.",
        )
    })?;

    Ok(Json(comments))
}

#[derive(Deserialize)]
struct NewComment {
    body: String,
    parent_id: Option<i64>,
}

async fn create_comment(
    State(db): State<PgPool>,
    Path(video_id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<NewComment>,
) -> Result<Json<Comment>, ApiError> {
    let (owner_id, comments_enabled) = visible_video(&db, &headers, video_id).await?;
    if !comments_enabled {
        return Err(error(StatusCode::FORBIDDEN, "Comments are disabled."));
    }

    let (user_id, _) = require_user(&db, &headers).await?;
    let body = input.body.trim();

    if body.is_empty() || body.chars().count() > 5000 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Comment must contain between 1 and 5000 characters.",
        ));
    }

    if let Some(parent_id) = input.parent_id {
        let parent_exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(
                SELECT 1 FROM video_comments
                WHERE id = $1 AND video_id = $2 AND deleted_at IS NULL
            )",
        )
        .bind(parent_id)
        .bind(video_id)
        .fetch_one(&db)
        .await
        .map_err(|err| {
            tracing::error!("Video reply validation failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not validate reply.",
            )
        })?;

        if !parent_exists {
            return Err(error(StatusCode::BAD_REQUEST, "Reply target not found."));
        }
    }

    let comment = sqlx::query_as::<_, Comment>(
        "INSERT INTO video_comments (video_id, author_id, parent_id, body)
         VALUES ($1, $2, $3, $4)
         RETURNING id, video_id, author_id, parent_id, body,
                   FALSE AS is_deleted,
                   created_at::text AS created_at,
                   updated_at::text AS updated_at",
    )
    .bind(video_id)
    .bind(user_id)
    .bind(input.parent_id)
    .bind(body)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Video comment creation failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not create comment.",
        )
    })?;

    let _ = owner_id;
    Ok(Json(comment))
}

async fn delete_comment(
    State(db): State<PgPool>,
    Path((video_id, comment_id)): Path<(i64, i64)>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let (owner_id, _) = visible_video(&db, &headers, video_id).await?;
    let (user_id, _) = require_user(&db, &headers).await?;

    let result = sqlx::query(
        "UPDATE video_comments
         SET deleted_at = NOW(), updated_at = NOW()
         WHERE id = $1 AND video_id = $2 AND deleted_at IS NULL
           AND (author_id = $3 OR $4 = $3)",
    )
    .bind(comment_id)
    .bind(video_id)
    .bind(user_id)
    .bind(owner_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Video comment deletion failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not delete comment.",
        )
    })?;

    if result.rows_affected() == 0 {
        return Err(error(
            StatusCode::NOT_FOUND,
            "Comment not found or you cannot delete it.",
        ));
    }

    Ok(Json(json!({"ok": true})))
}

async fn get_reactions(
    State(db): State<PgPool>,
    Path(video_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    visible_video(&db, &headers, video_id).await?;

    let counts = sqlx::query_as::<_, (i64, i64)>(
        "SELECT
            COUNT(*) FILTER (WHERE reaction = 'like'),
            COUNT(*) FILTER (WHERE reaction = 'dislike')
         FROM video_reactions WHERE video_id = $1",
    )
    .bind(video_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Video reaction counts failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load reactions.",
        )
    })?;

    let viewer = session_user(&db, &headers).await.map_err(|err| {
        tracing::error!("Reaction session lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not verify session.",
        )
    })?;

    let my_reaction = if let Some((user_id, _)) = viewer {
        sqlx::query_scalar::<_, String>(
            "SELECT reaction FROM video_reactions
             WHERE video_id = $1 AND user_id = $2",
        )
        .bind(video_id)
        .bind(user_id)
        .fetch_optional(&db)
        .await
        .map_err(|err| {
            tracing::error!("Viewer reaction lookup failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not load your reaction.",
            )
        })?
    } else {
        None
    };

    Ok(Json(json!({
        "likes": counts.0,
        "dislikes": counts.1,
        "my_reaction": my_reaction
    })))
}

#[derive(Deserialize)]
struct SetReaction {
    reaction: String,
}

async fn set_reaction(
    State(db): State<PgPool>,
    Path(video_id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<SetReaction>,
) -> Result<Json<Value>, ApiError> {
    visible_video(&db, &headers, video_id).await?;
    let (user_id, _) = require_user(&db, &headers).await?;

    if input.reaction != "like" && input.reaction != "dislike" {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Reaction must be 'like' or 'dislike'.",
        ));
    }

    sqlx::query(
        "INSERT INTO video_reactions (video_id, user_id, reaction)
         VALUES ($1, $2, $3)
         ON CONFLICT (video_id, user_id)
         DO UPDATE SET reaction = EXCLUDED.reaction, updated_at = NOW()",
    )
    .bind(video_id)
    .bind(user_id)
    .bind(&input.reaction)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Video reaction update failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not save reaction.",
        )
    })?;

    Ok(Json(json!({"ok": true, "my_reaction": input.reaction})))
}

async fn remove_reaction(
    State(db): State<PgPool>,
    Path(video_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    visible_video(&db, &headers, video_id).await?;
    let (user_id, _) = require_user(&db, &headers).await?;

    sqlx::query("DELETE FROM video_reactions WHERE video_id = $1 AND user_id = $2")
        .bind(video_id)
        .bind(user_id)
        .execute(&db)
        .await
        .map_err(|err| {
            tracing::error!("Video reaction removal failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not remove reaction.",
            )
        })?;

    Ok(Json(json!({"ok": true, "my_reaction": null})))
}

pub fn router(db: PgPool) -> Router {
    Router::new()
        .route(
            "/v1/videos/:video_id/comments",
            get(list_comments).post(create_comment),
        )
        .route(
            "/v1/videos/:video_id/comments/:comment_id",
            axum::routing::delete(delete_comment),
        )
        .route("/v1/videos/:video_id/reactions", get(get_reactions))
        .route(
            "/v1/videos/:video_id/reaction",
            axum::routing::post(set_reaction).delete(remove_reaction),
        )
        .with_state(db)
}
