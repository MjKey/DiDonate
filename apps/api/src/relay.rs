use std::collections::{HashMap, HashSet};
use std::str::FromStr;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use donate_core::{validate_card, BankCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::watch;
use uuid::Uuid;

use crate::cookies::AuthUser;
use crate::error::ApiError;
use crate::rate_limit::client_ip_from_headers;
use crate::state::AppState;

pub const RELAY_HEARTBEAT_SECS: u64 = 20;
pub const RELAY_TTL_SECS: u64 = 60;
pub const RELAY_MAX_CARDS: usize = 12;
const RELAY_MAX_MESSAGE_BYTES: usize = 16 * 1024;
const RELAY_SNAPSHOT_RATE_LIMIT: u32 = 120;

fn default_true() -> bool {
    true
}

/// Card payload accepted from the desktop app (snapshot frames and B -> A import).
#[derive(Debug, Clone, Deserialize)]
pub struct RelayCardInput {
    #[serde(default)]
    pub id: Option<Uuid>,
    pub bank_code: String,
    #[serde(default)]
    pub custom_bank_name: Option<String>,
    pub card_number: String,
    #[serde(default)]
    pub recipient_name: Option<String>,
    #[serde(default = "default_true")]
    pub is_enabled: bool,
    #[serde(default)]
    pub sort_order: i32,
}

/// Validated card stored only in server RAM while the desktop app is connected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayCard {
    pub id: Uuid,
    pub bank_code: String,
    pub custom_bank_name: Option<String>,
    pub card_number: String,
    pub recipient_name: Option<String>,
    pub is_enabled: bool,
    pub sort_order: i32,
}

pub fn validate_cards(inputs: Vec<RelayCardInput>) -> Result<Vec<RelayCard>, ApiError> {
    if inputs.len() > RELAY_MAX_CARDS {
        return Err(ApiError::bad_request(
            "too_many_cards",
            "Максимум 12 карт в одном профиле",
        ));
    }

    let mut cards = Vec::with_capacity(inputs.len());
    for input in inputs {
        let bank_code = BankCode::from_str(input.bank_code.trim())?;
        let validated = validate_card(&input.card_number)?;
        let custom_bank_name = crate::cabinet::clean_optional_text(input.custom_bank_name, 40)?;
        if bank_code == BankCode::Custom && custom_bank_name.is_none() {
            return Err(ApiError::bad_request(
                "custom_bank_name_required",
                "Укажите название банка для варианта «Другой банк»",
            ));
        }
        let recipient_name = crate::cabinet::clean_optional_text(input.recipient_name, 64)?;

        cards.push(RelayCard {
            id: input.id.unwrap_or_else(Uuid::new_v4),
            bank_code: bank_code.as_str().to_owned(),
            custom_bank_name,
            card_number: validated.normalized,
            recipient_name,
            is_enabled: input.is_enabled,
            sort_order: input.sort_order,
        });
    }

    let mut seen = HashSet::with_capacity(cards.len());
    for card in &cards {
        if !seen.insert(card.id) {
            return Err(ApiError::bad_request(
                "duplicate_card_id",
                "Идентификаторы карт должны быть уникальными",
            ));
        }
    }

    cards.sort_by_key(|card| (card.sort_order, card.id));
    Ok(cards)
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, sqlx::FromRow)]
pub struct ServerCardKey {
    pub bank_code: String,
    pub custom_bank_name: Option<String>,
    pub card_number: String,
    pub recipient_name: Option<String>,
    pub is_enabled: bool,
}

/// Confirms the desktop snapshot contains exactly the same card set as the DB.
pub fn snapshot_matches_server_cards(
    snapshot: &[RelayCard],
    server_cards: &[ServerCardKey],
) -> bool {
    if snapshot.len() != server_cards.len() {
        return false;
    }
    let mut from_snapshot: Vec<ServerCardKey> = snapshot
        .iter()
        .map(|card| ServerCardKey {
            bank_code: card.bank_code.clone(),
            custom_bank_name: card.custom_bank_name.clone(),
            card_number: card.card_number.clone(),
            recipient_name: card.recipient_name.clone(),
            is_enabled: card.is_enabled,
        })
        .collect();
    let mut from_server = server_cards.to_vec();
    from_snapshot.sort();
    from_server.sort();
    from_snapshot == from_server
}

#[derive(Debug)]
struct RelayEntry {
    connection_id: Uuid,
    kick_tx: watch::Sender<bool>,
    snapshot: Option<Vec<RelayCard>>,
    last_seen: Instant,
}

/// In-memory only store of card snapshots. Never persisted or logged.
#[derive(Debug, Default)]
pub struct RelayStore {
    entries: Mutex<HashMap<Uuid, RelayEntry>>,
}

impl RelayStore {
    fn lock(&self) -> MutexGuard<'_, HashMap<Uuid, RelayEntry>> {
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Registers a new active connection, kicking any previous one for this user.
    pub fn register(&self, user_id: Uuid, kick_tx: watch::Sender<bool>) -> Uuid {
        let connection_id = Uuid::new_v4();
        let mut entries = self.lock();
        if let Some(previous) = entries.get(&user_id) {
            let _ = previous.kick_tx.send(true);
        }
        entries.insert(
            user_id,
            RelayEntry {
                connection_id,
                kick_tx,
                snapshot: None,
                last_seen: Instant::now(),
            },
        );
        connection_id
    }

    pub fn update_snapshot(
        &self,
        user_id: Uuid,
        connection_id: Uuid,
        cards: Vec<RelayCard>,
    ) -> bool {
        let mut entries = self.lock();
        match entries.get_mut(&user_id) {
            Some(entry) if entry.connection_id == connection_id => {
                entry.snapshot = Some(cards);
                entry.last_seen = Instant::now();
                true
            }
            _ => false,
        }
    }

    pub fn heartbeat(&self, user_id: Uuid, connection_id: Uuid) -> bool {
        let mut entries = self.lock();
        match entries.get_mut(&user_id) {
            Some(entry) if entry.connection_id == connection_id => {
                entry.last_seen = Instant::now();
                true
            }
            _ => false,
        }
    }

    pub fn remove_snapshot(&self, user_id: Uuid, connection_id: Uuid) {
        let mut entries = self.lock();
        let Some(entry) = entries.get_mut(&user_id) else {
            return;
        };
        if entry.connection_id == connection_id {
            entry.snapshot = None;
        }
    }

    pub fn remove_connection(&self, user_id: Uuid, connection_id: Uuid) {
        let mut entries = self.lock();
        let matches = entries
            .get(&user_id)
            .is_some_and(|entry| entry.connection_id == connection_id);
        if matches {
            entries.remove(&user_id);
        }
    }

    /// Drops the published card snapshot but keeps the connection alive.
    pub fn clear_snapshot(&self, user_id: Uuid) {
        let mut entries = self.lock();
        if let Some(entry) = entries.get_mut(&user_id) {
            entry.snapshot = None;
            entry.last_seen = Instant::now();
        }
    }

    /// Removes the user's connection and snapshot (used when the account is deleted).
    pub fn disconnect_user(&self, user_id: Uuid) {
        self.lock().remove(&user_id);
    }

    pub fn get_snapshot(&self, user_id: Uuid) -> Option<Vec<RelayCard>> {
        self.get_snapshot_at(user_id, Instant::now())
    }

    fn get_snapshot_at(&self, user_id: Uuid, now: Instant) -> Option<Vec<RelayCard>> {
        let mut entries = self.lock();
        let expired = entries.get(&user_id).is_some_and(|entry| {
            now.saturating_duration_since(entry.last_seen) > Duration::from_secs(RELAY_TTL_SECS)
        });
        if expired {
            entries.remove(&user_id);
            return None;
        }
        entries
            .get(&user_id)
            .and_then(|entry| entry.snapshot.clone())
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ClientFrame {
    Snapshot { cards: Vec<RelayCardInput> },
    Heartbeat,
    Close,
}

fn error_parts(err: ApiError) -> (&'static str, String) {
    match err {
        ApiError::BadRequest(code, msg) => (code, msg),
        ApiError::Conflict(code, msg) => (code, msg),
        ApiError::Forbidden(msg) => ("forbidden", msg.to_owned()),
        ApiError::Unauthorized(msg) => ("unauthorized", msg.to_owned()),
        _ => (
            "invalid_snapshot",
            "Некорректный снимок реквизитов".to_owned(),
        ),
    }
}

async fn send_json(socket: &mut WebSocket, value: Value) -> bool {
    socket
        .send(Message::Text(value.to_string().into()))
        .await
        .is_ok()
}

async fn send_error(socket: &mut WebSocket, code: &str, message: &str) -> bool {
    send_json(
        socket,
        json!({ "type": "error", "code": code, "message": message }),
    )
    .await
}

/// Handles one text frame. Returns `false` when the connection should close.
async fn handle_text_frame(
    socket: &mut WebSocket,
    state: &AppState,
    user_id: Uuid,
    connection_id: Uuid,
    text: &str,
) -> bool {
    let Ok(frame) = serde_json::from_str::<ClientFrame>(text) else {
        return send_error(socket, "invalid_message", "Некорректный кадр протокола").await;
    };

    match frame {
        ClientFrame::Snapshot { cards } => {
            let key = format!("relay_snapshot:{user_id}");
            let limit_ok = state
                .rate_limiter
                .check(&key, RELAY_SNAPSHOT_RATE_LIMIT, Duration::from_secs(60))
                .is_ok();
            if !limit_ok {
                return send_error(socket, "rate_limited", "Слишком частые обновления снимка")
                    .await;
            }

            let cards = match validate_cards(cards) {
                Ok(cards) => cards,
                Err(err) => {
                    let (code, message) = error_parts(err);
                    return send_error(socket, code, &message).await;
                }
            };

            let count = cards.len();
            if !state.relay.update_snapshot(user_id, connection_id, cards) {
                return false;
            }
            send_json(socket, json!({ "type": "snapshot_ack", "cards": count })).await
        }
        ClientFrame::Heartbeat => {
            if !state.relay.heartbeat(user_id, connection_id) {
                return false;
            }
            send_json(socket, json!({ "type": "heartbeat_ack" })).await
        }
        ClientFrame::Close => {
            state.relay.remove_snapshot(user_id, connection_id);
            let _ = send_json(socket, json!({ "type": "closed" })).await;
            false
        }
    }
}

pub async fn relay_ws(
    State(state): State<AppState>,
    auth: AuthUser,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    if auth.client_kind != "desktop" {
        return Err(ApiError::Forbidden(
            "Relay доступен только из десктопного приложения",
        ));
    }

    let ip = client_ip_from_headers(&headers);
    state
        .rate_limiter
        .check(&format!("relay_connect:{ip}"), 30, Duration::from_secs(60))?;

    sqlx::query(
        "INSERT INTO audit_logs (user_id, action, meta_json) \
         VALUES ($1, 'relay.connect', '{}'::jsonb)",
    )
    .bind(auth.user_id)
    .execute(&state.db)
    .await
    .map_err(|_| ApiError::Internal)?;

    let user_id = auth.user_id;
    Ok(ws
        .max_message_size(RELAY_MAX_MESSAGE_BYTES)
        .max_frame_size(RELAY_MAX_MESSAGE_BYTES)
        .on_upgrade(move |socket| handle_socket(socket, state, user_id)))
}

async fn handle_socket(mut socket: WebSocket, state: AppState, user_id: Uuid) {
    let (kick_tx, mut kick_rx) = watch::channel(false);
    let connection_id = state.relay.register(user_id, kick_tx);

    let ready = json!({
        "type": "ready",
        "heartbeat_secs": RELAY_HEARTBEAT_SECS,
        "ttl_secs": RELAY_TTL_SECS,
    });
    if !send_json(&mut socket, ready).await {
        state.relay.remove_connection(user_id, connection_id);
        return;
    }

    let idle_timeout = Duration::from_secs(RELAY_TTL_SECS);
    loop {
        tokio::select! {
            changed = kick_rx.changed() => {
                if changed.is_err() || *kick_rx.borrow() {
                    let replaced = json!({
                        "type": "error",
                        "code": "connection_replaced",
                        "message": "Открыто новое соединение приложения",
                    });
                    let _ = send_json(&mut socket, replaced).await;
                    break;
                }
            }
            incoming = tokio::time::timeout(idle_timeout, socket.recv()) => {
                let keep_going = match incoming {
                    Ok(Some(Ok(Message::Text(text)))) => {
                        handle_text_frame(
                            &mut socket,
                            &state,
                            user_id,
                            connection_id,
                            text.as_str(),
                        )
                        .await
                    }
                    Ok(Some(Ok(Message::Close(_)))) | Ok(None) | Err(_) => false,
                    Ok(Some(Err(_))) => false,
                    Ok(Some(Ok(_))) => true,
                };
                if !keep_going {
                    break;
                }
            }
        }
    }

    state.relay.remove_connection(user_id, connection_id);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_input(card_number: &str, sort_order: i32) -> RelayCardInput {
        RelayCardInput {
            id: None,
            bank_code: "tbank".to_owned(),
            custom_bank_name: None,
            card_number: card_number.to_owned(),
            recipient_name: Some(" Test ".to_owned()),
            is_enabled: true,
            sort_order,
        }
    }

    #[test]
    fn validate_cards_checks_limits_and_formats() {
        // Valid Luhn test card.
        let cards = validate_cards(vec![sample_input("2202 2012 3456 7895", 2)]).unwrap();
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].bank_code, "tbank");
        assert_eq!(cards[0].recipient_name.as_deref(), Some("Test"));

        let too_many: Vec<_> = (0..13)
            .map(|i| sample_input("2202 2012 3456 7895", i))
            .collect();
        assert!(validate_cards(too_many).is_err());

        assert!(validate_cards(vec![sample_input("1234", 0)]).is_err());

        let custom = RelayCardInput {
            bank_code: "custom".to_owned(),
            custom_bank_name: None,
            ..sample_input("2202 2012 3456 7895", 0)
        };
        assert!(validate_cards(vec![custom]).is_err());
    }

    #[test]
    fn disconnect_user_drops_snapshot_and_connection() {
        let store = RelayStore::default();
        let user_id = Uuid::new_v4();
        let (tx, _rx) = watch::channel(false);
        let conn = store.register(user_id, tx);
        let cards = validate_cards(vec![sample_input("2202 2012 3456 7895", 0)]).unwrap();
        assert!(store.update_snapshot(user_id, conn, cards));
        assert!(store.get_snapshot(user_id).is_some());
        store.disconnect_user(user_id);
        assert!(store.get_snapshot(user_id).is_none());
        assert!(!store.heartbeat(user_id, conn));
    }

    #[test]
    fn store_kicks_previous_connection_and_expires_snapshots() {
        let store = RelayStore::default();
        let user_id = Uuid::new_v4();
        let (tx1, rx1) = watch::channel(false);
        let conn1 = store.register(user_id, tx1);
        let cards = validate_cards(vec![sample_input("2202 2012 3456 7895", 0)]).unwrap();
        assert!(store.update_snapshot(user_id, conn1, cards.clone()));
        assert!(store.get_snapshot(user_id).is_some());

        let (tx2, _rx2) = watch::channel(false);
        let conn2 = store.register(user_id, tx2);
        assert!(*rx1.borrow());
        // The previous connection is either flagged as changed or already closed.
        assert!(rx1.has_changed().is_err() || rx1.has_changed().unwrap());
        assert!(store.get_snapshot(user_id).is_none());
        assert!(!store.update_snapshot(user_id, conn1, cards.clone()));
        assert!(store.update_snapshot(user_id, conn2, cards));
        assert!(store.heartbeat(user_id, conn2));

        store.remove_connection(user_id, conn1);
        // Removing the stale connection must not drop the newer one.
        assert!(store.update_snapshot(user_id, conn2, Vec::new()));

        let future = Instant::now() + Duration::from_secs(RELAY_TTL_SECS + 1);
        assert!(store.get_snapshot_at(user_id, future).is_none());
        assert!(!store.heartbeat(user_id, conn2));

        store.remove_connection(user_id, conn2);
        assert!(store.get_snapshot(user_id).is_none());
    }

    #[test]
    fn snapshot_matches_server_cards_ignores_order() {
        let cards = validate_cards(vec![
            sample_input("2202 2012 3456 7895", 0),
            sample_input("2202 2012 3456 7895", 1),
        ])
        .unwrap();
        let normalized = cards[0].card_number.clone();
        let key = |enabled: bool| ServerCardKey {
            bank_code: "tbank".to_owned(),
            custom_bank_name: None,
            card_number: normalized.clone(),
            recipient_name: Some("Test".to_owned()),
            is_enabled: enabled,
        };
        let server = vec![key(true), key(true)];
        assert!(snapshot_matches_server_cards(&cards, &server));
        assert!(!snapshot_matches_server_cards(&cards, &server[..1]));
        assert!(!snapshot_matches_server_cards(
            &cards,
            &[key(true), key(false)]
        ));
    }
}
