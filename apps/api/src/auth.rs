use std::time::Duration;

use axum::extract::{Query, State};
use axum::http::header::SET_COOKIE;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use axum::Json;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use serde::{Deserialize, Serialize};
use tracing::{error, warn};
use uuid::Uuid;

use crate::cookies::{
    build_clear_cookie, build_session_cookie, generate_random_token, hash_token, AuthUser,
};
use crate::error::ApiError;
use crate::rate_limit::client_ip_from_headers;
use crate::state::AppState;
use crate::validation::{generate_initial_slug, pkce_code_challenge};

const SESSION_TTL_SECS: i64 = 30 * 86_400;
const DESKTOP_CODE_TTL_SECS: i64 = 120;

#[derive(Debug, Default, Deserialize)]
pub struct TwitchStartQuery {
    pub client: Option<String>,
    pub redirect_uri: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TwitchCallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DesktopExchangeRequest {
    pub code: String,
}

#[derive(Debug, Serialize)]
pub struct DesktopExchangeResponse {
    pub token: String,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
struct TwitchTokenResponse {
    access_token: String,
}

#[derive(Debug, Deserialize)]
struct TwitchUsersResponse {
    data: Vec<TwitchUserItem>,
}

#[derive(Debug, Deserialize)]
struct TwitchUserItem {
    id: String,
    login: String,
    display_name: String,
    profile_image_url: Option<String>,
}

#[derive(sqlx::FromRow)]
struct OAuthStateRow {
    code_verifier: String,
    client_kind: String,
    desktop_redirect_uri: Option<String>,
}

/// Desktop login only accepts a plain HTTP loopback callback on 127.0.0.1.
pub fn validate_desktop_redirect_uri(raw: &str) -> Result<String, ApiError> {
    let parsed = reqwest::Url::parse(raw.trim()).map_err(|_| {
        ApiError::bad_request(
            "invalid_redirect_uri",
            "Некорректный redirect_uri для приложения",
        )
    })?;
    let port = parsed.port().ok_or_else(|| {
        ApiError::bad_request(
            "invalid_redirect_uri",
            "redirect_uri должен содержать порт loopback-сервера",
        )
    })?;
    let valid = parsed.scheme() == "http"
        && parsed.host_str() == Some("127.0.0.1")
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.path() == "/callback"
        && parsed.query().is_none()
        && parsed.fragment().is_none();
    if !valid {
        return Err(ApiError::bad_request(
            "invalid_redirect_uri",
            "Desktop redirect_uri должен иметь вид http://127.0.0.1:<port>/callback",
        ));
    }
    Ok(format!("http://127.0.0.1:{port}/callback"))
}

#[derive(sqlx::FromRow)]
struct ExistingAccountRow {
    user_id: Uuid,
}

#[derive(sqlx::FromRow)]
struct SlugExistsRow {
    #[allow(dead_code)]
    id: Uuid,
}

#[derive(Serialize)]
pub struct LogoutResponse {
    pub ok: bool,
}

pub async fn twitch_start(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<TwitchStartQuery>,
) -> Result<Response, ApiError> {
    let ip = client_ip_from_headers(&headers);
    state
        .rate_limiter
        .check(&format!("auth:{ip}"), 30, Duration::from_secs(60))?;

    if !state.config.is_twitch_configured() {
        return Err(ApiError::ServiceUnavailable(
            "twitch_not_configured",
            "Twitch OAuth не настроен на сервере".to_owned(),
        ));
    }

    let client_kind = match query.client.as_deref().map(str::trim) {
        None | Some("") | Some("web") => "web",
        Some("desktop") => "desktop",
        Some(_) => {
            return Err(ApiError::bad_request(
                "invalid_client",
                "Неизвестный тип клиента авторизации",
            ))
        }
    };

    let desktop_redirect_uri = if client_kind == "desktop" {
        let raw = query.redirect_uri.as_deref().ok_or_else(|| {
            ApiError::bad_request(
                "missing_redirect_uri",
                "Для входа из приложения нужен redirect_uri",
            )
        })?;
        Some(validate_desktop_redirect_uri(raw)?)
    } else {
        None
    };

    let _ = sqlx::query("DELETE FROM oauth_states WHERE expires_at <= now()")
        .execute(&state.db)
        .await;
    let _ = sqlx::query("DELETE FROM desktop_auth_codes WHERE expires_at <= now()")
        .execute(&state.db)
        .await;

    let oauth_state = generate_random_token(24);
    let code_verifier = generate_random_token(32);
    let code_challenge = pkce_code_challenge(&code_verifier);
    let expires_at = Utc::now() + ChronoDuration::minutes(10);

    sqlx::query(
        "INSERT INTO oauth_states (state, code_verifier, client_kind, desktop_redirect_uri, expires_at) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(&oauth_state)
    .bind(&code_verifier)
    .bind(client_kind)
    .bind(&desktop_redirect_uri)
    .bind(expires_at)
    .execute(&state.db)
    .await
    .map_err(|err| {
        error!(?err, "failed to store oauth state");
        ApiError::Internal
    })?;

    let redirect_uri = state.config.twitch_redirect_uri();
    let auth_url = reqwest::Url::parse_with_params(
        "https://id.twitch.tv/oauth2/authorize",
        &[
            ("client_id", state.config.twitch_client_id.as_str()),
            ("redirect_uri", redirect_uri.as_str()),
            ("response_type", "code"),
            ("state", oauth_state.as_str()),
            ("code_challenge", code_challenge.as_str()),
            ("code_challenge_method", "S256"),
        ],
    )
    .map_err(|_| ApiError::Internal)?;

    Ok(Redirect::temporary(auth_url.as_str()).into_response())
}

pub async fn twitch_callback(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<TwitchCallbackQuery>,
) -> Result<Response, ApiError> {
    let ip = client_ip_from_headers(&headers);
    state
        .rate_limiter
        .check(&format!("auth_cb:{ip}"), 30, Duration::from_secs(60))?;

    if !state.config.is_twitch_configured() {
        return Err(ApiError::ServiceUnavailable(
            "twitch_not_configured",
            "Twitch OAuth не настроен на сервере".to_owned(),
        ));
    }

    if query.error.is_some() {
        let state_token = query
            .state
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let desktop_uri = if let Some(state_token) = state_token {
            let row: Option<OAuthStateRow> = sqlx::query_as(
                "DELETE FROM oauth_states WHERE state = $1 AND expires_at > now() \
                 RETURNING code_verifier, client_kind, desktop_redirect_uri",
            )
            .bind(state_token)
            .fetch_optional(&state.db)
            .await
            .map_err(|_| ApiError::Internal)?;
            row.filter(|row| row.client_kind == "desktop")
                .and_then(|row| row.desktop_redirect_uri)
        } else {
            None
        };
        let target = match desktop_uri {
            Some(uri) => format!("{uri}?error=denied"),
            None => format!("{}/dashboard?auth_error=denied", state.config.public_origin),
        };
        return Ok(Redirect::temporary(&target).into_response());
    }

    let code = query
        .code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::bad_request("missing_code", "Отсутствует code от Twitch"))?;

    let oauth_state = query
        .state
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::bad_request("missing_state", "Отсутствует state"))?;

    let state_row: Option<OAuthStateRow> = sqlx::query_as(
        "DELETE FROM oauth_states WHERE state = $1 AND expires_at > now() \
         RETURNING code_verifier, client_kind, desktop_redirect_uri",
    )
    .bind(oauth_state)
    .fetch_optional(&state.db)
    .await
    .map_err(|_| ApiError::Internal)?;

    let Some(saved_state) = state_row else {
        let target = format!(
            "{}/dashboard?auth_error=invalid_state",
            state.config.public_origin
        );
        return Ok(Redirect::temporary(&target).into_response());
    };

    let is_desktop = saved_state.client_kind == "desktop";
    let desktop_redirect_uri = if is_desktop {
        Some(
            saved_state
                .desktop_redirect_uri
                .clone()
                .ok_or(ApiError::Internal)?,
        )
    } else {
        None
    };

    let redirect_uri = state.config.twitch_redirect_uri();
    let token_res = state
        .http
        .post("https://id.twitch.tv/oauth2/token")
        .form(&[
            ("client_id", state.config.twitch_client_id.as_str()),
            ("client_secret", state.config.twitch_client_secret.as_str()),
            ("code", code),
            ("grant_type", "authorization_code"),
            ("redirect_uri", redirect_uri.as_str()),
            ("code_verifier", saved_state.code_verifier.as_str()),
        ])
        .send()
        .await
        .map_err(|err| {
            warn!(?err, "twitch token exchange request failed");
            ApiError::ServiceUnavailable(
                "twitch_unreachable",
                "Не удалось связаться с Twitch OAuth".to_owned(),
            )
        })?;

    if !token_res.status().is_success() {
        warn!(status = %token_res.status(), "twitch token exchange returned non-2xx");
        let target = match desktop_redirect_uri.as_deref() {
            Some(uri) => format!("{uri}?error=token_failed"),
            None => format!(
                "{}/dashboard?auth_error=token_failed",
                state.config.public_origin
            ),
        };
        return Ok(Redirect::temporary(&target).into_response());
    }

    let token_body: TwitchTokenResponse = token_res.json().await.map_err(|_| ApiError::Internal)?;

    let user_res = state
        .http
        .get("https://api.twitch.tv/helix/users")
        .bearer_auth(&token_body.access_token)
        .header("Client-Id", &state.config.twitch_client_id)
        .send()
        .await
        .map_err(|err| {
            warn!(?err, "twitch helix users request failed");
            ApiError::ServiceUnavailable(
                "twitch_unreachable",
                "Не удалось получить профиль Twitch".to_owned(),
            )
        })?;

    if !user_res.status().is_success() {
        warn!(status = %user_res.status(), "twitch helix users returned non-2xx");
        return Err(ApiError::ServiceUnavailable(
            "twitch_profile_failed",
            "Ошибка получения профиля Twitch".to_owned(),
        ));
    }

    let users_body: TwitchUsersResponse = user_res.json().await.map_err(|_| ApiError::Internal)?;
    let twitch_user = users_body
        .data
        .into_iter()
        .next()
        .ok_or(ApiError::Unauthorized(
            "Twitch не вернул данные пользователя",
        ))?;

    let mut tx = state.db.begin().await.map_err(|_| ApiError::Internal)?;

    let existing: Option<ExistingAccountRow> = sqlx::query_as(
        "SELECT user_id FROM oauth_accounts WHERE provider = 'twitch' AND provider_user_id = $1",
    )
    .bind(&twitch_user.id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::Internal)?;

    let user_id = if let Some(acc) = existing {
        sqlx::query(
            "UPDATE users SET twitch_login = $2, display_name = $3, avatar_url = $4, \
             updated_at = now() WHERE id = $1",
        )
        .bind(acc.user_id)
        .bind(&twitch_user.login)
        .bind(&twitch_user.display_name)
        .bind(&twitch_user.profile_image_url)
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::Internal)?;
        acc.user_id
    } else {
        let new_user_id = Uuid::new_v4();
        let mut candidate_slug = generate_initial_slug(&twitch_user.login);

        let slug_taken: Option<SlugExistsRow> =
            sqlx::query_as("SELECT id FROM users WHERE LOWER(slug) = LOWER($1)")
                .bind(&candidate_slug)
                .fetch_optional(&mut *tx)
                .await
                .map_err(|_| ApiError::Internal)?;

        if slug_taken.is_some() {
            let suffix = &new_user_id.simple().to_string()[..6];
            let trimmed: String = candidate_slug.chars().take(25).collect();
            candidate_slug = format!("{trimmed}_{suffix}");
        }

        sqlx::query(
            "INSERT INTO users (id, twitch_user_id, twitch_login, display_name, avatar_url, slug) \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(new_user_id)
        .bind(&twitch_user.id)
        .bind(&twitch_user.login)
        .bind(&twitch_user.display_name)
        .bind(&twitch_user.profile_image_url)
        .bind(&candidate_slug)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            error!(?err, "failed to create user");
            ApiError::Internal
        })?;

        sqlx::query(
            "INSERT INTO oauth_accounts (id, user_id, provider, provider_user_id) \
             VALUES ($1, $2, 'twitch', $3)",
        )
        .bind(Uuid::new_v4())
        .bind(new_user_id)
        .bind(&twitch_user.id)
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::Internal)?;

        let default_title = format!("Поддержать {}", twitch_user.display_name);
        sqlx::query("INSERT INTO donation_pages (user_id, title) VALUES ($1, $2)")
            .bind(new_user_id)
            .bind(default_title)
            .execute(&mut *tx)
            .await
            .map_err(|_| ApiError::Internal)?;

        new_user_id
    };

    if is_desktop {
        let auth_code = generate_random_token(32);
        let code_hash = hash_token(&auth_code);
        let code_expires = Utc::now() + ChronoDuration::seconds(DESKTOP_CODE_TTL_SECS);
        sqlx::query(
            "INSERT INTO desktop_auth_codes (code_hash, user_id, expires_at) \
             VALUES ($1, $2, $3)",
        )
        .bind(code_hash)
        .bind(user_id)
        .bind(code_expires)
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::Internal)?;
        tx.commit().await.map_err(|_| ApiError::Internal)?;

        let redirect_uri = desktop_redirect_uri.as_deref().ok_or(ApiError::Internal)?;
        let target = format!("{redirect_uri}?code={auth_code}");
        return Ok(Redirect::temporary(&target).into_response());
    }

    let session_token = generate_random_token(32);
    let token_hash = hash_token(&session_token);
    let session_ttl_secs = SESSION_TTL_SECS;
    let session_expires = Utc::now() + ChronoDuration::seconds(session_ttl_secs);

    sqlx::query(
        "INSERT INTO sessions (id, user_id, token_hash, client_kind, expires_at) \
         VALUES ($1, $2, $3, 'web', $4)",
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(token_hash)
    .bind(session_expires)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::Internal)?;

    tx.commit().await.map_err(|_| ApiError::Internal)?;

    let mode_row: Option<(Option<String>,)> =
        sqlx::query_as("SELECT card_storage_mode FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|_| ApiError::Internal)?;
    let has_storage_mode = mode_row.is_some_and(|(mode,)| mode.is_some());

    let cookie_str = build_session_cookie(
        &session_token,
        session_ttl_secs,
        state.config.secure_cookies,
    );
    let cookie_val = HeaderValue::from_str(&cookie_str).map_err(|_| ApiError::Internal)?;
    let redirect_target = if has_storage_mode {
        format!("{}/dashboard", state.config.public_origin)
    } else {
        format!("{}/onboarding/storage", state.config.public_origin)
    };

    let mut response = (StatusCode::FOUND, Redirect::to(&redirect_target)).into_response();
    response.headers_mut().insert(SET_COOKIE, cookie_val);
    Ok(response)
}

pub async fn desktop_exchange(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<DesktopExchangeRequest>,
) -> Result<Json<DesktopExchangeResponse>, ApiError> {
    let ip = client_ip_from_headers(&headers);
    state
        .rate_limiter
        .check(&format!("auth_exchange:{ip}"), 30, Duration::from_secs(60))?;

    let auth_code = body.code.trim();
    if auth_code.is_empty() {
        return Err(ApiError::Unauthorized(
            "Код авторизации недействителен или истёк",
        ));
    }
    let code_hash = hash_token(auth_code);

    let mut tx = state.db.begin().await.map_err(|_| ApiError::Internal)?;
    let consumed: Option<(Uuid,)> = sqlx::query_as(
        "UPDATE desktop_auth_codes SET used_at = now() \
         WHERE code_hash = $1 AND used_at IS NULL AND expires_at > now() \
         RETURNING user_id",
    )
    .bind(code_hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::Internal)?;

    let Some((user_id,)) = consumed else {
        return Err(ApiError::Unauthorized(
            "Код авторизации недействителен или истёк",
        ));
    };

    let session_token = generate_random_token(32);
    let token_hash = hash_token(&session_token);
    let expires_at = Utc::now() + ChronoDuration::seconds(SESSION_TTL_SECS);

    sqlx::query(
        "INSERT INTO sessions (id, user_id, token_hash, client_kind, expires_at) \
         VALUES ($1, $2, $3, 'desktop', $4)",
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(token_hash)
    .bind(expires_at)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::Internal)?;

    tx.commit().await.map_err(|_| ApiError::Internal)?;

    Ok(Json(DesktopExchangeResponse {
        token: session_token,
        expires_at,
    }))
}

pub async fn delete_account(
    State(state): State<AppState>,
    auth: AuthUser,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let ip = client_ip_from_headers(&headers);
    state
        .rate_limiter
        .check(&format!("write:{ip}"), 60, Duration::from_secs(60))?;

    let result = sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(auth.user_id)
        .execute(&state.db)
        .await
        .map_err(|_| ApiError::Internal)?;
    if result.rows_affected() == 0 {
        return Err(ApiError::NotFound("Аккаунт не найден"));
    }
    state.relay.disconnect_user(auth.user_id);

    let clear_str = build_clear_cookie(state.config.secure_cookies);
    let clear_val = HeaderValue::from_str(&clear_str).map_err(|_| ApiError::Internal)?;

    let mut response = Json(LogoutResponse { ok: true }).into_response();
    response.headers_mut().insert(SET_COOKIE, clear_val);
    Ok(response)
}

pub async fn logout(State(state): State<AppState>, auth: AuthUser) -> Result<Response, ApiError> {
    sqlx::query("DELETE FROM sessions WHERE id = $1")
        .bind(auth.session_id)
        .execute(&state.db)
        .await
        .map_err(|_| ApiError::Internal)?;

    let clear_str = build_clear_cookie(state.config.secure_cookies);
    let clear_val = HeaderValue::from_str(&clear_str).map_err(|_| ApiError::Internal)?;

    let mut response = Json(LogoutResponse { ok: true }).into_response();
    response.headers_mut().insert(SET_COOKIE, clear_val);
    Ok(response)
}

pub async fn logout_all(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Response, ApiError> {
    sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(auth.user_id)
        .execute(&state.db)
        .await
        .map_err(|_| ApiError::Internal)?;

    let _ = sqlx::query(
        "INSERT INTO audit_logs (user_id, action, meta_json) \
         VALUES ($1, 'session.revoke_all', '{}'::jsonb)",
    )
    .bind(auth.user_id)
    .execute(&state.db)
    .await;

    let clear_str = build_clear_cookie(state.config.secure_cookies);
    let clear_val = HeaderValue::from_str(&clear_str).map_err(|_| ApiError::Internal)?;

    let mut response = Json(LogoutResponse { ok: true }).into_response();
    response.headers_mut().insert(SET_COOKIE, clear_val);
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_redirect_uri_only_accepts_loopback_callback() {
        assert_eq!(
            validate_desktop_redirect_uri("http://127.0.0.1:53682/callback").unwrap(),
            "http://127.0.0.1:53682/callback"
        );
        assert!(validate_desktop_redirect_uri("https://127.0.0.1:53682/callback").is_err());
        assert!(validate_desktop_redirect_uri("http://localhost:53682/callback").is_err());
        assert!(validate_desktop_redirect_uri("http://127.0.0.1:53682/other").is_err());
        assert!(validate_desktop_redirect_uri("http://127.0.0.1:53682/callback?x=1").is_err());
        assert!(validate_desktop_redirect_uri("http://127.0.0.1:53682/callback#frag").is_err());
        assert!(validate_desktop_redirect_uri("http://127.0.0.1/callback").is_err());
        assert!(validate_desktop_redirect_uri("http://evil.example:53682/callback").is_err());
    }
}
