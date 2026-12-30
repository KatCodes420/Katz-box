use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{FromRow, PgPool};
use std::collections::HashSet;

type ApiError = (StatusCode, Json<Value>);

fn error(status: StatusCode, message: &'static str) -> ApiError {
    (status, Json(json!({"error": message})))
}

async fn require_user(db: &PgPool, headers: &HeaderMap) -> Result<i64, ApiError> {
    crate::auth::session_user(db, headers)
        .await
        .map_err(|err| {
            tracing::error!("Games social session lookup failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify session.",
            )
        })?
        .map(|user| user.0)
        .ok_or_else(|| error(StatusCode::UNAUTHORIZED, "Sign in first."))
}

#[derive(Debug, Serialize, FromRow)]
struct GameFriend {
    user_id: i64,
    username: String,
    display_name: String,
    avatar_url: Option<String>,
    is_pinned: bool,
    pinned_at: Option<String>,
    followed_at: String,
}

async fn list_friends(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<GameFriend>>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    let friends = sqlx::query_as::<_, GameFriend>(
        r#"
        SELECT u.id AS user_id,
               u.username,
               COALESCE(NULLIF(u.display_name, ''), u.username) AS display_name,
               u.avatar_url,
               (p.friend_id IS NOT NULL) AS is_pinned,
               CASE WHEN p.pinned_at IS NULL THEN NULL
                    ELSE p.pinned_at::text END AS pinned_at,
               f.created_at::text AS followed_at
        FROM user_follows f
        JOIN users u ON u.id = f.follower_id
        LEFT JOIN games_friend_pins p
          ON p.owner_id = $1 AND p.friend_id = u.id
        WHERE f.followed_id = $1
          AND u.email_verified = TRUE
        ORDER BY (p.friend_id IS NOT NULL) DESC,
                 p.pinned_at DESC NULLS LAST,
                 f.created_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Games friends lookup failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not load friends.")
    })?;

    Ok(Json(friends))
}

async fn pin_friend(
    Path(friend_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    if friend_id <= 0 || friend_id == user_id {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid friend."));
    }

    let follows_you = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (
            SELECT 1 FROM user_follows
            WHERE follower_id=$1 AND followed_id=$2
        )",
    )
    .bind(friend_id)
    .bind(user_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Games friend pin validation failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not pin friend.")
    })?;

    if !follows_you {
        return Err(error(
            StatusCode::NOT_FOUND,
            "Only your followers can be pinned as friends.",
        ));
    }

    sqlx::query(
        "INSERT INTO games_friend_pins (owner_id, friend_id)
         VALUES ($1,$2) ON CONFLICT DO NOTHING",
    )
    .bind(user_id)
    .bind(friend_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Games friend pin failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not pin friend.")
    })?;

    Ok(Json(json!({"pinned": true, "friend_id": friend_id})))
}

async fn unpin_friend(
    Path(friend_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    sqlx::query(
        "DELETE FROM games_friend_pins
         WHERE owner_id=$1 AND friend_id=$2",
    )
    .bind(user_id)
    .bind(friend_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Games friend unpin failed: {err}");
        error(StatusCode::INTERNAL_SERVER_ERROR, "Could not unpin friend.")
    })?;

    Ok(Json(json!({"pinned": false, "friend_id": friend_id})))
}

#[derive(Debug, Serialize, FromRow)]
struct GameInvitation {
    id: i64,
    game_id: i64,
    game_title: String,
    inviter_id: i64,
    inviter_username: String,
    inviter_display_name: String,
    invitee_id: i64,
    invitee_username: String,
    invitee_display_name: String,
    status: String,
    direction: String,
    created_at: String,
    responded_at: Option<String>,
}

async fn list_invitations(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<GameInvitation>>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    let invitations = sqlx::query_as::<_, GameInvitation>(
        r#"
        SELECT gi.id, gi.game_id, g.title AS game_title,
               gi.inviter_id, ui.username AS inviter_username,
               COALESCE(NULLIF(ui.display_name, ''), ui.username)
                   AS inviter_display_name,
               gi.invitee_id, ue.username AS invitee_username,
               COALESCE(NULLIF(ue.display_name, ''), ue.username)
                   AS invitee_display_name,
               gi.status,
               CASE WHEN gi.inviter_id=$1 THEN 'outgoing'
                    ELSE 'incoming' END AS direction,
               gi.created_at::text AS created_at,
               gi.responded_at::text AS responded_at
        FROM game_invitations gi
        JOIN games g ON g.id=gi.game_id
        JOIN users ui ON ui.id=gi.inviter_id
        JOIN users ue ON ue.id=gi.invitee_id
        WHERE gi.inviter_id=$1 OR gi.invitee_id=$1
        ORDER BY gi.created_at DESC, gi.id DESC
        LIMIT 100
        "#,
    )
    .bind(user_id)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game invitations lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load game invitations.",
        )
    })?;

    Ok(Json(invitations))
}

#[derive(Debug, Deserialize)]
struct CreateInvitations {
    invitee_ids: Vec<i64>,
}

async fn create_invitations(
    Path(game_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<CreateInvitations>,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    if input.invitee_ids.is_empty() || input.invitee_ids.len() > 50 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Choose between 1 and 50 followers.",
        ));
    }

    let unique: HashSet<i64> = input.invitee_ids.iter().copied().collect();
    if unique.len() != input.invitee_ids.len() || unique.iter().any(|id| *id <= 0 || *id == user_id)
    {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "The invitation list contains invalid or duplicate users.",
        ));
    }

    let game = sqlx::query_as::<_, (String, String, bool)>(
        r#"
        SELECT g.status, g.visibility,
               (g.developer_id=$2 OR EXISTS (
                   SELECT 1 FROM game_ownerships o
                   WHERE o.game_id=g.id AND o.user_id=$2
               )) AS can_invite
        FROM games g
        WHERE g.id=$1
        "#,
    )
    .bind(game_id)
    .bind(user_id)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game invitation access lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not verify game access.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Game not found."))?;

    if game.0 != "published" || !["public", "unlisted"].contains(&game.1.as_str()) {
        return Err(error(
            StatusCode::CONFLICT,
            "Only published public or unlisted games can be invited.",
        ));
    }
    if !game.2 {
        return Err(error(
            StatusCode::FORBIDDEN,
            "You must develop or own this game to invite followers.",
        ));
    }

    let mut tx = db.begin().await.map_err(|err| {
        tracing::error!("Game invitation transaction failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not create invitations.",
        )
    })?;

    let mut sent = 0usize;
    let mut already_pending = 0usize;

    for invitee_id in input.invitee_ids {
        let follows_you = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (
                SELECT 1 FROM user_follows
                WHERE follower_id=$1 AND followed_id=$2
            )",
        )
        .bind(invitee_id)
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Game invite follower check failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify invited follower.",
            )
        })?;

        if !follows_you {
            return Err(error(
                StatusCode::BAD_REQUEST,
                "Every invite recipient must follow you.",
            ));
        }

        let invitation_id = sqlx::query_scalar::<_, i64>(
            r#"
            INSERT INTO game_invitations (game_id, inviter_id, invitee_id)
            VALUES ($1,$2,$3)
            ON CONFLICT (game_id, invitee_id)
                WHERE status='pending'
            DO NOTHING
            RETURNING id
            "#,
        )
        .bind(game_id)
        .bind(user_id)
        .bind(invitee_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Game invitation insert failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not create game invitation.",
            )
        })?;

        if let Some(invitation_id) = invitation_id {
            sqlx::query(
                "INSERT INTO notifications
                    (recipient_id, actor_id, kind, game_invitation_id)
                 VALUES ($1,$2,'game_invite',$3)",
            )
            .bind(invitee_id)
            .bind(user_id)
            .bind(invitation_id)
            .execute(&mut *tx)
            .await
            .map_err(|err| {
                tracing::error!("Game invitation notification failed: {err}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not notify invited follower.",
                )
            })?;

            sent += 1;
        } else {
            already_pending += 1;
        }
    }

    tx.commit().await.map_err(|err| {
        tracing::error!("Game invitation commit failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not save game invitations.",
        )
    })?;

    Ok(Json(json!({
        "sent": sent,
        "already_pending": already_pending
    })))
}

#[derive(Debug, Deserialize)]
struct InvitationResponse {
    response: String,
}

async fn respond_invitation(
    Path(invitation_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<InvitationResponse>,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    if !["accepted", "declined"].contains(&input.response.as_str()) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Response must be accepted or declined.",
        ));
    }

    let mut tx = db.begin().await.map_err(|err| {
        tracing::error!("Game invitation response transaction failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not respond to invitation.",
        )
    })?;

    let invite = sqlx::query_as::<_, (i64, i64, i64, String, String, String)>(
        r#"
        SELECT gi.game_id, gi.inviter_id, gi.invitee_id, gi.status,
               g.status, g.visibility
        FROM game_invitations gi
        JOIN games g ON g.id=gi.game_id
        WHERE gi.id=$1
        FOR UPDATE OF gi
        "#,
    )
    .bind(invitation_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Game invitation response lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load invitation.",
        )
    })?
    .ok_or_else(|| error(StatusCode::NOT_FOUND, "Invitation not found."))?;

    if invite.2 != user_id {
        return Err(error(
            StatusCode::FORBIDDEN,
            "Only the invited follower can respond.",
        ));
    }
    if invite.3 != "pending" {
        return Err(error(
            StatusCode::CONFLICT,
            "This invitation is no longer pending.",
        ));
    }
    if invite.4 != "published" || !["public", "unlisted"].contains(&invite.5.as_str()) {
        return Err(error(
            StatusCode::CONFLICT,
            "This game is no longer available for invitations.",
        ));
    }

    sqlx::query(
        "UPDATE game_invitations
         SET status=$2, responded_at=NOW()
         WHERE id=$1",
    )
    .bind(invitation_id)
    .bind(&input.response)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Game invitation response update failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update invitation.",
        )
    })?;

    let added_to_library =
        input.response == "accepted" && ["public", "unlisted"].contains(&invite.5.as_str());

    if added_to_library {
        sqlx::query(
            "INSERT INTO game_ownerships (user_id, game_id, acquired_via)
             VALUES ($1,$2,'free_claim')
             ON CONFLICT (user_id, game_id) DO NOTHING",
        )
        .bind(user_id)
        .bind(invite.0)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!("Accepted game invitation library update failed: {err}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not add the game to your library.",
            )
        })?;
    }

    let notification_kind = if input.response == "accepted" {
        "game_invite_accepted"
    } else {
        "game_invite_declined"
    };

    sqlx::query(
        "INSERT INTO notifications (recipient_id, actor_id, kind, game_invitation_id)
         VALUES ($1,$2,$3,$4)",
    )
    .bind(invite.1)
    .bind(user_id)
    .bind(notification_kind)
    .bind(invitation_id)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Game invitation response notification failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not notify the inviter.",
        )
    })?;

    sqlx::query(
        "UPDATE notifications SET read_at=COALESCE(read_at,NOW())
         WHERE recipient_id=$1 AND game_invitation_id=$2",
    )
    .bind(user_id)
    .bind(invitation_id)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Game invitation notification update failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update invitation notification.",
        )
    })?;

    tx.commit().await.map_err(|err| {
        tracing::error!("Game invitation response commit failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not save invitation response.",
        )
    })?;

    Ok(Json(json!({
        "status": input.response,
        "game_id": invite.0,
        "added_to_library": added_to_library
    })))
}

async fn cancel_invitation(
    Path(invitation_id): Path<i64>,
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    let result = sqlx::query(
        "UPDATE game_invitations
         SET status='cancelled', responded_at=NOW()
         WHERE id=$1 AND inviter_id=$2 AND status='pending'",
    )
    .bind(invitation_id)
    .bind(user_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Game invitation cancellation failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not cancel invitation.",
        )
    })?;

    if result.rows_affected() == 0 {
        return Err(error(
            StatusCode::NOT_FOUND,
            "Pending invitation not found or not yours.",
        ));
    }

    Ok(Json(json!({"cancelled": true})))
}

pub fn router(db: PgPool) -> Router {
    Router::new()
        .route("/v1/game-social/friends", get(list_friends))
        .route(
            "/v1/game-social/friends/:friend_id/pin",
            post(pin_friend).delete(unpin_friend),
        )
        .route("/v1/game-social/invitations", get(list_invitations))
        .route(
            "/v1/game-social/invitations/:invitation_id/respond",
            post(respond_invitation),
        )
        .route(
            "/v1/game-social/invitations/:invitation_id",
            axum::routing::delete(cancel_invitation),
        )
        .route("/v1/games/:game_id/invitations", post(create_invitations))
        .with_state(db)
}
