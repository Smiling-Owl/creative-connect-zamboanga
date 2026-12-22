#![forbid(unsafe_code)]

use std::time::Duration;

use axum::http::header::{HeaderName, AUTHORIZATION, CONTENT_TYPE};
use axum::http::{HeaderValue, Method};
use junto_api::config::Config;
use junto_api::jobs::{enqueue_scheduled_digests, process_next_job};
use junto_api::metrics::MetricsRegistry;
use junto_api::notifications::NotificationClient;
use junto_api::observability::ErrorReporter;
use junto_api::routes::{self, AppState};
use junto_api::security::AuthRateLimiter;
use junto_api::storage::ObjectStorage;
use sqlx::postgres::PgPoolOptions;
use tokio::sync::watch;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .json()
        .init();

    let cfg = Config::from_env()?;
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&cfg.database_url)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;

    let storage = ObjectStorage::from_env();
    let notifier = NotificationClient::from_env();

    let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
    let worker_pool = pool.clone();
    let worker_handle = tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(5));
        loop {
            tokio::select! {
                _ = interval.tick() => {
                    loop {
                        match process_next_job(&worker_pool, &notifier).await {
                            Ok(true) => continue,
                            Ok(false) => break,
                            Err(err) => {
                                tracing::error!(error = %err, "background job poll failed");
                                break;
                            }
                        }
                    }
                }
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        tracing::info!("background job worker shutting down");
                        break;
                    }
                }
            }
        }
    });

    let scheduler_pool = pool.clone();
    let mut scheduler_shutdown_rx = shutdown_tx.subscribe();
    let scheduler_handle = tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(3600));
        loop {
            tokio::select! {
                _ = interval.tick() => {
                    if let Err(err) = enqueue_scheduled_digests(&scheduler_pool).await {
                        tracing::error!(error = %err, "scheduled digest enqueue failed");
                    }
                }
                _ = scheduler_shutdown_rx.changed() => {
                    if *scheduler_shutdown_rx.borrow() {
                        tracing::info!("scheduled digest task shutting down");
                        break;
                    }
                }
            }
        }
    });

    let cors = CorsLayer::new()
        .allow_origin(cfg.cors_origin.parse::<HeaderValue>()?)
        .allow_methods([Method::GET, Method::POST, Method::PATCH, Method::DELETE])
        .allow_headers([
            CONTENT_TYPE,
            AUTHORIZATION,
            HeaderName::from_static("idempotency-key"),
        ])
        .allow_credentials(true);

    let app = routes::router(AppState {
        pool,
        cookie_secure: cfg.session_cookie_secure,
        allowed_origin: cfg.cors_origin,
        storage,
        rate_limiter: AuthRateLimiter::from_env(),
        metrics: MetricsRegistry::new_arc(),
        metrics_bearer_token: cfg.metrics_bearer_token,
        error_reporter: ErrorReporter::from_env(),
    })
    .layer(cors)
    .layer(TraceLayer::new_for_http());

    let listener = tokio::net::TcpListener::bind(cfg.bind_addr).await?;
    tracing::info!(addr = %cfg.bind_addr, "junto-api listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal(shutdown_tx))
        .await?;

    let _ = worker_handle.await;
    let _ = scheduler_handle.await;
    Ok(())
}

async fn shutdown_signal(shutdown_tx: watch::Sender<bool>) {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutdown signal received");
    let _ = shutdown_tx.send(true);
}
