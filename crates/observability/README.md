# openorchestra-observability

Foundational observability primitives for OpenOrchestra: structured tracing,
metrics, and optional exporters (OTLP for traces, Prometheus for metrics).

## What this crate gives you

- **`init()`** — one-shot setup of tracing + metrics with sensible defaults.
- **`Builder`** — fluent customization when defaults aren't enough.
- **`MetricsRecorder` trait** — high-level API used by other OpenOrchestra
  crates so they never have to spell metric names by hand. `DefaultRecorder`
  and `NoopRecorder` impls included.
- **Typed events** — `TokenEvent`, `CostEvent`, `RoutingDecision`,
  `CacheEvent`, `LatencyEvent` carry exactly the structured data the
  recorders need.
- **`conventions` module** — all span names, metric names, and label keys
  as `pub const` strings. Reference these instead of typing literals.
- **Feature-gated exporters**:
  - `otlp` — OpenTelemetry OTLP gRPC for traces.
  - `prometheus` — Prometheus scrape endpoint for metrics.
  - `full` — both.

## Quick start

```rust,no_run
use openorchestra_observability as obs;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    obs::init()?;
    tracing::info!("ready");
    Ok(())
}
```

## With Prometheus

```toml
[dependencies]
openorchestra-observability = { path = "../observability", features = ["prometheus"] }
```

```rust,no_run
use openorchestra_observability as obs;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    obs::Builder::new().skip_metrics_install().install()?;
    obs::exporters::prometheus::install(None)?;
    // /metrics now served on 127.0.0.1:9464
    Ok(())
}
```

## Why both `tracing` AND `metrics`?

Short answer: they answer different questions.

- `tracing` answers **"what happened, in what order, with what context?"** —
  spans, parent-child relationships, structured events.
- `metrics` answers **"how many, how fast, how often?"** — counters,
  histograms, gauges, aggregated and queryable.

Conflating the two via a single subscriber is doable but always ends with
either a half-baked metrics pipeline or a heavy custom subscriber. Using
the right tool per concern keeps each side simple and lets the OTel
ecosystem do its job.

The `MetricsRecorder` trait sits above both: when you call
`recorder.record_tokens(&event)`, the default impl emits a `tracing::info!`
AND increments two `metrics::counter!`s. Business code stays declarative.

## Conventions

All names live in `conventions.rs`. If you're instrumenting a new code
path, add the constants there first, then reference them. This makes
dashboards and renames a single-file change.
