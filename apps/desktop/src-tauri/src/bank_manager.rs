use std::collections::HashMap;
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::Mutex;

use bank_adapters::{
    adapter_meta, build_observer_script, compute_dedup_key, evaluate_transaction,
    is_login_or_expired_url, is_url_allowed, parse_generic_dom, parse_json_payload,
    BankSessionState, DomCandidate, FilterSettings, RawBankTransaction,
};
use chrono::{TimeZone, Utc};
use donate_core::{find_bank, BankCode};
use integrations::NormalizedDonation;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};
use uuid::Uuid;

use crate::alert_engine::AlertQueue;
use crate::forwarder::ForwarderRuntime;
use crate::local_db::{LocalDb, StoredDonation, CACHE_BANK_FILTER};
use crate::moderation;
use crate::security::{self, DisplayAffinityStatus};
use crate::AppState;

const MONITORED_BANKS: [BankCode; 4] = [
    BankCode::Tbank,
    BankCode::Sber,
    BankCode::Alfa,
    BankCode::Custom,
];

#[derive(Debug, Clone, Serialize)]
pub struct BankSessionInfo {
    pub bank_code: String,
    pub name: String,
    pub adapter_version: String,
    pub state: BankSessionState,
    pub window_open: bool,
    pub window_visible: bool,
    pub blur_enabled: bool,
    pub stream_safe: DisplayAffinityStatus,
    pub custom_url: Option<String>,
    pub seen_count: i64,
    pub last_event_at: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BanksDashboardState {
    pub filter: FilterSettings,
    pub banks: Vec<BankSessionInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestSummary {
    pub received: usize,
    pub baseline_marked: usize,
    pub alerts_queued: usize,
    pub duplicates_skipped: usize,
}

#[derive(Debug, Clone)]
struct BankSlot {
    state: BankSessionState,
    window_visible: bool,
    blur_enabled: bool,
    stream_safe: DisplayAffinityStatus,
    custom_url: Option<String>,
    last_event_at: Option<String>,
    last_error: Option<String>,
}

impl BankSlot {
    fn new(dev_mode: bool) -> Self {
        Self {
            state: BankSessionState::Disconnected,
            window_visible: false,
            blur_enabled: !dev_mode,
            stream_safe: DisplayAffinityStatus::default(),
            custom_url: None,
            last_event_at: None,
            last_error: None,
        }
    }
}

pub struct BankManager {
    slots: Mutex<HashMap<BankCode, BankSlot>>,
    filter: Mutex<FilterSettings>,
    dev_mode: bool,
}

impl BankManager {
    pub fn new(db: &LocalDb, dev_mode: bool) -> Self {
        let mut slots = HashMap::new();
        for bank in MONITORED_BANKS {
            slots.insert(bank, BankSlot::new(dev_mode));
        }
        let filter = db
            .get_cache::<FilterSettings>(CACHE_BANK_FILTER)
            .ok()
            .flatten()
            .unwrap_or_default();
        Self {
            slots: Mutex::new(slots),
            filter: Mutex::new(filter),
            dev_mode,
        }
    }

    pub fn dashboard_state(&self, app: Option<&AppHandle>, db: &LocalDb) -> BanksDashboardState {
        let filter = self
            .filter
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let guard = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        let banks = MONITORED_BANKS
            .iter()
            .map(|bank| {
                let slot = guard
                    .get(bank)
                    .cloned()
                    .unwrap_or_else(|| BankSlot::new(self.dev_mode));
                let label = bank_window_label(*bank);
                let window = app.and_then(|handle| handle.get_webview_window(&label));
                let window_open = window.is_some();
                let window_visible = window
                    .as_ref()
                    .and_then(|w| w.is_visible().ok())
                    .unwrap_or(slot.window_visible && window_open);
                let seen_count = db.count_seen_transactions(bank.as_str()).unwrap_or(0);
                BankSessionInfo {
                    bank_code: bank.as_str().to_owned(),
                    name: find_bank(*bank).name.to_owned(),
                    adapter_version: adapter_meta(*bank).adapter_version.to_owned(),
                    state: slot.state,
                    window_open,
                    window_visible,
                    blur_enabled: slot.blur_enabled,
                    stream_safe: slot.stream_safe,
                    custom_url: slot.custom_url,
                    seen_count,
                    last_event_at: slot.last_event_at,
                    last_error: slot.last_error,
                }
            })
            .collect();
        BanksDashboardState { filter, banks }
    }

    pub fn set_filter(
        &self,
        db: &LocalDb,
        filter: FilterSettings,
    ) -> Result<FilterSettings, String> {
        let sanitized = FilterSettings {
            mode: filter.mode,
            min_amount_minor: filter.min_amount_minor.max(100),
            max_amount_minor: filter
                .max_amount_minor
                .max(filter.min_amount_minor.max(100)),
            monitoring_paused: filter.monitoring_paused,
        };
        db.set_cache(CACHE_BANK_FILTER, &sanitized)?;
        *self.filter.lock().unwrap_or_else(|e| e.into_inner()) = sanitized.clone();
        Ok(sanitized)
    }

    pub fn complete_baseline(&self, bank: BankCode) {
        let mut guard = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        let slot = guard
            .entry(bank)
            .or_insert_with(|| BankSlot::new(self.dev_mode));
        slot.state = BankSessionState::Monitoring;
        slot.last_error = None;
        slot.last_event_at = Some(Utc::now().to_rfc3339());
    }

    pub fn report_session_expired(&self, bank: BankCode, reason: Option<String>) {
        let mut guard = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        let slot = guard
            .entry(bank)
            .or_insert_with(|| BankSlot::new(self.dev_mode));
        slot.state = BankSessionState::SessionExpired;
        slot.last_error = reason.or_else(|| {
            Some(format!(
                "Требуется повторный вход в {}",
                find_bank(bank).short_name
            ))
        });
        slot.last_event_at = Some(Utc::now().to_rfc3339());
    }

    #[allow(clippy::too_many_arguments)]
    pub fn ingest_transactions_inner(
        &self,
        db: &LocalDb,
        alert_queue: &AlertQueue,
        forwarder: Option<&ForwarderRuntime>,
        bank: BankCode,
        txs: &[RawBankTransaction],
        is_baseline: bool,
        custom_prefix: Option<&str>,
    ) -> Result<IngestSummary, String> {
        let current_state = {
            let guard = self.slots.lock().unwrap_or_else(|e| e.into_inner());
            guard
                .get(&bank)
                .map(|s| s.state)
                .unwrap_or(BankSessionState::Disconnected)
        };
        let run_as_baseline = is_baseline
            || matches!(
                current_state,
                BankSessionState::AwaitingLogin | BankSessionState::BaselineSync
            );

        let filter = self
            .filter
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let mut summary = IngestSummary {
            received: txs.len(),
            baseline_marked: 0,
            alerts_queued: 0,
            duplicates_skipped: 0,
        };
        let mut batch_counts: HashMap<String, u32> = HashMap::new();

        for tx in txs {
            let occurrence_key = format!(
                "{}|{}|{}",
                tx.occurred_at_unix / 60,
                tx.amount_minor,
                tx.raw_comment
            );
            let occ_idx = {
                let entry = batch_counts.entry(occurrence_key).or_insert(0);
                let current = *entry;
                *entry += 1;
                current
            };

            if run_as_baseline {
                let dedup_key = compute_dedup_key(tx, occ_idx);
                if db.mark_transaction_seen(&dedup_key, bank.as_str(), true)? {
                    summary.baseline_marked += 1;
                } else {
                    summary.duplicates_skipped += 1;
                }
                continue;
            }

            let Some(eval) = evaluate_transaction(tx, occ_idx, &filter, custom_prefix) else {
                continue;
            };

            let received_at = Utc
                .timestamp_opt(tx.occurred_at_unix, 0)
                .single()
                .unwrap_or_else(Utc::now)
                .to_rfc3339();
            let now = Utc::now().to_rfc3339();
            let id = Uuid::new_v4().to_string();
            let currency = if tx.currency.trim().is_empty() {
                "RUB".to_owned()
            } else {
                tx.currency.trim().to_ascii_uppercase()
            };

            let mod_cfg = moderation::load_config(db);
            let mod_rules = db.list_moderation_rules().unwrap_or_default();
            let mod_out = moderation::apply_moderation(
                &mod_rules,
                eval.donor_name.as_deref(),
                eval.message.as_deref(),
            );
            let (mod_status, alert_status, should_queue) = if mod_out.blocked {
                ("rejected", "rejected", false)
            } else if mod_cfg.premoderation_enabled {
                ("pending", "pending_moderation", false)
            } else {
                ("approved", "queued", true)
            };

            let stored = StoredDonation {
                id: id.clone(),
                dedup_key: eval.dedup_key.clone(),
                bank_code: bank.as_str().to_owned(),
                amount_minor: tx.amount_minor,
                currency: currency.clone(),
                donor_name: eval.donor_name.clone(),
                message: mod_out.sanitized_message.clone(),
                raw_comment: tx.raw_comment.clone(),
                is_anonymous: eval.is_anonymous,
                is_test: false,
                moderation_status: mod_status.to_owned(),
                alert_status: alert_status.to_owned(),
                received_at: received_at.clone(),
                created_at: now,
            };

            if db.record_bank_donation_atomic(&stored)? {
                if should_queue {
                    let _ = db.add_donation_to_active_goals(tx.amount_minor);
                    if let Some(fwd) = forwarder {
                        fwd.enqueue_donation(db, &id);
                    }
                    let normalized = NormalizedDonation {
                        id,
                        dedup_key: eval.dedup_key,
                        bank_code: bank,
                        amount_minor: tx.amount_minor,
                        currency,
                        donor_name: eval.donor_name,
                        message: mod_out.sanitized_message,
                        received_at_iso: received_at,
                    };
                    alert_queue.push(normalized);
                    summary.alerts_queued += 1;
                }
            } else {
                summary.duplicates_skipped += 1;
            }
        }

        let mut guard = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        let slot = guard
            .entry(bank)
            .or_insert_with(|| BankSlot::new(self.dev_mode));
        if run_as_baseline {
            slot.state = BankSessionState::Monitoring;
        }
        slot.last_event_at = Some(Utc::now().to_rfc3339());
        Ok(summary)
    }
}

fn bank_window_label(bank: BankCode) -> String {
    format!("bank-{}", bank.as_str())
}

fn parse_bank_code(raw: &str) -> Result<BankCode, String> {
    BankCode::from_str(raw).map_err(|err| err.to_string())
}

fn bank_profile_dir(bank: BankCode) -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base
        .join("DiDonate")
        .join("webview-profiles")
        .join(bank.as_str());
    std::fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
    Ok(dir)
}

fn extract_https_host(url: &str) -> Option<String> {
    let rest = url.trim().strip_prefix("https://")?;
    let host_port = rest.split(['/', '?', '#']).next()?;
    let host = host_port.split(':').next().unwrap_or("").trim();
    if host.is_empty() {
        None
    } else {
        Some(host.to_ascii_lowercase())
    }
}

fn extract_any_http_host(url: &str) -> Option<String> {
    let trimmed = url.trim();
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))?;
    let host_port = rest.split(['/', '?', '#']).next()?;
    let host = host_port.split(':').next().unwrap_or("").trim();
    if host.is_empty() {
        None
    } else {
        Some(host.to_ascii_lowercase())
    }
}

fn comment_prefix_for(state: &AppState) -> String {
    state
        .db
        .load_profile()
        .ok()
        .flatten()
        .map(|p| p.page.comment_prefix)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| donate_core::DEFAULT_COMMENT_PREFIX.to_owned())
}

#[tauri::command]
pub fn banks_get_status(app: AppHandle, state: State<'_, AppState>) -> BanksDashboardState {
    state.banks.dashboard_state(Some(&app), &state.db)
}

#[tauri::command]
pub async fn bank_open(
    app: AppHandle,
    state: State<'_, AppState>,
    bank_code: String,
    custom_url: Option<String>,
) -> Result<BanksDashboardState, String> {
    let dev_mode = state.dev_mode;
    let bank = parse_bank_code(&bank_code)?;
    let label = bank_window_label(bank);

    if let Some(existing) = app.get_webview_window(&label) {
        let _ = existing.show();
        let _ = existing.unminimize();
        let _ = existing.set_focus();
        let affinity = if dev_mode {
            security::dev_mode_display_affinity()
        } else {
            security::apply_exclude_from_capture(&existing)
        };
        let mut guard = state.banks.slots.lock().unwrap_or_else(|e| e.into_inner());
        let slot = guard.entry(bank).or_insert_with(|| BankSlot::new(dev_mode));
        slot.window_visible = true;
        slot.stream_safe = affinity;
        return Ok(state.banks.dashboard_state(Some(&app), &state.db));
    }

    let target_url = if bank == BankCode::Custom {
        let raw = custom_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Укажите HTTPS-адрес банка для универсального адаптера".to_owned())?;
        if raw.starts_with("https://") || raw.starts_with("http://") {
            raw.to_owned()
        } else {
            format!("https://{raw}")
        }
    } else {
        adapter_meta(bank).start_url.to_owned()
    };

    let allowed_custom_host = if bank == BankCode::Custom {
        if dev_mode {
            Some(
                extract_any_http_host(&target_url)
                    .ok_or_else(|| "Укажите корректный HTTP/HTTPS-адрес (режим -dev)".to_owned())?,
            )
        } else {
            Some(
                extract_https_host(&target_url)
                    .ok_or_else(|| "Разрешены только корректные HTTPS-адреса банков".to_owned())?,
            )
        }
    } else {
        None
    };

    if !dev_mode && !is_url_allowed(bank, &target_url, allowed_custom_host.as_deref()) {
        return Err("Целевой URL не входит в разрешённый список доменов банка".to_owned());
    }

    let parsed_url =
        tauri::Url::parse(&target_url).map_err(|err| format!("Некорректный URL: {err}"))?;
    let blank_url =
        tauri::Url::parse("about:blank").map_err(|err| format!("Некорректный URL: {err}"))?;
    let profile_dir = bank_profile_dir(bank)?;
    let blur_enabled = {
        let guard = state.banks.slots.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .get(&bank)
            .map(|s| s.blur_enabled)
            .unwrap_or(!dev_mode)
    };
    let prefix = comment_prefix_for(&state);
    let observer_js = build_observer_script(bank, &prefix, blur_enabled);

    let nav_state = state.inner().clone();
    let nav_custom_host = allowed_custom_host.clone();
    let title = if dev_mode {
        format!("DiDonate - {} [DEV]", find_bank(bank).name)
    } else {
        format!("DiDonate - {} (Защищённый режим)", find_bank(bank).name)
    };

    let window = WebviewWindowBuilder::new(&app, label.as_str(), WebviewUrl::External(blank_url))
        .title(title)
        .inner_size(1100.0, 760.0)
        .devtools(true)
        .data_directory(profile_dir)
        .initialization_script(&observer_js)
        .on_navigation(move |nav_url| {
            let url_str = nav_url.as_str();
            if url_str == "about:blank" {
                return true;
            }
            let host = nav_url.host_str().unwrap_or("unknown");
            let allowed = dev_mode || is_url_allowed(bank, url_str, nav_custom_host.as_deref());
            nav_state
                .network_audit
                .record(host, &format!("bank:{}", bank.as_str()), allowed);
            if allowed && is_login_or_expired_url(bank, url_str) {
                let mut guard = nav_state
                    .banks
                    .slots
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                if let Some(slot) = guard.get_mut(&bank) {
                    if slot.state == BankSessionState::Monitoring {
                        slot.state = BankSessionState::SessionExpired;
                        slot.last_error = Some(format!(
                            "Сессия {} истекла, требуется повторный вход",
                            find_bank(bank).short_name
                        ));
                    }
                }
            }
            allowed
        })
        .build()
        .map_err(|err| format!("Не удалось открыть окно банка: {err}"))?;

    crate::russian_ca::attach_webview2_cert_handler(&window);
    let _ = window.navigate(parsed_url);

    let affinity = if dev_mode {
        security::dev_mode_display_affinity()
    } else {
        security::apply_exclude_from_capture(&window)
    };
    {
        let mut guard = state.banks.slots.lock().unwrap_or_else(|e| e.into_inner());
        let slot = guard.entry(bank).or_insert_with(|| BankSlot::new(dev_mode));
        slot.state = BankSessionState::AwaitingLogin;
        slot.window_visible = true;
        slot.stream_safe = affinity;
        slot.custom_url = if bank == BankCode::Custom {
            Some(target_url)
        } else {
            None
        };
        slot.last_error = None;
        slot.last_event_at = Some(Utc::now().to_rfc3339());
    }

    Ok(state.banks.dashboard_state(Some(&app), &state.db))
}

#[tauri::command]
pub fn bank_toggle_visibility(
    app: AppHandle,
    state: State<'_, AppState>,
    bank_code: String,
) -> Result<BanksDashboardState, String> {
    let bank = parse_bank_code(&bank_code)?;
    let label = bank_window_label(bank);
    let window = app
        .get_webview_window(&label)
        .ok_or_else(|| "Окно банка не открыто".to_owned())?;

    let visible = window.is_visible().unwrap_or(false);
    if visible {
        let _ = window.hide();
    } else {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }

    let mut guard = state.banks.slots.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(slot) = guard.get_mut(&bank) {
        slot.window_visible = !visible;
    }
    drop(guard);
    Ok(state.banks.dashboard_state(Some(&app), &state.db))
}

#[tauri::command]
pub fn bank_toggle_blur(
    app: AppHandle,
    state: State<'_, AppState>,
    bank_code: String,
    enabled: bool,
) -> Result<BanksDashboardState, String> {
    let bank = parse_bank_code(&bank_code)?;
    let label = bank_window_label(bank);
    if let Some(window) = app.get_webview_window(&label) {
        let flag = if enabled { "true" } else { "false" };
        let _ = window.eval(format!(
            "if (window.__didonateSetBlur) window.__didonateSetBlur({flag});"
        ));
    }

    let mut guard = state.banks.slots.lock().unwrap_or_else(|e| e.into_inner());
    let slot = guard
        .entry(bank)
        .or_insert_with(|| BankSlot::new(state.dev_mode));
    slot.blur_enabled = enabled;
    drop(guard);
    Ok(state.banks.dashboard_state(Some(&app), &state.db))
}

#[tauri::command]
pub fn bank_toggle_devtools(
    app: AppHandle,
    state: State<'_, AppState>,
    bank_code: String,
) -> Result<BanksDashboardState, String> {
    let bank = parse_bank_code(&bank_code)?;
    let label = bank_window_label(bank);
    let window = app
        .get_webview_window(&label)
        .ok_or_else(|| "Окно банка не открыто".to_owned())?;

    if window.is_devtools_open() {
        window.close_devtools();
    } else {
        let _ = window.show();
        let _ = window.unminimize();
        window.open_devtools();
    }

    Ok(state.banks.dashboard_state(Some(&app), &state.db))
}

#[tauri::command]
pub fn bank_complete_baseline(
    app: AppHandle,
    state: State<'_, AppState>,
    bank_code: String,
) -> Result<BanksDashboardState, String> {
    let bank = parse_bank_code(&bank_code)?;
    state.banks.complete_baseline(bank);
    Ok(state.banks.dashboard_state(Some(&app), &state.db))
}

#[tauri::command]
pub fn bank_close_and_clear(
    app: AppHandle,
    state: State<'_, AppState>,
    bank_code: String,
    clear_profile: bool,
) -> Result<BanksDashboardState, String> {
    let bank = parse_bank_code(&bank_code)?;
    let label = bank_window_label(bank);
    if let Some(window) = app.get_webview_window(&label) {
        let _ = window.close();
    }
    if clear_profile {
        let dir = bank_profile_dir(bank)?;
        if dir.exists() {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    let mut guard = state.banks.slots.lock().unwrap_or_else(|e| e.into_inner());
    let slot = guard
        .entry(bank)
        .or_insert_with(|| BankSlot::new(state.dev_mode));
    slot.state = BankSessionState::Disconnected;
    slot.window_visible = false;
    slot.last_error = None;
    drop(guard);
    Ok(state.banks.dashboard_state(Some(&app), &state.db))
}

#[tauri::command]
pub fn bank_set_filter(
    app: AppHandle,
    state: State<'_, AppState>,
    filter: FilterSettings,
) -> Result<BanksDashboardState, String> {
    state.banks.set_filter(&state.db, filter)?;
    Ok(state.banks.dashboard_state(Some(&app), &state.db))
}

#[tauri::command]
pub fn bank_ingest_transactions(
    state: State<'_, AppState>,
    bank_code: String,
    transactions: Vec<RawBankTransaction>,
    is_baseline: bool,
) -> Result<IngestSummary, String> {
    let bank = parse_bank_code(&bank_code)?;
    let prefix = comment_prefix_for(&state);
    state.banks.ingest_transactions_inner(
        &state.db,
        &state.alert_queue,
        Some(&state.forwarder),
        bank,
        &transactions,
        is_baseline,
        Some(&prefix),
    )
}

#[tauri::command]
pub fn bank_ingest_payload(
    state: State<'_, AppState>,
    bank_code: String,
    raw_json: String,
    is_baseline: bool,
) -> Result<IngestSummary, String> {
    let bank = parse_bank_code(&bank_code)?;
    let txs = parse_json_payload(bank, &raw_json);
    let prefix = comment_prefix_for(&state);
    state.banks.ingest_transactions_inner(
        &state.db,
        &state.alert_queue,
        Some(&state.forwarder),
        bank,
        &txs,
        is_baseline,
        Some(&prefix),
    )
}

#[tauri::command]
pub fn bank_ingest_dom(
    state: State<'_, AppState>,
    bank_code: String,
    candidates: Vec<DomCandidate>,
    is_baseline: bool,
) -> Result<IngestSummary, String> {
    let bank = parse_bank_code(&bank_code)?;
    let prefix = comment_prefix_for(&state);
    let mut txs = parse_generic_dom(&candidates, &prefix);
    for tx in &mut txs {
        tx.bank_code = bank;
    }
    state.banks.ingest_transactions_inner(
        &state.db,
        &state.alert_queue,
        Some(&state.forwarder),
        bank,
        &txs,
        is_baseline,
        Some(&prefix),
    )
}

#[tauri::command]
pub fn bank_report_session_expired(
    state: State<'_, AppState>,
    bank_code: String,
    reason: Option<String>,
) -> Result<(), String> {
    let bank = parse_bank_code(&bank_code)?;
    state.banks.report_session_expired(bank, reason);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::broadcast;

    #[test]
    fn ingest_baseline_then_monitoring_deduplicates_and_queues() {
        let path = std::env::temp_dir().join(format!("didonate-bank-mgr-{}.db", Uuid::new_v4()));
        let key = "55".repeat(32);
        let db = LocalDb::open(&path, &key).unwrap();
        let manager = BankManager::new(&db, false);
        let (sender, _) = broadcast::channel(8);
        let queue = AlertQueue::new(sender, None, None);

        let old_tx = RawBankTransaction {
            bank_code: BankCode::Tbank,
            external_tx_id: Some("op-old-1".to_owned()),
            amount_minor: 50_000,
            currency: "RUB".to_owned(),
            raw_comment: "Благотворительный донат [Подарок] от Old - Старый".to_owned(),
            sender_hint: None,
            occurred_at_unix: 1_765_900_000,
        };
        let baseline = manager
            .ingest_transactions_inner(
                &db,
                &queue,
                None,
                BankCode::Tbank,
                std::slice::from_ref(&old_tx),
                true,
                None,
            )
            .unwrap();
        assert_eq!(baseline.baseline_marked, 1);
        assert_eq!(baseline.alerts_queued, 0);
        assert_eq!(queue.status().pending.len(), 0);

        let new_tx = RawBankTransaction {
            bank_code: BankCode::Tbank,
            external_tx_id: Some("op-new-2".to_owned()),
            amount_minor: 100_000,
            currency: "RUB".to_owned(),
            raw_comment: "Благотворительный донат [Подарок] от NewFan - Топ".to_owned(),
            sender_hint: None,
            occurred_at_unix: 1_765_900_120,
        };
        let personal_tx = RawBankTransaction {
            bank_code: BankCode::Tbank,
            external_tx_id: Some("op-personal-3".to_owned()),
            amount_minor: 30_000,
            currency: "RUB".to_owned(),
            raw_comment: "Возврат долга".to_owned(),
            sender_hint: None,
            occurred_at_unix: 1_765_900_130,
        };

        let first_pass = manager
            .ingest_transactions_inner(
                &db,
                &queue,
                None,
                BankCode::Tbank,
                &[old_tx, new_tx.clone(), personal_tx],
                false,
                None,
            )
            .unwrap();
        assert_eq!(first_pass.alerts_queued, 1);
        assert_eq!(queue.status().pending.len(), 1);

        let second_pass = manager
            .ingest_transactions_inner(&db, &queue, None, BankCode::Tbank, &[new_tx], false, None)
            .unwrap();
        assert_eq!(second_pass.alerts_queued, 0);
        assert_eq!(second_pass.duplicates_skipped, 1);
        assert_eq!(db.list_donations(10).unwrap().len(), 1);

        drop(db);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("db-wal"));
        let _ = std::fs::remove_file(path.with_extension("db-shm"));
    }

    #[test]
    fn dev_mode_disables_default_blur() {
        let path = std::env::temp_dir().join(format!("didonate-bank-dev-{}.db", Uuid::new_v4()));
        let key = "66".repeat(32);
        let db = LocalDb::open(&path, &key).unwrap();
        let manager = BankManager::new(&db, true);
        let state = manager.dashboard_state(None, &db);
        assert!(state.banks.iter().all(|bank| !bank.blur_enabled));

        drop(db);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("db-wal"));
        let _ = std::fs::remove_file(path.with_extension("db-shm"));
    }
}
