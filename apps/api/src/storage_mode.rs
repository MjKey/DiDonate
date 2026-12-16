use std::time::Duration;

use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::cookies::AuthUser;
use crate::error::ApiError;
use crate::rate_limit::client_ip_from_headers;
use crate::relay::{self, ServerCardKey};
use crate::state::AppState;

pub const MODE_SERVER: &str = "server";
pub const MODE_APP_ONLY: &str = "app_only";

fn normalize_mode(raw: &str) -> Result<&'static str, ApiError> {
    match raw.trim() {
        MODE_SERVER => Ok(MODE_SERVER),
        MODE_APP_ONLY => Ok(MODE_APP_ONLY),
        _ => Err(ApiError::bad_request(
            "invalid_storage_mode",
            "Режим хранения должен быть «server» или «app_only»",
        )),
    }
}

#[derive(Debug, Serialize)]
pub struct StorageModeResponse {
    pub card_storage_mode: Option<String>,
    pub payment_methods_count: i64,
    pub can_switch_to_app_only: bool,
    pub app_online: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateStorageModeRequest {
    pub mode: String,
}

fn build_response(
    mode: Option<String>,
    payment_methods_count: i64,
    can_switch_to_app_only: bool,
    app_online: bool,
) -> StorageModeResponse {
    StorageModeResponse {
        card_storage_mode: mode,
        payment_methods_count,
        can_switch_to_app_only,
        app_online,
    }
}

async fn can_switch_to_app_only(
    state: &AppState,
    user_id: Uuid,
    payment_methods_count: i64,
) -> Result<bool, ApiError> {
    if payment_methods_count == 0 {
        return Ok(true);
    }
    let Some(snapshot) = state.relay.get_snapshot(user_id) else {
        return Ok(false);
    };
    let server_cards: Vec<ServerCardKey> = sqlx::query_as(
        "SELECT bank_code, custom_bank_name, card_number, recipient_name, is_enabled \
         FROM payment_methods WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await
    .map_err(|_| ApiError::Internal)?;
    Ok(relay::snapshot_matches_server_cards(
        &snapshot,
        &server_cards,
    ))
}

pub async fn get_storage_mode(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<StorageModeResponse>, ApiError> {
    let row: Option<(Option<String>,)> =
        sqlx::query_as("SELECT card_storage_mode FROM users WHERE id = $1")
            .bind(auth.user_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|_| ApiError::Internal)?;
    let mode = row.ok_or(ApiError::Internal)?.0;

    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM payment_methods WHERE user_id = $1")
        .bind(auth.user_id)
        .fetch_one(&state.db)
        .await
        .map_err(|_| ApiError::Internal)?;

    let app_online = state.relay.get_snapshot(auth.user_id).is_some();
    let can_switch = can_switch_to_app_only(&state, auth.user_id, count.0).await?;

    Ok(Json(build_response(mode, count.0, can_switch, app_online)))
}

pub async fn update_storage_mode(
    State(state): State<AppState>,
    auth: AuthUser,
    headers: HeaderMap,
    Json(body): Json<UpdateStorageModeRequest>,
) -> Result<Json<StorageModeResponse>, ApiError> {
    let ip = client_ip_from_headers(&headers);
    state
        .rate_limiter
        .check(&format!("write:{ip}"), 60, Duration::from_secs(60))?;

    let target = normalize_mode(&body.mode)?;

    let mut tx = state.db.begin().await.map_err(|_| ApiError::Internal)?;

    let row: Option<(Option<String>,)> =
        sqlx::query_as("SELECT card_storage_mode FROM users WHERE id = $1 FOR UPDATE")
            .bind(auth.user_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| ApiError::Internal)?;
    let current = row.ok_or(ApiError::Internal)?.0;

    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM payment_methods WHERE user_id = $1")
        .bind(auth.user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| ApiError::Internal)?;

    if current.as_deref() == Some(target) {
        tx.commit().await.map_err(|_| ApiError::Internal)?;
        let app_online = state.relay.get_snapshot(auth.user_id).is_some();
        let can_switch = can_switch_to_app_only(&state, auth.user_id, count.0).await?;
        return Ok(Json(build_response(
            current, count.0, can_switch, app_online,
        )));
    }

    let mut deleted_cards = 0i64;
    if target == MODE_APP_ONLY && count.0 > 0 {
        let server_cards: Vec<ServerCardKey> = sqlx::query_as(
            "SELECT bank_code, custom_bank_name, card_number, recipient_name, is_enabled \
             FROM payment_methods WHERE user_id = $1 ORDER BY sort_order ASC, created_at ASC",
        )
        .bind(auth.user_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| ApiError::Internal)?;

        let confirmed = state
            .relay
            .get_snapshot(auth.user_id)
            .is_some_and(|cards| relay::snapshot_matches_server_cards(&cards, &server_cards));
        if !confirmed {
            return Err(ApiError::conflict(
                "app_confirmation_required",
                "Запустите приложение DiDonate, дождитесь синхронизации карт и повторите попытку",
            ));
        }

        sqlx::query("DELETE FROM payment_methods WHERE user_id = $1")
            .bind(auth.user_id)
            .execute(&mut *tx)
            .await
            .map_err(|_| ApiError::Internal)?;
        deleted_cards = count.0;
    }

    sqlx::query("UPDATE users SET card_storage_mode = $2, updated_at = now() WHERE id = $1")
        .bind(auth.user_id)
        .bind(target)
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::Internal)?;

    let meta = if deleted_cards > 0 {
        json!({
            "mode": target,
            "previous": current,
            "deleted_cards": deleted_cards,
        })
    } else {
        json!({
            "mode": target,
            "previous": current,
        })
    };
    sqlx::query(
        "INSERT INTO audit_logs (user_id, action, meta_json) \
         VALUES ($1, 'storage_mode.change', $2)",
    )
    .bind(auth.user_id)
    .bind(meta)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::Internal)?;

    tx.commit().await.map_err(|_| ApiError::Internal)?;

    if target == MODE_SERVER {
        state.relay.clear_snapshot(auth.user_id);
    }

    let remaining_count = if target == MODE_APP_ONLY { 0 } else { count.0 };
    let app_online = state.relay.get_snapshot(auth.user_id).is_some();
    let can_switch = can_switch_to_app_only(&state, auth.user_id, remaining_count).await?;
    Ok(Json(build_response(
        Some(target.to_owned()),
        remaining_count,
        can_switch,
        app_online,
    )))
}

/// Locks the user's storage mode inside an existing transaction and returns it.
pub async fn lock_storage_mode(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
) -> Result<Option<String>, ApiError> {
    let row: Option<(Option<String>,)> =
        sqlx::query_as("SELECT card_storage_mode FROM users WHERE id = $1 FOR UPDATE")
            .bind(user_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(|_| ApiError::Internal)?;
    Ok(row.ok_or(ApiError::Internal)?.0)
}

/// Cards added through the website are only allowed in `server` storage mode.
pub fn ensure_can_store_cards_on_server(mode: Option<&str>) -> Result<(), ApiError> {
    match mode {
        Some(MODE_SERVER) => Ok(()),
        None => Err(ApiError::conflict(
            "storage_mode_required",
            "Сначала выберите, как хранить карты, на странице настройки режима",
        )),
        _ => Err(ApiError::conflict(
            "storage_mode_app_only",
            "В режиме «Только через приложение» карты добавляются в приложении",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_mode_accepts_only_known_modes() {
        assert_eq!(normalize_mode("server").unwrap(), MODE_SERVER);
        assert_eq!(normalize_mode(" app_only ").unwrap(), MODE_APP_ONLY);
        assert!(normalize_mode("local").is_err());
        assert!(normalize_mode("").is_err());
    }

    #[test]
    fn card_storage_guard_enforces_choice_and_mode() {
        assert!(ensure_can_store_cards_on_server(Some(MODE_SERVER)).is_ok());
        assert!(ensure_can_store_cards_on_server(None).is_err());
        assert!(ensure_can_store_cards_on_server(Some(MODE_APP_ONLY)).is_err());
    }

    #[test]
    fn switching_without_cards_is_allowed() {
        let resp = build_response(Some(MODE_SERVER.to_owned()), 0, true, false);
        assert!(resp.can_switch_to_app_only);
        assert!(!resp.app_online);
        let resp = build_response(Some(MODE_SERVER.to_owned()), 2, false, true);
        assert!(!resp.can_switch_to_app_only);
        assert!(resp.app_online);
    }
}
