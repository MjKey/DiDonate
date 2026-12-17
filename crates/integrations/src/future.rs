use async_trait::async_trait;

use crate::{DonationForwarder, ForwardError, ForwardResult, NormalizedDonation};

#[derive(Debug, Default)]
pub struct DonatePayForwarder;

#[async_trait]
impl DonationForwarder for DonatePayForwarder {
    fn provider_id(&self) -> &'static str {
        "donatepay"
    }

    async fn forward(&self, _donation: &NormalizedDonation) -> Result<ForwardResult, ForwardError> {
        Err(ForwardError::NotConfigured)
    }
}

#[derive(Debug, Default)]
pub struct StreamElementsForwarder;

#[async_trait]
impl DonationForwarder for StreamElementsForwarder {
    fn provider_id(&self) -> &'static str {
        "streamelements"
    }

    async fn forward(&self, _donation: &NormalizedDonation) -> Result<ForwardResult, ForwardError> {
        Err(ForwardError::NotConfigured)
    }
}

#[derive(Debug, Default)]
pub struct ObsWebSocketForwarder;

#[async_trait]
impl DonationForwarder for ObsWebSocketForwarder {
    fn provider_id(&self) -> &'static str {
        "obs_websocket"
    }

    async fn forward(&self, _donation: &NormalizedDonation) -> Result<ForwardResult, ForwardError> {
        Err(ForwardError::NotConfigured)
    }
}
