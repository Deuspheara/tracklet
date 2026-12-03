//! Tracing for the server and clients: OTLP trace export (gRPC to the collector), enabled by
//! `OTLP_ENDPOINT`; spans carry `tx_id` / `sync_id`. `release`: the names Sentry events carry
//! (release, environment, commit). With the `sentry` feature, `errors` sends error reports
//! (server and worker).
use opentelemetry::trace::TracerProvider as _;
use opentelemetry_otlp::WithExportConfig;
use opentelemetry_sdk::{Resource, trace::SdkTracerProvider};
use std::sync::OnceLock;
use tracing_subscriber::registry::LookupSpan;

pub mod release;

/// Kept so that `shutdown` can send what is still waiting.
static PROVIDER: OnceLock<SdkTracerProvider> = OnceLock::new();

/// Call inside a Tokio runtime: the exporter's connection runs on it.
pub fn otlp_layer<S>(
    endpoint: &str,
    service: &'static str,
) -> Option<tracing_opentelemetry::OpenTelemetryLayer<S, opentelemetry_sdk::trace::Tracer>>
where
    S: tracing::Subscriber + for<'a> LookupSpan<'a>,
{
    let exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_tonic()
        .with_endpoint(endpoint)
        .build()
        .ok()?;
    let provider = SdkTracerProvider::builder()
        .with_batch_exporter(exporter)
        .with_resource(Resource::builder().with_service_name(service).build())
        .build();
    let tracer = provider.tracer(service);
    opentelemetry::global::set_tracer_provider(provider.clone());
    // A second call keeps the first provider for `shutdown`: a program makes only one.
    let _ = PROVIDER.set(provider);
    Some(tracing_opentelemetry::layer().with_tracer(tracer))
}

/// The id of the trace `span` belongs to, when it is exported: for a log line to name it.
pub fn trace_id(span: &tracing::Span) -> Option<String> {
    use opentelemetry::trace::TraceContextExt;
    use tracing_opentelemetry::OpenTelemetrySpanExt;
    let context = span.context();
    let found = context.span().span_context().clone();
    (found.is_valid() && found.is_sampled()).then(|| found.trace_id().to_string())
}

/// Flush buffered spans (call before a short-lived process exits).
pub fn shutdown() {
    if let Some(provider) = PROVIDER.get() {
        // Nothing to do about spans that could not be sent as the program ends.
        let _ = provider.shutdown();
    }
}

#[cfg(feature = "sentry")]
pub mod errors;
