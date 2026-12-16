use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::{Query, State};
use axum::response::Html;
use axum::routing::get;
use axum::Router;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;

use crate::api_client::ApiClient;
use crate::secrets;

const LOGIN_TIMEOUT_SECS: u64 = 180;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub token: String,
    pub expires_at: String,
}

type CallbackSlot = Arc<Mutex<Option<oneshot::Sender<Result<String, String>>>>>;

#[derive(Debug, Deserialize)]
struct CallbackQuery {
    code: Option<String>,
    error: Option<String>,
}

pub fn load_stored_session() -> Result<Option<Session>, String> {
    let Some(raw) = secrets::get_secret(secrets::SECRET_SESSION)? else {
        return Ok(None);
    };
    let session: Session = match serde_json::from_str(&raw) {
        Ok(session) => session,
        Err(_) => {
            let _ = secrets::delete_secret(secrets::SECRET_SESSION);
            return Ok(None);
        }
    };
    if session.token.trim().is_empty() || is_session_expired(&session) {
        let _ = secrets::delete_secret(secrets::SECRET_SESSION);
        return Ok(None);
    }
    Ok(Some(session))
}

pub fn save_session(session: &Session) -> Result<(), String> {
    let raw = serde_json::to_string(session).map_err(|err| err.to_string())?;
    secrets::set_secret(secrets::SECRET_SESSION, &raw)
}

pub fn clear_stored_session() -> Result<(), String> {
    secrets::delete_secret(secrets::SECRET_SESSION)
}

pub fn is_session_expired(session: &Session) -> bool {
    match DateTime::parse_from_rfc3339(&session.expires_at) {
        Ok(expires_at) => expires_at.with_timezone(&Utc) <= Utc::now(),
        Err(_) => true,
    }
}

async fn callback_handler(State(slot): State<CallbackSlot>, Query(query): Query<CallbackQuery>) -> Html<&'static str> {
    let outcome = if let Some(error) = query.error {
        Err(if error == "denied" {
            "Доступ через Twitch отклонён".to_owned()
        } else {
            "Не удалось завершить вход через Twitch".to_owned()
        })
    } else if let Some(code) = query.code.filter(|code| !code.trim().is_empty()) {
        Ok(code)
    } else {
        Err("Сервер не вернул код авторизации".to_owned())
    };

    let sender = slot
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take();
    if let Some(sender) = sender {
        let _ = sender.send(outcome);
    }

    Html(
        "<!doctype html><html lang=\"ru\"><head><meta charset=\"utf-8\">\
         <title>DiDonate — вход</title></head>\
         <body style=\"font-family:Segoe UI,system-ui,sans-serif;background:#0b0f17;color:#e6edf7;\
         display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0\">\
         <div style=\"max-width:460px;padding:28px;border:1px solid #1f293d;border-radius:16px;\
         background:#121826;text-align:center\">\
         <h2 style=\"margin:0 0 10px\">Авторизация DiDonate</h2>\
         <p style=\"margin:0;color:#94a3b8\">Можно закрыть эту вкладку и вернуться в приложение.</p>\
         </div></body></html>",
    )
}

/// Full desktop Twitch login: opens the system browser, waits for the loopback
/// callback and exchanges the one-time code for a desktop Bearer session.
pub async fn login_via_browser(api: &ApiClient) -> Result<Session, String> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|err| format!("Не удалось запустить локальный сервер входа: {err}"))?;
    let port = listener
        .local_addr()
        .map_err(|err| err.to_string())?
        .port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");
    let auth_url = api.auth_url(&redirect_uri).map_err(|err| err.message)?;

    let slot: CallbackSlot = Arc::new(Mutex::new(None));
    let (tx, rx) = oneshot::channel();
    *slot
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(tx);

    let app = Router::new()
        .route("/callback", get(callback_handler))
        .with_state(slot);
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    if let Err(err) = open::that(&auth_url) {
        server.abort();
        return Err(format!("Не удалось открыть браузер: {err}"));
    }

    let outcome = match tokio::time::timeout(Duration::from_secs(LOGIN_TIMEOUT_SECS), rx).await {
        Ok(Ok(result)) => result,
        Ok(Err(_)) => Err("Локальный сервер входа был остановлен".to_owned()),
        Err(_) => Err("Время ожидания входа через Twitch истекло".to_owned()),
    };
    server.abort();

    let code = outcome?;
    let exchanged = api.exchange_code(&code).await.map_err(|err| err.message)?;
    let session = Session {
        token: exchanged.token,
        expires_at: exchanged.expires_at,
    };
    save_session(&session)?;
    Ok(session)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_expiry_is_checked() {
        let past = Session {
            token: "tok".to_owned(),
            expires_at: "2000-01-01T00:00:00Z".to_owned(),
        };
        assert!(is_session_expired(&past));
        let future = Session {
            token: "tok".to_owned(),
            expires_at: "2999-01-01T00:00:00Z".to_owned(),
        };
        assert!(!is_session_expired(&future));
    }
}
