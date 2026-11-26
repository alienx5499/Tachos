//! Composition only: read config, connect adapters, run the refresh job and the HTTP server.

use std::sync::{Arc, RwLock};
use std::time::Duration;
use tachos_guard::adapters::health_webhook::FeatureHealthWebhook;
use tachos_guard::adapters::http::{LatestReport, router};
use tachos_guard::adapters::plan_file::read_plan;
use tachos_guard::adapters::postgres::{self, PgStore};
use tachos_guard::application::refresh::refresh_once;
use tachos_guard::domain::health::HealthStatus;
use tachos_guard::domain::plan::Plan;

struct Config {
    database_url: String,
    plan_path: String,
    bind: String,
    refresh: Duration,
    health_webhook_url: Option<String>,
    public_results_url: String,
}

fn config() -> Result<Config, String> {
    let need = |k: &str| std::env::var(k).map_err(|_| format!("missing env {k}"));
    Ok(Config {
        database_url: need("DATABASE_URL")?,
        plan_path: need("PLAN_PATH")?,
        bind: std::env::var("BIND").unwrap_or_else(|_| "0.0.0.0:8080".into()),
        refresh: Duration::from_secs(
            std::env::var("REFRESH_SECONDS")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(60),
        ),
        health_webhook_url: std::env::var("HEALTH_WEBHOOK_URL")
            .ok()
            .filter(|s| !s.is_empty()),
        public_results_url: std::env::var("PUBLIC_RESULTS_URL")
            .unwrap_or_else(|_| "http://localhost:8080/".into()),
    })
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let cfg = config()?;
    let plan = read_plan(&cfg.plan_path)?;
    let store = postgres::connect(&cfg.database_url).await?;
    let missing = store.missing_columns().await?;
    if !missing.is_empty() {
        return Err(format!(
            "Flagsmith event table lacks columns {missing:?}; pin a known Flagsmith image"
        )
        .into());
    }
    let notifier = cfg.health_webhook_url.clone().map(|url| {
        FeatureHealthWebhook::new(reqwest::Client::new(), url, cfg.public_results_url.clone())
    });
    let latest = LatestReport::default();
    tokio::spawn(refresh_loop(
        store,
        plan,
        notifier,
        latest.clone(),
        cfg.refresh,
    ));

    let listener = tokio::net::TcpListener::bind(&cfg.bind).await?;
    tracing::info!(bind = %cfg.bind, "guard.listening");
    axum::serve(listener, router(latest))
        .with_graceful_shutdown(shutdown())
        .await?;
    Ok(())
}

async fn refresh_loop(
    store: PgStore,
    plan: Plan,
    notifier: Option<FeatureHealthWebhook>,
    latest: LatestReport,
    every: Duration,
) {
    let mut ticker = tokio::time::interval(every);
    let mut health: Option<HealthStatus> = None;
    loop {
        ticker.tick().await;
        let publish = |report| publish(&latest, report);
        health = refresh_once(
            &store,
            &plan,
            notifier.as_ref(),
            publish,
            health,
            chrono::Utc::now(),
        )
        .await;
    }
}

fn publish(latest: &LatestReport, report: Arc<tachos_guard::domain::report::Report>) {
    let lock: &RwLock<_> = latest;
    if let Ok(mut slot) = lock.write() {
        *slot = Some(report);
    }
}

async fn shutdown() {
    let _ = tokio::signal::ctrl_c().await;
}
