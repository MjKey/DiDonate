use std::env;
use std::net::SocketAddr;

use axum::http::{HeaderValue, Method};
use axum::routing::get;
use axum::{Json, Router};
use donate_core::{all_banks, BankDto, BanksResponse, HealthResponse};
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tracing::info;
use tracing_subscriber::EnvFilter;

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        service: "didonate-api",
        version: env!("CARGO_PKG_VERSION"),
    })
}

async fn list_banks() -> Json<BanksResponse> {
    let banks = all_banks().iter().map(BankDto::from).collect();
    Json(BanksResponse { banks })
}

fn build_cors_layer() -> CorsLayer {
    let origin = env::var("PUBLIC_ORIGIN").unwrap_or_else(|_| "https://di.mjkey.ru".to_owned());
    let parsed_origin = origin
        .parse::<HeaderValue>()
        .unwrap_or_else(|_| HeaderValue::from_static("https://di.mjkey.ru"));

    CorsLayer::new().allow_origin(parsed_origin).allow_methods([
        Method::GET,
        Method::POST,
        Method::PUT,
        Method::PATCH,
        Method::DELETE,
    ])
}

pub fn build_router() -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/api/v1/health", get(health))
        .route("/api/v1/banks", get(list_banks))
        .layer(build_cors_layer())
        .layer(TraceLayer::new_for_http())
}

#[tokio::main]
async fn main() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let listen_addr = env::var("API_LISTEN_ADDR").unwrap_or_else(|_| "0.0.0.0:3111".to_owned());
    let addr: SocketAddr = listen_addr
        .parse()
        .expect("API_LISTEN_ADDR must be a valid socket address");

    info!(%addr, "starting didonate-api");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind TCP listener");
    axum::serve(listener, build_router())
        .await
        .expect("server terminated unexpectedly");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn health_returns_ok_status() {
        let Json(resp) = health().await;
        assert_eq!(resp.status, "ok");
        assert_eq!(resp.service, "didonate-api");
    }

    #[tokio::test]
    async fn list_banks_returns_all_supported_banks() {
        let Json(resp) = list_banks().await;
        assert_eq!(resp.banks.len(), 8);
        assert_eq!(resp.banks[0].short_name, "Т-Банк");
    }

    #[test]
    fn router_builds_without_panics() {
        let _ = build_router();
    }
}
