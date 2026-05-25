//! Optional exporters for traces (OTLP) and metrics (Prometheus).
//!
//! These modules are feature-gated. Enable the `otlp` or `prometheus`
//! features to use them.

#[cfg(feature = "otlp")]
pub mod otlp;

#[cfg(feature = "prometheus")]
pub mod prometheus;
