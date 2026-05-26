//! High-level observability initialization.
//!
//! Use [`init`] for the common case ("just set things up sanely"), or
//! [`Builder`] when you need to customize.

use crate::tracing::Format;

/// Initialization errors.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Failed to install the tracing subscriber.
    #[error("tracing init failed: {0}")]
    Tracing(String),
    /// Failed to install the metrics recorder.
    #[error("metrics init failed: {0}")]
    Metrics(String),
}

/// Initialize tracing and metrics with sensible defaults.
///
/// Equivalent to `Builder::new().install()`. Reads `RUST_LOG` for tracing
/// filtering and installs a no-op metrics recorder so that uninstrumented
/// `metrics::counter!` calls don't warn.
///
/// # Errors
///
/// Returns an error if either subsystem fails to initialize.
pub fn init() -> Result<(), Error> {
    Builder::new().install()
}

/// Fluent builder for observability initialization.
#[derive(Debug, Clone)]
pub struct Builder {
    format: Format,
    install_metrics: bool,
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}

impl Builder {
    /// Create a new builder with default settings.
    #[must_use]
    pub fn new() -> Self {
        Self {
            format: Format::default(),
            install_metrics: true,
        }
    }

    /// Set the tracing output format.
    #[must_use]
    pub const fn format(mut self, format: Format) -> Self {
        self.format = format;
        self
    }

    /// Skip installing the no-op metrics recorder.
    ///
    /// Use this when you plan to install your own (e.g. Prometheus) recorder
    /// separately to avoid a "recorder already installed" error.
    #[must_use]
    pub const fn skip_metrics_install(mut self) -> Self {
        self.install_metrics = false;
        self
    }

    /// Install both subsystems globally.
    ///
    /// Tracing is set up via [`crate::tracing::init_subscriber`]. Metrics
    /// require no explicit install for the default no-op case — the
    /// `metrics` crate uses a built-in no-op fallback when no recorder
    /// has been set, so this method does nothing on the metrics side
    /// unless an exporter is wired in via the relevant feature.
    ///
    /// # Errors
    ///
    /// Returns an error if tracing initialization fails.
    pub fn install(self) -> Result<(), Error> {
        crate::tracing::init_subscriber(self.format).map_err(|e| Error::Tracing(e.to_string()))?;
        // `install_metrics` is preserved for API forward-compatibility but
        // currently has no effect: see the module docs on `crate::metrics`.
        let _ = self.install_metrics;
        Ok(())
    }
}
