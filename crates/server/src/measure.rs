//! What each request costs: count, status, duration, response bytes and database statements, per
//! route, on `/metrics` (which only the host reaches; `deploy/routes.caddy`).
//!
//! Statements are counted from the records `sqlx` writes for each one it runs: `query_counter` is
//! a tracing layer the binary (and the budget test) installs beside its log output. A statement
//! counts for a request when it runs on the request's own task, which every read does; the
//! engine's group commit applies writes on a task of its own, so those show in the mutation
//! metrics instead. `BEGIN` and `COMMIT` are not recorded by `sqlx` and so are not counted.
//! Owns: `query_counter`, `record`. Not allowed: logging anything about a request but its route.
use axum::{
    body::Body,
    extract::{MatchedPath, Request},
    middleware::Next,
    response::Response,
};
use http_body::{Body as HttpBody, Frame, SizeHint};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::task::{Context, Poll};
use std::time::Instant;
use tracing::{Event, Level, Subscriber, subscriber::Interest};
use tracing_subscriber::{
    Layer, filter::Targets, layer::Context as LayerContext, registry::LookupSpan,
};

tokio::task_local! {
    /// The statements run so far by the request on this task.
    static STATEMENTS: Arc<AtomicU32>;
}

/// The target `sqlx` records statements under.
const STATEMENT: &str = "sqlx::query";

struct Count;

impl<S: Subscriber> Layer<S> for Count {
    fn register_callsite(&self, _: &'static tracing::Metadata<'static>) -> Interest {
        Interest::always()
    }

    fn on_event(&self, event: &Event<'_>, _: LayerContext<'_, S>) {
        if event.metadata().target() != STATEMENT {
            return;
        }
        // Outside a request (background jobs, the engine's writer) there is nothing to add to.
        let _ = STATEMENTS.try_with(|n| n.fetch_add(1, Ordering::Relaxed));
    }
}

/// The layer that counts statements. It carries its own filter, so the other layers' filters
/// must be given to them (`Layer::with_filter`), not to the whole subscriber.
pub fn query_counter<S>() -> impl Layer<S>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    Count.with_filter(Targets::new().with_target(STATEMENT, Level::DEBUG))
}

/// Counts what one request costs. Outermost, so that bytes are those sent after compression.
pub async fn record(request: Request, next: Next) -> Response {
    let method = request.method().as_str().to_owned();
    // The route's pattern, never the path: ids would make a series per row.
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or_else(|| "unmatched".to_owned(), |p| p.as_str().to_owned());
    let statements = Arc::new(AtomicU32::new(0));
    let started = Instant::now();
    let response = STATEMENTS
        .scope(statements.clone(), next.run(request))
        .await;

    let status = response.status().as_u16().to_string();
    metrics::counter!("tracklet_http_requests_total",
        "method" => method.clone(), "route" => route.clone(), "status" => status)
    .increment(1);
    metrics::histogram!("tracklet_http_request_seconds",
        "method" => method.clone(), "route" => route.clone())
    .record(started.elapsed().as_secs_f64());
    metrics::histogram!("tracklet_http_db_queries",
        "method" => method.clone(), "route" => route.clone())
    .record(f64::from(statements.load(Ordering::Relaxed)));

    let (parts, body) = response.into_parts();
    Response::from_parts(
        parts,
        Body::new(Counted {
            body,
            sent: 0,
            method,
            route,
        }),
    )
}

/// A response body that says how long it was once it is done with, however it ends.
struct Counted {
    body: Body,
    sent: u64,
    method: String,
    route: String,
}

impl HttpBody for Counted {
    type Data = <Body as HttpBody>::Data;
    type Error = <Body as HttpBody>::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        let polled = Pin::new(&mut self.body).poll_frame(cx);
        if let Poll::Ready(Some(Ok(frame))) = &polled
            && let Some(data) = frame.data_ref()
        {
            self.sent += data.len() as u64;
        }
        polled
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        metrics::histogram!("tracklet_http_response_bytes",
            "method" => std::mem::take(&mut self.method),
            "route" => std::mem::take(&mut self.route))
        .record(self.sent as f64);
    }
}
