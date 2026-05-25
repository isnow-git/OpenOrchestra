//! # OpenOrchestra Observability
//!
//! Foundational observability primitives for OpenOrchestra crates: structured
//! tracing, metrics, and optional exporters (OTLP, Prometheus).
//!
//! ## Quick start
//!
//! ```no_run
//! use openorchestra_observability as obs;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! obs::init()?;
//! ::tracing::info!("ready");
//! # Ok(())
//! # }
//! ```
//!
//! For advanced setups (custom subscribers, custom recorders), use the
//! [`tracing`] and [`metrics`] submodules directly.
//!
//! ## Features
//!
//! - `otlp`       — enable OpenTelemetry OTLP exporter for traces.
//! - `prometheus` — enable Prometheus scrape endpoint for metrics.
//! - `full`       — enable all exporters.
//!
//! ## Conventions
//!
//! Span names, metric names, and label keys live in [`conventions`].
//! Always reference constants from there rather than typing strings inline.

#![warn(missing_docs)]
#![warn(clippy::all)]
#![warn(clippy::pedantic)]
#![warn(clippy::nursery)]
#![allow(clippy::module_name_repetitions)]
#![allow(clippy::missing_errors_doc)]
#![cfg_attr(not(test), warn(clippy::unwrap_used))]
#![cfg_attr(not(test), warn(clippy::expect_used))]

pub mod conventions;
pub mod events;
pub mod init;
pub mod metrics;
pub mod recorder;
pub mod tracing;

#[cfg(any(feature = "otlp", feature = "prometheus"))]
pub mod exporters;

pub use init::{init, Builder, Error};
pub use recorder::{DefaultRecorder, MetricsRecorder, NoopRecorder};
