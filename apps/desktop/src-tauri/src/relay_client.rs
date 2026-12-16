use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use serde_json::{json, Value};
use tokio::net::TcpStream;
use tokio::sync::watch;
use tokio::time::interval;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

use crate::AppState;

const HEARTBEAT_SECS: u64 = 20;
const RECONNECT_MAX_SECS: u64 = 30;

type WsSink = SplitSink<WebSocketStream<MaybeTlsStream<TcpStream>>, Message>;
type WsStream = SplitStream<WebSocketStream<MaybeTlsStream<TcpStream>>>;

#[derive(Debug, Clone, Default, Serialize)]
pub struct RelayStatus {
    pub connected: bool,
    pub published_cards: usize,
    pub last_snapshot_ack_at: Option<String>,
    pub last_heartbeat_ack_at: Option<String>,
    pub last_error: Option<String>,
    pub reconnect_attempts: u32,
    #[serde(skip)]
    pub acked_generation: u64,
}

pub struct RelayRuntime {
    pub status: Mutex<RelayStatus>,
    generation: AtomicU64,
    pub notify_tx: watch::Sender<u64>,
}

impl Default for RelayRuntime {
    fn default() -> Self {
        let (notify_tx, _) = watch::channel(0);
        Self {
            status: Mutex::new(RelayStatus::default()),
            generation: AtomicU64::new(0),
            notify_tx,
        }
    }
}

impl RelayRuntime {
    /// Requests the relay task to publish a fresh snapshot. Returns the generation.
    pub fn notify(&self) -> u64 {
        let next = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let _ = self.notify_tx.send(next);
        next
    }

    pub fn current_generation(&self) -> u64 {
        self.generation.load(Ordering::SeqCst)
    }

    pub fn snapshot_status(&self) -> RelayStatus {
        self.status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

fn update_status<F: FnOnce(&mut RelayStatus)>(state: &AppState, update: F) {
    let mut status = state
        .relay
        .status
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    update(&mut status);
}

fn snapshot_cards(state: &AppState) -> Vec<Value> {
    match state.db.load_cards() {
        Ok(cards) => cards
            .into_iter()
            .map(|card| {
                json!({
                    "id": card.id,
                    "bank_code": card.bank_code,
                    "custom_bank_name": card.custom_bank_name,
                    "card_number": card.card_number,
                    "recipient_name": card.recipient_name,
                    "is_enabled": card.is_enabled,
                    "sort_order": card.sort_order,
                })
            })
            .collect(),
        Err(_) => Vec::new(),
    }
}

pub async fn wait_for_snapshot_ack(state: &AppState, generation: u64, timeout: Duration) -> bool {
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        {
            let status = state
                .relay
                .status
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if status.connected && status.acked_generation >= generation {
                return true;
            }
        }
        if tokio::time::Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

pub async fn run_relay_loop(state: AppState) {
    let mut notify_rx = state.relay.notify_tx.subscribe();
    let mut backoff_secs = 2u64;

    loop {
        let token = state.session_token();
        if token.is_none() || !state.publish_enabled() {
            update_status(&state, |status| {
                status.connected = false;
                status.published_cards = 0;
                status.acked_generation = 0;
            });
            let _ = tokio::time::timeout(Duration::from_secs(2), notify_rx.changed()).await;
            backoff_secs = 2;
            continue;
        }

        let ws_url = match state.api.relay_ws_url() {
            Ok(url) => url,
            Err(err) => {
                update_status(&state, |status| {
                    status.connected = false;
                    status.last_error = Some(err.message);
                });
                tokio::time::sleep(Duration::from_secs(backoff_secs)).await;
                backoff_secs = (backoff_secs * 2).min(RECONNECT_MAX_SECS);
                continue;
            }
        };
        let token = token.unwrap_or_default();

        let request = match ws_url.into_client_request() {
            Ok(mut request) => {
                match HeaderValue::from_str(&format!("Bearer {token}")) {
                    Ok(value) => {
                        request.headers_mut().insert("Authorization", value);
                        request
                    }
                    Err(_) => {
                        update_status(&state, |status| {
                            status.last_error =
                                Some("Некорректный токен авторизации".to_owned());
                        });
                        tokio::time::sleep(Duration::from_secs(backoff_secs)).await;
                        backoff_secs = (backoff_secs * 2).min(RECONNECT_MAX_SECS);
                        continue;
                    }
                }
            }
            Err(err) => {
                update_status(&state, |status| {
                    status.last_error = Some(format!("Некорректный адрес relay: {err}"));
                });
                tokio::time::sleep(Duration::from_secs(backoff_secs)).await;
                backoff_secs = (backoff_secs * 2).min(RECONNECT_MAX_SECS);
                continue;
            }
        };

        match connect_async(request).await {
            Ok((socket, _response)) => {
                backoff_secs = 2;
                let replaced = run_connected(&state, socket, &token, &mut notify_rx).await;
                update_status(&state, |status| {
                    status.connected = false;
                    status.published_cards = 0;
                    status.acked_generation = 0;
                });
                if replaced {
                    // Another app instance took over the relay; wait for an explicit
                    // event before attempting to reconnect.
                    let _ = tokio::time::timeout(Duration::from_secs(60), notify_rx.changed()).await;
                } else {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }
            Err(err) => {
                update_status(&state, |status| {
                    status.connected = false;
                    status.published_cards = 0;
                    status.reconnect_attempts = status.reconnect_attempts.saturating_add(1);
                    status.last_error = Some(format!("Ошибка подключения к relay: {err}"));
                });
                tokio::time::sleep(Duration::from_secs(backoff_secs)).await;
                backoff_secs = (backoff_secs * 2).min(RECONNECT_MAX_SECS);
            }
        }
    }
}

enum FrameOutcome {
    Continue,
    Reconnect,
    Replaced,
}

async fn send_json(write: &mut WsSink, value: Value) -> bool {
    write
        .send(Message::Text(value.to_string().into()))
        .await
        .is_ok()
}

fn handle_server_frame(state: &AppState, text: &str, last_sent_gen: &mut u64) -> FrameOutcome {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return FrameOutcome::Continue;
    };
    match value.get("type").and_then(Value::as_str) {
        Some("snapshot_ack") => {
            let count = value
                .get("cards")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            update_status(state, |status| {
                status.published_cards = count;
                status.last_snapshot_ack_at = Some(chrono::Utc::now().to_rfc3339());
                status.acked_generation = *last_sent_gen;
            });
            FrameOutcome::Continue
        }
        Some("heartbeat_ack") => {
            update_status(state, |status| {
                status.last_heartbeat_ack_at = Some(chrono::Utc::now().to_rfc3339());
            });
            FrameOutcome::Continue
        }
        Some("closed") => FrameOutcome::Reconnect,
        Some("error") => {
            let code = value
                .get("code")
                .and_then(Value::as_str)
                .unwrap_or("relay_error");
            let message = value
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("Ошибка relay-канала");
            update_status(state, |status| {
                status.last_error = Some(format!("{message} ({code})"));
            });
            if code == "connection_replaced" {
                FrameOutcome::Replaced
            } else {
                FrameOutcome::Continue
            }
        }
        _ => FrameOutcome::Continue,
    }
}

async fn run_connected(
    state: &AppState,
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    token: &str,
    notify_rx: &mut watch::Receiver<u64>,
) -> bool {
    let (mut write, mut read) = socket.split();

    let ready_ok = match tokio::time::timeout(Duration::from_secs(10), read.next()).await {
        Ok(Some(Ok(Message::Text(text)))) => serde_json::from_str::<Value>(text.as_str())
            .ok()
            .and_then(|value| {
                value
                    .get("type")
                    .and_then(Value::as_str)
                    .map(|kind| kind == "ready")
            })
            .unwrap_or(false),
        _ => false,
    };
    if !ready_ok {
        update_status(state, |status| {
            status.last_error = Some("Relay не отправил кадр ready".to_owned());
        });
        return false;
    }

    update_status(state, |status| {
        status.connected = true;
        status.published_cards = 0;
        status.last_error = None;
        status.reconnect_attempts = 0;
        status.acked_generation = 0;
    });

    let mut last_sent_gen = state.relay.current_generation();
    let cards = snapshot_cards(state);
    if !send_json(&mut write, json!({ "type": "snapshot", "cards": cards })).await {
        return false;
    }

    let mut heartbeat = interval(Duration::from_secs(HEARTBEAT_SECS));
    heartbeat.tick().await;
    let mut replaced = false;

    loop {
        tokio::select! {
            _ = heartbeat.tick() => {
                if state.session_token().as_deref() != Some(token) || !state.publish_enabled() {
                    let _ = send_json(&mut write, json!({ "type": "close" })).await;
                    break;
                }
                if !send_json(&mut write, json!({ "type": "heartbeat" })).await {
                    break;
                }
            }
            changed = notify_rx.changed() => {
                if changed.is_err() {
                    break;
                }
                let generation = *notify_rx.borrow_and_update();
                if state.session_token().as_deref() != Some(token) || !state.publish_enabled() {
                    let _ = send_json(&mut write, json!({ "type": "close" })).await;
                    break;
                }
                let cards = snapshot_cards(state);
                last_sent_gen = generation;
                if !send_json(&mut write, json!({ "type": "snapshot", "cards": cards })).await {
                    break;
                }
            }
            incoming = read.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        match handle_server_frame(state, text.as_str(), &mut last_sent_gen) {
                            FrameOutcome::Continue => {}
                            FrameOutcome::Reconnect => break,
                            FrameOutcome::Replaced => {
                                replaced = true;
                                break;
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {}
                    Some(Err(err)) => {
                        update_status(state, |status| {
                            status.last_error = Some(format!("Обрыв relay-соединения: {err}"));
                        });
                        break;
                    }
                }
            }
        }
    }

    replaced
}
