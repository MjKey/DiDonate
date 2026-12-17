use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use donate_core::BankCode;
use integrations::{
    next_retry_delay_secs, DonationAlertsConfig, DonationAlertsForwarder, DonationForwarder,
    ForwardError, ForwardResult, NormalizedDonation, TwitchChatConfig, TwitchChatForwarder,
    WebhookConfig, WebhookForwarder,
};
use serde::Serialize;
use tauri::State;
use tokio::sync::Notify;
use tokio::time::interval;
use uuid::Uuid;

use crate::local_db::{ForwardDeliveryRecord, IntegrationRecord, LocalDb, StoredDonation};
use crate::secrets;
use crate::AppState;

#[derive(Debug, Clone, Serialize)]
pub struct DonationAlertsView {
    pub enabled: bool,
    pub has_token: bool,
    pub config: DonationAlertsConfig,
}

#[derive(Debug, Clone, Serialize)]
pub struct WebhookView {
    pub enabled: bool,
    pub has_secret: bool,
    pub url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TwitchChatView {
    pub enabled: bool,
    pub has_token: bool,
    pub config: TwitchChatConfig,
}

#[derive(Debug, Clone, Serialize)]
pub struct IntegrationsDashboardState {
    pub donationalerts: DonationAlertsView,
    pub webhook: WebhookView,
    pub twitch_chat: TwitchChatView,
    pub deliveries: Vec<ForwardDeliveryRecord>,
}

#[derive(Clone, Default)]
pub struct ForwarderRuntime {
    notify: Arc<Notify>,
}

impl ForwarderRuntime {
    pub fn start(&self, db: Arc<LocalDb>) {
        let notify = self.notify.clone();
        tauri::async_runtime::spawn(async move {
            let mut tick = interval(Duration::from_secs(3));
            loop {
                tokio::select! {
                    _ = notify.notified() => {}
                    _ = tick.tick() => {}
                }
                process_due_deliveries(&db).await;
            }
        });
    }

    pub fn enqueue_donation(&self, db: &LocalDb, donation_id: &str) {
        let _ = db.enqueue_forward_deliveries(donation_id);
        self.notify.notify_one();
    }
}

async fn process_due_deliveries(db: &LocalDb) {
    let now = Utc::now().to_rfc3339();
    let due = match db.list_due_forward_deliveries(&now) {
        Ok(list) => list,
        Err(_) => return,
    };
    if due.is_empty() {
        return;
    }
    let integrations = db.list_integrations().unwrap_or_default();

    for delivery in due {
        let Some(intg) = integrations
            .iter()
            .find(|i| i.id == delivery.integration_id)
        else {
            let _ = db.mark_delivery_failed(
                &delivery.id,
                delivery.attempts + 1,
                "Missing integration",
                None,
                true,
            );
            continue;
        };
        let Ok(Some(stored)) = db.get_donation(&delivery.donation_id) else {
            let _ = db.mark_delivery_failed(
                &delivery.id,
                delivery.attempts + 1,
                "Missing donation",
                None,
                true,
            );
            continue;
        };
        let normalized = stored_to_normalized(&stored);
        match dispatch_forward(intg, &normalized).await {
            Ok(_) => {
                let _ = db.mark_delivery_delivered(&delivery.id, &Utc::now().to_rfc3339());
            }
            Err(err) => {
                let next_attempts = delivery.attempts + 1;
                let final_failed = next_attempts >= 5 || matches!(err, ForwardError::NotConfigured);
                let next_retry = if final_failed {
                    None
                } else {
                    let secs = next_retry_delay_secs(next_attempts as u32);
                    Some((Utc::now() + chrono::Duration::seconds(secs)).to_rfc3339())
                };
                let _ = db.mark_delivery_failed(
                    &delivery.id,
                    next_attempts,
                    &err.to_string(),
                    next_retry.as_deref(),
                    final_failed,
                );
            }
        }
    }
}

fn stored_to_normalized(stored: &StoredDonation) -> NormalizedDonation {
    NormalizedDonation {
        id: stored.id.clone(),
        dedup_key: stored.dedup_key.clone(),
        bank_code: BankCode::from_str(&stored.bank_code).unwrap_or(BankCode::Custom),
        amount_minor: stored.amount_minor,
        currency: stored.currency.clone(),
        donor_name: stored.donor_name.clone(),
        message: stored.message.clone(),
        received_at_iso: stored.received_at.clone(),
    }
}

async fn dispatch_forward(
    intg: &IntegrationRecord,
    donation: &NormalizedDonation,
) -> Result<ForwardResult, ForwardError> {
    match intg.provider.as_str() {
        "donationalerts" => {
            let cfg: DonationAlertsConfig =
                serde_json::from_str(&intg.config_json).unwrap_or_default();
            let token = secrets::get_secret(secrets::SECRET_DA_TOKEN)
                .ok()
                .flatten()
                .unwrap_or_default();
            let fwd = DonationAlertsForwarder::new(cfg, token)?;
            fwd.forward(donation).await
        }
        "webhook" => {
            let mut cfg: WebhookConfig =
                serde_json::from_str(&intg.config_json).unwrap_or_default();
            cfg.secret = secrets::get_secret(secrets::SECRET_WEBHOOK_SECRET)
                .ok()
                .flatten()
                .filter(|s| !s.trim().is_empty());
            let fwd = WebhookForwarder::new(cfg)?;
            fwd.forward(donation).await
        }
        "twitch_chat" => {
            let cfg: TwitchChatConfig = serde_json::from_str(&intg.config_json).unwrap_or_default();
            let token = secrets::get_secret(secrets::SECRET_TWITCH_CHAT_TOKEN)
                .ok()
                .flatten()
                .unwrap_or_default();
            let fwd = TwitchChatForwarder::new(cfg, token)?;
            fwd.forward(donation).await
        }
        _ => Err(ForwardError::NotConfigured),
    }
}

fn build_dashboard_state(db: &LocalDb) -> Result<IntegrationsDashboardState, String> {
    let list = db.list_integrations()?;

    let da_rec = list.iter().find(|i| i.provider == "donationalerts");
    let da_cfg: DonationAlertsConfig = da_rec
        .and_then(|r| serde_json::from_str(&r.config_json).ok())
        .unwrap_or_default();
    let da_has_token = secrets::get_secret(secrets::SECRET_DA_TOKEN)
        .ok()
        .flatten()
        .is_some_and(|s| !s.trim().is_empty());

    let wh_rec = list.iter().find(|i| i.provider == "webhook");
    let wh_cfg: WebhookConfig = wh_rec
        .and_then(|r| serde_json::from_str(&r.config_json).ok())
        .unwrap_or_default();
    let wh_has_secret = secrets::get_secret(secrets::SECRET_WEBHOOK_SECRET)
        .ok()
        .flatten()
        .is_some_and(|s| !s.trim().is_empty());

    let tc_rec = list.iter().find(|i| i.provider == "twitch_chat");
    let tc_cfg: TwitchChatConfig = tc_rec
        .and_then(|r| serde_json::from_str(&r.config_json).ok())
        .unwrap_or_default();
    let tc_has_token = secrets::get_secret(secrets::SECRET_TWITCH_CHAT_TOKEN)
        .ok()
        .flatten()
        .is_some_and(|s| !s.trim().is_empty());

    Ok(IntegrationsDashboardState {
        donationalerts: DonationAlertsView {
            enabled: da_rec.is_some_and(|r| r.is_enabled),
            has_token: da_has_token,
            config: da_cfg,
        },
        webhook: WebhookView {
            enabled: wh_rec.is_some_and(|r| r.is_enabled),
            has_secret: wh_has_secret,
            url: wh_cfg.url,
        },
        twitch_chat: TwitchChatView {
            enabled: tc_rec.is_some_and(|r| r.is_enabled),
            has_token: tc_has_token,
            config: tc_cfg,
        },
        deliveries: db.list_recent_deliveries(25)?,
    })
}

#[tauri::command]
pub fn integrations_get_state(
    state: State<'_, AppState>,
) -> Result<IntegrationsDashboardState, String> {
    build_dashboard_state(&state.db)
}

#[tauri::command]
pub fn integration_save_donationalerts(
    state: State<'_, AppState>,
    enabled: bool,
    config: DonationAlertsConfig,
    access_token: Option<String>,
) -> Result<IntegrationsDashboardState, String> {
    if let Some(tok) = access_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        secrets::set_secret(secrets::SECRET_DA_TOKEN, tok)?;
    }
    let rec = IntegrationRecord {
        id: "donationalerts".to_owned(),
        provider: "donationalerts".to_owned(),
        is_enabled: enabled,
        config_json: serde_json::to_string(&config).map_err(|e| e.to_string())?,
        secret_ref: Some(secrets::SECRET_DA_TOKEN.to_owned()),
        updated_at: Utc::now().to_rfc3339(),
    };
    state.db.upsert_integration(&rec)?;
    build_dashboard_state(&state.db)
}

#[tauri::command]
pub fn integration_save_webhook(
    state: State<'_, AppState>,
    enabled: bool,
    url: String,
    secret: Option<String>,
) -> Result<IntegrationsDashboardState, String> {
    if let Some(sec) = secret.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        secrets::set_secret(secrets::SECRET_WEBHOOK_SECRET, sec)?;
    }
    let cfg = WebhookConfig {
        url: url.trim().to_owned(),
        secret: None,
    };
    let rec = IntegrationRecord {
        id: "webhook".to_owned(),
        provider: "webhook".to_owned(),
        is_enabled: enabled,
        config_json: serde_json::to_string(&cfg).map_err(|e| e.to_string())?,
        secret_ref: Some(secrets::SECRET_WEBHOOK_SECRET.to_owned()),
        updated_at: Utc::now().to_rfc3339(),
    };
    state.db.upsert_integration(&rec)?;
    build_dashboard_state(&state.db)
}

#[tauri::command]
pub fn integration_save_twitch_chat(
    state: State<'_, AppState>,
    enabled: bool,
    config: TwitchChatConfig,
    access_token: Option<String>,
) -> Result<IntegrationsDashboardState, String> {
    if let Some(tok) = access_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        secrets::set_secret(secrets::SECRET_TWITCH_CHAT_TOKEN, tok)?;
    }
    let rec = IntegrationRecord {
        id: "twitch_chat".to_owned(),
        provider: "twitch_chat".to_owned(),
        is_enabled: enabled,
        config_json: serde_json::to_string(&config).map_err(|e| e.to_string())?,
        secret_ref: Some(secrets::SECRET_TWITCH_CHAT_TOKEN.to_owned()),
        updated_at: Utc::now().to_rfc3339(),
    };
    state.db.upsert_integration(&rec)?;
    build_dashboard_state(&state.db)
}

#[tauri::command]
pub async fn integration_test_forward(
    state: State<'_, AppState>,
    provider: String,
) -> Result<ForwardResult, String> {
    let list = state.db.list_integrations()?;
    let intg = list
        .into_iter()
        .find(|i| i.provider == provider)
        .ok_or_else(|| "Сначала сохраните настройки интеграции".to_owned())?;
    let sample = NormalizedDonation {
        id: Uuid::new_v4().to_string(),
        dedup_key: format!("test-fwd-{}", Uuid::new_v4()),
        bank_code: BankCode::Tbank,
        amount_minor: 50_000,
        currency: "RUB".to_owned(),
        donor_name: Some("DiDonateTest".to_owned()),
        message: Some("Тестовая отправка интеграции".to_owned()),
        received_at_iso: Utc::now().to_rfc3339(),
    };
    dispatch_forward(&intg, &sample)
        .await
        .map_err(|err| err.to_string())
}
