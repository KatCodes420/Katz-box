use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::post,
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;

use crate::auth::session_user;

type ApiError = (StatusCode, Json<Value>);

fn error(status: StatusCode, message: &str) -> ApiError {
    (status, Json(json!({"error": message})))
}

async fn visible_video(
    db: &PgPool,
    headers: &HeaderMap,
    video_id: i64,
) -> Result<(i64, String), ApiError> {
    let record = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT user_id, visibility, status FROM videos WHERE id = $1",
    )
    .bind(video_id)
    .fetch_optional(db)
    .await
    .map_err(|err| {
        tracing::error!("Engagement video lookup failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load video.")
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Video not found."))?;

    let (owner_id, visibility, status) = record;

    if status != "ready" || visibility == "private" {
        let viewer = session_user(db, headers).await.map_err(|err| {
            tracing::error!("Engagement session lookup failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify access.",
            )
        })?;

        if status != "ready" || viewer.as_ref().map(|u| u.0) != Some(owner_id) {
            return Err(error(StatusCode::NOT_FOUND, "Video not found."));
        }
    }

    Ok((owner_id, visibility))
}

async fn record_view(
    State(db): State<PgPool>,
    Path(video_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let (owner_id, _) = visible_video(&db, &headers, video_id).await?;

    let viewer = session_user(&db, &headers).await.map_err(|err| {
        tracing::error!("View session lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not verify viewer.",
        )
    })?;

    // A creator's own playback must not inflate their view count.
    if viewer.as_ref().map(|u| u.0) == Some(owner_id) {
        let count: i64 = sqlx::query_scalar("SELECT view_count FROM videos WHERE id = $1")
            .bind(video_id)
            .fetch_one(&db)
            .await
            .map_err(|_| {
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not load view count.",
                )
            })?;

        return Ok(Json(json!({"counted": false, "view_count": count})));
    }

    // Anonymous viewers use an opaque browser-generated identifier.
    let viewer_key = if let Some((user_id, _)) = viewer {
        format!("user:{user_id}")
    } else {
        let supplied = headers
            .get("x-katzbox-viewer")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");

        if !(20..=80).contains(&supplied.len())
            || !supplied
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(error(
                StatusCode::BAD_REQUEST,
                "A valid viewer identifier is required.",
            ));
        }
        format!("anon:{supplied}")
    };

    let result = sqlx::query_as::<_, (bool, i64)>(
        r#"
        WITH eligible AS (
            INSERT INTO video_viewers (video_id, viewer_key)
            VALUES ($1, $2)
            ON CONFLICT (video_id, viewer_key)
            DO UPDATE SET
                last_viewed_at = NOW(),
                view_count = video_viewers.view_count + 1
            WHERE video_viewers.last_viewed_at < NOW() - INTERVAL '24 hours'
            RETURNING 1
        ),
        bumped AS (
            UPDATE videos
            SET view_count = view_count + 1
            WHERE id = $1 AND EXISTS (SELECT 1 FROM eligible)
            RETURNING view_count
        )
        SELECT
            EXISTS(SELECT 1 FROM bumped) AS counted,
            COALESCE(
                (SELECT view_count FROM bumped),
                (SELECT view_count FROM videos WHERE id = $1)
            ) AS view_count
        "#,
    )
    .bind(video_id)
    .bind(viewer_key)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Video view recording failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not record video view.",
        )
    })?;

    Ok(Json(json!({
        "counted": result.0,
        "view_count": result.1
    })))
}

#[derive(Deserialize)]
struct ReportInput {
    reason: String,
    #[serde(default)]
    details: String,
}

async fn report_video(
    State(db): State<PgPool>,
    Path(video_id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<ReportInput>,
) -> Result<Json<Value>, ApiError> {
    let _ = visible_video(&db, &headers, video_id).await?;

    let (reporter_id, _) = session_user(&db, &headers)
        .await
        .map_err(|err| {
            tracing::error!("Report session lookup failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify account.",
            )
        })?
        .ok_or_else(|| error(StatusCode::UNAUTHORIZED, "Sign in to report content."))?;

    let allowed = [
        "spam",
        "harassment",
        "violence",
        "sexual_content",
        "copyright",
        "misinformation",
        "other",
    ];

    if !allowed.contains(&input.reason.as_str()) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Choose a valid report reason.",
        ));
    }

    let details = input.details.trim();
    if details.chars().count() > 2000 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Report details must be 2000 characters or fewer.",
        ));
    }

    let inserted = sqlx::query(
        r#"
        INSERT INTO video_reports (video_id, reporter_id, reason, details)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (video_id, reporter_id) WHERE status = 'pending'
        DO NOTHING
        "#,
    )
    .bind(video_id)
    .bind(reporter_id)
    .bind(&input.reason)
    .bind(details)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Video report insert failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not submit report.",
        )
    })?;

    if inserted.rows_affected() == 0 {
        return Err(error(
            StatusCode::CONFLICT,
            "You already have a pending report for this video.",
        ));
    }

    Ok(Json(
        json!({"ok": true, "message": "Report submitted for review."}),
    ))
}

pub fn router(db: PgPool) -> Router {
    Router::new()
        .route("/v1/videos/:video_id/view", post(record_view))
        .route("/v1/videos/:video_id/report", post(report_video))
        .with_state(db)
}
