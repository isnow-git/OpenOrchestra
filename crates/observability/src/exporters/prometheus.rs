//! Prometheus exporter for metrics.
//!
//! Exposes a `/metrics` HTTP endpoint on the configured listen address.
//! Defaults to `127.0.0.1:9464` (matches the OTel Collector's Prometheus
//! receiver default).

use metrics_exporter_prometheus::PrometheusBuilder;
use std::net::SocketAddr;

/// Errors specific to Prometheus setup.
#[derive(Debug, thiserror::Error)]
pub enum PrometheusError {
    /// Installation of the recorder/server failed.
    #[error("prometheus install failed: {0}")]
    Install(String),
}

/// Install the Prometheus metrics recorder and start the HTTP scrape endpoint.
///
/// `listen` is the address `/metrics` will be served from. Pass `None` to use
/// the default of `127.0.0.1:9464`.
///
/// # Errors
///
/// Returns an error if the recorder or HTTP server cannot be installed.
pub fn install(listen: Option<SocketAddr>) -> Result<(), PrometheusError> {
    let addr = listen.unwrap_or_else(|| {
        "127.0.0.1:9464"
            .parse()
            .expect("hardcoded socket addr is valid")
    });

    PrometheusBuilder::new()
        .with_http_listener(addr)
        .install()
        .map_err(|e| PrometheusError::Install(e.to_string()))?;

    Ok(())
}
