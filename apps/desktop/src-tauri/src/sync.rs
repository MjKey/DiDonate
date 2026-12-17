use std::str::FromStr;
use std::time::Duration;

use chrono::Utc;
use donate_core::{validate_card, BankCode, CoreError};
use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

use crate::api_client::{ApiCallError, ImportCardPayload, StorageModeResponse};
use crate::auth;
use crate::local_db::{
    cards_fingerprint, CachedCard, CachedProfile, CACHE_FINGERPRINT, CACHE_PUBLISH_ENABLED,
    CACHE_STORAGE_MODE,
};
use crate::relay_client::wait_for_snapshot_ack;
use crate::AppState;

const MAX_CARDS: usize = 12;

#[derive(Debug, Default, Clone)]
pub struct SyncState {
    pub storage_mode: Option<StorageModeResponse>,
    pub cards_warning: Option<String>,
    pub last_sync_at: Option<String>,
    pub last_sync_error: Option<String>,
    pub syncing: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AccountState {
    pub authenticated: bool,
    pub session_expires_at: Option<String>,
    pub profile: Option<CachedProfile>,
    pub storage_mode: Option<StorageModeResponse>,
    pub cards: Vec<CachedCard>,
    pub relay: crate::relay_client::RelayStatus,
    pub cards_warning: Option<String>,
    pub last_sync_at: Option<String>,
    pub last_sync_error: Option<String>,
    pub syncing: bool,
    pub publish_enabled: bool,
    pub web_url: String,
}

#[derive(Debug, Serialize)]
pub struct FingerprintCheck {
    pub mode: Option<String>,
    pub local_fingerprint: String,
    pub remote_fingerprint: Option<String>,
    pub matches: bool,
    pub warning: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LocalCardInput {
    pub bank_code: String,
    pub custom_bank_name: Option<String>,
    pub card_number: String,
    pub recipient_name: Option<String>,
}

pub fn account_state(state: &AppState) -> AccountState {
    let session = state
        .session
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    let profile = state.db.load_profile().ok().flatten();
    let cards = state.db.load_cards().unwrap_or_default();
    let sync = state
        .sync
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    AccountState {
        authenticated: session.is_some(),
        session_expires_at: session.map(|session| session.expires_at),
        profile,
        storage_mode: sync.storage_mode,
        cards,
        relay: state.relay.snapshot_status(),
        cards_warning: sync.cards_warning,
        last_sync_at: sync.last_sync_at,
        last_sync_error: sync.last_sync_error,
        syncing: sync.syncing,
        publish_enabled: state.publish_enabled(),
        web_url: state.api.base_url().to_owned(),
    }
}

pub fn handle_api_auth_failure(state: &AppState, err: &ApiCallError) {
    if !err.unauthorized() {
        return;
    }
    let clear_cards = current_mode(state).as_deref() == Some("server");
    {
        let mut session = state
            .session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *session = None;
    }
    let _ = auth::clear_stored_session();
    let _ = state.db.clear_auth_cache(clear_cards);
    {
        let mut sync = state
            .sync
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        sync.storage_mode = None;
        sync.cards_warning = None;
    }
    state.relay.notify();
}

fn require_token(state: &AppState) -> Result<String, ApiCallError> {
    state.session_token().ok_or_else(|| ApiCallError {
        status: Some(401),
        code: "unauthorized".to_owned(),
        message: "Требуется вход через Twitch".to_owned(),
    })
}

pub fn current_mode(state: &AppState) -> Option<String> {
    let sync_mode = {
        let sync = state
            .sync
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        sync.storage_mode
            .as_ref()
            .and_then(|mode| mode.card_storage_mode.clone())
    };
    if sync_mode.is_some() {
        return sync_mode;
    }
    state
        .db
        .load_profile()
        .ok()
        .flatten()
        .and_then(|profile| profile.user.card_storage_mode)
}

fn require_app_only(state: &AppState) -> Result<(), String> {
    match current_mode(state).as_deref() {
        Some("app_only") => Ok(()),
        Some("server") => {
            Err("В режиме «На сервере» карты редактируются на сайте в личном кабинете".to_owned())
        }
        _ => Err(
            "Сначала выберите режим хранения на сайте и синхронизируйте профиль в приложении"
                .to_owned(),
        ),
    }
}

fn clean_optional_text(value: Option<String>, max_len: usize) -> Result<Option<String>, String> {
    let Some(value) = value else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > max_len {
        return Err(format!("Поле не должно превышать {max_len} символов"));
    }
    Ok(Some(trimmed.to_owned()))
}

fn validate_local_card(
    input: &LocalCardInput,
    dev_mode: bool,
) -> Result<(String, Option<String>, String, Option<String>), String> {
    let bank_code =
        BankCode::from_str(input.bank_code.trim()).map_err(|_| "Неизвестный банк".to_owned())?;
    let custom_bank_name = clean_optional_text(input.custom_bank_name.clone(), 40)?;
    if bank_code == BankCode::Custom && custom_bank_name.is_none() {
        return Err("Укажите название банка для варианта «Другой банк»".to_owned());
    }
    let recipient_name = clean_optional_text(input.recipient_name.clone(), 64)?;
    let normalized = if dev_mode {
        let trimmed = input.card_number.trim();
        if trimmed.is_empty() {
            return Err("Введите номер карты".to_owned());
        }
        if trimmed
            .chars()
            .any(|ch| !(ch.is_ascii_digit() || ch == ' ' || ch == '-'))
        {
            return Err("Номер карты должен содержать только цифры".to_owned());
        }
        let digits: String = trimmed.chars().filter(|ch| ch.is_ascii_digit()).collect();
        if !(12..=19).contains(&digits.len()) {
            return Err("В режиме -dev укажите от 12 до 19 цифр номера карты".to_owned());
        }
        digits
    } else {
        validate_card(&input.card_number)
            .map_err(|err| match err {
                CoreError::EmptyCardNumber => "Введите номер карты".to_owned(),
                CoreError::InvalidCardCharacters => {
                    "Номер карты должен содержать только цифры".to_owned()
                }
                CoreError::InvalidCardLength { .. } => {
                    "Проверьте номер карты: обычно в нём от 16 до 19 цифр".to_owned()
                }
                CoreError::InvalidCardLuhn => {
                    "Проверьте точность номера карты - возможно, допущена опечатка".to_owned()
                }
                CoreError::UnknownBankCode(_) => "Выбран неподдерживаемый банк".to_owned(),
            })?
            .normalized
    };
    Ok((
        bank_code.as_str().to_owned(),
        custom_bank_name,
        normalized,
        recipient_name,
    ))
}

fn persist_local_cards(state: &AppState, cards: &[CachedCard]) -> Result<(), String> {
    let mut sorted = cards.to_vec();
    sorted.sort_by_key(|card| (card.sort_order, card.id));
    for (idx, card) in sorted.iter_mut().enumerate() {
        card.sort_order = idx as i32;
    }
    state.db.save_cards(&sorted)?;
    let fingerprint = cards_fingerprint(&sorted)?;
    state.db.set_cache(CACHE_FINGERPRINT, &fingerprint)?;
    {
        let mut sync = state
            .sync
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        sync.cards_warning = None;
    }
    state.relay.notify();
    Ok(())
}

pub async fn sync_profile_inner(state: &AppState) -> Result<(), ApiCallError> {
    {
        let mut sync = state
            .sync
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        sync.syncing = true;
    }
    let result = sync_profile_work(state).await;
    {
        let mut sync = state
            .sync
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        sync.syncing = false;
        match &result {
            Ok(()) => {
                sync.last_sync_at = Some(Utc::now().to_rfc3339());
                sync.last_sync_error = None;
            }
            Err(err) => {
                sync.last_sync_error = Some(err.message.clone());
            }
        }
    }
    result
}

async fn sync_profile_work(state: &AppState) -> Result<(), ApiCallError> {
    let token = require_token(state)?;
    let me = state.api.get_me(&token).await?;
    let mode_response = state.api.get_storage_mode(&token).await?;
    let mode = me.user.card_storage_mode.clone();
    let existing_fp: Option<String> = state
        .db
        .get_cache(CACHE_FINGERPRINT)
        .map_err(ApiCallError::local)?;
    let mut new_warning: Option<String> = None;

    if mode.as_deref() == Some("server") {
        let remote_cards: Vec<CachedCard> =
            me.payment_methods.iter().map(CachedCard::from).collect();
        let fingerprint = cards_fingerprint(&remote_cards).map_err(ApiCallError::local)?;
        if let Some(previous) = &existing_fp {
            if previous != &fingerprint {
                new_warning = Some(
                    "Список карт изменился с последней синхронизации. \
                     Пожалуйста, проверьте ваши реквизиты."
                        .to_owned(),
                );
            }
        }
        state
            .db
            .save_cards(&remote_cards)
            .map_err(ApiCallError::local)?;
        state
            .db
            .set_cache(CACHE_FINGERPRINT, &fingerprint)
            .map_err(ApiCallError::local)?;
    } else {
        let local_cards = state.db.load_cards().map_err(ApiCallError::local)?;
        if existing_fp.is_none() {
            let fingerprint = cards_fingerprint(&local_cards).map_err(ApiCallError::local)?;
            state
                .db
                .set_cache(CACHE_FINGERPRINT, &fingerprint)
                .map_err(ApiCallError::local)?;
        }
    }

    let profile = CachedProfile {
        user: me.user,
        page: me.page,
        synced_at: Utc::now().to_rfc3339(),
    };
    state
        .db
        .save_profile(&profile)
        .map_err(ApiCallError::local)?;
    state
        .db
        .set_cache(CACHE_STORAGE_MODE, &mode_response)
        .map_err(ApiCallError::local)?;

    {
        let mut sync = state
            .sync
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        sync.storage_mode = Some(mode_response);
        sync.cards_warning = new_warning;
    }
    state.relay.notify();
    Ok(())
}

pub async fn activate_session(state: &AppState, session: auth::Session) {
    {
        let mut guard = state
            .session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = Some(session);
    }
    state.relay.notify();
}

#[tauri::command]
pub fn auth_get_status(state: State<'_, AppState>) -> Result<AccountState, String> {
    Ok(account_state(state.inner()))
}

#[tauri::command]
pub async fn sync_profile_from_server(state: State<'_, AppState>) -> Result<AccountState, String> {
    let state = state.inner();
    match sync_profile_inner(state).await {
        Ok(()) => Ok(account_state(state)),
        Err(err) => {
            handle_api_auth_failure(state, &err);
            Err(err.message)
        }
    }
}

#[tauri::command]
pub async fn verify_cards_fingerprint(
    state: State<'_, AppState>,
) -> Result<FingerprintCheck, String> {
    let state = state.inner();
    let cards = state.db.load_cards()?;
    let local_fingerprint = cards_fingerprint(&cards)?;
    let mode = current_mode(state);

    if mode.as_deref() == Some("server") {
        let token = require_token(state).map_err(|err| {
            handle_api_auth_failure(state, &err);
            err.message
        })?;
        let me = state.api.get_me(&token).await.map_err(|err| {
            handle_api_auth_failure(state, &err);
            err.message
        })?;
        let remote_cards: Vec<CachedCard> =
            me.payment_methods.iter().map(CachedCard::from).collect();
        let remote_fingerprint = cards_fingerprint(&remote_cards)?;
        let matches = local_fingerprint == remote_fingerprint;
        let warning = if matches {
            None
        } else {
            Some(
                "Список карт на сервере отличается от локальной копии. \
                 Синхронизируйте профиль и проверьте реквизиты."
                    .to_owned(),
            )
        };
        {
            let mut sync = state
                .sync
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            sync.cards_warning = warning.clone();
        }
        return Ok(FingerprintCheck {
            mode,
            local_fingerprint,
            remote_fingerprint: Some(remote_fingerprint),
            matches,
            warning,
        });
    }

    let stored: Option<String> = state.db.get_cache(CACHE_FINGERPRINT)?;
    let matches = stored
        .as_deref()
        .map(|fp| fp == local_fingerprint)
        .unwrap_or(true);
    if stored.is_none() {
        state.db.set_cache(CACHE_FINGERPRINT, &local_fingerprint)?;
    }
    {
        let mut sync = state
            .sync
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        sync.cards_warning = None;
    }
    Ok(FingerprintCheck {
        mode,
        local_fingerprint,
        remote_fingerprint: None,
        matches,
        warning: None,
    })
}

#[tauri::command]
pub fn create_local_card(
    state: State<'_, AppState>,
    input: LocalCardInput,
) -> Result<AccountState, String> {
    let state = state.inner();
    require_app_only(state)?;
    let (bank_code, custom_bank_name, card_number, recipient_name) =
        validate_local_card(&input, state.dev_mode)?;
    let mut cards = state.db.load_cards()?;
    if cards.len() >= MAX_CARDS {
        return Err(format!("Максимум {MAX_CARDS} карт в одном профиле"));
    }
    let next_order = cards.iter().map(|card| card.sort_order).max().unwrap_or(-1) + 1;
    cards.push(CachedCard {
        id: Uuid::new_v4(),
        bank_code,
        custom_bank_name,
        card_number,
        recipient_name,
        is_enabled: true,
        sort_order: next_order,
    });
    persist_local_cards(state, &cards)?;
    Ok(account_state(state))
}

#[tauri::command]
pub fn set_local_card_enabled(
    state: State<'_, AppState>,
    id: Uuid,
    enabled: bool,
) -> Result<AccountState, String> {
    let state = state.inner();
    require_app_only(state)?;
    let mut cards = state.db.load_cards()?;
    let card = cards
        .iter_mut()
        .find(|card| card.id == id)
        .ok_or_else(|| "Карта не найдена".to_owned())?;
    card.is_enabled = enabled;
    persist_local_cards(state, &cards)?;
    Ok(account_state(state))
}

#[tauri::command]
pub fn delete_local_card(state: State<'_, AppState>, id: Uuid) -> Result<AccountState, String> {
    let state = state.inner();
    require_app_only(state)?;
    let mut cards = state.db.load_cards()?;
    let before = cards.len();
    cards.retain(|card| card.id != id);
    if cards.len() == before {
        return Err("Карта не найдена".to_owned());
    }
    persist_local_cards(state, &cards)?;
    Ok(account_state(state))
}

#[tauri::command]
pub fn set_publish_enabled(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<AccountState, String> {
    let state = state.inner();
    state.db.set_cache(CACHE_PUBLISH_ENABLED, &enabled)?;
    state.relay.notify();
    Ok(account_state(state))
}

#[tauri::command]
pub async fn switch_to_app_only(state: State<'_, AppState>) -> Result<AccountState, String> {
    let state = state.inner();
    match current_mode(state).as_deref() {
        Some("app_only") => return Ok(account_state(state)),
        Some("server") => {}
        _ => {
            return Err(
                "Сначала выберите режим хранения карт на сайте в разделе онбординга".to_owned(),
            );
        }
    }

    if let Err(err) = sync_profile_inner(state).await {
        handle_api_auth_failure(state, &err);
        return Err(err.message);
    }
    let token = require_token(state).map_err(|err| {
        handle_api_auth_failure(state, &err);
        err.message
    })?;

    let cards_count = state.db.load_cards()?.len();
    if cards_count > 0 {
        let generation = state.relay.notify();
        let acked = wait_for_snapshot_ack(state, generation, Duration::from_secs(8)).await;
        if !acked {
            return Err(
                "Не удалось подтвердить получение карт приложением: проверьте соединение с \
                 сервером и повторите попытку."
                    .to_owned(),
            );
        }
    }

    let response = state
        .api
        .update_storage_mode(&token, "app_only")
        .await
        .map_err(|err| {
            handle_api_auth_failure(state, &err);
            err.message
        })?;

    let _ = state.db.set_cache(CACHE_STORAGE_MODE, &response);
    if let Ok(Some(mut profile)) = state.db.load_profile() {
        profile.user.card_storage_mode = Some("app_only".to_owned());
        let _ = state.db.save_profile(&profile);
    }
    {
        let mut sync = state
            .sync
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        sync.storage_mode = Some(response);
    }
    state.relay.notify();
    Ok(account_state(state))
}

#[tauri::command]
pub async fn import_cards_to_server(state: State<'_, AppState>) -> Result<AccountState, String> {
    let state = state.inner();
    match current_mode(state).as_deref() {
        Some("app_only") => {}
        Some("server") => return Err("Карты уже хранятся на сервере".to_owned()),
        _ => {
            return Err(
                "Сначала выберите режим хранения карт на сайте и синхронизируйте профиль"
                    .to_owned(),
            );
        }
    }
    let token = require_token(state).map_err(|err| {
        handle_api_auth_failure(state, &err);
        err.message
    })?;
    let cards = state.db.load_cards()?;
    if cards.is_empty() {
        return Err("В приложении нет карт для переноса на сервер".to_owned());
    }
    let payloads: Vec<ImportCardPayload> = cards
        .iter()
        .map(|card| ImportCardPayload {
            id: card.id.to_string(),
            bank_code: card.bank_code.clone(),
            custom_bank_name: card.custom_bank_name.clone(),
            card_number: card.card_number.clone(),
            recipient_name: card.recipient_name.clone(),
            is_enabled: card.is_enabled,
            sort_order: card.sort_order,
        })
        .collect();
    let response = state
        .api
        .import_payment_methods(&token, &payloads)
        .await
        .map_err(|err| {
            handle_api_auth_failure(state, &err);
            err.message
        })?;
    let estimated = StorageModeResponse {
        card_storage_mode: Some(response.card_storage_mode),
        payment_methods_count: response.imported as i64,
        can_switch_to_app_only: false,
        app_online: state.relay.snapshot_status().connected,
    };
    let _ = state.db.set_cache(CACHE_STORAGE_MODE, &estimated);
    {
        let mut sync = state
            .sync
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        sync.storage_mode = Some(estimated);
    }
    if let Err(err) = sync_profile_inner(state).await {
        handle_api_auth_failure(state, &err);
        return Err(err.message);
    }
    Ok(account_state(state))
}
