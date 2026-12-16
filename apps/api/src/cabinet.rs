use std::str::FromStr;
use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;
use chrono::{DateTime, Utc};
use donate_core::{
    detect_payment_system, find_bank, format_card_groups, mask_card, validate_card, BankCode,
    PaymentSystem,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::cookies::AuthUser;
use crate::error::ApiError;
use crate::rate_limit::client_ip_from_headers;
use crate::relay::{self, RelayCardInput};
use crate::state::AppState;
use crate::storage_mode;
use crate::validation::validate_slug;

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct UserProfileDto {
    pub id: Uuid,
    pub twitch_login: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub slug: String,
    pub card_storage_mode: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct DonationPageDto {
    pub title: String,
    pub description: String,
    pub theme_json: Value,
    pub comment_prefix: String,
    pub min_amount_hint: Option<i32>,
    pub preset_amounts_json: Value,
    pub max_nick_len: i16,
    pub max_msg_len: i16,
    pub is_published: bool,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, sqlx::FromRow)]
struct PaymentMethodRow {
    id: Uuid,
    bank_code: String,
    custom_bank_name: Option<String>,
    card_number: String,
    recipient_name: Option<String>,
    is_enabled: bool,
    sort_order: i32,
    created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct CabinetPaymentMethodDto {
    pub id: Uuid,
    pub bank_code: String,
    pub bank_name: String,
    pub short_name: String,
    pub accent_color: String,
    pub max_comment_length: usize,
    pub custom_bank_name: Option<String>,
    pub card_number: String,
    pub formatted_card: String,
    pub masked_card: String,
    pub payment_system: PaymentSystem,
    pub recipient_name: Option<String>,
    pub is_enabled: bool,
    pub sort_order: i32,
    pub created_at: DateTime<Utc>,
}

impl From<PaymentMethodRow> for CabinetPaymentMethodDto {
    fn from(row: PaymentMethodRow) -> Self {
        let code = BankCode::from_str(&row.bank_code).unwrap_or(BankCode::Custom);
        let meta = find_bank(code);
        let custom_label = row
            .custom_bank_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let bank_name = if code == BankCode::Custom {
            custom_label.unwrap_or(meta.name).to_owned()
        } else {
            meta.name.to_owned()
        };
        let short_name = if code == BankCode::Custom {
            custom_label.unwrap_or(meta.short_name).to_owned()
        } else {
            meta.short_name.to_owned()
        };

        let formatted_card = format_card_groups(&row.card_number);
        let masked_card = mask_card(&row.card_number);
        let payment_system = detect_payment_system(&row.card_number);

        Self {
            id: row.id,
            bank_code: code.as_str().to_owned(),
            bank_name,
            short_name,
            accent_color: meta.accent_color.to_owned(),
            max_comment_length: meta.max_comment_length,
            custom_bank_name: row.custom_bank_name,
            card_number: row.card_number,
            formatted_card,
            masked_card,
            payment_system,
            recipient_name: row.recipient_name,
            is_enabled: row.is_enabled,
            sort_order: row.sort_order,
            created_at: row.created_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct MeResponse {
    pub user: UserProfileDto,
    pub page: DonationPageDto,
    pub payment_methods: Vec<CabinetPaymentMethodDto>,
}

#[derive(Debug, Deserialize)]
pub struct UpdatePageRequest {
    pub slug: String,
    pub title: String,
    pub description: String,
    pub theme_json: Value,
    pub comment_prefix: String,
    pub min_amount_hint: Option<i32>,
    pub preset_amounts: Vec<i32>,
    pub max_nick_len: i16,
    pub max_msg_len: i16,
    pub is_published: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreatePaymentMethodRequest {
    pub bank_code: String,
    pub custom_bank_name: Option<String>,
    pub card_number: String,
    pub recipient_name: Option<String>,
    pub is_enabled: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct UpdatePaymentMethodRequest {
    pub bank_code: Option<String>,
    pub custom_bank_name: Option<String>,
    pub card_number: Option<String>,
    pub recipient_name: Option<String>,
    pub is_enabled: Option<bool>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct ReorderRequest {
    pub ids: Vec<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct ImportPaymentMethodsRequest {
    pub cards: Vec<RelayCardInput>,
}

#[derive(Debug, Serialize)]
pub struct ImportPaymentMethodsResponse {
    pub card_storage_mode: String,
    pub imported: usize,
}

#[derive(Debug, Serialize)]
pub struct OkResponse {
    pub ok: bool,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct AuditLogEntryDto {
    pub id: i64,
    pub action: String,
    pub meta_json: Value,
    pub created_at: DateTime<Utc>,
}

async fn load_me_data(state: &AppState, user_id: Uuid) -> Result<MeResponse, ApiError> {
    let user: UserProfileDto = sqlx::query_as(
        "SELECT id, twitch_login, display_name, avatar_url, slug, card_storage_mode, created_at \
         FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_one(&state.db)
    .await
    .map_err(|_| ApiError::Internal)?;

    let page: DonationPageDto = sqlx::query_as(
        "SELECT title, description, theme_json, comment_prefix, min_amount_hint, \
         preset_amounts_json, max_nick_len, max_msg_len, is_published, updated_at \
         FROM donation_pages WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_one(&state.db)
    .await
    .map_err(|_| ApiError::Internal)?;

    let rows: Vec<PaymentMethodRow> = sqlx::query_as(
        "SELECT id, bank_code, custom_bank_name, card_number, recipient_name, \
         is_enabled, sort_order, created_at \
         FROM payment_methods WHERE user_id = $1 ORDER BY sort_order ASC, created_at ASC",
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await
    .map_err(|_| ApiError::Internal)?;

    let payment_methods = rows
        .into_iter()
        .map(CabinetPaymentMethodDto::from)
        .collect();
    Ok(MeResponse {
        user,
        page,
        payment_methods,
    })
}

pub async fn get_me(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<MeResponse>, ApiError> {
    Ok(Json(load_me_data(&state, auth.user_id).await?))
}

pub async fn update_page(
    State(state): State<AppState>,
    auth: AuthUser,
    headers: HeaderMap,
    Json(body): Json<UpdatePageRequest>,
) -> Result<Json<MeResponse>, ApiError> {
    let ip = client_ip_from_headers(&headers);
    state
        .rate_limiter
        .check(&format!("write:{ip}"), 60, Duration::from_secs(60))?;

    let clean_slug = validate_slug(&body.slug)?;
    let title = body.title.trim();
    if title.is_empty() || title.chars().count() > 80 {
        return Err(ApiError::bad_request(
            "invalid_title",
            "Заголовок страницы должен быть от 1 до 80 символов",
        ));
    }
    let description = body.description.trim();
    if description.chars().count() > 500 {
        return Err(ApiError::bad_request(
            "invalid_description",
            "Описание не может превышать 500 символов",
        ));
    }

    let prefix = body.comment_prefix.trim();
    if prefix.is_empty() || prefix.chars().count() > 64 {
        return Err(ApiError::bad_request(
            "invalid_prefix",
            "Префикс комментария должен быть от 1 до 64 символов",
        ));
    }

    if !(8..=32).contains(&body.max_nick_len) {
        return Err(ApiError::bad_request(
            "invalid_nick_len",
            "Макс. длина ника должна быть от 8 до 32",
        ));
    }
    if !(40..=250).contains(&body.max_msg_len) {
        return Err(ApiError::bad_request(
            "invalid_msg_len",
            "Макс. длина сообщения должна быть от 40 до 250",
        ));
    }

    if let Some(min_amt) = body.min_amount_hint {
        if !(1..=1_000_000).contains(&min_amt) {
            return Err(ApiError::bad_request(
                "invalid_min_amount",
                "Подсказка мин. суммы должна быть от 1 до 1 000 000",
            ));
        }
    }

    let presets: Vec<i32> = body
        .preset_amounts
        .into_iter()
        .filter(|&v| (10..=1_000_000).contains(&v))
        .take(6)
        .collect();
    let presets_json = serde_json::to_value(&presets).map_err(|_| ApiError::Internal)?;

    let mut tx = state.db.begin().await.map_err(|_| ApiError::Internal)?;

    let slug_res = sqlx::query("UPDATE users SET slug = $2, updated_at = now() WHERE id = $1")
        .bind(auth.user_id)
        .bind(&clean_slug)
        .execute(&mut *tx)
        .await;

    if let Err(err) = slug_res {
        if let Some(db_err) = err.as_database_error() {
            if db_err.is_unique_violation() {
                return Err(ApiError::conflict(
                    "slug_taken",
                    "Этот адрес уже занят другим стримером",
                ));
            }
        }
        return Err(ApiError::Internal);
    }

    sqlx::query(
        "UPDATE donation_pages SET \
         title = $2, description = $3, theme_json = $4, comment_prefix = $5, \
         min_amount_hint = $6, preset_amounts_json = $7, max_nick_len = $8, \
         max_msg_len = $9, is_published = $10, updated_at = now() \
         WHERE user_id = $1",
    )
    .bind(auth.user_id)
    .bind(title)
    .bind(description)
    .bind(&body.theme_json)
    .bind(prefix)
    .bind(body.min_amount_hint)
    .bind(presets_json)
    .bind(body.max_nick_len)
    .bind(body.max_msg_len)
    .bind(body.is_published)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::Internal)?;

    tx.commit().await.map_err(|_| ApiError::Internal)?;

    Ok(Json(load_me_data(&state, auth.user_id).await?))
}

pub(crate) fn clean_optional_text(
    raw: Option<String>,
    max_len: usize,
) -> Result<Option<String>, ApiError> {
    match raw {
        None => Ok(None),
        Some(val) => {
            let trimmed = val.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else if trimmed.chars().count() > max_len {
                Err(ApiError::bad_request(
                    "field_too_long",
                    format!("Значение поля не должно превышать {max_len} символов"),
                ))
            } else {
                Ok(Some(trimmed.to_owned()))
            }
        }
    }
}

pub async fn create_payment_method(
    State(state): State<AppState>,
    auth: AuthUser,
    headers: HeaderMap,
    Json(body): Json<CreatePaymentMethodRequest>,
) -> Result<Json<CabinetPaymentMethodDto>, ApiError> {
    let ip = client_ip_from_headers(&headers);
    state
        .rate_limiter
        .check(&format!("write:{ip}"), 60, Duration::from_secs(60))?;

    let bank_code = BankCode::from_str(&body.bank_code)?;
    let validated = validate_card(&body.card_number)?;
    let custom_bank_name = clean_optional_text(body.custom_bank_name, 40)?;
    if bank_code == BankCode::Custom && custom_bank_name.is_none() {
        return Err(ApiError::bad_request(
            "custom_bank_name_required",
            "Укажите название банка для варианта «Другой банк»",
        ));
    }
    let recipient_name = clean_optional_text(body.recipient_name, 64)?;
    let is_enabled = body.is_enabled.unwrap_or(true);

    let mut tx = state.db.begin().await.map_err(|_| ApiError::Internal)?;

    let current_mode = storage_mode::lock_storage_mode(&mut tx, auth.user_id).await?;
    storage_mode::ensure_can_store_cards_on_server(current_mode.as_deref())?;

    let count_row: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM payment_methods WHERE user_id = $1")
            .bind(auth.user_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| ApiError::Internal)?;

    if count_row.0 >= 12 {
        return Err(ApiError::bad_request(
            "too_many_cards",
            "Максимум 12 карт в одном профиле",
        ));
    }

    let next_order = count_row.0 as i32;
    let new_id = Uuid::new_v4();

    let row: PaymentMethodRow = sqlx::query_as(
        "INSERT INTO payment_methods \
         (id, user_id, bank_code, custom_bank_name, card_number, recipient_name, is_enabled, sort_order) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
         RETURNING id, bank_code, custom_bank_name, card_number, recipient_name, is_enabled, sort_order, created_at",
    )
    .bind(new_id)
    .bind(auth.user_id)
    .bind(bank_code.as_str())
    .bind(&custom_bank_name)
    .bind(&validated.normalized)
    .bind(&recipient_name)
    .bind(is_enabled)
    .bind(next_order)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| ApiError::Internal)?;

    let meta = json!({
        "bank_code": bank_code.as_str(),
        "masked_card": validated.masked,
    });
    sqlx::query(
        "INSERT INTO audit_logs (user_id, action, meta_json) \
         VALUES ($1, 'payment_method.create', $2)",
    )
    .bind(auth.user_id)
    .bind(meta)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::Internal)?;

    tx.commit().await.map_err(|_| ApiError::Internal)?;
    Ok(Json(CabinetPaymentMethodDto::from(row)))
}

pub async fn update_payment_method(
    State(state): State<AppState>,
    auth: AuthUser,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdatePaymentMethodRequest>,
) -> Result<Json<CabinetPaymentMethodDto>, ApiError> {
    let ip = client_ip_from_headers(&headers);
    state
        .rate_limiter
        .check(&format!("write:{ip}"), 60, Duration::from_secs(60))?;

    let mut tx = state.db.begin().await.map_err(|_| ApiError::Internal)?;

    let existing: Option<PaymentMethodRow> = sqlx::query_as(
        "SELECT id, bank_code, custom_bank_name, card_number, recipient_name, \
         is_enabled, sort_order, created_at \
         FROM payment_methods WHERE id = $1 AND user_id = $2",
    )
    .bind(id)
    .bind(auth.user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::Internal)?;

    let current = existing.ok_or(ApiError::NotFound("Карта не найдена"))?;

    let new_bank_code = match body.bank_code {
        Some(ref code) => BankCode::from_str(code)?,
        None => BankCode::from_str(&current.bank_code).unwrap_or(BankCode::Custom),
    };

    let new_custom_name = match body.custom_bank_name {
        Some(raw) => clean_optional_text(Some(raw), 40)?,
        None => current.custom_bank_name,
    };
    if new_bank_code == BankCode::Custom && new_custom_name.is_none() {
        return Err(ApiError::bad_request(
            "custom_bank_name_required",
            "Укажите название банка для варианта «Другой банк»",
        ));
    }

    let (new_card_number, masked_for_audit) = match body.card_number {
        Some(ref raw) => {
            let v = validate_card(raw)?;
            (v.normalized, v.masked)
        }
        None => {
            let masked = mask_card(&current.card_number);
            (current.card_number, masked)
        }
    };

    let new_recipient = match body.recipient_name {
        Some(raw) => clean_optional_text(Some(raw), 64)?,
        None => current.recipient_name,
    };

    let new_enabled = body.is_enabled.unwrap_or(current.is_enabled);
    let new_order = body.sort_order.unwrap_or(current.sort_order);

    let updated: PaymentMethodRow = sqlx::query_as(
        "UPDATE payment_methods SET \
         bank_code = $3, custom_bank_name = $4, card_number = $5, \
         recipient_name = $6, is_enabled = $7, sort_order = $8, updated_at = now() \
         WHERE id = $1 AND user_id = $2 \
         RETURNING id, bank_code, custom_bank_name, card_number, recipient_name, \
         is_enabled, sort_order, created_at",
    )
    .bind(id)
    .bind(auth.user_id)
    .bind(new_bank_code.as_str())
    .bind(&new_custom_name)
    .bind(&new_card_number)
    .bind(&new_recipient)
    .bind(new_enabled)
    .bind(new_order)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| ApiError::Internal)?;

    let meta = json!({
        "bank_code": new_bank_code.as_str(),
        "masked_card": masked_for_audit,
        "is_enabled": new_enabled,
    });
    sqlx::query(
        "INSERT INTO audit_logs (user_id, action, meta_json) \
         VALUES ($1, 'payment_method.update', $2)",
    )
    .bind(auth.user_id)
    .bind(meta)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::Internal)?;

    tx.commit().await.map_err(|_| ApiError::Internal)?;
    Ok(Json(CabinetPaymentMethodDto::from(updated)))
}

pub async fn import_payment_methods(
    State(state): State<AppState>,
    auth: AuthUser,
    headers: HeaderMap,
    Json(body): Json<ImportPaymentMethodsRequest>,
) -> Result<Json<ImportPaymentMethodsResponse>, ApiError> {
    if auth.client_kind != "desktop" {
        return Err(ApiError::Forbidden(
            "Импорт карт доступен только из десктопного приложения",
        ));
    }

    let ip = client_ip_from_headers(&headers);
    state
        .rate_limiter
        .check(&format!("write:{ip}"), 60, Duration::from_secs(60))?;

    if body.cards.is_empty() {
        return Err(ApiError::bad_request(
            "no_cards",
            "Передайте хотя бы одну карту для импорта",
        ));
    }
    let cards = relay::validate_cards(body.cards)?;

    let mut tx = state.db.begin().await.map_err(|_| ApiError::Internal)?;
    let current = storage_mode::lock_storage_mode(&mut tx, auth.user_id).await?;
    match current.as_deref() {
        Some(storage_mode::MODE_APP_ONLY) => {}
        Some(storage_mode::MODE_SERVER) => {
            return Err(ApiError::conflict(
                "already_server",
                "Режим хранения карт уже «На сервере»",
            ));
        }
        _ => {
            return Err(ApiError::conflict(
                "storage_mode_required",
                "Сначала выберите режим хранения карт",
            ));
        }
    }

    sqlx::query("DELETE FROM payment_methods WHERE user_id = $1")
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::Internal)?;

    for (idx, card) in cards.iter().enumerate() {
        sqlx::query(
            "INSERT INTO payment_methods \
             (id, user_id, bank_code, custom_bank_name, card_number, recipient_name, \
              is_enabled, sort_order) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(Uuid::new_v4())
        .bind(auth.user_id)
        .bind(card.bank_code.as_str())
        .bind(&card.custom_bank_name)
        .bind(&card.card_number)
        .bind(&card.recipient_name)
        .bind(card.is_enabled)
        .bind(idx as i32)
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::Internal)?;

        let meta = json!({
            "bank_code": card.bank_code.as_str(),
            "masked_card": mask_card(&card.card_number),
        });
        sqlx::query(
            "INSERT INTO audit_logs (user_id, action, meta_json) \
             VALUES ($1, 'payment_method.create', $2)",
        )
        .bind(auth.user_id)
        .bind(meta)
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::Internal)?;
    }

    sqlx::query("UPDATE users SET card_storage_mode = 'server', updated_at = now() WHERE id = $1")
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::Internal)?;

    let meta = json!({
        "mode": storage_mode::MODE_SERVER,
        "previous": storage_mode::MODE_APP_ONLY,
        "imported_cards": cards.len(),
    });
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
    state.relay.clear_snapshot(auth.user_id);

    Ok(Json(ImportPaymentMethodsResponse {
        card_storage_mode: storage_mode::MODE_SERVER.to_owned(),
        imported: cards.len(),
    }))
}

pub async fn reorder_payment_methods(
    State(state): State<AppState>,
    auth: AuthUser,
    headers: HeaderMap,
    Json(body): Json<ReorderRequest>,
) -> Result<Json<OkResponse>, ApiError> {
    let ip = client_ip_from_headers(&headers);
    state
        .rate_limiter
        .check(&format!("write:{ip}"), 60, Duration::from_secs(60))?;

    let mut tx = state.db.begin().await.map_err(|_| ApiError::Internal)?;
    for (idx, pm_id) in body.ids.iter().enumerate() {
        sqlx::query("UPDATE payment_methods SET sort_order = $3 WHERE id = $1 AND user_id = $2")
            .bind(pm_id)
            .bind(auth.user_id)
            .bind(idx as i32)
            .execute(&mut *tx)
            .await
            .map_err(|_| ApiError::Internal)?;
    }
    tx.commit().await.map_err(|_| ApiError::Internal)?;
    Ok(Json(OkResponse { ok: true }))
}

pub async fn delete_payment_method(
    State(state): State<AppState>,
    auth: AuthUser,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<OkResponse>, ApiError> {
    let ip = client_ip_from_headers(&headers);
    state
        .rate_limiter
        .check(&format!("write:{ip}"), 60, Duration::from_secs(60))?;

    let mut tx = state.db.begin().await.map_err(|_| ApiError::Internal)?;

    let deleted: Option<PaymentMethodRow> = sqlx::query_as(
        "DELETE FROM payment_methods WHERE id = $1 AND user_id = $2 \
         RETURNING id, bank_code, custom_bank_name, card_number, recipient_name, \
         is_enabled, sort_order, created_at",
    )
    .bind(id)
    .bind(auth.user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::Internal)?;

    let row = deleted.ok_or(ApiError::NotFound("Карта не найдена"))?;

    let meta = json!({
        "bank_code": row.bank_code,
        "masked_card": mask_card(&row.card_number),
    });
    sqlx::query(
        "INSERT INTO audit_logs (user_id, action, meta_json) \
         VALUES ($1, 'payment_method.delete', $2)",
    )
    .bind(auth.user_id)
    .bind(meta)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::Internal)?;

    tx.commit().await.map_err(|_| ApiError::Internal)?;
    Ok(Json(OkResponse { ok: true }))
}

pub async fn get_audit_logs(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<AuditLogEntryDto>>, ApiError> {
    let rows: Vec<AuditLogEntryDto> = sqlx::query_as(
        "SELECT id, action, meta_json, created_at FROM audit_logs \
         WHERE user_id = $1 ORDER BY created_at DESC LIMIT 50",
    )
    .bind(auth.user_id)
    .fetch_all(&state.db)
    .await
    .map_err(|_| ApiError::Internal)?;

    Ok(Json(rows))
}
