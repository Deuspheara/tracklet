//! The `worker` binary: the same settings as the server (`DATABASE_URL`, `NATS_URL`,
//! `TEMPORAL_ADDRESS`, the GitHub App's). `--healthcheck` answers whether the database and
//! Temporal can be reached.
use bus::{Bus, MemoryBus, NatsBus};
use server::{config::Config, integrations::outbox, state_from_pool};
use std::sync::Arc;
use std::time::Duration;
use tracing_subscriber::EnvFilter;

/// The worker writes one thing at a time per connection: a small pool is plenty, and Postgres
/// allows 100 connections in all.
const DB_CONNECTIONS: u32 = 8;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cfg = Config::from_env();
    let temporal = cfg
        .temporal
        .clone()
        .ok_or_else(|| anyhow::anyhow!("set TEMPORAL_ADDRESS"))?;
    if std::env::args().any(|a| a == "--healthcheck") {
        let healthy = tokio::time::timeout(Duration::from_secs(5), async {
            sqlx::PgPool::connect(&cfg.database_url).await?;
            outbox::connect(&temporal).await?;
            anyhow::Ok(())
        })
        .await;
        std::process::exit(if matches!(healthy, Ok(Ok(()))) { 0 } else { 1 });
    }
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,sqlx=warn".into());
    tracing_subscriber::fmt().with_env_filter(filter).init();
    cfg.validate().map_err(anyhow::Error::msg)?;
    let bus: Arc<dyn Bus> = match &cfg.nats_url {
        Some(url) => Arc::new(NatsBus::connect(url).await?),
        None => {
            tracing::warn!("NATS_URL not set: open apps will not hear of the worker's changes");
            Arc::new(MemoryBus::new())
        }
    };
    let pg = sqlx::postgres::PgPoolOptions::new()
        .max_connections(DB_CONNECTIONS)
        .connect(&cfg.database_url)
        .await?;
    let st = state_from_pool(cfg, pg, bus, None)?;
    // Temporal may start after us; the server makes the tables.
    let client = loop {
        let ready = async {
            sqlx::query("SELECT 1 FROM connections LIMIT 0")
                .execute(&st.pg)
                .await?;
            outbox::connect(&temporal).await
        };
        match ready.await {
            Ok(client) => break client,
            Err(e) => {
                tracing::info!(error = %e, "waiting for the database and Temporal");
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }
    };
    tracing::info!(queue = %temporal.task_queue, "tracklet worker serving");
    worker::run(st, client, &temporal.task_queue, stop_signal()).await
}

/// Ctrl-C, or the SIGTERM of `docker stop`.
async fn stop_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}
