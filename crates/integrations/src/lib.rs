use async_trait::async_trait;
use donate_core::BankCode;
use serde::{Deserialize, Serialize};
use thiserror::Error;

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

pub fn format_da_custom_alert_header(donation: &NormalizedDonation) -> String {
    let donor = donation
        .donor_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Аноним");
    let major = donation.amount_minor / 100;
    let minor = (donation.amount_minor % 100).abs();
    if minor == 0 {
        format!("{donor} — {major} {}", donation.currency)
    } else {
        format!("{donor} — {major}.{minor:02} {}", donation.currency)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_da_header_for_named_and_anonymous_donations() {
        let named = NormalizedDonation {
            id: "1".to_owned(),
            dedup_key: "abc".to_owned(),
            bank_code: BankCode::Tbank,
            amount_minor: 50_000,
            currency: "RUB".to_owned(),
            donor_name: Some("MjKey".to_owned()),
            message: Some("Привет".to_owned()),
            received_at_iso: "2026-12-16T18:00:00Z".to_owned(),
        };
        assert_eq!(format_da_custom_alert_header(&named), "MjKey — 500 RUB");

        let anon = NormalizedDonation {
            donor_name: None,
            amount_minor: 12_345,
            ..named
        };
        assert_eq!(format_da_custom_alert_header(&anon), "Аноним — 123.45 RUB");
    }
}
