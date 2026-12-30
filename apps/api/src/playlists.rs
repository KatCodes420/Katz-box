use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{FromRow, PgPool};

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
            tracing::error!("Playlist session lookup failed: {err}");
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

#[derive(Debug, Serialize, FromRow)]
struct Playlist {
    id: i64,
    public_id: String,
    owner_id: i64,
    title: String,
    description: String,
    playlist_type: String,
    visibility: String,
    item_count: i32,
    created_at: String,
    updated_at: String,
    follower_count: i64,
    is_following: bool,
    is_owner: bool,
}

#[derive(Debug, Deserialize)]
struct CreatePlaylist {
    title: String,
    #[serde(default)]
    description: String,
    playlist_type: String,
    #[serde(default = "private_visibility")]
    visibility: String,
}

fn private_visibility() -> String {
    "private".to_owned()
}

#[derive(Debug, Deserialize)]
struct UpdatePlaylist {
    title: Option<String>,
    description: Option<String>,
    visibility: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AddItem {
    content_type: String,
    content_id: i64,
}

#[derive(Debug, Deserialize)]
struct ReorderItems {
    item_ids: Vec<i64>,
}

#[derive(Debug, Deserialize)]
struct ListQuery {
    playlist_type: Option<String>,
    q: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
struct PlaylistItem {
    id: i64,
    position: i64,
    content_type: String,
    content_id: i64,
    title: Option<String>,
    duration_ms: Option<i64>,
    added_at: String,
    video_user_id: Option<i64>,
    video_description: Option<String>,
    video_is_short: Option<bool>,
    video_view_count: Option<i64>,
    video_visibility: Option<String>,
    video_status: Option<String>,
    track_status: Option<String>,
    track_release_title: Option<String>,
    music_video_video_id: Option<i64>,
    music_video_user_id: Option<i64>,
    music_video_description: Option<String>,
    music_video_is_short: Option<bool>,
    music_video_view_count: Option<i64>,
    music_video_visibility: Option<String>,
    music_video_status: Option<String>,
}

async fn playlist_access(
    db: &PgPool,
    playlist_id: i64,
    viewer: Option<i64>,
    edit: bool,
) -> Result<Playlist, ApiError> {
    let playlist = sqlx::query_as::<_, Playlist>(
        r#"
        SELECT p.id,
               p.public_id::text AS public_id,
               p.owner_id,
               p.title,
               p.description,
               p.playlist_type,
               p.visibility,
               p.item_count,
               p.created_at::text AS created_at,
               p.updated_at::text AS updated_at,
               (SELECT COUNT(*) FROM playlist_followers pf
                WHERE pf.playlist_id = p.id) AS follower_count,
               EXISTS(
                   SELECT 1 FROM playlist_followers pf
                   WHERE pf.playlist_id = p.id AND pf.user_id = $2
               ) AS is_following,
               (p.owner_id = $2) AS is_owner
        FROM playlists p
        WHERE p.id = $1
        "#,
    )
    .bind(playlist_id)
    .bind(viewer.unwrap_or(-1))
    .fetch_optional(db)
    .await
    .map_err(|err| {
        tracing::error!("Playlist lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load playlist.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Playlist not found."))?;

    let is_collaborator = if let Some(user_id) = viewer {
        sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM playlist_collaborators WHERE playlist_id=$1 AND user_id=$2)",
        )
        .bind(playlist_id)
        .bind(user_id)
        .fetch_one(db)
        .await
        .unwrap_or(false)
    } else {
        false
    };

    if edit {
        if !playlist.is_owner && !is_collaborator {
            return Err(error(
                StatusCode::FORBIDDEN,
                "You cannot edit this playlist.",
            ));
        }
    } else if playlist.visibility == "private" && !playlist.is_owner && !is_collaborator {
        return Err(error(StatusCode::NOT_FOUND, "Playlist not found."));
    }

    Ok(playlist)
}

async fn create_playlist(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<CreatePlaylist>,
) -> Result<(StatusCode, Json<Playlist>), ApiError> {
    let user_id = require_user(&db, &headers).await?;

    let title = input.title.trim();
    let description = input.description.trim();

    if title.is_empty() || title.chars().count() > 160 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Title must contain 1–160 characters.",
        ));
    }
    if description.chars().count() > 3000 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Description cannot exceed 3000 characters.",
        ));
    }
    if !["music", "video", "mixed"].contains(&input.playlist_type.as_str()) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Playlist type must be music, video or mixed.",
        ));
    }
    if !["private", "unlisted", "public"].contains(&input.visibility.as_str()) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Invalid playlist visibility.",
        ));
    }

    let playlist = sqlx::query_as::<_, Playlist>(
        r#"
        INSERT INTO playlists (owner_id, title, description, playlist_type, visibility, published_at)
        VALUES ($1, $2, $3, $4, $5,
                CASE WHEN $5 = 'public' THEN NOW() ELSE NULL END)
        RETURNING id, public_id::text AS public_id, owner_id, title, description,
                  playlist_type, visibility, item_count,
                  created_at::text AS created_at, updated_at::text AS updated_at,
                  0::bigint AS follower_count, FALSE AS is_following, TRUE AS is_owner
        "#,
    )
    .bind(user_id)
    .bind(title)
    .bind(description)
    .bind(&input.playlist_type)
    .bind(&input.visibility)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Playlist creation failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not create playlist.")
    })?;

    Ok((StatusCode::CREATED, Json(playlist)))
}

async fn list_mine(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<Playlist>>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    let playlists = sqlx::query_as::<_, Playlist>(
        r#"
        SELECT p.id, p.public_id::text AS public_id, p.owner_id, p.title,
               p.description, p.playlist_type, p.visibility, p.item_count,
               p.created_at::text AS created_at, p.updated_at::text AS updated_at,
               (SELECT COUNT(*) FROM playlist_followers pf WHERE pf.playlist_id=p.id) AS follower_count,
               EXISTS(SELECT 1 FROM playlist_followers pf
                      WHERE pf.playlist_id=p.id AND pf.user_id=$1) AS is_following,
               (p.owner_id=$1) AS is_owner
        FROM playlists p
        WHERE p.owner_id=$1
           OR EXISTS(
               SELECT 1 FROM playlist_collaborators pc
               WHERE pc.playlist_id=p.id AND pc.user_id=$1
           )
        ORDER BY p.updated_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Playlist library lookup failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load your playlists.")
    })?;

    Ok(Json(playlists))
}

async fn discover(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> Result<Json<Vec<Playlist>>, ApiError> {
    let viewer = optional_user(&db, &headers).await?;

    if let Some(ref kind) = query.playlist_type {
        if !["music", "video", "mixed"].contains(&kind.as_str()) {
            return Err(error(StatusCode::BAD_REQUEST, "Invalid playlist type."));
        }
    }

    let search = query
        .q
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());

    if search
        .as_ref()
        .map_or(false, |value| value.chars().count() > 120)
    {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Search query must be 120 characters or fewer.",
        ));
    }

    let playlists = sqlx::query_as::<_, Playlist>(
        r#"
        SELECT p.id, p.public_id::text AS public_id, p.owner_id, p.title,
               p.description, p.playlist_type, p.visibility, p.item_count,
               p.created_at::text AS created_at, p.updated_at::text AS updated_at,
               (SELECT COUNT(*) FROM playlist_followers pf WHERE pf.playlist_id=p.id) AS follower_count,
               EXISTS(SELECT 1 FROM playlist_followers pf
                      WHERE pf.playlist_id=p.id AND pf.user_id=$3) AS is_following,
               (p.owner_id=$3) AS is_owner
        FROM playlists p
        WHERE p.visibility='public'
          AND ($1::text IS NULL OR p.playlist_type=$1)
          AND (
              $2::text IS NULL
              OR p.title ILIKE '%' || $2 || '%'
              OR COALESCE(p.description, '') ILIKE '%' || $2 || '%'
          )
        ORDER BY (SELECT COUNT(*) FROM playlist_followers pf
                  WHERE pf.playlist_id=p.id) DESC,
                 p.updated_at DESC, p.id DESC
        LIMIT 100
        "#,
    )
    .bind(query.playlist_type)
    .bind(search)
    .bind(viewer.unwrap_or(-1))
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Playlist discovery failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not discover playlists.")
    })?;

    Ok(Json(playlists))
}

async fn get_playlist(
    State(db): State<PgPool>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let viewer = optional_user(&db, &headers).await?;
    let playlist = playlist_access(&db, id, viewer, false).await?;

    let items = sqlx::query_as::<_, PlaylistItem>(
        r#"
        SELECT pi.id, pi.position,
               CASE
                 WHEN pi.track_id IS NOT NULL THEN 'track'
                 WHEN pi.video_id IS NOT NULL THEN 'video'
                 ELSE 'music_video'
               END AS content_type,
               COALESCE(pi.track_id, pi.video_id, pi.music_video_id) AS content_id,
               COALESCE(mt.title, v.title, mv.title) AS title,
               COALESCE(mt.duration_ms, v.duration_ms, mv.duration_ms) AS duration_ms,
               pi.added_at::text AS added_at,
               v.user_id AS video_user_id,
               v.description AS video_description,
               v.is_short AS video_is_short,
               v.view_count AS video_view_count,
               v.visibility AS video_visibility,
               v.status AS video_status,
               mt.status AS track_status,
               r.title AS track_release_title,
               mvv.id AS music_video_video_id,
               mv.artist_id AS music_video_user_id,
               mv.description AS music_video_description,
               mvv.is_short AS music_video_is_short,
               mvv.view_count AS music_video_view_count,
               mv.visibility AS music_video_visibility,
               mv.status AS music_video_status
        FROM playlist_items pi
        LEFT JOIN music_tracks mt ON mt.id=pi.track_id
        LEFT JOIN music_releases r ON r.id=mt.release_id
        LEFT JOIN videos v ON v.id=pi.video_id
        LEFT JOIN music_videos mv ON mv.id=pi.music_video_id
        LEFT JOIN videos mvv ON mvv.id=mv.video_id
        WHERE pi.playlist_id=$1
        ORDER BY pi.position, pi.id
        "#,
    )
    .bind(id)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Playlist items lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load playlist items.",
        )
    })?;

    Ok(Json(json!({"playlist": playlist, "items": items})))
}

async fn update_playlist(
    State(db): State<PgPool>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<UpdatePlaylist>,
) -> Result<Json<Playlist>, ApiError> {
    let user_id = require_user(&db, &headers).await?;
    let current = playlist_access(&db, id, Some(user_id), true).await?;

    let title = input.title.as_deref().unwrap_or(&current.title).trim();
    let description = input
        .description
        .as_deref()
        .unwrap_or(&current.description)
        .trim();
    let visibility = input.visibility.as_deref().unwrap_or(&current.visibility);

    if title.is_empty() || title.chars().count() > 160 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Title must contain 1–160 characters.",
        ));
    }
    if description.chars().count() > 3000 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Description cannot exceed 3000 characters.",
        ));
    }
    if !["private", "unlisted", "public"].contains(&visibility) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Invalid playlist visibility.",
        ));
    }

    let playlist = sqlx::query_as::<_, Playlist>(
        r#"
        UPDATE playlists p
        SET title=$2, description=$3, visibility=$4,
            published_at=CASE WHEN $4='public' THEN COALESCE(p.published_at,NOW()) ELSE p.published_at END,
            updated_at=NOW()
        WHERE p.id=$1
        RETURNING p.id, p.public_id::text AS public_id, p.owner_id, p.title,
                  p.description, p.playlist_type, p.visibility, p.item_count,
                  p.created_at::text AS created_at, p.updated_at::text AS updated_at,
                  (SELECT COUNT(*) FROM playlist_followers pf WHERE pf.playlist_id=p.id) AS follower_count,
                  EXISTS(SELECT 1 FROM playlist_followers pf
                         WHERE pf.playlist_id=p.id AND pf.user_id=$5) AS is_following,
                  (p.owner_id=$5) AS is_owner
        "#,
    )
    .bind(id)
    .bind(title)
    .bind(description)
    .bind(visibility)
    .bind(user_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Playlist update failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not update playlist.")
    })?;

    Ok(Json(playlist))
}

async fn delete_playlist(
    State(db): State<PgPool>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let user_id = require_user(&db, &headers).await?;
    let result = sqlx::query("DELETE FROM playlists WHERE id=$1 AND owner_id=$2")
        .bind(id)
        .bind(user_id)
        .execute(&db)
        .await
        .map_err(|err| {
            tracing::error!("Playlist deletion failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not delete playlist.",
            )
        })?;

    if result.rows_affected() == 0 {
        return Err(error(
            StatusCode::NOT_FOUND,
            "Playlist not found or you are not its owner.",
        ));
    }

    Ok(StatusCode::NO_CONTENT)
}

async fn validate_content(
    db: &PgPool,
    content_type: &str,
    content_id: i64,
    user_id: i64,
    playlist_visibility: &str,
) -> Result<(), ApiError> {
    let exists = match content_type {
        "track" => sqlx::query_scalar::<_, bool>(
            r#"
            SELECT EXISTS(
                SELECT 1 FROM music_tracks t
                JOIN music_releases r ON r.id=t.release_id
                WHERE t.id=$1 AND t.status='ready'
                  AND (
                    (r.status='published' AND r.visibility='public')
                    OR ($2 = 'private' AND r.artist_id=$3)
                  )
            )
            "#,
        )
        .bind(content_id)
        .bind(playlist_visibility)
        .bind(user_id)
        .fetch_one(db)
        .await,
        "video" => sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM videos WHERE id=$1 AND status='ready' AND visibility='public')",
        )
        .bind(content_id)
        .fetch_one(db)
        .await,
        "music_video" => sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM music_videos WHERE id=$1 AND status IN ('ready','published') AND visibility='public')",
        )
        .bind(content_id)
        .fetch_one(db)
        .await,
        _ => return Err(error(StatusCode::BAD_REQUEST, "Content type must be track, video or music_video.")),
    }
    .map_err(|err| {
        tracing::error!("Playlist content validation failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not validate playlist content.")
    })?;

    if !exists {
        return Err(error(
            StatusCode::NOT_FOUND,
            "Content is unavailable or not publicly playable.",
        ));
    }

    Ok(())
}

async fn add_item(
    State(db): State<PgPool>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<AddItem>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let user_id = require_user(&db, &headers).await?;
    let playlist = playlist_access(&db, id, Some(user_id), true).await?;

    let allowed = match playlist.playlist_type.as_str() {
        "music" => input.content_type == "track",
        "video" => input.content_type == "video" || input.content_type == "music_video",
        "mixed" => ["track", "video", "music_video"].contains(&input.content_type.as_str()),
        _ => false,
    };

    if !allowed {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "This content type is not allowed in this playlist.",
        ));
    }

    validate_content(
        &db,
        &input.content_type,
        input.content_id,
        user_id,
        &playlist.visibility,
    )
    .await?;

    let mut tx = db.begin().await.map_err(|err| {
        tracing::error!("Playlist transaction start failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update playlist.",
        )
    })?;

    let position: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(position)+1,0) FROM playlist_items WHERE playlist_id=$1",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Playlist position lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not add playlist item.",
        )
    })?;

    let result = match input.content_type.as_str() {
        "track" => sqlx::query(
            "INSERT INTO playlist_items(playlist_id,added_by,position,track_id) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING",
        ).bind(id).bind(user_id).bind(position).bind(input.content_id).execute(&mut *tx).await,
        "video" => sqlx::query(
            "INSERT INTO playlist_items(playlist_id,added_by,position,video_id) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING",
        ).bind(id).bind(user_id).bind(position).bind(input.content_id).execute(&mut *tx).await,
        "music_video" => sqlx::query(
            "INSERT INTO playlist_items(playlist_id,added_by,position,music_video_id) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING",
        ).bind(id).bind(user_id).bind(position).bind(input.content_id).execute(&mut *tx).await,
        _ => unreachable!(),
    }.map_err(|err| {
        tracing::error!("Playlist item insert failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not add playlist item.")
    })?;

    if result.rows_affected() == 0 {
        return Err(error(
            StatusCode::CONFLICT,
            "That item is already in this playlist.",
        ));
    }

    sqlx::query(
        "UPDATE playlists SET item_count=(SELECT COUNT(*) FROM playlist_items WHERE playlist_id=$1), updated_at=NOW() WHERE id=$1",
    )
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Playlist count update failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not update playlist.")
    })?;

    tx.commit().await.map_err(|err| {
        tracing::error!("Playlist transaction commit failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not save playlist item.",
        )
    })?;

    Ok((StatusCode::CREATED, Json(json!({"added": true}))))
}

async fn remove_item(
    State(db): State<PgPool>,
    Path((id, item_id)): Path<(i64, i64)>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let user_id = require_user(&db, &headers).await?;
    playlist_access(&db, id, Some(user_id), true).await?;

    let mut tx = db.begin().await.map_err(|err| {
        tracing::error!("Playlist transaction start failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update playlist.",
        )
    })?;

    sqlx::query("DELETE FROM playlist_items WHERE id=$1 AND playlist_id=$2")
        .bind(item_id)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Playlist item deletion failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not remove playlist item.",
            )
        })?;

    sqlx::query(
        "UPDATE playlists SET item_count=(SELECT COUNT(*) FROM playlist_items WHERE playlist_id=$1), updated_at=NOW() WHERE id=$1",
    )
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Playlist count update failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not update playlist.")
    })?;

    tx.commit().await.map_err(|err| {
        tracing::error!("Playlist removal commit failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not save playlist changes.",
        )
    })?;

    Ok(StatusCode::NO_CONTENT)
}

async fn reorder_items(
    State(db): State<PgPool>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<ReorderItems>,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;
    playlist_access(&db, id, Some(user_id), true).await?;

    if input.item_ids.len() > 1000 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "A playlist cannot reorder more than 1000 items at once.",
        ));
    }

    let mut unique = input.item_ids.clone();
    unique.sort_unstable();
    unique.dedup();

    if unique.len() != input.item_ids.len() {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Duplicate item IDs are not allowed.",
        ));
    }

    let existing: Vec<i64> =
        sqlx::query_scalar("SELECT id FROM playlist_items WHERE playlist_id=$1 ORDER BY id")
            .bind(id)
            .fetch_all(&db)
            .await
            .map_err(|err| {
                tracing::error!("Playlist reorder lookup failed: {err}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not reorder playlist.",
                )
            })?;

    if existing.len() != input.item_ids.len() || existing.iter().any(|id| !unique.contains(id)) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Provide every playlist item ID exactly once.",
        ));
    }

    let mut tx = db.begin().await.map_err(|err| {
        tracing::error!("Playlist reorder transaction failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not reorder playlist.",
        )
    })?;

    for (position, item_id) in input.item_ids.iter().enumerate() {
        sqlx::query("UPDATE playlist_items SET position=$1 WHERE id=$2 AND playlist_id=$3")
            .bind(position as i64)
            .bind(item_id)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|err| {
                tracing::error!("Playlist item reorder failed: {err}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not reorder playlist.",
                )
            })?;
    }

    sqlx::query("UPDATE playlists SET updated_at=NOW() WHERE id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Playlist timestamp update failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not update playlist.",
            )
        })?;

    tx.commit().await.map_err(|err| {
        tracing::error!("Playlist reorder commit failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not save playlist order.",
        )
    })?;

    Ok(Json(json!({"reordered": true})))
}

async fn follow_playlist(
    State(db): State<PgPool>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    let visibility =
        sqlx::query_scalar::<_, String>("SELECT visibility FROM playlists WHERE id=$1")
            .bind(id)
            .fetch_optional(&db)
            .await
            .map_err(|err| {
                tracing::error!("Playlist follow lookup failed: {err}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not follow playlist.",
                )
            })?
            .ok_or_else(|| error(StatusCode::NOT_FOUND, "Playlist not found."))?;

    if visibility != "public" {
        return Err(error(StatusCode::NOT_FOUND, "Playlist not found."));
    }

    sqlx::query(
        "INSERT INTO playlist_followers(playlist_id,user_id) VALUES($1,$2) ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(user_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Playlist follow insert failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not follow playlist.",
        )
    })?;

    Ok(Json(json!({"following": true})))
}

async fn unfollow_playlist(
    State(db): State<PgPool>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    sqlx::query("DELETE FROM playlist_followers WHERE playlist_id=$1 AND user_id=$2")
        .bind(id)
        .bind(user_id)
        .execute(&db)
        .await
        .map_err(|err| {
            tracing::error!("Playlist unfollow failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not unfollow playlist.",
            )
        })?;

    Ok(Json(json!({"following": false})))
}

pub fn router(db: PgPool) -> Router {
    Router::new()
        .route("/v1/playlists", get(discover).post(create_playlist))
        .route("/v1/playlists/mine", get(list_mine))
        .route(
            "/v1/playlists/:id",
            get(get_playlist)
                .put(update_playlist)
                .delete(delete_playlist),
        )
        .route("/v1/playlists/:id/items", axum::routing::post(add_item))
        .route(
            "/v1/playlists/:id/items/reorder",
            axum::routing::put(reorder_items),
        )
        .route(
            "/v1/playlists/:id/items/:item_id",
            axum::routing::delete(remove_item),
        )
        .route(
            "/v1/playlists/:id/follow",
            axum::routing::post(follow_playlist).delete(unfollow_playlist),
        )
        .with_state(db)
}
