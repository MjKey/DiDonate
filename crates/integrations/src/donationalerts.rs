use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    format_amount_minor, DonationForwarder, ForwardError, ForwardResult, NormalizedDonation,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DonationAlertsConfig {
    pub api_base_url: String,
    pub header_template: String,
    pub image_url: Option<String>,
    pub sound_url: Option<String>,
}

impl Default for DonationAlertsConfig {
    fn default() -> Self {
        Self {
            api_base_url: "https://www.donationalerts.com".to_owned(),
            header_template: "{donor} — {amount} {currency}".to_owned(),
            image_url: None,
            sound_url: None,
        }
    }
}

pub fn build_da_oauth_url(client_id: &str, redirect_uri: &str, state: &str) -> String {
    format!(
        "https://www.donationalerts.com/oauth/authorize?client_id={}&redirect_uri={}&\
         response_type=code&scope=oauth-custom_alert-store&state={}",
        percent_encode(client_id.trim()),
        percent_encode(redirect_uri.trim()),
        percent_encode(state.trim())
    )
}

pub fn render_template(template: &str, donation: &NormalizedDonation) -> String {
    let donor = donation
        .donor_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Аноним");
    let amount = format_amount_minor(donation.amount_minor);
    let message = donation.message.as_deref().unwrap_or("");
    template
        .replace("{donor}", donor)
        .replace("{amount}", &amount)
        .replace("{currency}", &donation.currency)
        .replace("{message}", message)
        .replace("{bank}", donation.bank_code.as_str())
}

pub struct DonationAlertsForwarder {
    client: Client,
    config: DonationAlertsConfig,
    access_token: String,
}

impl DonationAlertsForwarder {
    pub fn new(config: DonationAlertsConfig, access_token: String) -> Result<Self, ForwardError> {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .map_err(|err| ForwardError::Transport(err.to_string()))?;
        Ok(Self {
            client,
            config,
            access_token,
        })
    }
}

#[async_trait]
impl DonationForwarder for DonationAlertsForwarder {
    fn provider_id(&self) -> &'static str {
        "donationalerts"
    }

    async fn forward(&self, donation: &NormalizedDonation) -> Result<ForwardResult, ForwardError> {
        let token = self.access_token.trim();
        if token.is_empty() {
            return Err(ForwardError::NotConfigured);
        }
        let base = self.config.api_base_url.trim().trim_end_matches('/');
        let url = format!("{base}/api/v1/custom_alert");
        let header = render_template(&self.config.header_template, donation);
        let mut body = json!({
            "external_id": donation.dedup_key,
            "header": header,
            "message": donation.message.as_deref().unwrap_or(""),
            "is_shown": 0
        });
        if let Some(img) = self
            .config
            .image_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            body["image_url"] = json!(img);
        }
        if let Some(snd) = self
            .config
            .sound_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            body["sound_url"] = json!(snd);
        }

        let resp = self
            .client
            .post(url)
            .bearer_auth(token)
            .json(&body)
            .send()
            .await
            .map_err(|err| ForwardError::Transport(err.to_string()))?;

        let status = resp.status().as_u16();
        if !resp.status().is_success() {
            let text = resp.text().await.unwrap_or_default();
            return Err(ForwardError::RemoteError {
                status,
                message: text,
            });
        }

        let parsed = resp.json::<serde_json::Value>().await.ok();
        let external_id = parsed
            .as_ref()
            .and_then(|v| v.pointer("/data/id"))
            .map(|id| id.to_string());

        Ok(ForwardResult {
            provider: self.provider_id().to_owned(),
            external_id,
        })
    }
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(*byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
