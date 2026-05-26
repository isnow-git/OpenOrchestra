//! OTLP exporter for traces.
//!
//! Wires an OpenTelemetry tracer to the `tracing` ecosystem so that spans
//! created with the `tracing` macros are exported via gRPC OTLP.
//!
//! Endpoint defaults to `http://localhost:4317` (`OTel` Collector default).
//! Override via the `OTEL_EXPORTER_OTLP_ENDPOINT` environment variable.

use opentelemetry::{trace::TracerProvider as _, KeyValue};
use opentelemetry_otlp::WithExportConfig;
use opentelemetry_sdk::{runtime, trace::TracerProvider, Resource};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter, Registry};

/// Errors specific to OTLP setup.
#[derive(Debug, thiserror::Error)]
pub enum OtlpError {
    /// Underlying OpenTelemetry error.
    #[error("opentelemetry: {0}")]
    OpenTelemetry(String),
    /// Subscriber install failure.
    #[error("subscriber: {0}")]
    Subscriber(String),
}

/// Install a tracing subscriber that exports spans via OTLP.
///
/// `service_name` is reported as the `OTel` `service.name` resource attribute.
///
/// Must be called from within a Tokio runtime context (the OTLP exporter
/// spawns background tasks on the active runtime).
///
/// # Errors
///
/// Returns an error if the exporter cannot be initialized or the global
/// subscriber is already set.
pub fn install(service_name: impl Into<String>) -> Result<(), OtlpError> {
    let endpoint = std::env::var("OTEL_EXPORTER_OTLP_ENDPOINT")
        .unwrap_or_else(|_| "http://localhost:4317".to_string());

    let exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_tonic()
        .with_endpoint(endpoint)
        .build()
        .map_err(|e| OtlpError::OpenTelemetry(e.to_string()))?;

    let provider = TracerProvider::builder()
        .with_batch_exporter(exporter, runtime::Tokio)
        .with_resource(Resource::new([KeyValue::new(
            "service.name",
            service_name.into(),
        )]))
        .build();

    let tracer = provider.tracer("openorchestra");
    let otel_layer = tracing_opentelemetry::layer().with_tracer(tracer);

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    Registry::default()
        .with(filter)
        .with(otel_layer)
        .with(tracing_subscriber::fmt::layer().compact())
        .try_init()
        .map_err(|e: tracing_subscriber::util::TryInitError| {
            OtlpError::Subscriber(e.to_string())
        })?;

    Ok(())
}
