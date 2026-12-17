use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::{DonationForwarder, ForwardError, ForwardResult, NormalizedDonation};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebhookConfig {
    pub url: String,
    pub secret: Option<String>,
}

pub fn compute_hmac_sha256_hex(secret: &str, message: &[u8]) -> String {
    const BLOCK_SIZE: usize = 64;
    let secret_bytes = secret.as_bytes();
    let mut key_block = [0u8; BLOCK_SIZE];
    if secret_bytes.len() > BLOCK_SIZE {
        let hashed = Sha256::digest(secret_bytes);
        key_block[..hashed.len()].copy_from_slice(&hashed);
    } else {
        key_block[..secret_bytes.len()].copy_from_slice(secret_bytes);
    }

    let mut ipad = [0x36u8; BLOCK_SIZE];
    let mut opad = [0x5cu8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }

    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(message);
    let inner_digest = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_digest);
    let final_digest = outer.finalize();

    let mut hex = String::with_capacity(final_digest.len() * 2);
    for b in final_digest {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

pub struct WebhookForwarder {
    client: Client,
    config: WebhookConfig,
}

impl WebhookForwarder {
    pub fn new(config: WebhookConfig) -> Result<Self, ForwardError> {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .map_err(|err| ForwardError::Transport(err.to_string()))?;
        Ok(Self { client, config })
    }
}

#[async_trait]
impl DonationForwarder for WebhookForwarder {
    fn provider_id(&self) -> &'static str {
        "webhook"
    }

    async fn forward(&self, donation: &NormalizedDonation) -> Result<ForwardResult, ForwardError> {
        let url = self.config.url.trim();
        if url.is_empty() {
            return Err(ForwardError::NotConfigured);
        }

        let payload = json!({
            "event": "donation.created",
            "id": donation.id,
            "dedup_key": donation.dedup_key,
            "bank_code": donation.bank_code.as_str(),
            "amount_minor": donation.amount_minor,
            "currency": donation.currency,
            "donor_name": donation.donor_name,
            "message": donation.message,
            "received_at": donation.received_at_iso,
        });
        let raw_body =
            serde_json::to_vec(&payload).map_err(|err| ForwardError::Transport(err.to_string()))?;

        let mut req = self
            .client
            .post(url)
            .header("Content-Type", "application/json")
            .body(raw_body.clone());

        if let Some(secret) = self
            .config
            .secret
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let sig = compute_hmac_sha256_hex(secret, &raw_body);
            req = req.header("X-DiDonate-Signature", format!("sha256={sig}"));
        }

        let resp = req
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
