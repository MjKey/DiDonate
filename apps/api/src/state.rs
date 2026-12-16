use std::sync::Arc;

use sqlx::PgPool;

use crate::config::AppConfig;
use crate::rate_limit::RateLimiter;
use crate::relay::RelayStore;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub http: reqwest::Client,
    pub config: AppConfig,
    pub rate_limiter: Arc<RateLimiter>,
    pub relay: Arc<RelayStore>,
}
