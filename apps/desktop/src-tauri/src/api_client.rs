use std::fmt;
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiUser {
    pub id: String,
    pub twitch_login: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub slug: String,
    pub card_storage_mode: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiPage {
    pub title: String,
    pub description: String,
    pub theme_json: Value,
    pub comment_prefix: String,
    pub min_amount_hint: Option<i32>,
    pub preset_amounts_json: Value,
    pub max_nick_len: i16,
    pub max_msg_len: i16,
    pub is_published: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiPaymentMethod {
    pub id: String,
    pub bank_code: String,
    pub custom_bank_name: Option<String>,
    pub card_number: String,
    pub recipient_name: Option<String>,
    pub is_enabled: bool,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeResponse {
    pub user: ApiUser,
    pub page: ApiPage,
    pub payment_methods: Vec<ApiPaymentMethod>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageModeResponse {
    pub card_storage_mode: Option<String>,
    pub payment_methods_count: i64,
    pub can_switch_to_app_only: bool,
    pub app_online: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DesktopExchangeResponse {
    pub token: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ImportPaymentMethodsResponse {
    pub card_storage_mode: String,
    pub imported: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportCardPayload {
    pub id: String,
    pub bank_code: String,
    pub custom_bank_name: Option<String>,
    pub card_number: String,
    pub recipient_name: Option<String>,
    pub is_enabled: bool,
    pub sort_order: i32,
}

#[derive(Debug, Clone)]
pub struct ApiCallError {
    pub status: Option<u16>,
    pub code: String,
    pub message: String,
}

impl ApiCallError {
    pub fn local(message: impl Into<String>) -> Self {
        Self {
            status: None,
            code: "local_error".to_owned(),
            message: message.into(),
        }
    }

    pub fn unauthorized(&self) -> bool {
        self.status == Some(401)
    }
}

impl fmt::Display for ApiCallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

#[derive(Debug, Deserialize)]
struct ApiErrorBody {
    error: String,
    code: String,
}

#[derive(Clone)]
pub struct ApiClient {
    http: reqwest::Client,
    base_url: String,
}

impl ApiClient {
    pub fn new(base_url: String) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .expect("failed to initialize desktop HTTP client");
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn web_url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    pub fn auth_url(&self, redirect_uri: &str) -> Result<String, ApiCallError> {
        let mut url = reqwest::Url::parse(&format!("{}/api/v1/auth/twitch", self.base_url))
            .map_err(|err| ApiCallError::local(err.to_string()))?;
        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("client", "desktop");
            pairs.append_pair("redirect_uri", redirect_uri);
        }
        Ok(url.to_string())
    }

    pub fn relay_ws_url(&self) -> Result<String, ApiCallError> {
        if let Some(rest) = self.base_url.strip_prefix("https://") {
            Ok(format!("wss://{rest}/api/v1/relay/ws"))
        } else if let Some(rest) = self.base_url.strip_prefix("http://") {
            Ok(format!("ws://{rest}/api/v1/relay/ws"))
        } else {
            Err(ApiCallError::local(
                "API URL должен начинаться с http:// или https://",
            ))
        }
    }

    async fn parse_response<T: DeserializeOwned>(
        response: reqwest::Response,
    ) -> Result<T, ApiCallError> {
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|err| ApiCallError::local(err.to_string()))?;
        if !status.is_success() {
            let parsed: Option<ApiErrorBody> = serde_json::from_str(&text).ok();
            let (code, message) = match parsed {
                Some(body) => (body.code, body.error),
                None => (
                    "http_error".to_owned(),
                    format!("Ошибка сервера (HTTP {})", status.as_u16()),
                ),
            };
            return Err(ApiCallError {
                status: Some(status.as_u16()),
                code,
                message,
            });
        }
        serde_json::from_str(&text).map_err(|err| ApiCallError {
            status: Some(status.as_u16()),
            code: "invalid_response".to_owned(),
            message: format!("Некорректный ответ сервера: {err}"),
        })
    }

    async fn send(&self, request: reqwest::RequestBuilder) -> Result<reqwest::Response, ApiCallError> {
        request
            .send()
            .await
            .map_err(|err| ApiCallError::local(format!("Нет связи с сервером: {err}")))
    }

    pub async fn exchange_code(&self, code: &str) -> Result<DesktopExchangeResponse, ApiCallError> {
        let response = self
            .send(
                self.http
                    .post(format!("{}/api/v1/auth/desktop/exchange", self.base_url))
                    .json(&serde_json::json!({ "code": code })),
            )
            .await?;
        Self::parse_response(response).await
    }

    pub async fn get_me(&self, token: &str) -> Result<MeResponse, ApiCallError> {
        let response = self
            .send(
                self.http
                    .get(format!("{}/api/v1/me", self.base_url))
                    .bearer_auth(token),
            )
            .await?;
        Self::parse_response(response).await
    }

    pub async fn get_storage_mode(
        &self,
        token: &str,
    ) -> Result<StorageModeResponse, ApiCallError> {
        let response = self
            .send(
                self.http
                    .get(format!("{}/api/v1/me/storage-mode", self.base_url))
                    .bearer_auth(token),
            )
            .await?;
        Self::parse_response(response).await
    }

    pub async fn update_storage_mode(
        &self,
        token: &str,
        mode: &str,
    ) -> Result<StorageModeResponse, ApiCallError> {
        let response = self
            .send(
                self.http
                    .put(format!("{}/api/v1/me/storage-mode", self.base_url))
                    .bearer_auth(token)
                    .json(&serde_json::json!({ "mode": mode })),
            )
            .await?;
        Self::parse_response(response).await
    }

    pub async fn import_payment_methods(
        &self,
        token: &str,
        cards: &[ImportCardPayload],
    ) -> Result<ImportPaymentMethodsResponse, ApiCallError> {
        let response = self
            .send(
                self.http
                    .post(format!(
                        "{}/api/v1/me/payment-methods/import",
                        self.base_url
                    ))
                    .bearer_auth(token)
                    .json(&serde_json::json!({ "cards": cards })),
            )
            .await?;
        Self::parse_response(response).await
    }

    pub async fn logout(&self, token: &str) -> Result<(), ApiCallError> {
        let response = self
            .send(
                self.http
                    .post(format!("{}/api/v1/auth/logout", self.base_url))
                    .bearer_auth(token),
            )
            .await?;
        let _: Value = Self::parse_response(response).await?;
        Ok(())
    }
}
