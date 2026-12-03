//! Tracing for the server: the OTLP exporter (the shared `telemetry` crate, also used by the
//! desktop and bench clients) and the span each request runs in.
//!
//! Error reports (`errors`, ADR 0033) are started by the binaries, with `report_source`.
//!
//! Owns: `request_span`, `request_done`, `report_source`. Not allowed: recording anything about a request but its
//! method, route and status.
use axum::{
    extract::{MatchedPath, Request},
    response::Response,
};
use std::time::Duration;
pub use telemetry::*;
use tracing::{Span, field::Empty};

/// The span of a request: its method, the route's pattern (never the path, which can hold ids and
/// tokens) and, when traces are exported, the trace id, so that a log line leads to its trace.
/// The health check and the metrics are asked for all the time and get none.
pub fn request_span(request: &Request) -> Span {
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or("unmatched", MatchedPath::as_str);
    if matches!(route, "/healthz" | "/metrics") {
        return Span::none();
    }
    let method = request.method();
    let span = tracing::info_span!(
        "request",
        %method,
        route,
        status = Empty,
        trace_id = Empty,
        otel.name = %format_args!("{method} {route}"),
        otel.kind = "server",
    );
    if let Some(id) = trace_id(&span) {
        // As text, so that the log reads `trace_id=…` without quotes.
        span.record("trace_id", tracing::field::display(id));
    }
    span
}

/// Note the answer's status on the request's span.
pub fn request_done<B>(response: &Response<B>, _: Duration, span: &Span) {
    span.record("status", response.status().as_u16());
}

/// Who sends the error reports of `component` (`server` or `worker`): one Sentry project,
/// `tracklet-server`, for both; the crates whose frames are ours.
pub fn report_source(component: &'static str) -> errors::Source {
    errors::Source {
        surface: "server",
        component,
        in_app: &[
            "server",
            "worker",
            "sync_server",
            "connectors",
            "bus",
            "model",
            "protocol",
            "telemetry",
        ],
    }
}
