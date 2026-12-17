#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod alert_engine;
mod api_client;
mod auth;
mod bank_manager;
mod forwarder;
mod hotkeys;
mod local_db;
mod moderation;
mod obs_server;
mod relay_client;
mod russian_ca;
mod secrets;
mod security;
mod sync;
mod tts;
mod widgets;

use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use alert_engine::AlertQueue;
use api_client::{ApiClient, StorageModeResponse};
use bank_adapters::BankSessionState;
use bank_manager::BankManager;
use donate_core::{
    all_banks, format_comment, parse_comment, validate_card, BankCode, BankDto,
    CommentFormatOptions, FormattedComment, ParsedDonationComment, ValidatedCard,
};
use forwarder::ForwarderRuntime;
use integrations::NormalizedDonation;
use local_db::{LocalDb, CACHE_PUBLISH_ENABLED, CACHE_STORAGE_MODE};
use relay_client::RelayRuntime;
use security::NetworkAuditLog;
use serde::Serialize;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, State};
use tts::TtsRuntime;

use crate::obs_server::ObsRuntime;

#[derive(Debug, Serialize)]
struct AppInfo {
    name: &'static str,
    version: &'static str,
    mode: &'static str,
    dev_mode: bool,
    initial_bank_state: BankSessionState,
    api_base_url: String,
}

#[derive(Clone)]
pub struct AppState {
    pub api: ApiClient,
    pub db: Arc<LocalDb>,
    pub dev_mode: bool,
    pub session: Arc<Mutex<Option<auth::Session>>>,
    pub sync: Arc<Mutex<sync::SyncState>>,
    pub relay: Arc<RelayRuntime>,
    pub obs: Arc<ObsRuntime>,
    pub alert_queue: Arc<AlertQueue>,
    pub banks: Arc<BankManager>,
    pub network_audit: Arc<NetworkAuditLog>,
    pub tts: Arc<TtsRuntime>,
    pub forwarder: Arc<ForwarderRuntime>,
    pub login_in_progress: Arc<AtomicBool>,
}

fn parse_dev_flag<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter().skip(1).any(|arg| {
        let val = arg.as_ref();
        val.eq_ignore_ascii_case("-dev") || val.eq_ignore_ascii_case("--dev")
    })
}

fn detect_dev_mode() -> bool {
    parse_dev_flag(std::env::args())
        || std::env::var("DIDONATE_DEV")
            .is_ok_and(|val| val == "1" || val.eq_ignore_ascii_case("true"))
}

impl AppState {
    fn initialize() -> Result<Self, String> {
        let dev_mode = detect_dev_mode();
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
        let obs = Arc::new(ObsRuntime::new(Some(db.clone()), dev_mode)?);
        let tts = Arc::new(TtsRuntime::new(&db));
        let alert_queue = Arc::new(AlertQueue::new(
            obs.sender(),
            Some(db.clone()),
            Some(tts.clone()),
        ));
        let banks = Arc::new(BankManager::new(&db, dev_mode));
        let network_audit = Arc::new(NetworkAuditLog::default());
        let api_host = api
            .base_url()
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .split('/')
            .next()
            .unwrap_or("di.mjkey.ru");
        network_audit.record(api_host, "api", true);
        network_audit.record("127.0.0.1:39110", "obs_local", true);
        let forwarder = Arc::new(ForwarderRuntime::default());
        Ok(Self {
            api,
            db,
            dev_mode,
            session,
            sync,
            relay: Arc::new(RelayRuntime::default()),
            obs,
            alert_queue,
            banks,
            network_audit,
            tts,
            forwarder,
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
        mode: if state.dev_mode {
            "DEV (запись)"
        } else {
            "Локальный клиент"
        },
        dev_mode: state.dev_mode,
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

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn main() {
    let state = AppState::initialize().expect("failed to initialize DiDonate state");

    tauri::Builder::default()
        .setup(move |app| {
            app.manage(state.clone());

            if state.dev_mode {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.set_title("DiDonate [DEV]");
                }
            }

            state.alert_queue.start();

            let show_label = "Открыть DiDonate";
            let show_item = MenuItem::with_id(app, "show", show_label, true, None::<&str>)?;
            let initial_pause_label = if state.alert_queue.is_paused() {
                "Возобновить алерты"
            } else {
                "Пауза алертов"
            };
            let pause_item =
                MenuItem::with_id(app, "toggle_pause", initial_pause_label, true, None::<&str>)?;
            let separator = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &pause_item, &separator, &quit_item])?;

            let pause_item_handle = pause_item.clone();
            let tray_state = state.clone();
            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("DiDonate")
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "show" => show_main_window(app),
                    "toggle_pause" => {
                        let paused = tray_state.alert_queue.toggle_pause();
                        let label = if paused {
                            "Возобновить алерты"
                        } else {
                            "Пауза алертов"
                        };
                        let _ = pause_item_handle.set_text(label);
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            tray_builder.build(app)?;

            let relay_state = state.clone();
            tauri::async_runtime::spawn(async move {
                relay_client::run_relay_loop(relay_state).await;
            });

            let obs_state = state.clone();
            obs_state.obs.start();

            state.forwarder.start(state.db.clone());

            hotkeys::start_global_hotkeys(state.clone());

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
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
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
            alert_engine::alert_test_donation,
            alert_engine::donations_list,
            alert_engine::alert_replay_donation,
            bank_manager::banks_get_status,
            bank_manager::bank_open,
            bank_manager::bank_toggle_visibility,
            bank_manager::bank_toggle_blur,
            bank_manager::bank_toggle_devtools,
            bank_manager::bank_complete_baseline,
            bank_manager::bank_close_and_clear,
            bank_manager::bank_set_filter,
            bank_manager::bank_ingest_transactions,
            bank_manager::bank_ingest_payload,
            bank_manager::bank_ingest_dom,
            bank_manager::bank_report_session_expired,
            russian_ca::certs_get_russian_ca_status,
            russian_ca::certs_install_russian_ca,
            security::security_network_log,
            tts::tts_get_settings,
            tts::tts_save_settings,
            tts::tts_stop,
            tts::tts_test,
            moderation::moderation_get_state,
            moderation::moderation_set_config,
            moderation::moderation_add_rule,
            moderation::moderation_delete_rule,
            moderation::moderation_decide,
            widgets::widgets_get_state,
            widgets::variation_save,
            widgets::variation_delete,
            widgets::media_list,
            widgets::media_import_base64,
            widgets::media_delete,
            widgets::goals_list,
            widgets::goal_save,
            widgets::goal_adjust_offset,
            widgets::goal_reset,
            widgets::goal_delete,
            widgets::stream_labels_export_now,
            hotkeys::hotkeys_get_bindings,
            forwarder::integrations_get_state,
            forwarder::integration_save_donationalerts,
            forwarder::integration_save_webhook,
            forwarder::integration_save_twitch_chat,
            forwarder::integration_test_forward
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

    #[test]
    fn parse_dev_flag_handles_cli_variants() {
        assert!(!parse_dev_flag(["didonate-desktop.exe"]));
        assert!(parse_dev_flag(["didonate-desktop.exe", "-dev"]));
        assert!(parse_dev_flag(["didonate-desktop.exe", "--dev"]));
        assert!(parse_dev_flag(["didonate-desktop.exe", "-DEV"]));
        assert!(!parse_dev_flag(["-dev"]));
    }
}
