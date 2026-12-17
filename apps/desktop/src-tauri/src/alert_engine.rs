use std::str::FromStr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::Utc;
use donate_core::BankCode;
use integrations::NormalizedDonation;
use serde::{Deserialize, Serialize};
use tauri::State;
use tokio::sync::{broadcast, mpsc};
use tokio::time::interval;
use uuid::Uuid;

use crate::AppState;

const ALERT_QUEUE_CAPACITY: usize = 64;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AlertQueueAction {
    Skip,
    Pause,
    Resume,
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
}

#[derive(Clone)]
pub struct AlertQueue {
    sender: mpsc::UnboundedSender<AlertQueueAction>,
    state: Arc<Mutex<AlertQueueState>>,
    obs_sender: broadcast::Sender<String>,
}

impl AlertQueue {
    pub fn new(obs_sender: broadcast::Sender<String>) -> Self {
        let (sender, receiver) = mpsc::unbounded_channel();
        let state = Arc::new(Mutex::new(AlertQueueState {
            paused: false,
            current: None,
            pending: Vec::new(),
        }));
        let queue = Self {
            sender,
            state: state.clone(),
            obs_sender,
        };
        tokio::spawn(Self::run_loop(state, receiver, queue.obs_sender.clone()));
        queue
    }

    pub fn push(&self, donation: NormalizedDonation) {
        let alert = QueuedAlert {
            id: Uuid::new_v4().to_string(),
            donation,
            created_at: Utc::now().to_rfc3339(),
            attempts: 0,
        };
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.pending.push(alert);
    }

    pub fn action(&self, action: AlertQueueAction) -> Result<(), String> {
        self.sender
            .send(action)
            .map_err(|_| "Alert queue closed".to_owned())
    }

    pub fn status(&self) -> AlertQueueState {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    async fn run_loop(
        state: Arc<Mutex<AlertQueueState>>,
        mut receiver: mpsc::UnboundedReceiver<AlertQueueAction>,
        obs_sender: broadcast::Sender<String>,
    ) {
        let mut tick = interval(Duration::from_millis(500));
        loop {
            tokio::select! {
                action = receiver.recv() => {
                    if let Some(action) = action {
                        let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
                        Self::handle_action(&mut guard, action, &obs_sender);
                    }
                }
                _ = tick.tick() => {
                    let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
                    if !guard.paused && guard.current.is_none() {
                        if let Some(next) = guard.pending.pop() {
                            guard.current = Some(next.clone());
                            Self::broadcast_alert(&next, &obs_sender);
                        }
                    }
                }
            }
        }
    }

    fn handle_action(
        guard: &mut AlertQueueState,
        action: AlertQueueAction,
        obs_sender: &broadcast::Sender<String>,
    ) {
        match action {
            AlertQueueAction::Skip => {
                guard.current = None;
            }
            AlertQueueAction::Pause => {
                guard.paused = true;
            }
            AlertQueueAction::Resume => {
                guard.paused = false;
            }
            AlertQueueAction::Clear => {
                guard.pending.clear();
            }
            AlertQueueAction::Retry { id } => {
                if let Some(current) = guard.current.take() {
                    if current.id == id {
                        guard.current = Some(current.clone());
                        Self::broadcast_alert(&current, obs_sender);
                    }
                }
            }
        }
    }

    fn broadcast_alert(alert: &QueuedAlert, obs_sender: &broadcast::Sender<String>) {
        let payload = serde_json::json!({
            "type": "donation",
            "payload": {
                "donor_name": alert.donation.donor_name.as_ref().map(|s| s.as_str()).unwrap_or("Аноним"),
                "amount_formatted": format_amount(alert.donation.amount_minor, &alert.donation.currency),
                "message": alert.donation.message.as_ref().map(|s| s.as_str()).unwrap_or(""),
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
) -> Result<(), String> {
    let donation = NormalizedDonation {
        id: Uuid::new_v4().to_string(),
        dedup_key: format!("test-{}", Uuid::new_v4()),
        bank_code: input
            .bank_code
            .as_deref()
            .and_then(|c| BankCode::from_str(c).ok())
            .unwrap_or(BankCode::Tbank),
        amount_minor: input.amount_minor.max(1),
        currency: input.currency.unwrap_or_else(|| "RUB".to_owned()),
        donor_name: input.donor_name.filter(|s| !s.trim().is_empty()),
        message: input.message.filter(|s| !s.trim().is_empty()),
        received_at_iso: Utc::now().to_rfc3339(),
    };

    state.alert_queue.push(donation);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::broadcast;

    fn make_queue() -> AlertQueue {
        let (sender, _) = broadcast::channel(4);
        AlertQueue::new(sender)
    }

    #[tokio::test]
    async fn queue_push_and_skip() {
        let queue = make_queue();
        let donation = NormalizedDonation {
            id: "1".to_owned(),
            dedup_key: "test-1".to_owned(),
            bank_code: BankCode::Tbank,
            amount_minor: 1000,
            currency: "RUB".to_owned(),
            donor_name: Some("Test".to_owned()),
            message: None,
            received_at_iso: Utc::now().to_rfc3339(),
        };
        queue.push(donation);
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(queue.status().current.is_some());
        queue.action(AlertQueueAction::Skip).unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(queue.status().current.is_none());
    }
}