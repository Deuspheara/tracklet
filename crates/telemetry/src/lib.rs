//! OTLP trace export (gRPC to the collector). Enabled by `OTLP_ENDPOINT`; spans carry `tx_id` / `sync_id`.
use opentelemetry::KeyValue;
use opentelemetry::trace::TracerProvider as _;
use opentelemetry_otlp::WithExportConfig;
use opentelemetry_sdk::{Resource, runtime, trace::TracerProvider};
use tracing_subscriber::registry::LookupSpan;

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
    let provider = TracerProvider::builder()
        .with_batch_exporter(exporter, runtime::Tokio)
        .with_resource(Resource::new([KeyValue::new("service.name", service)]))
        .build();
    let tracer = provider.tracer(service);
    opentelemetry::global::set_tracer_provider(provider);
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
    opentelemetry::global::shutdown_tracer_provider();
}
