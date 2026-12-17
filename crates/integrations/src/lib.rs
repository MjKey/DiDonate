pub mod donationalerts;
pub mod future;
pub mod twitch_chat;
pub mod webhook;

use async_trait::async_trait;
use donate_core::BankCode;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use donationalerts::{
    build_da_oauth_url, render_template, DonationAlertsConfig, DonationAlertsForwarder,
};
pub use future::{DonatePayForwarder, ObsWebSocketForwarder, StreamElementsForwarder};
pub use twitch_chat::{TwitchChatConfig, TwitchChatForwarder};
pub use webhook::{compute_hmac_sha256_hex, WebhookConfig, WebhookForwarder};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedDonation {
    pub id: String,
    pub dedup_key: String,
    pub bank_code: BankCode,
    pub amount_minor: i64,
    pub currency: String,
    pub donor_name: Option<String>,
    pub message: Option<String>,
    pub received_at_iso: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForwardResult {
    pub provider: String,
    pub external_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ForwardError {
    #[error("integration is not configured")]
    NotConfigured,
    #[error("remote endpoint returned status {status}: {message}")]
    RemoteError { status: u16, message: String },
    #[error("transport error: {0}")]
    Transport(String),
}

#[async_trait]
pub trait DonationForwarder: Send + Sync {
    fn provider_id(&self) -> &'static str;
    async fn forward(&self, donation: &NormalizedDonation) -> Result<ForwardResult, ForwardError>;
}

pub fn format_amount_minor(amount_minor: i64) -> String {
    let major = amount_minor / 100;
    let minor = (amount_minor % 100).abs();
    if minor == 0 {
        major.to_string()
    } else {
        format!("{major}.{minor:02}")
    }
}

pub fn format_da_custom_alert_header(donation: &NormalizedDonation) -> String {
    let donor = donation
        .donor_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Аноним");
    format!(
        "{donor} - {} {}",
        format_amount_minor(donation.amount_minor),
        donation.currency
    )
}

pub fn next_retry_delay_secs(attempts: u32) -> i64 {
    match attempts {
        0 | 1 => 5,
        2 => 15,
        3 => 60,
        _ => 300,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_donation() -> NormalizedDonation {
        NormalizedDonation {
            id: "1".to_owned(),
            dedup_key: "abc".to_owned(),
            bank_code: BankCode::Tbank,
            amount_minor: 50_000,
            currency: "RUB".to_owned(),
            donor_name: Some("MjKey".to_owned()),
            message: Some("Привет".to_owned()),
            received_at_iso: "2026-12-16T18:00:00Z".to_owned(),
        }
    }

    #[test]
    fn formats_da_header_for_named_and_anonymous_donations() {
        let named = sample_donation();
        assert_eq!(format_da_custom_alert_header(&named), "MjKey - 500 RUB");

        let anon = NormalizedDonation {
            donor_name: None,
            amount_minor: 12_345,
            ..named
        };
        assert_eq!(format_da_custom_alert_header(&anon), "Аноним - 123.45 RUB");
    }

    #[test]
    fn hmac_sha256_matches_rfc4231_case1() {
        let key = "\x0b".repeat(20);
        let sig = compute_hmac_sha256_hex(&key, b"Hi There");
        assert_eq!(
            sig,
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    #[test]
    fn retry_backoff_and_templates_work() {
        assert_eq!(next_retry_delay_secs(1), 5);
        assert_eq!(next_retry_delay_secs(2), 15);
        assert_eq!(next_retry_delay_secs(3), 60);
        assert_eq!(next_retry_delay_secs(4), 300);

        let url = build_da_oauth_url("1234", "http://127.0.0.1:39110/cb", "st-1");
        assert!(url.contains("oauth-custom_alert-store"));
        assert!(url.contains("client_id=1234"));

        let text = render_template(
            "От {donor} ({amount} {currency}): {message}",
            &sample_donation(),
        );
        assert_eq!(text, "От MjKey (500 RUB): Привет");
    }

    #[tokio::test]
    async fn future_forwarders_return_not_configured() {
        let donation = sample_donation();
        assert_eq!(
            DonatePayForwarder.forward(&donation).await,
            Err(ForwardError::NotConfigured)
        );
        assert_eq!(
            StreamElementsForwarder.forward(&donation).await,
            Err(ForwardError::NotConfigured)
        );
        assert_eq!(
            ObsWebSocketForwarder.forward(&donation).await,
            Err(ForwardError::NotConfigured)
        );
    }
}
