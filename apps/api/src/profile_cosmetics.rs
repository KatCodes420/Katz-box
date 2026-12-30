use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{FromRow, PgPool};

type ApiError = (StatusCode, Json<Value>);

fn error(status: StatusCode, message: &str) -> ApiError {
    (status, Json(json!({"error": message})))
}

async fn require_user(db: &PgPool, headers: &HeaderMap) -> Result<i64, ApiError> {
    match crate::auth::session_user(db, headers).await {
        Ok(Some((user_id, _))) => Ok(user_id),
        Ok(None) => Err(error(StatusCode::UNAUTHORIZED, "Sign in first.")),
        Err(err) => {
            tracing::error!("Cosmetic session lookup failed: {err}");
            Err(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not verify session.",
            ))
        }
    }
}

#[derive(Debug, Serialize, FromRow)]
struct CosmeticItem {
    cosmetic_key: String,
    name: String,
    description: String,
    slot: String,
    icon: String,
    style_key: String,
    rarity: String,
    source_type: String,
    source_key: String,
    unlocked_at: String,
    equipped_slot: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
struct PublicCosmetic {
    slot: String,
    cosmetic_key: String,
    name: String,
    icon: String,
    style_key: String,
    rarity: String,
}

#[derive(Debug, Deserialize)]
struct EquipmentUpdate {
    slot: String,
    cosmetic_key: Option<String>,
}

fn valid_equipment_slot(slot: &str) -> bool {
    matches!(
        slot,
        "avatar_frame"
            | "avatar_decoration"
            | "profile_banner"
            | "nameplate"
            | "profile_badge_1"
            | "profile_badge_2"
            | "profile_badge_3"
    )
}

async fn list_my_cosmetics(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<CosmeticItem>>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    let items = sqlx::query_as::<_, CosmeticItem>(
        r#"
        SELECT c.cosmetic_key,
               c.name,
               c.description,
               c.slot,
               c.icon,
               c.style_key,
               c.rarity,
               o.source_type,
               o.source_key,
               o.unlocked_at::text AS unlocked_at,
               e.slot AS equipped_slot
        FROM profile_cosmetic_ownership o
        JOIN profile_cosmetics c ON c.id=o.cosmetic_id
        LEFT JOIN profile_cosmetic_equipment e
          ON e.user_id=o.user_id AND e.cosmetic_id=o.cosmetic_id
        WHERE o.user_id=$1
        ORDER BY c.slot, o.unlocked_at DESC, c.name
        "#,
    )
    .bind(user_id)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Cosmetic inventory lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load cosmetics.",
        )
    })?;

    Ok(Json(items))
}

async fn update_equipment(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<EquipmentUpdate>,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    if !valid_equipment_slot(&input.slot) {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid equipment slot."));
    }

    let Some(cosmetic_key) = input.cosmetic_key.as_deref() else {
        let result =
            sqlx::query("DELETE FROM profile_cosmetic_equipment WHERE user_id=$1 AND slot=$2")
                .bind(user_id)
                .bind(&input.slot)
                .execute(&db)
                .await
                .map_err(|err| {
                    tracing::error!("Cosmetic unequip failed: {err}");
                    error(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "Could not unequip cosmetic.",
                    )
                })?;

        return Ok(Json(json!({
            "equipped": false,
            "slot": input.slot,
            "removed": result.rows_affected() > 0
        })));
    };

    let cosmetic_key = cosmetic_key.trim();
    if cosmetic_key.is_empty() || cosmetic_key.len() > 100 {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid cosmetic key."));
    }

    let cosmetic = sqlx::query_as::<_, (i64, String)>(
        r#"
        SELECT c.id, c.slot
        FROM profile_cosmetics c
        JOIN profile_cosmetic_ownership o
          ON o.cosmetic_id=c.id AND o.user_id=$1
        WHERE c.cosmetic_key=$2
        "#,
    )
    .bind(user_id)
    .bind(cosmetic_key)
    .fetch_optional(&db)
    .await
    .map_err(|err| {
        tracing::error!("Cosmetic ownership lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not verify cosmetic.",
        )
    })?
    .ok_or_else(|| {
        error(
            StatusCode::FORBIDDEN,
            "You have not unlocked this cosmetic.",
        )
    })?;

    let compatible = if input.slot.starts_with("profile_badge_") {
        cosmetic.1 == "profile_badge"
    } else {
        cosmetic.1 == input.slot
    };

    if !compatible {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "This cosmetic cannot be equipped in that slot.",
        ));
    }

    let mut tx = db.begin().await.map_err(|err| {
        tracing::error!("Cosmetic equipment transaction failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not equip cosmetic.",
        )
    })?;

    sqlx::query(
        "DELETE FROM profile_cosmetic_equipment
         WHERE user_id=$1 AND (slot=$2 OR cosmetic_id=$3)",
    )
    .bind(user_id)
    .bind(&input.slot)
    .bind(cosmetic.0)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Old cosmetic equipment removal failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not update equipment.",
        )
    })?;

    sqlx::query(
        "INSERT INTO profile_cosmetic_equipment (user_id, slot, cosmetic_id)
         VALUES ($1, $2, $3)
         ON CONFLICT (user_id, slot)
         DO UPDATE SET cosmetic_id=EXCLUDED.cosmetic_id, equipped_at=NOW()",
    )
    .bind(user_id)
    .bind(&input.slot)
    .bind(cosmetic.0)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!("Cosmetic equipment update failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not equip cosmetic.",
        )
    })?;

    tx.commit().await.map_err(|err| {
        tracing::error!("Cosmetic equipment commit failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not save equipment.",
        )
    })?;

    Ok(Json(json!({
        "equipped": true,
        "slot": input.slot,
        "cosmetic_key": cosmetic_key
    })))
}

async fn list_profile_cosmetics(
    Path(username): Path<String>,
    State(db): State<PgPool>,
) -> Result<Json<Vec<PublicCosmetic>>, ApiError> {
    let items = sqlx::query_as::<_, PublicCosmetic>(
        r#"
        SELECT e.slot,
               c.cosmetic_key,
               c.name,
               c.icon,
               c.style_key,
               c.rarity
        FROM users u
        JOIN profile_cosmetic_equipment e ON e.user_id=u.id
        JOIN profile_cosmetics c ON c.id=e.cosmetic_id
        WHERE LOWER(u.username)=LOWER($1)
          AND u.email_verified=TRUE
        ORDER BY e.slot
        "#,
    )
    .bind(username)
    .fetch_all(&db)
    .await
    .map_err(|err| {
        tracing::error!("Public cosmetic lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load profile cosmetics.",
        )
    })?;

    Ok(Json(items))
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
struct ProfileStyle {
    display_name_font: String,
    display_name_effect: String,
    name_color: String,
    gradient_start: String,
    gradient_end: String,
    prism_color_1: String,
    prism_color_2: String,
    prism_color_3: String,
    prism_color_4: String,
    prism_color_5: String,
    profile_theme: String,
    profile_effect: String,
}

fn valid_hex_color(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|byte| byte.is_ascii_hexdigit())
}

fn valid_profile_style(style: &ProfileStyle) -> bool {
    const FONTS: &[&str] = &[
        "default",
        "sleek",
        "rounded",
        "pixel",
        "gothic",
        "handwritten",
        "arcade",
        "terminal",
        "elegant",
        "comic",
        "condensed",
        "display",
    ];
    const EFFECTS: &[&str] = &["solid", "gradient", "neon", "toon", "pop", "gummy", "prism"];
    const THEMES: &[&str] = &["dark", "midnight", "aurora", "sakura", "ember", "ocean"];
    const PROFILE_EFFECTS: &[&str] = &[
        "none",
        "aurora",
        "stardust",
        "electric_pulse",
        "floating_stars",
        "falling_petals",
        "drifting_embers",
    ];

    FONTS.contains(&style.display_name_font.as_str())
        && EFFECTS.contains(&style.display_name_effect.as_str())
        && THEMES.contains(&style.profile_theme.as_str())
        && PROFILE_EFFECTS.contains(&style.profile_effect.as_str())
        && [
            style.name_color.as_str(),
            style.gradient_start.as_str(),
            style.gradient_end.as_str(),
            style.prism_color_1.as_str(),
            style.prism_color_2.as_str(),
            style.prism_color_3.as_str(),
            style.prism_color_4.as_str(),
            style.prism_color_5.as_str(),
        ]
        .iter()
        .all(|color| valid_hex_color(color))
}

async fn get_my_profile_style(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<ProfileStyle>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    sqlx::query(
        "INSERT INTO profile_style_settings (user_id)
         VALUES ($1) ON CONFLICT (user_id) DO NOTHING",
    )
    .bind(user_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Profile style initialization failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load profile style.",
        )
    })?;

    let style = sqlx::query_as::<_, ProfileStyle>(
        r#"
        SELECT display_name_font, display_name_effect, name_color,
               gradient_start, gradient_end,
               prism_color_1, prism_color_2, prism_color_3,
               prism_color_4, prism_color_5,
               profile_theme, profile_effect
        FROM profile_style_settings
        WHERE user_id = $1
        "#,
    )
    .bind(user_id)
    .fetch_one(&db)
    .await
    .map_err(|err| {
        tracing::error!("Profile style lookup failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not load profile style.",
        )
    })?;

    Ok(Json(style))
}

async fn update_my_profile_style(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(style): Json<ProfileStyle>,
) -> Result<Json<ProfileStyle>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    if !valid_profile_style(&style) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "One or more profile style settings are invalid.",
        ));
    }

    sqlx::query(
        r#"
        INSERT INTO profile_style_settings (
            user_id, display_name_font, display_name_effect, name_color,
            gradient_start, gradient_end,
            prism_color_1, prism_color_2, prism_color_3,
            prism_color_4, prism_color_5, profile_theme, profile_effect
        )
        VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13
        )
        ON CONFLICT (user_id) DO UPDATE SET
            display_name_font = EXCLUDED.display_name_font,
            display_name_effect = EXCLUDED.display_name_effect,
            name_color = EXCLUDED.name_color,
            gradient_start = EXCLUDED.gradient_start,
            gradient_end = EXCLUDED.gradient_end,
            prism_color_1 = EXCLUDED.prism_color_1,
            prism_color_2 = EXCLUDED.prism_color_2,
            prism_color_3 = EXCLUDED.prism_color_3,
            prism_color_4 = EXCLUDED.prism_color_4,
            prism_color_5 = EXCLUDED.prism_color_5,
            profile_theme = EXCLUDED.profile_theme,
            profile_effect = EXCLUDED.profile_effect,
            updated_at = NOW()
        "#,
    )
    .bind(user_id)
    .bind(&style.display_name_font)
    .bind(&style.display_name_effect)
    .bind(&style.name_color)
    .bind(&style.gradient_start)
    .bind(&style.gradient_end)
    .bind(&style.prism_color_1)
    .bind(&style.prism_color_2)
    .bind(&style.prism_color_3)
    .bind(&style.prism_color_4)
    .bind(&style.prism_color_5)
    .bind(&style.profile_theme)
    .bind(&style.profile_effect)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Profile style save failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not save profile style.",
        )
    })?;

    Ok(Json(style))
}

async fn reset_my_profile_style(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    sqlx::query(
        r#"
        INSERT INTO profile_style_settings (user_id)
        VALUES ($1)
        ON CONFLICT (user_id) DO UPDATE SET
            display_name_font = DEFAULT,
            display_name_effect = DEFAULT,
            name_color = DEFAULT,
            gradient_start = DEFAULT,
            gradient_end = DEFAULT,
            prism_color_1 = DEFAULT,
            prism_color_2 = DEFAULT,
            prism_color_3 = DEFAULT,
            prism_color_4 = DEFAULT,
            prism_color_5 = DEFAULT,
            profile_theme = DEFAULT,
            profile_effect = DEFAULT,
            updated_at = NOW()
        "#,
    )
    .bind(user_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Profile style reset failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not reset profile style.",
        )
    })?;

    Ok(Json(json!({"reset": true})))
}

async fn claim_avatar_decorations(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    let result = sqlx::query(
        r#"
        INSERT INTO profile_cosmetic_ownership
            (user_id, cosmetic_id, source_type, source_key)
        SELECT $1, id, 'free_collection', 'avatar-decorations'
        FROM profile_cosmetics
        WHERE slot = 'avatar_decoration'
        ON CONFLICT (user_id, cosmetic_id) DO NOTHING
        "#,
    )
    .bind(user_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Avatar decoration collection claim failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not claim avatar decorations.",
        )
    })?;

    Ok(Json(json!({
        "claimed": result.rows_affected(),
        "collection": "avatar-decorations"
    })))
}

async fn claim_starter_cosmetic(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user_id = require_user(&db, &headers).await?;

    let result = sqlx::query(
        r#"
        INSERT INTO profile_cosmetic_ownership
            (user_id, cosmetic_id, source_type, source_key)
        SELECT $1, id, 'free_starter', 'gamer-starter'
        FROM profile_cosmetics
        WHERE cosmetic_key = 'gamer-starter-frame'
        ON CONFLICT (user_id, cosmetic_id) DO NOTHING
        "#,
    )
    .bind(user_id)
    .execute(&db)
    .await
    .map_err(|err| {
        tracing::error!("Starter cosmetic claim failed: {err}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not claim starter cosmetic.",
        )
    })?;

    Ok(Json(json!({
        "claimed": result.rows_affected() > 0,
        "cosmetic_key": "gamer-starter-frame"
    })))
}

pub fn router(db: PgPool) -> Router {
    Router::new()
        .route(
            "/v1/profile/style",
            get(get_my_profile_style).put(update_my_profile_style),
        )
        .route(
            "/v1/profile/style/reset",
            axum::routing::post(reset_my_profile_style),
        )
        .route("/v1/profile/cosmetics", get(list_my_cosmetics))
        .route(
            "/v1/profile/cosmetics/claim-starter",
            axum::routing::post(claim_starter_cosmetic),
        )
        .route(
            "/v1/profile/cosmetics/claim-avatar-decorations",
            axum::routing::post(claim_avatar_decorations),
        )
        .route("/v1/profile/cosmetics/equipment", put(update_equipment))
        .route(
            "/v1/profiles/:username/cosmetics",
            get(list_profile_cosmetics),
        )
        .with_state(db)
}
