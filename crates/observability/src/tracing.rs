//! Low-level tracing subscriber installation.
//!
//! Most callers should use [`crate::init()`] instead, which sets up tracing
//! and metrics together with sensible defaults. Use this module directly
//! only when you need to compose a custom subscriber stack.

use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

/// Output format for the tracing fmt layer.
#[derive(Debug, Clone, Copy, Default)]
pub enum Format {
    /// Compact human-readable output (default).
    #[default]
    Compact,
    /// Pretty multi-line output, useful for local debugging.
    Pretty,
    /// Structured JSON, one event per line.
    Json,
}

/// Install the global tracing subscriber.
///
/// Reads `RUST_LOG` for filtering; falls back to `info` if unset.
/// Returns an error if a subscriber has already been installed.
///
/// # Errors
///
/// Returns an error if the global subscriber cannot be set (already installed).
pub fn init_subscriber(format: Format) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    let registry = tracing_subscriber::registry().with(filter);

    match format {
        Format::Compact => registry
            .with(tracing_subscriber::fmt::layer().compact())
            .try_init()?,
        Format::Pretty => registry
            .with(tracing_subscriber::fmt::layer().pretty())
            .try_init()?,
        Format::Json => registry
            .with(tracing_subscriber::fmt::layer().json())
            .try_init()?,
    }

    Ok(())
}
