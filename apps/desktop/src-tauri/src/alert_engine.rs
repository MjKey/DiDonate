use std::collections::VecDeque;
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::Utc;
use donate_core::BankCode;
use integrations::NormalizedDonation;
use serde::{Deserialize, Serialize};
use tauri::State;
use tokio::sync::{broadcast, mpsc};
use tokio::time::interval;
use uuid::Uuid;

use crate::local_db::{LocalDb, StoredDonation};
use crate::tts::TtsRuntime;
use crate::widgets::{self, AlertVariationConfig};
use crate::AppState;

pub const DEFAULT_ALERT_DURATION: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AlertQueueAction {
    Skip,
    Pause,
    Resume,
    TogglePause,
    Clear,
    Retry { id: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueuedAlert {
    pub id: String,
    pub donation: NormalizedDonation,
    pub created_at: String,
    pub attempts: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct AlertQueueState {
    pub paused: bool,
    pub current: Option<QueuedAlert>,
    pub pending: Vec<QueuedAlert>,
    pub duration_ms: u64,
}

struct QueueInner {
    paused: bool,
    current: Option<QueuedAlert>,
    current_started_at: Option<Instant>,
    current_duration: Duration,
    seen_any_in_session: bool,
    pending: VecDeque<QueuedAlert>,
}

#[derive(Clone)]
pub struct AlertQueue {
    sender: mpsc::UnboundedSender<AlertQueueAction>,
    receiver: Arc<Mutex<Option<mpsc::UnboundedReceiver<AlertQueueAction>>>>,
    inner: Arc<Mutex<QueueInner>>,
    obs_sender: broadcast::Sender<String>,
    db: Option<Arc<LocalDb>>,
    tts: Option<Arc<TtsRuntime>>,
    alert_duration: Duration,
    allow_variation_duration: bool,
}

impl AlertQueue {
    pub fn new(
        obs_sender: broadcast::Sender<String>,
        db: Option<Arc<LocalDb>>,
        tts: Option<Arc<TtsRuntime>>,
    ) -> Self {
        Self::create(obs_sender, db, tts, DEFAULT_ALERT_DURATION, true)
    }

    pub fn with_duration(
        obs_sender: broadcast::Sender<String>,
        db: Option<Arc<LocalDb>>,
        alert_duration: Duration,
    ) -> Self {
        Self::create(obs_sender, db, None, alert_duration, false)
    }

    fn create(
        obs_sender: broadcast::Sender<String>,
        db: Option<Arc<LocalDb>>,
        tts: Option<Arc<TtsRuntime>>,
        alert_duration: Duration,
        allow_variation_duration: bool,
    ) -> Self {
        let (sender, receiver) = mpsc::unbounded_channel();
        let inner = Arc::new(Mutex::new(QueueInner {
            paused: false,
            current: None,
            current_started_at: None,
            current_duration: alert_duration,
            seen_any_in_session: false,
            pending: VecDeque::new(),
        }));
        Self {
            sender,
            receiver: Arc::new(Mutex::new(Some(receiver))),
            inner,
            obs_sender,
            db,
            tts,
            alert_duration,
            allow_variation_duration,
        }
    }

    pub fn start(&self) {
        let Some(receiver) = self
            .receiver
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        else {
            return;
        };
        let inner = self.inner.clone();
        let obs_sender = self.obs_sender.clone();
        let db = self.db.clone();
        let tts = self.tts.clone();
        let alert_duration = self.alert_duration;
        let allow_var = self.allow_variation_duration;
        tauri::async_runtime::spawn(Self::run_loop(
            inner,
            receiver,
            obs_sender,
            db,
            tts,
            alert_duration,
            allow_var,
        ));
    }

    #[cfg(test)]
    fn start_for_test(&self) {
        let Some(receiver) = self
            .receiver
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        else {
            return;
        };
        let inner = self.inner.clone();
        let obs_sender = self.obs_sender.clone();
        let db = self.db.clone();
        let tts = self.tts.clone();
        let alert_duration = self.alert_duration;
        let allow_var = self.allow_variation_duration;
        tokio::spawn(Self::run_loop(
            inner,
            receiver,
            obs_sender,
            db,
            tts,
            alert_duration,
            allow_var,
        ));
    }

    pub fn push(&self, donation: NormalizedDonation) {
        let alert = QueuedAlert {
            id: Uuid::new_v4().to_string(),
            donation,
            created_at: Utc::now().to_rfc3339(),
            attempts: 0,
        };
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.pending.push_back(alert);
    }

    pub fn action(&self, action: AlertQueueAction) -> Result<(), String> {
        self.sender
            .send(action)
            .map_err(|_| "Alert queue closed".to_owned())
    }

    pub fn toggle_pause(&self) -> bool {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.paused = !guard.paused;
        guard.paused
    }

    pub fn is_paused(&self) -> bool {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).paused
    }

    pub fn status(&self) -> AlertQueueState {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        AlertQueueState {
            paused: guard.paused,
            current: guard.current.clone(),
            pending: guard.pending.iter().cloned().collect(),
            duration_ms: guard.current_duration.as_millis() as u64,
        }
    }

    async fn run_loop(
        inner: Arc<Mutex<QueueInner>>,
        mut receiver: mpsc::UnboundedReceiver<AlertQueueAction>,
        obs_sender: broadcast::Sender<String>,
        db: Option<Arc<LocalDb>>,
        tts: Option<Arc<TtsRuntime>>,
        alert_duration: Duration,
        allow_var_duration: bool,
    ) {
        let mut tick = interval(Duration::from_millis(100));
        loop {
            tokio::select! {
                action = receiver.recv() => {
                    match action {
                        Some(action) => Self::handle_action(
                            &inner,
                            action,
                            &obs_sender,
                            db.as_deref(),
                            tts.as_deref(),
                            alert_duration,
                            allow_var_duration,
                        ),
                        None => break,
                    }
                }
                _ = tick.tick() => {
                    Self::tick_queue(
                        &inner,
                        &obs_sender,
                        db.as_deref(),
                        tts.as_deref(),
                        alert_duration,
                        allow_var_duration,
                    );
                }
            }
        }
    }

    fn handle_action(
        inner: &Arc<Mutex<QueueInner>>,
        action: AlertQueueAction,
        obs_sender: &broadcast::Sender<String>,
        db: Option<&LocalDb>,
        tts: Option<&TtsRuntime>,
        alert_duration: Duration,
        allow_var_duration: bool,
    ) {
        match action {
            AlertQueueAction::Skip => {
                let skipped = {
                    let mut guard = inner.lock().unwrap_or_else(|e| e.into_inner());
                    guard.current_started_at = None;
                    guard.current.take()
                };
                if let Some(alert) = skipped {
                    if let Some(db) = db {
                        let _ = db.update_donation_alert_status(&alert.donation.id, "skipped");
                    }
                    if let Some(tts) = tts {
                        tts.stop();
                    }
                    let payload = serde_json::json!({ "type": "skip" });
                    let _ = obs_sender.send(payload.to_string());
                }
            }
            AlertQueueAction::Pause => {
                inner.lock().unwrap_or_else(|e| e.into_inner()).paused = true;
            }
            AlertQueueAction::Resume => {
                inner.lock().unwrap_or_else(|e| e.into_inner()).paused = false;
            }
            AlertQueueAction::TogglePause => {
                let mut guard = inner.lock().unwrap_or_else(|e| e.into_inner());
                guard.paused = !guard.paused;
            }
            AlertQueueAction::Clear => {
                inner
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .pending
                    .clear();
            }
            AlertQueueAction::Retry { id } => {
                let retried = {
                    let mut guard = inner.lock().unwrap_or_else(|e| e.into_inner());
                    if guard.current.as_ref().is_some_and(|c| c.id == id) {
                        if let Some(current) = guard.current.as_mut() {
                            current.attempts += 1;
                        }
                        guard.current_started_at = Some(Instant::now());
                        guard.current.clone()
                    } else {
                        None
                    }
                };
                if let Some(alert) = retried {
                    let variation = Self::pick_variation(&alert, db, false);
                    let dur =
                        Self::effective_duration(&variation, alert_duration, allow_var_duration);
                    Self::broadcast_alert(&alert, &variation, obs_sender, dur);
                    if let Some(tts) = tts {
                        tts.speak_if_eligible(
                            alert.donation.amount_minor,
                            alert.donation.donor_name.as_deref(),
                            alert.donation.message.as_deref(),
                        );
                    }
                }
            }
        }
    }

    fn tick_queue(
        inner: &Arc<Mutex<QueueInner>>,
        obs_sender: &broadcast::Sender<String>,
        db: Option<&LocalDb>,
        tts: Option<&TtsRuntime>,
        alert_duration: Duration,
        allow_var_duration: bool,
    ) {
        let finished = {
            let mut guard = inner.lock().unwrap_or_else(|e| e.into_inner());
            let dur = guard.current_duration;
            let expired = guard
                .current_started_at
                .is_some_and(|started| started.elapsed() >= dur);
            if expired {
                guard.current_started_at = None;
                guard.current.take()
            } else {
                None
            }
        };
        if let Some(done) = finished {
            if let Some(db) = db {
                let _ = db.update_donation_alert_status(&done.donation.id, "shown");
            }
        }

        let next = {
            let mut guard = inner.lock().unwrap_or_else(|e| e.into_inner());
            if !guard.paused && guard.current.is_none() {
                if let Some(alert) = guard.pending.pop_front() {
                    let is_first = !guard.seen_any_in_session;
                    guard.seen_any_in_session = true;
                    guard.current = Some(alert.clone());
                    guard.current_started_at = Some(Instant::now());
                    Some((alert, is_first))
                } else {
                    None
                }
            } else {
                None
            }
        };
        if let Some((alert, is_first)) = next {
            let variation = Self::pick_variation(&alert, db, is_first);
            let dur = Self::effective_duration(&variation, alert_duration, allow_var_duration);
            {
                let mut guard = inner.lock().unwrap_or_else(|e| e.into_inner());
                guard.current_duration = dur;
            }
            if let Some(db) = db {
                let _ = db.update_donation_alert_status(&alert.donation.id, "showing");
                let _ = widgets::export_stream_labels(db);
                widgets::broadcast_goal_and_stats(db, obs_sender);
            }
            Self::broadcast_alert(&alert, &variation, obs_sender, dur);
            if let Some(tts) = tts {
                tts.speak_if_eligible(
                    alert.donation.amount_minor,
                    alert.donation.donor_name.as_deref(),
                    alert.donation.message.as_deref(),
                );
            }
        }
    }

    fn pick_variation(
        alert: &QueuedAlert,
        db: Option<&LocalDb>,
        is_first: bool,
    ) -> AlertVariationConfig {
        let Some(db) = db else {
            return AlertVariationConfig::default();
        };
        let records = db.list_alert_variations().unwrap_or_default();
        if records.is_empty() {
            return AlertVariationConfig::default();
        }
        widgets::select_variation(
            &records,
            alert.donation.amount_minor,
            alert.donation.bank_code.as_str(),
            is_first,
        )
    }

    fn effective_duration(
        variation: &AlertVariationConfig,
        fallback: Duration,
        allow_variation_duration: bool,
    ) -> Duration {
        if allow_variation_duration && variation.duration_ms >= 2000 {
            Duration::from_millis(variation.duration_ms.clamp(2000, 30_000))
        } else {
            fallback
        }
    }

    fn broadcast_alert(
        alert: &QueuedAlert,
        variation: &AlertVariationConfig,
        obs_sender: &broadcast::Sender<String>,
        alert_duration: Duration,
    ) {
        let donor = alert.donation.donor_name.as_deref().unwrap_or("Аноним");
        let amount_formatted = format_amount(alert.donation.amount_minor, &alert.donation.currency);
        let message = alert.donation.message.as_deref().unwrap_or("");
        let rendered_custom_html = variation
            .custom_html
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|tpl| {
                widgets::render_custom_template(
                    tpl,
                    donor,
                    &format!("{}", alert.donation.amount_minor / 100),
                    &alert.donation.currency,
                    message,
                    alert.donation.bank_code.as_str(),
                )
            });

        let payload = serde_json::json!({
            "type": "donation",
            "payload": {
                "id": alert.donation.id,
                "donor_name": donor,
                "amount_formatted": amount_formatted,
                "message": message,
                "duration_ms": alert_duration.as_millis() as u64,
                "variation": variation,
                "rendered_custom_html": rendered_custom_html,
            }
        });
        let _ = obs_sender.send(payload.to_string());
    }
}

fn format_amount(minor: i64, currency: &str) -> String {
    let major = minor / 100;
    let minor_part = (minor % 100).abs();
    if minor_part == 0 {
        format!("{major} {currency}")
    } else {
        format!("{major}.{minor_part:02} {currency}")
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TestDonationInput {
    pub donor_name: Option<String>,
    pub amount_minor: i64,
    pub currency: Option<String>,
    pub message: Option<String>,
    pub bank_code: Option<String>,
}

#[tauri::command]
pub fn alert_queue_status(state: State<'_, AppState>) -> AlertQueueState {
    state.alert_queue.status()
}

#[tauri::command]
pub fn alert_queue_action(
    state: State<'_, AppState>,
    action: AlertQueueAction,
) -> Result<(), String> {
    state.alert_queue.action(action)
}

#[tauri::command]
pub async fn alert_test_donation(
    state: State<'_, AppState>,
    input: TestDonationInput,
) -> Result<StoredDonation, String> {
    let id = Uuid::new_v4().to_string();
    let dedup_key = format!("test-{id}");
    let bank_code = input
        .bank_code
        .as_deref()
        .and_then(|c| BankCode::from_str(c).ok())
        .unwrap_or(BankCode::Tbank);
    let amount_minor = input.amount_minor.max(1);
    let currency = input
        .currency
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("RUB")
        .to_owned();
    let donor_name = input
        .donor_name
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    let message = input
        .message
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    let now = Utc::now().to_rfc3339();

    let stored = StoredDonation {
        id: id.clone(),
        dedup_key: dedup_key.clone(),
        bank_code: bank_code.as_str().to_owned(),
        amount_minor,
        currency: currency.clone(),
        donor_name: donor_name.clone(),
        message: message.clone(),
        raw_comment: String::new(),
        is_anonymous: donor_name.is_none(),
        is_test: true,
        moderation_status: "approved".to_owned(),
        alert_status: "queued".to_owned(),
        received_at: now.clone(),
        created_at: now.clone(),
    };
    state.db.insert_donation(&stored)?;

    let donation = NormalizedDonation {
        id,
        dedup_key,
        bank_code,
        amount_minor,
        currency,
        donor_name,
        message,
        received_at_iso: now,
    };
    state.alert_queue.push(donation);
    Ok(stored)
}

#[tauri::command]
pub fn donations_list(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<StoredDonation>, String> {
    state.db.list_donations(limit.unwrap_or(50))
}

#[tauri::command]
pub fn alert_replay_donation(
    state: State<'_, AppState>,
    donation_id: String,
) -> Result<(), String> {
    let stored = state
        .db
        .get_donation(&donation_id)?
        .ok_or_else(|| "Донат не найден".to_owned())?;
    state
        .db
        .update_donation_alert_status(&stored.id, "queued")?;

    let donation = NormalizedDonation {
        id: stored.id,
        dedup_key: stored.dedup_key,
        bank_code: BankCode::from_str(&stored.bank_code).unwrap_or(BankCode::Custom),
        amount_minor: stored.amount_minor,
        currency: stored.currency,
        donor_name: stored.donor_name,
        message: stored.message,
        received_at_iso: stored.received_at,
    };
    state.alert_queue.push(donation);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::broadcast;

    fn sample_donation(id: &str, donor: &str) -> NormalizedDonation {
        NormalizedDonation {
            id: id.to_owned(),
            dedup_key: format!("test-{id}"),
            bank_code: BankCode::Tbank,
            amount_minor: 50_000,
            currency: "RUB".to_owned(),
            donor_name: Some(donor.to_owned()),
            message: Some("Hello".to_owned()),
            received_at_iso: Utc::now().to_rfc3339(),
        }
    }

    #[tokio::test]
    async fn queue_fifo_auto_advance_and_skip() {
        let (sender, mut receiver) = broadcast::channel(16);
        let queue = AlertQueue::with_duration(sender, None, Duration::from_millis(120));
        queue.start_for_test();

        queue.push(sample_donation("1", "First"));
        queue.push(sample_donation("2", "Second"));

        let first_msg = tokio::time::timeout(Duration::from_secs(1), receiver.recv())
            .await
            .unwrap()
            .unwrap();
        let first_json: serde_json::Value = serde_json::from_str(&first_msg).unwrap();
        assert_eq!(first_json["type"], "donation");
        assert_eq!(first_json["payload"]["donor_name"], "First");

        let second_msg = tokio::time::timeout(Duration::from_secs(1), receiver.recv())
            .await
            .unwrap()
            .unwrap();
        let second_json: serde_json::Value = serde_json::from_str(&second_msg).unwrap();
        assert_eq!(second_json["type"], "donation");
        assert_eq!(second_json["payload"]["donor_name"], "Second");

        queue.action(AlertQueueAction::Skip).unwrap();
        let skip_msg = tokio::time::timeout(Duration::from_secs(1), receiver.recv())
            .await
            .unwrap()
            .unwrap();
        let skip_json: serde_json::Value = serde_json::from_str(&skip_msg).unwrap();
        assert_eq!(skip_json["type"], "skip");

        tokio::time::sleep(Duration::from_millis(120)).await;
        assert!(queue.status().current.is_none());
    }

    #[tokio::test]
    async fn queue_pause_and_resume() {
        let (sender, mut receiver) = broadcast::channel(8);
        let queue = AlertQueue::with_duration(sender, None, Duration::from_millis(500));
        queue.start_for_test();

        queue.action(AlertQueueAction::Pause).unwrap();
        tokio::time::sleep(Duration::from_millis(120)).await;
        assert!(queue.is_paused());

        queue.push(sample_donation("1", "PausedDonor"));
        tokio::time::sleep(Duration::from_millis(150)).await;
        assert!(queue.status().current.is_none());
        assert_eq!(queue.status().pending.len(), 1);
        assert!(receiver.try_recv().is_err());

        queue.action(AlertQueueAction::Resume).unwrap();
        let msg = tokio::time::timeout(Duration::from_secs(1), receiver.recv())
            .await
            .unwrap()
            .unwrap();
        let json: serde_json::Value = serde_json::from_str(&msg).unwrap();
        assert_eq!(json["payload"]["donor_name"], "PausedDonor");
    }
}
