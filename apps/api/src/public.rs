use std::str::FromStr;

use axum::extract::{Path, State};
use axum::http::header::CACHE_CONTROL;
use axum::http::HeaderValue;
use axum::response::{IntoResponse, Response};
use axum::Json;
use donate_core::{
    all_banks, detect_payment_system, find_bank, format_card_groups, BankCode, BankDto,
    BanksResponse, HealthResponse, PaymentSystem,
};
use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

use crate::error::ApiError;
use crate::state::AppState;
use crate::storage_mode::{MODE_APP_ONLY, MODE_SERVER};

#[derive(Debug, sqlx::FromRow)]
struct PublicPageRow {
    user_id: Uuid,
    twitch_login: String,
    display_name: String,
    avatar_url: Option<String>,
    slug: String,
    title: String,
    description: String,
    theme_json: Value,
    comment_prefix: String,
    min_amount_hint: Option<i32>,
    preset_amounts_json: Value,
    max_nick_len: i16,
    max_msg_len: i16,
    card_storage_mode: Option<String>,
}

#[derive(Debug, sqlx::FromRow)]
struct PublicCardRow {
    id: Uuid,
    bank_code: String,
    custom_bank_name: Option<String>,
    card_number: String,
    recipient_name: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PublicStreamerDto {
    pub twitch_login: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub slug: String,
}

#[derive(Debug, Serialize)]
pub struct PublicPageSettingsDto {
    pub title: String,
    pub description: String,
    pub theme_json: Value,
    pub comment_prefix: String,
    pub min_amount_hint: Option<i32>,
    pub preset_amounts_json: Value,
    pub max_nick_len: i16,
    pub max_msg_len: i16,
}

#[derive(Debug, Serialize)]
pub struct PublicPaymentMethodDto {
    pub id: Uuid,
    pub bank_code: String,
    pub bank_name: String,
    pub short_name: String,
    pub accent_color: String,
    pub max_comment_length: usize,
    pub supports_interbank_comment: bool,
    pub card_number: String,
    pub formatted_card: String,
    pub payment_system: PaymentSystem,
    pub recipient_name: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PublicPageResponse {
    pub streamer: PublicStreamerDto,
    pub page: PublicPageSettingsDto,
    pub online: bool,
    pub payment_methods: Vec<PublicPaymentMethodDto>,
}

pub async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        service: "didonate-api",
        version: env!("CARGO_PKG_VERSION"),
    })
}

pub async fn list_banks() -> Json<BanksResponse> {
    let banks = all_banks().iter().map(BankDto::from).collect();
    Json(BanksResponse { banks })
}

pub async fn get_public_page(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Response, ApiError> {
    let clean_slug = slug.trim().to_ascii_lowercase();
    if clean_slug.is_empty() {
        return Err(ApiError::NotFound("Страница не найдена"));
    }

    let row: Option<PublicPageRow> = sqlx::query_as(
        "SELECT u.id AS user_id, u.twitch_login, u.display_name, u.avatar_url, u.slug, \
         p.title, p.description, p.theme_json, p.comment_prefix, p.min_amount_hint, \
         p.preset_amounts_json, p.max_nick_len, p.max_msg_len, u.card_storage_mode \
         FROM users u \
         JOIN donation_pages p ON p.user_id = u.id \
         WHERE LOWER(u.slug) = $1 AND p.is_published = true \
           AND u.card_storage_mode IS NOT NULL",
    )
    .bind(&clean_slug)
    .fetch_optional(&state.db)
    .await
    .map_err(|_| ApiError::Internal)?;

    let page_row = row.ok_or(ApiError::NotFound("Страница доната не найдена"))?;

    let mode = page_row.card_storage_mode.as_deref().unwrap_or_default();

    // In `app_only` mode card details come only from the desktop app's RAM snapshot
    // (relay). Without a fresh snapshot the page is offline.
    let (online, card_rows) = if mode == MODE_SERVER {
        let rows: Vec<PublicCardRow> = sqlx::query_as(
            "SELECT id, bank_code, custom_bank_name, card_number, recipient_name \
             FROM payment_methods \
             WHERE user_id = $1 AND is_enabled = true \
             ORDER BY sort_order ASC, created_at ASC",
        )
        .bind(page_row.user_id)
        .fetch_all(&state.db)
        .await
        .map_err(|_| ApiError::Internal)?;
        (true, rows)
    } else if mode == MODE_APP_ONLY {
        match state.relay.get_snapshot(page_row.user_id) {
            Some(cards) => {
                let rows = cards
                    .into_iter()
                    .filter(|card| card.is_enabled)
                    .map(|card| PublicCardRow {
                        id: card.id,
                        bank_code: card.bank_code,
                        custom_bank_name: card.custom_bank_name,
                        card_number: card.card_number,
                        recipient_name: card.recipient_name,
                    })
                    .collect();
                (true, rows)
            }
            None => (false, Vec::new()),
        }
    } else {
        (false, Vec::new())
    };

    let payment_methods = card_rows
        .into_iter()
        .map(|c| {
            let code = BankCode::from_str(&c.bank_code).unwrap_or(BankCode::Custom);
            let meta = find_bank(code);
            let custom_label = c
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

            PublicPaymentMethodDto {
                id: c.id,
                bank_code: code.as_str().to_owned(),
                bank_name,
                short_name,
                accent_color: meta.accent_color.to_owned(),
                max_comment_length: meta.max_comment_length,
                supports_interbank_comment: meta.supports_interbank_comment,
                formatted_card: format_card_groups(&c.card_number),
                payment_system: detect_payment_system(&c.card_number),
                card_number: c.card_number,
                recipient_name: c.recipient_name,
            }
        })
        .collect();

    let body = PublicPageResponse {
        streamer: PublicStreamerDto {
            twitch_login: page_row.twitch_login,
            display_name: page_row.display_name,
            avatar_url: page_row.avatar_url,
            slug: page_row.slug,
        },
        page: PublicPageSettingsDto {
            title: page_row.title,
            description: page_row.description,
            theme_json: page_row.theme_json,
            comment_prefix: page_row.comment_prefix,
            min_amount_hint: page_row.min_amount_hint,
            preset_amounts_json: page_row.preset_amounts_json,
            max_nick_len: page_row.max_nick_len,
            max_msg_len: page_row.max_msg_len,
        },
        online,
        payment_methods,
    };

    let mut response = Json(body).into_response();
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}
