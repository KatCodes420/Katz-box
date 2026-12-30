use axum::http::Method;
mod auth;
mod creator;
mod games;
mod games_social;
mod live;
mod live_interactions;
mod music;
mod playlists;
mod profile_cosmetics;
mod profiles;
mod social;
mod video_engagement;
mod video_social;
mod videos;

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::get,
    Json, Router,
};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use sqlx::{postgres::PgPoolOptions, FromRow, PgPool};
use std::{
    net::SocketAddr,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};
use tower_http::{cors::CorsLayer, trace::TraceLayer};

#[derive(Clone)]
struct AppState {
    connected: Arc<AtomicUsize>,
    db: PgPool,
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
    service: &'static str,
    presence_connections: usize,
}

#[derive(Debug, Clone, Serialize, FromRow)]
struct Post {
    id: i64,
    name: String,
    handle: String,
    time: String,
    #[sqlx(default)]
    created_at: Option<String>,
    avatar: String,
    avatar_url: Option<String>,
    #[sqlx(default)]
    avatar_frame_style: Option<String>,
    #[sqlx(default)]
    profile_banner_style: Option<String>,
    #[sqlx(default)]
    nameplate_name: Option<String>,
    #[sqlx(default)]
    nameplate_style: Option<String>,
    #[sqlx(default)]
    profile_badge_icons: Option<String>,
    #[sqlx(default)]
    display_name_font: Option<String>,
    #[sqlx(default)]
    display_name_effect: Option<String>,
    #[sqlx(default)]
    name_color: Option<String>,
    #[sqlx(default)]
    gradient_start: Option<String>,
    #[sqlx(default)]
    gradient_end: Option<String>,
    #[sqlx(default)]
    prism_color_1: Option<String>,
    #[sqlx(default)]
    prism_color_2: Option<String>,
    #[sqlx(default)]
    prism_color_3: Option<String>,
    #[sqlx(default)]
    prism_color_4: Option<String>,
    #[sqlx(default)]
    prism_color_5: Option<String>,
    #[sqlx(default)]
    profile_theme: Option<String>,
    #[sqlx(default)]
    profile_effect: Option<String>,
    #[sqlx(default)]
    avatar_decoration_style: Option<String>,
    text: String,
    tags: String,
    likes: i64,
    replies: i64,
    media: Option<String>,
    note: Option<String>,
    helpful: Option<i64>,
    edited: bool,
    #[sqlx(default)]
    reposts: i64,
    #[sqlx(default)]
    reposted_by: Option<String>,
    #[sqlx(default)]
    reposted_by_display_name: Option<String>,
    #[sqlx(default)]
    quoted_post_id: Option<i64>,
    #[sqlx(default)]
    quoted_name: Option<String>,
    #[sqlx(default)]
    quoted_handle: Option<String>,
    #[sqlx(default)]
    quoted_text: Option<String>,
}

#[derive(Deserialize)]
struct CreatePost {
    text: String,
    #[serde(default)]
    tags: String,
    #[serde(default)]
    quoted_post_id: Option<i64>,
}

async fn health(State(state): State<AppState>) -> Json<Health> {
    Json(Health {
        status: "ok",
        service: "katz-box-api",
        presence_connections: state.connected.load(Ordering::Relaxed),
    })
}

async fn list_posts(
    State(state): State<AppState>,
) -> Result<Json<Vec<Post>>, (StatusCode, Json<serde_json::Value>)> {
    let posts = sqlx::query_as::<_, Post>(
        r#"
        SELECT id, name, handle, time, avatar,
               (SELECT u.avatar_url FROM users u WHERE u.id = posts.author_id) AS avatar_url,
(SELECT ci.avatar_frame_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS avatar_frame_style,
               (SELECT ci.profile_banner_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS profile_banner_style,
               (SELECT ci.nameplate_name FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS nameplate_name,
               (SELECT ci.nameplate_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS nameplate_style,
               (SELECT ci.profile_badge_icons FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS profile_badge_icons,
               (SELECT ci.display_name_font FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS display_name_font,
               (SELECT ci.display_name_effect FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS display_name_effect,
               (SELECT ci.name_color FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS name_color,
               (SELECT ci.gradient_start FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS gradient_start,
               (SELECT ci.gradient_end FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS gradient_end,
               (SELECT ci.prism_color_1 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_1,
               (SELECT ci.prism_color_2 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_2,
               (SELECT ci.prism_color_3 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_3,
               (SELECT ci.prism_color_4 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_4,
               (SELECT ci.prism_color_5 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_5,
               (SELECT ci.profile_theme FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS profile_theme,
               (SELECT ci.profile_effect FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS profile_effect,
               (SELECT ci.avatar_decoration_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS avatar_decoration_style,
                              text, tags, likes, replies, media, note, helpful, edited,
                              posts.created_at::TEXT AS created_at,
               (SELECT COUNT(*) FROM post_reposts r WHERE r.post_id = posts.id) AS reposts,
               quoted_post_id,
               (SELECT q.name FROM posts q WHERE q.id = posts.quoted_post_id) AS quoted_name,
               (SELECT q.handle FROM posts q WHERE q.id = posts.quoted_post_id) AS quoted_handle,
               (SELECT q.text FROM posts q WHERE q.id = posts.quoted_post_id) AS quoted_text
        FROM posts
        ORDER BY created_at DESC, id DESC
        "#,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!("Database post query failed: {error}");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Could not load posts"})),
        )
    })?;

    Ok(Json(posts))
}

async fn following_feed(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<Post>>, (StatusCode, Json<serde_json::Value>)> {
    let (user_id, _) = match auth::session_user(&state.db, &headers).await {
        Ok(Some(user)) => user,
        Ok(None) => {
            return Err((
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({
                    "error": "Sign in to view your Following feed."
                })),
            ));
        }
        Err(error) => {
            tracing::error!("Following feed session lookup failed: {error}");
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "error": "Could not verify login session."
                })),
            ));
        }
    };

    let posts = sqlx::query_as::<_, Post>(
        r#"
        WITH feed_items AS (
            SELECT p.id, p.name, p.handle, p.time, p.avatar,
                   (SELECT u.avatar_url FROM users u WHERE u.id = p.author_id) AS avatar_url,
(SELECT ci.avatar_frame_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS avatar_frame_style,
               (SELECT ci.profile_banner_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS profile_banner_style,
               (SELECT ci.nameplate_name FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS nameplate_name,
               (SELECT ci.nameplate_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS nameplate_style,
               (SELECT ci.profile_badge_icons FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS profile_badge_icons,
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
                                  p.text, p.tags, p.likes, p.replies, p.media, p.note, p.helpful, p.edited,
                   (SELECT COUNT(*) FROM post_reposts r WHERE r.post_id = p.id) AS reposts,
                   NULL::TEXT AS reposted_by,
                   NULL::TEXT AS reposted_by_display_name,
                   p.quoted_post_id,
                   (SELECT q.name FROM posts q WHERE q.id = p.quoted_post_id) AS quoted_name,
                   (SELECT q.handle FROM posts q WHERE q.id = p.quoted_post_id) AS quoted_handle,
                   (SELECT q.text FROM posts q WHERE q.id = p.quoted_post_id) AS quoted_text,
                   p.created_at AS feed_created_at
            FROM posts p
            WHERE p.author_id = $1
               OR EXISTS (
                   SELECT 1 FROM user_follows f
                   WHERE f.follower_id = $1 AND f.followed_id = p.author_id
               )

            UNION ALL

            SELECT p.id, p.name, p.handle, p.time, p.avatar,
                   (SELECT author.avatar_url FROM users author WHERE author.id = p.author_id) AS avatar_url,
(SELECT ci.avatar_frame_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS avatar_frame_style,
               (SELECT ci.profile_banner_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS profile_banner_style,
               (SELECT ci.nameplate_name FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS nameplate_name,
               (SELECT ci.nameplate_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS nameplate_style,
               (SELECT ci.profile_badge_icons FROM profile_cosmetic_public_identity ci WHERE ci.user_id = p.author_id) AS profile_badge_icons,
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
                                  p.text, p.tags, p.likes, p.replies, p.media, p.note, p.helpful, p.edited,
                   (SELECT COUNT(*) FROM post_reposts count_row WHERE count_row.post_id = p.id) AS reposts,
                   u.username AS reposted_by,
                   COALESCE(NULLIF(u.display_name, ''), u.username) AS reposted_by_display_name,
                   p.quoted_post_id,
                   (SELECT q.name FROM posts q WHERE q.id = p.quoted_post_id) AS quoted_name,
                   (SELECT q.handle FROM posts q WHERE q.id = p.quoted_post_id) AS quoted_handle,
                   (SELECT q.text FROM posts q WHERE q.id = p.quoted_post_id) AS quoted_text,
                   r.created_at AS feed_created_at
            FROM post_reposts r
            JOIN posts p ON p.id = r.post_id
            JOIN users u ON u.id = r.user_id
            WHERE r.user_id = $1
               OR EXISTS (
                   SELECT 1 FROM user_follows f
                   WHERE f.follower_id = $1 AND f.followed_id = r.user_id
               )
        )
        SELECT id, name, handle, time, avatar, avatar_url,
               avatar_frame_style, profile_banner_style, nameplate_name,
               nameplate_style, profile_badge_icons,
               display_name_font, display_name_effect, name_color,
               gradient_start, gradient_end,
               prism_color_1, prism_color_2, prism_color_3,
               prism_color_4, prism_color_5, profile_theme, profile_effect,
               avatar_decoration_style,
               text, tags, likes, replies, media, note, helpful, edited,
               reposts, reposted_by, reposted_by_display_name,
               quoted_post_id, quoted_name, quoted_handle, quoted_text,
               feed_created_at::TEXT AS created_at
        FROM feed_items
        ORDER BY feed_created_at DESC, id DESC
        LIMIT 100
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!("Following feed query failed: {error}");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({
                "error": "Could not load your Following feed."
            })),
        )
    })?;

    Ok(Json(posts))
}

async fn get_post(
    State(state): State<AppState>,
    Path(post_id): Path<i64>,
) -> Result<Json<Post>, (StatusCode, Json<serde_json::Value>)> {
    let post = sqlx::query_as::<_, Post>(
        r#"
        SELECT id, name, handle, time, avatar,
               (SELECT u.avatar_url FROM users u WHERE u.id = posts.author_id) AS avatar_url,
(SELECT ci.avatar_frame_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS avatar_frame_style,
               (SELECT ci.profile_banner_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS profile_banner_style,
               (SELECT ci.nameplate_name FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS nameplate_name,
               (SELECT ci.nameplate_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS nameplate_style,
               (SELECT ci.profile_badge_icons FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS profile_badge_icons,
               (SELECT ci.display_name_font FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS display_name_font,
               (SELECT ci.display_name_effect FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS display_name_effect,
               (SELECT ci.name_color FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS name_color,
               (SELECT ci.gradient_start FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS gradient_start,
               (SELECT ci.gradient_end FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS gradient_end,
               (SELECT ci.prism_color_1 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_1,
               (SELECT ci.prism_color_2 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_2,
               (SELECT ci.prism_color_3 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_3,
               (SELECT ci.prism_color_4 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_4,
               (SELECT ci.prism_color_5 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_5,
               (SELECT ci.profile_theme FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS profile_theme,
               (SELECT ci.profile_effect FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS profile_effect,
               (SELECT ci.avatar_decoration_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS avatar_decoration_style,
                              text, tags, likes, replies, media, note, helpful, edited,
                              posts.created_at::TEXT AS created_at,
               (SELECT COUNT(*) FROM post_reposts r WHERE r.post_id = posts.id) AS reposts,
               quoted_post_id,
               (SELECT q.name FROM posts q WHERE q.id = posts.quoted_post_id) AS quoted_name,
               (SELECT q.handle FROM posts q WHERE q.id = posts.quoted_post_id) AS quoted_handle,
               (SELECT q.text FROM posts q WHERE q.id = posts.quoted_post_id) AS quoted_text
        FROM posts
        WHERE id = $1
        "#,
    )
    .bind(post_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|error| {
        tracing::error!("Single post query failed: {error}");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Could not load this post."})),
        )
    })?;

    match post {
        Some(post) => Ok(Json(post)),
        None => Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "This post is no longer available."})),
        )),
    }
}

async fn update_post(
    State(state): State<AppState>,
    Path(post_id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<CreatePost>,
) -> impl IntoResponse {
    let (author_id, _) = match auth::session_user(&state.db, &headers).await {
        Ok(Some(user)) => user,
        Ok(None) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({"error": "A valid login session is required to edit posts."})),
            ).into_response();
        }
        Err(error) => {
            tracing::error!("Post edit session lookup failed: {error}");
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Could not verify login session."})),
            )
                .into_response();
        }
    };

    let text = input.text.trim();
    if text.is_empty() || text.len() > 10_000 {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "Post text must contain 1 to 10000 bytes."})),
        )
            .into_response();
    }

    let result = sqlx::query_as::<_, Post>(
        r#"
        UPDATE posts
        SET text = $3, edited = TRUE
        WHERE id = $1 AND author_id = $2
        RETURNING id, name, handle, time, avatar,
                  (SELECT u.avatar_url FROM users u WHERE u.id = posts.author_id) AS avatar_url,
(SELECT ci.avatar_frame_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS avatar_frame_style,
               (SELECT ci.profile_banner_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS profile_banner_style,
               (SELECT ci.nameplate_name FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS nameplate_name,
               (SELECT ci.nameplate_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS nameplate_style,
               (SELECT ci.profile_badge_icons FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS profile_badge_icons,
               (SELECT ci.display_name_font FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS display_name_font,
               (SELECT ci.display_name_effect FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS display_name_effect,
               (SELECT ci.name_color FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS name_color,
               (SELECT ci.gradient_start FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS gradient_start,
               (SELECT ci.gradient_end FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS gradient_end,
               (SELECT ci.prism_color_1 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_1,
               (SELECT ci.prism_color_2 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_2,
               (SELECT ci.prism_color_3 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_3,
               (SELECT ci.prism_color_4 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_4,
               (SELECT ci.prism_color_5 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_5,
               (SELECT ci.profile_theme FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS profile_theme,
               (SELECT ci.profile_effect FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS profile_effect,
               (SELECT ci.avatar_decoration_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS avatar_decoration_style,
                                 text, tags, likes, replies, media, note, helpful, edited,
                                 posts.created_at::TEXT AS created_at
        "#,
    )
    .bind(post_id)
    .bind(author_id)
    .bind(text)
    .fetch_optional(&state.db)
    .await;

    match result {
        Ok(Some(post)) => Json(post).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "Post not found or you do not own it."})),
        )
            .into_response(),
        Err(error) => {
            tracing::error!("Post update failed: {error}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Could not update post."})),
            )
                .into_response()
        }
    }
}

async fn create_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CreatePost>,
) -> impl IntoResponse {
    let (author_id, username) = match auth::session_user(&state.db, &headers).await {
        Ok(Some(user)) => user,
        Ok(None) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({"error": "A valid login session is required to publish."})),
            )
                .into_response();
        }
        Err(error) => {
            tracing::error!("Post author session lookup failed: {error}");
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Could not verify login session."})),
            )
                .into_response();
        }
    };

    let handle = format!("@{username}");
    let avatar = username.chars().next().unwrap_or('K').to_string();
    let text = input.text.trim();

    if text.is_empty() || text.len() > 10_000 {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": "Post text must contain 1 to 10000 bytes."
            })),
        )
            .into_response();
    }

    if let Some(quoted_id) = input.quoted_post_id {
        let exists =
            sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM posts WHERE id = $1)")
                .bind(quoted_id)
                .fetch_one(&state.db)
                .await;

        match exists {
            Ok(true) => {}
            Ok(false) => {
                return (
                    StatusCode::NOT_FOUND,
                    Json(serde_json::json!({"error": "The original post could not be found."})),
                )
                    .into_response()
            }
            Err(error) => {
                tracing::error!("Quote target lookup failed: {error}");
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({"error": "Could not verify the quoted post."})),
                )
                    .into_response();
            }
        }
    }

    let result = sqlx::query_as::<_, Post>(
        r#"
        INSERT INTO posts (author_id, name, handle, avatar, text, tags, quoted_post_id)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING id, name, handle, time, avatar,
                  (SELECT u.avatar_url FROM users u WHERE u.id = posts.author_id) AS avatar_url,
(SELECT ci.avatar_frame_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS avatar_frame_style,
               (SELECT ci.profile_banner_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS profile_banner_style,
               (SELECT ci.nameplate_name FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS nameplate_name,
               (SELECT ci.nameplate_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS nameplate_style,
               (SELECT ci.profile_badge_icons FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS profile_badge_icons,
               (SELECT ci.display_name_font FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS display_name_font,
               (SELECT ci.display_name_effect FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS display_name_effect,
               (SELECT ci.name_color FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS name_color,
               (SELECT ci.gradient_start FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS gradient_start,
               (SELECT ci.gradient_end FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS gradient_end,
               (SELECT ci.prism_color_1 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_1,
               (SELECT ci.prism_color_2 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_2,
               (SELECT ci.prism_color_3 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_3,
               (SELECT ci.prism_color_4 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_4,
               (SELECT ci.prism_color_5 FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS prism_color_5,
               (SELECT ci.profile_theme FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS profile_theme,
               (SELECT ci.profile_effect FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS profile_effect,
               (SELECT ci.avatar_decoration_style FROM profile_cosmetic_public_identity ci WHERE ci.user_id = posts.author_id) AS avatar_decoration_style,
                                 text, tags, likes, replies, media, note, helpful, edited,
                                 posts.created_at::TEXT AS created_at,
                  (SELECT COUNT(*) FROM post_reposts r WHERE r.post_id = posts.id) AS reposts,
                  quoted_post_id,
                  (SELECT q.name FROM posts q WHERE q.id = posts.quoted_post_id) AS quoted_name,
                  (SELECT q.handle FROM posts q WHERE q.id = posts.quoted_post_id) AS quoted_handle,
                  (SELECT q.text FROM posts q WHERE q.id = posts.quoted_post_id) AS quoted_text
        "#,
    )
    .bind(author_id)
    .bind(username)
    .bind(handle)
    .bind(avatar)
    .bind(text)
    .bind(input.tags)
    .bind(input.quoted_post_id)
    .fetch_one(&state.db)
    .await;

    match result {
        Ok(post) => {
            if let Some(quoted_id) = input.quoted_post_id {
                if let Err(err) = sqlx::query(
                    "INSERT INTO notifications (recipient_id, actor_id, kind, post_id)
                     SELECT author_id, $1, 'quote', $2
                     FROM posts
                     WHERE id = $3 AND author_id <> $1",
                )
                .bind(author_id)
                .bind(post.id)
                .bind(quoted_id)
                .execute(&state.db)
                .await
                {
                    tracing::error!("Quote notification insert failed: {err}");
                }
            }
            (StatusCode::CREATED, Json(post)).into_response()
        }
        Err(error) => {
            tracing::error!("Database post insert failed: {error}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Could not create post"})),
            )
                .into_response()
        }
    }
}

// Demo-only identity check. Replace with DID signature verification,
// nonce replay protection, key rotation/revocation, and scoped authorization.
async fn did_auth_stub() -> impl IntoResponse {
    (
        StatusCode::NOT_IMPLEMENTED,
        Json(serde_json::json!({
            "error": "DID authentication is a development stub",
            "required": [
                "challenge nonce",
                "signature verification",
                "audience binding",
                "replay protection"
            ]
        })),
    )
}

async fn validate_payment(Json(body): Json<serde_json::Value>) -> impl IntoResponse {
    let Some(uri) = body.get("uri").and_then(|v| v.as_str()) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "uri is required"})),
        );
    };

    match katzbox_core::validate_payment_uri(uri) {
        Ok(destination) => (
            StatusCode::OK,
            Json(serde_json::json!({
                "valid_syntax": true,
                "destination": destination,
                "warning": "Syntax only; destination ownership and payment validity are not verified."
            })),
        ),
        Err(error) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "valid_syntax": false,
                "error": error
            })),
        ),
    }
}

async fn ws_presence(ws: WebSocketUpgrade, State(state): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(socket: WebSocket, state: AppState) {
    state.connected.fetch_add(1, Ordering::Relaxed);

    let (mut sender, mut receiver) = socket.split();

    let welcome =
        serde_json::json!({"type": "presence.ready", "room": "lobby", "demo": true}).to_string();

    let _ = sender.send(Message::Text(welcome)).await;

    while let Some(Ok(message)) = receiver.next().await {
        match message {
            Message::Text(text) if text.len() <= 2048 => {
                let response = serde_json::json!({"type": "presence.echo", "payload": text});

                if sender
                    .send(Message::Text(response.to_string()))
                    .await
                    .is_err()
                {
                    break;
                }
            }
            Message::Close(_) => break,
            _ => {}
        }
    }

    state.connected.fetch_sub(1, Ordering::Relaxed);
}

fn allowed_web_origins() -> Vec<String> {
    let configured = std::env::var("KATZBOX_WEB_ORIGINS")
        .or_else(|_| std::env::var("KATZBOX_WEB_ORIGIN"))
        .unwrap_or_else(|_| "http://127.0.0.1:5173".to_owned());

    let origins: Vec<String> = configured
        .split(',')
        .map(str::trim)
        .filter(|origin| !origin.is_empty())
        .map(str::to_owned)
        .collect();

    if origins.is_empty() {
        vec!["http://127.0.0.1:5173".to_owned()]
    } else {
        origins
    }
}

// Protect cookie-authenticated state-changing requests against cross-site requests.
// Bearer-token clients are not affected by this cookie-specific check.
async fn csrf_guard(
    request: axum::http::Request<axum::body::Body>,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let method = request.method();

    let is_write = method != axum::http::Method::GET
        && method != axum::http::Method::HEAD
        && method != axum::http::Method::OPTIONS;

    if is_write {
        let has_session_cookie = request
            .headers()
            .get(axum::http::header::COOKIE)
            .and_then(|value| value.to_str().ok())
            .map(|cookies| {
                cookies.split(';').any(|part| {
                    part.trim()
                        .split_once('=')
                        .map(|(name, _)| name == "katzbox_session")
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false);

        if has_session_cookie {
            let supplied_origin = request
                .headers()
                .get(axum::http::header::ORIGIN)
                .and_then(|value| value.to_str().ok());

            let allowed_origins = allowed_web_origins();
            if !allowed_origins
                .iter()
                .any(|origin| Some(origin.as_str()) == supplied_origin)
            {
                return (
                    StatusCode::FORBIDDEN,
                    Json(serde_json::json!({
                        "error": "Request origin is not allowed."
                    })),
                )
                    .into_response();
            }
        }
    }

    next.run(request).await
}

async fn security_headers(
    request: axum::http::Request<axum::body::Body>,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let mut response = next.run(request).await;

    for (name, value) in [
        ("x-content-type-options", "nosniff"),
        ("x-frame-options", "DENY"),
        ("referrer-policy", "strict-origin-when-cross-origin"),
        (
            "permissions-policy",
            "camera=(), microphone=(), geolocation=()",
        ),
        ("x-permitted-cross-domain-policies", "none"),
    ] {
        response.headers_mut().insert(
            axum::http::HeaderName::from_static(name),
            axum::http::HeaderValue::from_static(value),
        );
    }

    response
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt().with_env_filter("info").init();

    let database_url = std::env::var("DATABASE_URL")
        .expect("DATABASE_URL is missing. Check the project .env file.");

    let db = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await
        .expect("Could not connect to PostgreSQL.");

    sqlx::query("SELECT 1")
        .execute(&db)
        .await
        .expect("PostgreSQL connection test failed.");

    tracing::info!("Connected to Katz-box PostgreSQL database.");

    let redis_url =
        std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379/".to_owned());

    let redis_client = redis::Client::open(redis_url).expect("Invalid REDIS_URL.");

    let redis = redis::aio::ConnectionManager::new(redis_client)
        .await
        .expect("Could not connect to Redis. Authentication rate limiting requires Redis.");

    tracing::info!("Connected to Katz-box Redis rate limiter.");

    let state = AppState {
        connected: Arc::new(AtomicUsize::new(0)),
        db,
    };

    let app = Router::new()
        .route("/health", get(health))
        .route("/v1/posts", get(list_posts).post(create_post))
        .route("/v1/posts/:post_id", get(get_post).put(update_post))
        .route("/v1/feed/following", get(following_feed))
        .route("/v1/auth/did", get(did_auth_stub))
        .route(
            "/v1/payments/validate",
            axum::routing::post(validate_payment),
        )
        .route("/v1/presence/ws", get(ws_presence))
        .with_state(state.clone())
        .merge(auth::router(auth::AuthState {
            db: state.db.clone(),
            redis,
        }))
        .merge(profiles::router(state.db.clone()))
        .merge(profile_cosmetics::router(state.db.clone()))
        .merge(creator::router(state.db.clone()))
        .merge(social::router(state.db.clone()))
        .merge(music::router(state.db.clone()))
        .merge(games::router(state.db.clone()))
        .merge(games_social::router(state.db.clone()))
        .merge(playlists::router(state.db.clone()))
        .merge(videos::router(state.db.clone()))
        .merge(live::router(state.db.clone()))
        .merge(live_interactions::router(state.db.clone()))
        .merge(video_social::router(state.db.clone()))
        .merge(video_engagement::router(state.db.clone()))
        .layer(axum::middleware::from_fn(csrf_guard))
        .layer(
            CorsLayer::new()
                .allow_origin(
                    allowed_web_origins()
                        .into_iter()
                        .filter_map(|origin| origin.parse::<axum::http::HeaderValue>().ok())
                        .collect::<Vec<_>>(),
                )
                .allow_credentials(true)
                .allow_methods([
                    Method::GET,
                    Method::POST,
                    Method::PUT,
                    Method::DELETE,
                    Method::OPTIONS,
                ])
                .allow_headers([
                    axum::http::header::CONTENT_TYPE,
                    axum::http::header::AUTHORIZATION,
                    axum::http::HeaderName::from_static("x-katzbox-client"),
                    axum::http::HeaderName::from_static("x-katzbox-viewer"),
                ]),
        )
        .layer(TraceLayer::new_for_http())
        .layer(axum::middleware::from_fn(security_headers));

    let addr: SocketAddr = std::env::var("KATZBOX_API_BIND")
        .unwrap_or_else(|_| "127.0.0.1:3000".to_owned())
        .parse()
        .expect("KATZBOX_API_BIND must be a valid socket address");

    tracing::info!("Katz-box API listening on http://{addr}");

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .unwrap();
}
