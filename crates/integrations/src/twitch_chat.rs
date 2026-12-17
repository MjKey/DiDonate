use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::donationalerts::render_template;
use crate::{DonationForwarder, ForwardError, ForwardResult, NormalizedDonation};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TwitchChatConfig {
    pub client_id: String,
    pub broadcaster_id: String,
    pub sender_id: String,
    pub template: String,
}

impl Default for TwitchChatConfig {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            broadcaster_id: String::new(),
            sender_id: String::new(),
            template: "Спасибо, {donor}, за поддержку на {amount} {currency}!".to_owned(),
        }
    }
}

pub struct TwitchChatForwarder {
    client: Client,
    config: TwitchChatConfig,
    access_token: String,
}

impl TwitchChatForwarder {
    pub fn new(config: TwitchChatConfig, access_token: String) -> Result<Self, ForwardError> {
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
impl DonationForwarder for TwitchChatForwarder {
    fn provider_id(&self) -> &'static str {
        "twitch_chat"
    }

    async fn forward(&self, donation: &NormalizedDonation) -> Result<ForwardResult, ForwardError> {
        let token = self.access_token.trim();
        if token.is_empty()
            || self.config.client_id.trim().is_empty()
            || self.config.broadcaster_id.trim().is_empty()
            || self.config.sender_id.trim().is_empty()
        {
            return Err(ForwardError::NotConfigured);
        }

        let msg: String = render_template(&self.config.template, donation)
            .chars()
            .take(500)
            .collect();
        let body = json!({
            "broadcaster_id": self.config.broadcaster_id.trim(),
            "sender_id": self.config.sender_id.trim(),
            "message": msg,
        });

        let resp = self
            .client
            .post("https://api.twitch.tv/helix/chat/messages")
            .header("Client-Id", self.config.client_id.trim())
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

        Ok(ForwardResult {
            provider: self.provider_id().to_owned(),
            external_id: None,
        })
    }
}
