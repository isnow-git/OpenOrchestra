//! Minimal example: initialize observability and record a few events.
//!
//! Run with: `cargo run -p openorchestra-observability --example basic_init`
//!
//! With Prometheus exporter:
//!   `cargo run -p openorchestra-observability --example basic_init --features prometheus`
//!   Then `curl http://127.0.0.1:9464/metrics` in another terminal.

use obs::events::{CacheEvent, LatencyEvent, Outcome, RoutingDecision, TokenEvent};
use obs::recorder::{DefaultRecorder, MetricsRecorder};
use openorchestra_observability as obs;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Set up tracing + (no-op) metrics.
    obs::Builder::new()
        .format(obs::tracing::Format::Pretty)
        .skip_metrics_install() // we install Prometheus below if enabled
        .install()?;

    // 2. Optionally install the Prometheus exporter.
    #[cfg(feature = "prometheus")]
    obs::exporters::prometheus::install(None)?;

    // 3. Use the recorder.
    let recorder = DefaultRecorder;

    recorder.record_tokens(&TokenEvent {
        provider: "anthropic".into(),
        model: "claude-sonnet-4-20250514".into(),
        tokens_in: 1024,
        tokens_out: 256,
    });

    recorder.record_routing(&RoutingDecision {
        target: "anthropic:claude-sonnet-4-20250514".into(),
        reason: "high_quality_required".into(),
    });

    recorder.record_cache(&CacheEvent {
        kind: "semantic".into(),
        hit: false,
    });

    recorder.record_latency(&LatencyEvent {
        operation: "llm.request".into(),
        millis: 842,
        outcome: Outcome::Success,
    });

    ::tracing::info!("done");

    // Keep the process alive briefly so Prometheus has time to be scraped
    // when running the example interactively.
    #[cfg(feature = "prometheus")]
    {
        println!("Prometheus endpoint: http://127.0.0.1:9464/metrics");
        println!("Sleeping 30s — try `curl http://127.0.0.1:9464/metrics`");
        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
    }

    Ok(())
}
