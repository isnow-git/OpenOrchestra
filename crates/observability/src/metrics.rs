//! Low-level metrics recorder installation.
//!
//! Use this module only when you need to install a non-default `metrics`
//! recorder yourself (Prometheus, custom backend, etc.). When no recorder
//! is installed, the `metrics` crate uses a built-in no-op fallback with
//! near-zero overhead, so calls like `metrics::counter!` are always safe
//! even before [`crate::init()`] is called.
//!
//! This module currently exposes only a marker error type, kept here so
//! that future helpers (e.g. install-once guards, dispatcher wrappers)
//! have a stable home.

/// Marker error type for metrics installation failures.
#[derive(Debug, thiserror::Error)]
#[error("metrics recorder installation failed: {0}")]
pub struct InstallError(pub String);
