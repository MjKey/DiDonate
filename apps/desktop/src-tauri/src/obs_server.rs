use std::sync::{Arc, Mutex};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use futures_util::StreamExt;
use rand::RngCore;
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

use crate::secrets;

const PORT: u16 = 39110;
const SECRET: &str = "obs_widget_token";

#[derive(RustEmbed)]
#[folder = "assets/widgets/"]
struct WidgetAssets;

#[derive(Clone)]
struct ServerState {
    token: String,
    port: u16,
    events: broadcast::Sender<String>,
}

#[derive(Clone)]
pub struct ObsRuntime {
    state: ServerState,
    error: Arc<Mutex<Option<String>>>,
}

#[derive(Serialize)]
pub struct ObsStatus {
    pub url: Option<String>,
    pub error: Option<String>,
}

#[derive(Deserialize)]
struct WidgetQuery {
    token: Option<String>,
}

impl ObsRuntime {
    pub fn new() -> Result<Self, String> {
        let token = match secrets::get_secret(SECRET)? {
            Some(token) if token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()) => {
                token
            }
            Some(_) => return Err("Некорректный токен OBS в хранилище секретов".to_owned()),
            None => {
                let mut bytes = [0u8; 32];
                rand::rngs::OsRng.fill_bytes(&mut bytes);
                let token = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
                secrets::set_secret(SECRET, &token)?;
                token
            }
        };
        let (events, _) = broadcast::channel(64);
        Ok(Self {
            state: ServerState {
                token,
                port: PORT,
                events,
            },
            error: Arc::new(Mutex::new(None)),
        })
    }

    pub fn sender(&self) -> broadcast::Sender<String> {
        self.state.events.clone()
    }

    pub fn start(&self) {
        let runtime = self.clone();
        tauri::async_runtime::spawn(async move {
            let listener = match tokio::net::TcpListener::bind(("127.0.0.1", PORT)).await {
                Ok(listener) => listener,
                Err(err) => {
                    *runtime.error.lock().unwrap_or_else(|e| e.into_inner()) =
                        Some(format!("Не удалось запустить OBS-сервер: {err}"));
                    return;
                }
            };
            if let Err(err) = axum::serve(listener, router(runtime.state)).await {
                *runtime.error.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some(format!("OBS-сервер остановлен: {err}"));
            }
        });
    }

    pub fn status(&self) -> ObsStatus {
        let error = self.error.lock().unwrap_or_else(|e| e.into_inner()).clone();
        ObsStatus {
            url: if error.is_none() {
                Some(format!(
                    "http://127.0.0.1:{}/widgets/alert?token={}",
                    self.state.port, self.state.token
                ))
            } else {
                None
            },
            error,
        }
    }
}

fn authorized(headers: &HeaderMap, query: &WidgetQuery, state: &ServerState) -> bool {
    let expected_host = format!("127.0.0.1:{}", state.port);
    let expected_origin = format!("http://{expected_host}");
    let host_ok = headers.get_all(header::HOST).iter().count() == 1
        && headers.get(header::HOST).and_then(|v| v.to_str().ok()) == Some(&expected_host);
    let origins = headers.get_all(header::ORIGIN);
    let origin_ok = origins.iter().count() == 0
        || (origins.iter().count() == 1
            && headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) == Some(&expected_origin));
    host_ok && origin_ok && query.token.as_deref() == Some(&state.token)
}

async fn alert(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<WidgetQuery>,
) -> Response {
    if !authorized(&headers, &query, &state) {
        return StatusCode::FORBIDDEN.into_response();
    }
    match WidgetAssets::get("alert.html") {
        Some(asset) => (
            [
                (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                (header::CACHE_CONTROL, "no-store"),
                (header::REFERRER_POLICY, "no-referrer"),
                (header::CONTENT_SECURITY_POLICY, "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'"),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            asset.data.into_owned(),
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn websocket(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<WidgetQuery>,
    ws: WebSocketUpgrade,
) -> Response {
    if !authorized(&headers, &query, &state) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let receiver = state.events.subscribe();
    ws.max_message_size(1024)
        .on_upgrade(move |socket| forward_events(socket, receiver))
}

async fn forward_events(mut socket: WebSocket, mut receiver: broadcast::Receiver<String>) {
    loop {
        tokio::select! {
            event = receiver.recv() => match event {
                Ok(event) => {
                    if socket.send(Message::Text(event.into())).await.is_err() {
                        break;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            },
            message = socket.next() => match message {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                _ => {}
            }
        }
    }
}

fn router(state: ServerState) -> Router {
    Router::new()
        .route("/widgets/alert", get(alert))
        .route("/api/v1/obs/ws", get(websocket))
        .with_state(state)
}

#[tauri::command]
pub fn obs_status(state: tauri::State<'_, crate::AppState>) -> ObsStatus {
    state.obs.status()
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::StreamExt;
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;

    #[tokio::test]
    async fn widget_and_websocket_enforce_access_and_forward_events() {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        let (events, _) = broadcast::channel(4);
        let state = ServerState {
            token: "secret".to_owned(),
            port,
            events: events.clone(),
        };
        let task = tokio::spawn(async move {
            axum::serve(listener, router(state)).await.unwrap();
        });
        let base = format!("http://127.0.0.1:{port}");
        let client = reqwest::Client::new();
        let url = format!("{base}/widgets/alert?token=secret");
        assert_eq!(
            client.get(&url).send().await.unwrap().status(),
            StatusCode::OK
        );
        assert_eq!(
            client
                .get(format!("{base}/widgets/alert"))
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            client
                .get(&url)
                .header(header::HOST, "evil.example")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            client
                .get(&url)
                .header(header::ORIGIN, "https://evil.example")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );

        let ws_url = format!("ws://127.0.0.1:{port}/api/v1/obs/ws?token=secret");
        let mut request = ws_url.into_client_request().unwrap();
        request
            .headers_mut()
            .insert(header::ORIGIN, base.parse().unwrap());
        let (mut socket, _) = tokio_tungstenite::connect_async(request).await.unwrap();
        events.send("hello".to_owned()).unwrap();
        let message = tokio::time::timeout(std::time::Duration::from_secs(2), socket.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(message.into_text().unwrap(), "hello");
        task.abort();
    }
}
