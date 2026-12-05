//! The `server` binary: settings checks, migrations, background jobs, and the listener.
//!
//! Flags: `--healthcheck` (container healthcheck), `--migrate-only`,
//! `--send-test-email <address>` (check the SMTP settings), `--schema-hash` (the data model this
//! build serves, used by `deploy/test/drill.py`), `--openapi` (the web API's description),
//! `--record-types` (its row types), `--openapi-v1` (the public API's description),
//! `--repair-integrity` (`repair`),
//! `--adopt-workspace`, `--agent-token`, `--erase-account`, `--erase-workspace`, `--restart-syncs`, `--oauth-client`
//! and `--oauth-clients` (`operator`), `--send-test-error` (check `SENTRY_DSN`).
//!
//! Error reports (`SENTRY_DSN`, ADR 0033) start before the async runtime, as Sentry asks.
use bus::{Bus, MemoryBus, NatsBus};
use server::{build_state, config::Config, mail, router, webhook_router};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tracing_subscriber::{EnvFilter, Layer, layer::SubscriberExt, util::SubscriberInitExt};

/// Flags that answer at once: no error reports for them (the healthcheck runs every few seconds).
const QUICK_FLAGS: [&str; 5] = [
    "--healthcheck",
    "--openapi",
    "--openapi-v1",
    "--record-types",
    "--schema-hash",
];

fn main() -> anyhow::Result<()> {
    let quick = std::env::args().any(|a| QUICK_FLAGS.contains(&a.as_str()));
    let reports = match Config::from_env().error_reports {
        Some(settings) if !quick => {
            server::telemetry::errors::init(&settings, server::telemetry::report_source("server"))
        }
        _ => None,
    };
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(run(reports.is_some()))
}

async fn run(reports: bool) -> anyhow::Result<()> {
    if std::env::args().any(|a| a == "--healthcheck") {
        // Used by the container healthcheck (the runtime image has no curl).
        std::process::exit(if healthy(&Config::from_env().bind_addr) {
            0
        } else {
            1
        });
    }
    if std::env::args().any(|a| a == "--openapi") {
        print!("{}", server::web::openapi_json());
        return Ok(());
    }
    if std::env::args().any(|a| a == "--openapi-v1") {
        print!("{}", server::api_doc::openapi_v1_json());
        return Ok(());
    }
    if std::env::args().any(|a| a == "--record-types") {
        print!("{}", server::web::records::typescript::types());
        return Ok(());
    }
    if std::env::args().any(|a| a == "--schema-hash") {
        println!("{}", model::SCHEMA_HASH);
        return Ok(());
    }
    let otel = std::env::var("OTLP_ENDPOINT")
        .ok()
        .and_then(|ep| server::telemetry::otlp_layer(&ep, "tracklet-server"));
    // Each output has its own filter: the statement counter must see what the log leaves out.
    let filter = || EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,sqlx=warn".into());
    tracing_subscriber::registry()
        .with(server::measure::query_counter())
        .with(
            tracing_subscriber::fmt::layer()
                // Colour codes only for a person watching; a log collector reads plain text.
                .with_ansi(std::io::IsTerminal::is_terminal(&std::io::stdout()))
                .with_filter(filter()),
        )
        .with(otel.map(|layer| layer.with_filter(filter())))
        // `error!` events, to Sentry, whatever RUST_LOG says.
        .with(reports.then(server::telemetry::errors::layer))
        .init();
    let cfg = Config::from_env();
    cfg.validate().map_err(anyhow::Error::msg)?;
    if std::env::args().any(|a| a == "--send-test-error") {
        let id = server::telemetry::errors::send_test().map_err(anyhow::Error::msg)?;
        println!("test error report sent: event {id}");
        return Ok(());
    }
    let args: Vec<String> = std::env::args().collect();
    if let Some(at) = args.iter().position(|a| a == "--send-test-email") {
        let to = args
            .get(at + 1)
            .ok_or_else(|| anyhow::anyhow!("usage: --send-test-email <address>"))?;
        mail::Mailer::new(&cfg.smtp)?
            .send(to, mail::test_message(&cfg.public_url))
            .await?;
        tracing::info!("test email accepted by {}:{}", cfg.smtp.host, cfg.smtp.port);
        return Ok(());
    }
    if cfg.dev_auth {
        tracing::warn!("DEV_AUTH is on: anyone who reaches this server can sign in as anyone");
    }
    let metrics = metrics_exporter_prometheus::PrometheusBuilder::new()
        .install_recorder()
        .ok();
    let bus: Arc<dyn Bus> = match &cfg.nats_url {
        Some(url) => Arc::new(NatsBus::connect(url).await?),
        None => {
            tracing::warn!("NATS_URL not set: using the in-memory bus (single instance only)");
            Arc::new(MemoryBus::new())
        }
    };
    let st = build_state(cfg.clone(), bus, metrics).await?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == server::repair::FLAG) {
        // Maintenance instead of serving; touches the data only with `--apply`.
        return server::repair::run(&st, server::repair::Options::parse(&args)?).await;
    }
    sqlx::migrate!("../../migrations").run(&st.pg).await?;
    if std::env::args().any(|a| a == "--migrate-only") {
        tracing::info!("migrations applied");
        return Ok(());
    }

    if let Some(at) = args.iter().position(|a| {
        [
            server::operator::ADOPT,
            server::operator::AGENT,
            server::operator::FORMAT,
            server::operator::IMPORT,
            server::operator::ERASE,
            server::operator::ERASE_WORKSPACE,
            server::operator::REVIEW,
            server::operator::RESTART_SYNCS,
            server::operator::OAUTH_CLIENT,
            server::operator::OAUTH_CLIENTS,
            server::operator::VAULT_RESEAL,
            server::operator::CONNECT_TOKEN,
        ]
        .contains(&a.as_str())
    }) {
        return server::operator::run(&st, &args[at..]).await;
    }

    server::billing::reconcile(&st).await?;
    server::reindex::run_once(&st).await?;
    server::review::close(&st).await?;

    if cfg.read_cache_warm > 0 {
        tokio::spawn(server::web::warm(st.clone(), cfg.read_cache_warm));
    }

    // Say early (and without blocking the start) when sign-in mails cannot be delivered.
    let mailer = st.mailer.clone();
    tokio::spawn(async move {
        if let Err(e) = mailer.check().await {
            tracing::warn!(error = %e, "mail server not reachable: email sign-in will fail");
        }
    });

    // The periodic jobs, each run by one replica at a time.
    server::jobs::spawn(&st, server::push::Senders::from_config(&cfg)?);

    // A listener for the webhooks alone, so they can be published without the rest.
    if let Some(addr) = &cfg.webhook_bind_addr {
        let hooks = tokio::net::TcpListener::bind(addr).await?;
        tracing::info!(addr = %addr, "listening for webhooks only");
        let app = webhook_router(st.clone()).into_make_service_with_connect_info::<SocketAddr>();
        tokio::spawn(async move {
            if let Err(e) = axum::serve(hooks, app).await {
                tracing::error!(error = %e, "the webhook listener stopped");
            }
        });
    }

    let listener = tokio::net::TcpListener::bind(&cfg.bind_addr).await?;
    let web = st.web.clone();
    tracing::info!(addr = %cfg.bind_addr, instance = %cfg.instance_id, "tracklet server listening");
    // The peer address is what sign-in rate limits count (see `throttle`).
    axum::serve(
        listener,
        router(st).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        stop_signal().await;
        web.close_streams();
    })
    .await?;
    Ok(())
}

/// Ctrl-C, or the SIGTERM of `docker stop` (ignored by default for a container's first process).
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

/// `GET /healthz` of the server on this machine answers 200 (the database answers it).
fn healthy(bind_addr: &str) -> bool {
    use std::io::{Read, Write};
    let addr = bind_addr
        .replace("0.0.0.0", "127.0.0.1")
        .replace("[::]", "[::1]");
    let probe = || -> std::io::Result<bool> {
        let addr = std::net::ToSocketAddrs::to_socket_addrs(&addr)?
            .next()
            .ok_or(std::io::ErrorKind::AddrNotAvailable)?;
        let mut s = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(2))?;
        s.set_read_timeout(Some(Duration::from_secs(2)))?;
        s.write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
        let mut head = [0u8; 15];
        s.read_exact(&mut head)?;
        Ok(head.starts_with(b"HTTP/1.1 200"))
    };
    probe().unwrap_or(false)
}
