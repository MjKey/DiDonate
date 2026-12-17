#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod alert_engine;
mod api_client;
mod auth;
mod local_db;
mod obs_server;
mod relay_client;
mod secrets;
mod sync;

use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use alert_engine::AlertQueue;
use api_client::{ApiClient, StorageModeResponse};
use bank_adapters::BankSessionState;
use donate_core::{
    all_banks, format_comment, parse_comment, validate_card, BankCode, BankDto,
    CommentFormatOptions, FormattedComment, ParsedDonationComment, ValidatedCard,
};
use integrations::NormalizedDonation;
use local_db::{LocalDb, CACHE_PUBLISH_ENABLED, CACHE_STORAGE_MODE};
use relay_client::RelayRuntime;
use serde::Serialize;
use tauri::{Manager, State};

use crate::obs_server::ObsRuntime;

#[derive(Debug, Serialize)]
struct AppInfo {
    name: &'static str,
    version: &'static str,
    mode: &'static str,
    initial_bank_state: BankSessionState,
    api_base_url: String,
}

#[derive(Clone)]
pub struct AppState {
    pub api: ApiClient,
    pub db: Arc<LocalDb>,
    pub session: Arc<Mutex<Option<auth::Session>>>,
    pub sync: Arc<Mutex<sync::SyncState>>,
    pub relay: Arc<RelayRuntime>,
    pub obs: Arc<ObsRuntime>,
    pub alert_queue: Arc<AlertQueue>,
    pub login_in_progress: Arc<AtomicBool>,
}

impl AppState {
    fn initialize() -> Result<Self, String> {
        let base_url = std::env::var("DIDONATE_API_URL")
            .ok()
            .map(|value| value.trim().trim_end_matches('/').to_owned())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "https://di.mjkey.ru".to_owned());
        let api = ApiClient::new(base_url);
        let db = Arc::new(LocalDb::open_default()?);
        if db.get_cache::<bool>(CACHE_PUBLISH_ENABLED)?.is_none() {
            db.set_cache(CACHE_PUBLISH_ENABLED, &true)?;
        }
        let session = Arc::new(Mutex::new(auth::load_stored_session()?));
        let storage_mode = db.get_cache::<StorageModeResponse>(CACHE_STORAGE_MODE)?;
        let sync = Arc::new(Mutex::new(sync::SyncState {
            storage_mode,
            ..Default::default()
        }));
        let obs = Arc::new(ObsRuntime::new()?);
        let alert_queue = Arc::new(AlertQueue::new(obs.sender()));
        Ok(Self {
            api,
            db,
            session,
            sync,
            relay: Arc::new(RelayRuntime::default()),
            obs,
            alert_queue,
            login_in_progress: Arc::new(AtomicBool::new(false)),
        })
    }

    pub fn session_token(&self) -> Option<String> {
        self.session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
            .map(|session| session.token.clone())
    }

    pub fn publish_enabled(&self) -> bool {
        self.db
            .get_cache::<bool>(CACHE_PUBLISH_ENABLED)
            .ok()
            .flatten()
            .unwrap_or(true)
    }
}

#[tauri::command]
fn get_app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        name: "DiDonate",
        version: env!("CARGO_PKG_VERSION"),
        mode: "Zero-Knowledge Local Client",
        initial_bank_state: BankSessionState::Disconnected,
        api_base_url: state.api.base_url().to_owned(),
    }
}

#[tauri::command]
fn get_supported_banks() -> Vec<BankDto> {
    all_banks().iter().map(BankDto::from).collect()
}

#[tauri::command]
fn validate_card_number(raw: String) -> Result<ValidatedCard, String> {
    validate_card(&raw).map_err(|err| err.to_string())
}

#[tauri::command]
fn format_donation_comment(
    nickname: Option<String>,
    message: Option<String>,
    bank_code: Option<String>,
) -> FormattedComment {
    let bank = bank_code
        .as_deref()
        .and_then(|code| BankCode::from_str(code).ok())
        .unwrap_or(BankCode::Custom);

    let opts = CommentFormatOptions {
        bank,
        ..Default::default()
    };

    format_comment(nickname.as_deref(), message.as_deref(), &opts)
}

#[tauri::command]
fn parse_donation_comment(raw_comment: String) -> ParsedDonationComment {
    parse_comment(&raw_comment, None)
}

#[tauri::command]
fn preview_donation_dto(donor_name: Option<String>, message: Option<String>) -> NormalizedDonation {
    NormalizedDonation {
        id: "preview".to_owned(),
        dedup_key: "preview".to_owned(),
        bank_code: BankCode::Tbank,
        amount_minor: 50_000,
        currency: "RUB".to_owned(),
        donor_name,
        message,
        received_at_iso: "2026-12-16T00:00:00Z".to_owned(),
    }
}

#[tauri::command]
async fn auth_start_twitch(state: State<'_, AppState>) -> Result<sync::AccountState, String> {
    let state = state.inner().clone();
    if state.login_in_progress.swap(true, Ordering::SeqCst) {
        return Err("Вход через Twitch уже выполняется".to_owned());
    }

    let result = async {
        let session = auth::login_via_browser(&state.api).await?;
        sync::activate_session(&state, session).await;
        match sync::sync_profile_inner(&state).await {
            Ok(()) => Ok(sync::account_state(&state)),
            Err(err) => {
                sync::handle_api_auth_failure(&state, &err);
                Err(err.message)
            }
        }
    }
    .await;

    state.login_in_progress.store(false, Ordering::SeqCst);
    result
}

#[tauri::command]
async fn auth_logout(state: State<'_, AppState>) -> Result<sync::AccountState, String> {
    let state = state.inner().clone();
    if let Some(token) = state.session_token() {
        let _ = state.api.logout(&token).await;
    }
    let clear_cards = sync::current_mode(&state).as_deref() == Some("server");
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
        let mut sync_state = state
            .sync
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *sync_state = sync::SyncState::default();
    }
    state.relay.notify();
    Ok(sync::account_state(&state))
}

#[tauri::command]
fn open_site(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let trimmed = path.trim();
    let path = if trimmed.starts_with('/') {
        trimmed.to_owned()
    } else {
        format!("/{trimmed}")
    };
    let url = state.api.web_url(&path);
    open::that(url).map_err(|err| err.to_string())
}

fn main() {
    let state = AppState::initialize().expect("failed to initialize DiDonate state");

    tauri::Builder::default()
        .setup(move |app| {
            app.manage(state.clone());

            let relay_state = state.clone();
            tauri::async_runtime::spawn(async move {
                relay_client::run_relay_loop(relay_state).await;
            });

            let obs_state = state.clone();
            obs_state.obs.start();

            let startup_state = state.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(500)).await;
                if startup_state.session_token().is_some() {
                    if let Err(err) = sync::sync_profile_inner(&startup_state).await {
                        sync::handle_api_auth_failure(&startup_state, &err);
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            get_supported_banks,
            validate_card_number,
            format_donation_comment,
            parse_donation_comment,
            preview_donation_dto,
            auth_start_twitch,
            auth_logout,
            open_site,
            sync::auth_get_status,
            sync::sync_profile_from_server,
            sync::verify_cards_fingerprint,
            sync::create_local_card,
            sync::set_local_card_enabled,
            sync::delete_local_card,
            sync::set_publish_enabled,
            sync::switch_to_app_only,
            sync::import_cards_to_server,
            obs_server::obs_status,
            alert_engine::alert_queue_status,
            alert_engine::alert_queue_action,
            alert_engine::alert_test_donation
        ])
        .run(tauri::generate_context!())
        .expect("error while running DiDonate desktop application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_commands_smoke_test() {
        assert_eq!(get_supported_banks().len(), 8);

        let formatted = format_donation_comment(
            Some("TestUser".to_owned()),
            Some("Привет".to_owned()),
            Some("tbank".to_owned()),
        );
        let parsed = parse_donation_comment(formatted.text);
        assert!(parsed.matched_prefix);
        assert_eq!(parsed.donor_name.as_deref(), Some("TestUser"));
        assert_eq!(parsed.message.as_deref(), Some("Привет"));
    }

    #[test]
    fn api_client_maps_relay_ws_url() {
        let prod = ApiClient::new("https://di.mjkey.ru".to_owned());
        assert_eq!(
            prod.relay_ws_url().unwrap(),
            "wss://di.mjkey.ru/api/v1/relay/ws"
        );
        let local = ApiClient::new("http://127.0.0.1:3111/".to_owned());
        assert_eq!(
            local.relay_ws_url().unwrap(),
            "ws://127.0.0.1:3111/api/v1/relay/ws"
        );
    }
}
