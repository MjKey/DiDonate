mod auth;
mod cabinet;
mod config;
mod cookies;
mod error;
mod public;
mod rate_limit;
mod relay;
mod state;
mod storage_mode;
mod validation;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::http::header::{AUTHORIZATION, CONTENT_TYPE, COOKIE};
use axum::http::{HeaderValue, Method};
use axum::routing::{get, patch, post, put};
use axum::Router;
use sqlx::postgres::PgPoolOptions;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tracing::info;
use tracing_subscriber::EnvFilter;

use crate::config::AppConfig;
use crate::rate_limit::RateLimiter;
use crate::relay::RelayStore;
use crate::state::AppState;

fn build_cors_layer(public_origin: &str) -> CorsLayer {
    let parsed_origin = public_origin
        .parse::<HeaderValue>()
        .unwrap_or_else(|_| HeaderValue::from_static("https://di.mjkey.ru"));

    CorsLayer::new()
        .allow_origin(parsed_origin)
        .allow_credentials(true)
        .allow_headers([AUTHORIZATION, CONTENT_TYPE, COOKIE])
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
}

pub fn build_router(state: AppState) -> Router {
    let cors = build_cors_layer(&state.config.public_origin);

    Router::new()
        .route("/health", get(public::health))
        .route("/api/v1/health", get(public::health))
        .route("/api/v1/banks", get(public::list_banks))
        .route("/api/v1/public/pages/{slug}", get(public::get_public_page))
        .route("/api/v1/auth/twitch", get(auth::twitch_start))
        .route("/api/v1/auth/twitch/callback", get(auth::twitch_callback))
        .route(
            "/api/v1/auth/desktop/exchange",
            post(auth::desktop_exchange),
        )
        .route("/api/v1/relay/ws", get(relay::relay_ws))
        .route("/api/v1/auth/logout", post(auth::logout))
        .route("/api/v1/auth/logout-all", post(auth::logout_all))
        .route(
            "/api/v1/me",
            get(cabinet::get_me).delete(auth::delete_account),
        )
        .route(
            "/api/v1/me/storage-mode",
            get(storage_mode::get_storage_mode).put(storage_mode::update_storage_mode),
        )
        .route("/api/v1/me/page", put(cabinet::update_page))
        .route(
            "/api/v1/me/payment-methods",
            post(cabinet::create_payment_method),
        )
        .route(
            "/api/v1/me/payment-methods/import",
            post(cabinet::import_payment_methods),
        )
        .route(
            "/api/v1/me/payment-methods/reorder",
            put(cabinet::reorder_payment_methods),
        )
        .route(
            "/api/v1/me/payment-methods/{id}",
            patch(cabinet::update_payment_method).delete(cabinet::delete_payment_method),
        )
        .route("/api/v1/me/audit", get(cabinet::get_audit_logs))
        .with_state(state)
        .layer(cors)
        .layer(TraceLayer::new_for_http())
}

#[tokio::main]
async fn main() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let config = AppConfig::from_env().expect("invalid server configuration");
    let addr: SocketAddr = config
        .listen_addr
        .parse()
        .expect("API_LISTEN_ADDR must be a valid socket address");

    let db = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
        .await
        .expect("failed to connect to PostgreSQL");

    sqlx::migrate!("./migrations")
        .run(&db)
        .await
        .expect("failed to run database migrations");

    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .expect("failed to initialize HTTP client");

    let state = AppState {
        db,
        http,
        config,
        rate_limiter: Arc::new(RateLimiter::default()),
        relay: Arc::new(RelayStore::default()),
    };

    info!(%addr, "starting didonate-api");
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind TCP listener");
    axum::serve(listener, build_router(state))
        .await
        .expect("server terminated unexpectedly");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn health_and_banks_endpoints_work() {
        let axum::Json(h) = public::health().await;
        assert_eq!(h.status, "ok");

        let axum::Json(b) = public::list_banks().await;
        assert_eq!(b.banks.len(), 8);
    }
}
