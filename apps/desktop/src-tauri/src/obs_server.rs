use std::sync::{Arc, Mutex};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use futures_util::StreamExt;
use rand::RngCore;
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

use crate::local_db::LocalDb;
use crate::{secrets, widgets};

const PORT: u16 = 39110;
const SECRET: &str = "obs_widget_token";
const WIDGET_CSP: &str = concat!(
    "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; ",
    "connect-src 'self'; img-src 'self' data:; media-src 'self'"
);

#[derive(RustEmbed)]
#[folder = "assets/widgets/"]
struct WidgetAssets;

#[derive(Clone)]
struct ServerState {
    token: String,
    port: u16,
    dev_mode: bool,
    events: broadcast::Sender<String>,
    db: Option<Arc<LocalDb>>,
}

#[derive(Clone)]
pub struct ObsRuntime {
    state: ServerState,
    error: Arc<Mutex<Option<String>>>,
}

#[derive(Serialize)]
pub struct ObsStatus {
    pub url: Option<String>,
    pub alert_url: Option<String>,
    pub goal_url: Option<String>,
    pub stats_url: Option<String>,
    pub ticker_url: Option<String>,
    pub api_base_url: Option<String>,
    pub error: Option<String>,
}

#[derive(Deserialize)]
struct WidgetQuery {
    token: Option<String>,
}

impl ObsRuntime {
    pub fn new(db: Option<Arc<LocalDb>>, dev_mode: bool) -> Result<Self, String> {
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
                dev_mode,
                events,
                db,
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
        if error.is_some() {
            return ObsStatus {
                url: None,
                alert_url: None,
                goal_url: None,
                stats_url: None,
                ticker_url: None,
                api_base_url: None,
                error,
            };
        }
        let base = format!("http://127.0.0.1:{}", self.state.port);
        let q = format!("token={}", self.state.token);
        let alert_url = format!("{base}/widgets/alert?{q}");
        ObsStatus {
            url: Some(alert_url.clone()),
            alert_url: Some(alert_url),
            goal_url: Some(format!("{base}/widgets/goal?{q}")),
            stats_url: Some(format!("{base}/widgets/stats?{q}")),
            ticker_url: Some(format!("{base}/widgets/ticker?{q}")),
            api_base_url: Some(format!("{base}/api/v1")),
            error: None,
        }
    }
}

fn authorized(headers: &HeaderMap, query: &WidgetQuery, state: &ServerState) -> bool {
    if state.dev_mode {
        return true;
    }
    let expected_host = format!("127.0.0.1:{}", state.port);
    let expected_origin = format!("http://{expected_host}");
    let host_ok = headers.get_all(header::HOST).iter().count() == 1
        && headers.get(header::HOST).and_then(|v| v.to_str().ok()) == Some(&expected_host);
    let origins = headers.get_all(header::ORIGIN);
    let origin_ok = origins.iter().count() == 0
        || (origins.iter().count() == 1
            && headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) == Some(&expected_origin));
    let bearer_token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|raw| raw.strip_prefix("Bearer "))
        .map(str::trim);
    let token_ok = query.token.as_deref() == Some(state.token.as_str())
        || bearer_token == Some(state.token.as_str());
    host_ok && origin_ok && token_ok
}

fn serve_widget(
    asset_name: &str,
    headers: &HeaderMap,
    query: &WidgetQuery,
    state: &ServerState,
) -> Response {
    if !authorized(headers, query, state) {
        return StatusCode::FORBIDDEN.into_response();
    }
    match WidgetAssets::get(asset_name) {
        Some(asset) => (
            [
                (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                (header::CACHE_CONTROL, "no-store"),
                (header::REFERRER_POLICY, "no-referrer"),
                (header::CONTENT_SECURITY_POLICY, WIDGET_CSP),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            asset.data.into_owned(),
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn alert(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<WidgetQuery>,
) -> Response {
    serve_widget("alert.html", &headers, &query, &state)
}

async fn goal(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<WidgetQuery>,
) -> Response {
    serve_widget("goal.html", &headers, &query, &state)
}

async fn stats(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<WidgetQuery>,
) -> Response {
    serve_widget("stats.html", &headers, &query, &state)
}

async fn ticker(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<WidgetQuery>,
) -> Response {
    serve_widget("ticker.html", &headers, &query, &state)
}

async fn media_file(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Path(file_id): Path<String>,
    Query(query): Query<WidgetQuery>,
) -> Response {
    if !authorized(&headers, &query, &state) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(clean) = widgets::validate_media_filename(&file_id) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let Ok(dir) = widgets::media_dir() else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let path = dir.join(&clean);
    match tokio::fs::read(&path).await {
        Ok(bytes) => (
            [
                (header::CONTENT_TYPE, widgets::media_mime_type(&clean)),
                (header::CACHE_CONTROL, "no-store"),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            bytes,
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn snapshot(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<WidgetQuery>,
) -> Response {
    if !authorized(&headers, &query, &state) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let json = match state.db.as_deref() {
        Some(db) => widgets::build_obs_snapshot_json(db),
        None => serde_json::json!({ "goals": [], "stats": null, "recent": [] }),
    };
    Json(json).into_response()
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

async fn api_donations(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<WidgetQuery>,
) -> Response {
    if !authorized(&headers, &query, &state) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let list = match state.db.as_deref() {
        Some(db) => db.list_donations(50).unwrap_or_default(),
        None => Vec::new(),
    };
    Json(serde_json::json!({ "donations": list })).into_response()
}

async fn api_stats(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<WidgetQuery>,
) -> Response {
    if !authorized(&headers, &query, &state) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let stats = state.db.as_deref().and_then(|db| db.stats_summary().ok());
    Json(serde_json::json!({ "stats": stats })).into_response()
}

async fn api_goals(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<WidgetQuery>,
) -> Response {
    if !authorized(&headers, &query, &state) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let goals = match state.db.as_deref() {
        Some(db) => db.list_donation_goals().unwrap_or_default(),
        None => Vec::new(),
    };
    Json(serde_json::json!({ "goals": goals })).into_response()
}

fn router(state: ServerState) -> Router {
    Router::new()
        .route("/widgets/alert", get(alert))
        .route("/widgets/goal", get(goal))
        .route("/widgets/stats", get(stats))
        .route("/widgets/ticker", get(ticker))
        .route("/media/{file_id}", get(media_file))
        .route("/api/v1/obs/snapshot", get(snapshot))
        .route("/api/v1/obs/ws", get(websocket))
        .route("/api/v1/events/ws", get(websocket))
        .route("/api/v1/donations", get(api_donations))
        .route("/api/v1/stats", get(api_stats))
        .route("/api/v1/goals", get(api_goals))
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
            dev_mode: false,
            events: events.clone(),
            db: None,
        };
        let task = tokio::spawn(async move {
            axum::serve(listener, router(state)).await.unwrap();
        });
        let base = format!("http://127.0.0.1:{port}");
        let client = reqwest::Client::new();
        for widget in ["alert", "goal", "stats", "ticker"] {
            let url = format!("{base}/widgets/{widget}?token=secret");
            assert_eq!(
                client.get(&url).send().await.unwrap().status(),
                StatusCode::OK
            );
        }
        assert_eq!(
            client
                .get(format!("{base}/api/v1/donations"))
                .header(header::AUTHORIZATION, "Bearer secret")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        assert_eq!(
            client
                .get(format!("{base}/api/v1/donations"))
                .header(header::AUTHORIZATION, "Bearer wrong")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        let traversal_status = client
            .get(format!("{base}/media/..%2Fsecret.png?token=secret"))
            .send()
            .await
            .unwrap()
            .status();
        assert!(
            traversal_status == StatusCode::BAD_REQUEST
                || traversal_status == StatusCode::NOT_FOUND
        );
        let url = format!("{base}/widgets/alert?token=secret");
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

    #[tokio::test]
    async fn dev_mode_relaxes_widget_access() {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        let (events, _) = broadcast::channel(4);
        let state = ServerState {
            token: "secret".to_owned(),
            port,
            dev_mode: true,
            events,
            db: None,
        };
        let task = tokio::spawn(async move {
            axum::serve(listener, router(state)).await.unwrap();
        });
        let client = reqwest::Client::new();
        let res = client
            .get(format!("http://127.0.0.1:{port}/widgets/alert"))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        task.abort();
    }
}
