# openorchestra-observability

Foundational tracing, metrics, and exporters for the [OpenOrchestra](https://github.com/isnow-git/openorchestra) workspace.

This crate is the transverse observability layer of the workspace. It defines:

- The **high-level setup API**: `init()` and `Builder` for one-shot subscriber and metrics initialization.
- The **recording abstraction**: `MetricsRecorder` trait, with `DefaultRecorder` (fans out to `tracing` and `metrics`) and `NoopRecorder` (tests) implementations.
- The **typed event payloads** emitted by orchestration subsystems: `TokenEvent`, `CostEvent`, `RoutingDecision`, `CacheEvent`, `LatencyEvent`.
- The **naming conventions**: every span name, metric name, and label key is a `pub const` in `conventions`. Other crates reference these constants rather than hardcoding strings.
- Feature-gated **exporters**: `otlp` for traces (via OpenTelemetry gRPC), `prometheus` for metrics, `full` for both.

`openorchestra-observability` depends only on `openorchestra-core`. Every other crate in the workspace depends on it for instrumentation. This makes it the natural place for cross-cutting observability decisions and the natural choice when wiring a custom exporter or recorder.

## Quick start

```rust,no_run
use openorchestra_observability as obs;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    obs::init()?;
    ::tracing::info!("ready");
    Ok(())
}
```

For more control over the subscriber format or metrics installation, use `Builder`:

```rust,no_run
use openorchestra_observability as obs;
use obs::tracing::Format;

obs::Builder::new()
    .format(Format::Json)
    .install()?;
```

## Recording events

Downstream crates depend on the `MetricsRecorder` trait rather than calling `metrics::counter!` directly. This centralizes naming and makes substitution trivial in tests.

```rust
use openorchestra_observability::{
    events::{Outcome, TokenEvent, LatencyEvent},
    recorder::{DefaultRecorder, MetricsRecorder},
};

let recorder = DefaultRecorder;

recorder.record_tokens(&TokenEvent {
    provider: "anthropic".into(),
    model: "claude-sonnet-4-20250514".into(),
    tokens_in: 1024,
    tokens_out: 256,
});

recorder.record_latency(&LatencyEvent {
    operation: "llm.request".into(),
    millis: 842,
    outcome: Outcome::Success,
});
```

`DefaultRecorder` emits a `tracing` event AND increments the corresponding `metrics` counters/histograms. Whatever exporter is globally installed (Prometheus, OTLP, no-op) picks them up automatically.

In tests, swap in `NoopRecorder` to silence the instrumentation without touching call sites.

## Exporters

Exporters are feature-gated to keep the default build slim. Enable them on the consuming binary's dependency.

### Prometheus (metrics)

```toml
openorchestra-observability = { path = "../observability", features = ["prometheus"] }
```

```rust,no_run
use openorchestra_observability as obs;

obs::Builder::new().install()?;
obs::exporters::prometheus::install(None)?; // serves /metrics on 127.0.0.1:9464
```

### OTLP (traces)

```toml
openorchestra-observability = { path = "../observability", features = ["otlp"] }
```

```rust,no_run
use openorchestra_observability as obs;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    obs::exporters::otlp::install("my-service")?; // requires a Tokio runtime
    Ok(())
}
```

The endpoint defaults to `http://localhost:4317` and can be overridden via the `OTEL_EXPORTER_OTLP_ENDPOINT` environment variable.

### Both

The `full` feature enables `otlp` and `prometheus` together. There is also a runnable example:

```bash
cargo run -p openorchestra-observability --example basic_init --features full
```

## Conventions

All span names, metric names, and label keys live in `conventions.rs` as `pub const` strings. When instrumenting a new code path, add the constant there first, then reference it from the call site. This keeps dashboards stable across renames and makes grep-ability trivial.

```rust
use openorchestra_observability::conventions::{METRIC_TOKENS_IN, LABEL_PROVIDER};

::metrics::counter!(METRIC_TOKENS_IN, LABEL_PROVIDER => "ollama").increment(42);
```

## Why both `tracing` and `metrics`?

They answer different questions. `tracing` answers *"what happened, in what order, with what context?"* (spans, events, parent-child relationships). `metrics` answers *"how many, how fast, how often?"* (counters, histograms, gauges, aggregated and queryable). Conflating the two via a single subscriber tends to produce either a half-baked metrics pipeline or a heavy custom subscriber. Keeping them separate lets each side stay simple and lets the OpenTelemetry ecosystem do its job.

The `MetricsRecorder` trait sits on top of both: a single `record_*` call emits the right event on each side, and business code stays declarative.

## Status

Work-in-progress. APIs are not yet stable. See the [project roadmap](https://github.com/isnow-git/openorchestra/blob/main/docs/roadmap.md).

## License

MIT — see [LICENSE](../../LICENSE).
