//! Tracklet server: sign-in and auth, sync gateway (WebSocket + HTTP), public API, web app API.
pub mod admin;
pub mod ai;
pub mod api;
pub mod api_agent;
pub mod api_branch;
pub mod api_bulk;
mod api_bulk_view;
pub mod api_changes;
pub mod api_checkpoint;
pub mod api_description;
pub mod api_doc;
pub mod api_docs_page;
pub mod api_issue_fields;
pub mod api_labels;
pub mod api_planning;
pub mod api_projects;
pub mod api_subscription;
pub mod app_links;
pub mod attachment_links;
pub mod attachments;
pub mod auth;
pub mod authz;
pub mod billing;
pub mod billing_stripe;
pub mod change_authors;
pub mod change_origins;
pub mod cli;
pub mod clock;
pub mod config;
pub mod erase;
pub mod erase_workspace;
pub mod error;
pub mod github;
pub mod hub;
pub mod i18n;
pub mod import;
pub mod inbound;
pub mod integrations;
pub mod jobs;
pub mod link_previews;
pub mod mail;
pub mod mail_count;
mod mail_error;
pub mod mail_html;
pub mod mail_suppress;
pub mod mcp;
pub mod measure;
pub mod notify_mail;
pub mod oauth;
pub mod operator;
pub mod outgoing;
pub mod outside;
pub mod previews;
pub mod public_pages;
pub mod push;
pub mod ratelimit;
pub mod reindex;
pub mod repair;
pub mod reports;
pub mod review;
pub mod signin;
pub mod signin_page;
pub mod snapshots;
pub mod state;
pub mod sync_http;
mod sync_room;
pub mod telemetry;
pub mod throttle;
pub mod usage;
pub mod vault;
pub mod web;

use axum::{Router, extract::State, http::StatusCode, routing::get};
use bus::Bus;
use config::Config;
use protocol::Codec;
use std::sync::Arc;
use sync_server::{Engine, PgStore, SystemClock};
use tower_http::{compression::CompressionLayer, cors::CorsLayer, trace::TraceLayer};

pub use state::AppState;

pub fn router(st: AppState) -> Router {
    let api = Router::new()
        .route("/healthz", get(healthz))
        .route("/metrics", get(metrics))
        .merge(auth::routes())
        .merge(billing::routes())
        .merge(signin_page::routes())
        .merge(public_pages::routes())
        .merge(api_docs_page::routes())
        .merge(app_links::routes())
        .merge(admin::routes())
        .merge(sync_http::routes())
        .merge(integrations::routes())
        .merge(import::runs::routes())
        .merge(integrations::browser_routes())
        .merge(ai::routes())
        .merge(ai::public_routes())
        .merge(api::routes())
        .merge(api_projects::routes())
        .merge(api_agent::routes())
        .merge(api_branch::routes())
        .merge(api_checkpoint::routes())
        .merge(api_subscription::routes())
        .merge(api_changes::routes())
        .merge(api_description::routes())
        .merge(api_bulk::routes())
        .merge(api_planning::routes())
        .merge(github::routes())
        .merge(outgoing::routes())
        .merge(inbound::admin_routes())
        .merge(inbound::webhook_routes())
        .merge(oauth::routes())
        .merge(billing_stripe::routes());
    crate::mcp::with_mcp(api, st.clone())
        .layer(CorsLayer::permissive())
        // Merged after the CORS layer: the browser app is served from this origin and signs in
        // with a cookie, so its API answers no other origin. Signing in answers no other
        // origin either: a page of another site cannot make this server send sign-in mails.
        .merge(signin::routes())
        .merge(web::router(st.clone()))
        // The WebSocket and bootstrap frames are already zstd-framed; compression only helps JSON.
        // zstd, Brotli or gzip, as the client accepts.
        .layer(CompressionLayer::new())
        .layer(axum::middleware::from_fn(measure::record))
        .layer(axum::middleware::from_fn_with_state(
            st.cfg.public_url.starts_with("https://"),
            response_headers,
        ))
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(telemetry::request_span)
                .on_response(telemetry::request_done),
        )
        .with_state(st)
}

/// The router of the webhook listener (`WEBHOOK_BIND_ADDR`): safe to publish, even from a server
/// whose main address only this machine may reach.
pub fn webhook_router(st: AppState) -> Router {
    github::webhook_routes()
        .merge(integrations::webhook_routes())
        .merge(inbound::webhook_routes())
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(telemetry::request_span)
                .on_response(telemetry::request_done),
        )
        .with_state(st)
}

/// Headers every answer carries unless the handler (or the proxy in front) already set them.
async fn response_headers(
    State(https): State<bool>,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    use axum::http::{HeaderName, HeaderValue, header};
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    let mut set = |name: HeaderName, value: &'static str| {
        h.entry(name).or_insert(HeaderValue::from_static(value));
    };
    set(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    if https {
        set(header::STRICT_TRANSPORT_SECURITY, "max-age=31536000");
    }
    res
}

async fn healthz(State(st): State<AppState>) -> (StatusCode, &'static str) {
    if st.database_answers().await {
        (StatusCode::OK, "ok")
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "db unavailable")
    }
}

async fn metrics(State(st): State<AppState>) -> String {
    st.metrics.as_ref().map(|h| h.render()).unwrap_or_default()
}

/// Build the application state from configuration (shared by the binary and tests).
pub async fn build_state(
    cfg: Config,
    bus: Arc<dyn Bus>,
    metrics: Option<metrics_exporter_prometheus::PrometheusHandle>,
) -> anyhow::Result<AppState> {
    let pg = sqlx::postgres::PgPoolOptions::new()
        .max_connections(32)
        .connect(&cfg.database_url)
        .await?;
    state_from_pool(cfg, pg, bus, metrics)
}

/// Same as [`build_state`] with an existing pool (integration tests use `sqlx::test` pools).
pub fn state_from_pool(
    cfg: Config,
    pg: sqlx::PgPool,
    bus: Arc<dyn Bus>,
    metrics: Option<metrics_exporter_prometheus::PrometheusHandle>,
) -> anyhow::Result<AppState> {
    let store = PgStore::new(pg.clone());
    let engine = Arc::new(Engine::new(
        Arc::new(store.clone()),
        bus.clone(),
        Arc::new(SystemClock),
    ));
    let hub = hub::Hub::new(bus.clone(), Codec::default());
    let mailer = mail::Mailer::new(&cfg.smtp)?.with_fallback(cfg.smtp_fallback.as_ref())?;
    let blobs = snapshots::blobs_from(&cfg);
    let limiter = Arc::new(ratelimit::RateLimiter::new(cfg.rate_limit_per_sec));
    let web = Arc::new(web::WebState::new(cfg.read_cache_bytes));
    let integrations = Arc::new(integrations::Integrations::new(&cfg, pg.clone())?);
    Ok(AppState {
        cfg: Arc::new(cfg),
        pg,
        store,
        engine,
        hub,
        bus,
        limiter,
        sync_room: Default::default(),
        mailer,
        metrics,
        blobs,
        webhooks: Default::default(),
        web,
        integrations,
        http: reqwest::Client::new(),
    })
}
