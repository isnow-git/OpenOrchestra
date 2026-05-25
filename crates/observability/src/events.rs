//! Typed event payloads emitted by OpenOrchestra subsystems.
//!
//! Events are intentionally separate from raw `metrics::counter!` calls:
//! they carry contextual fields (provider, model, outcome) that make sense
//! to emit as structured log events AND that downstream recorders can fan
//! out to metrics with appropriate labels.
//!
//! Producers construct these and pass them to a [`MetricsRecorder`]; the
//! recorder is the only place that knows how to project them onto
//! `tracing` events and `metrics` counters/histograms.
//!
//! [`MetricsRecorder`]: crate::recorder::MetricsRecorder

use serde::{Deserialize, Serialize};

/// A single token-accounting event emitted by an LLM call.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenEvent {
    /// Provider that produced the tokens (e.g. `"anthropic"`).
    pub provider: String,
    /// Model identifier.
    pub model: String,
    /// Input tokens consumed.
    pub tokens_in: u64,
    /// Output tokens produced.
    pub tokens_out: u64,
}

/// A cost event in micro-USD (integer to avoid float drift across many events).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostEvent {
    /// Provider that incurred the cost.
    pub provider: String,
    /// Model identifier.
    pub model: String,
    /// Cost in micro-USD (1 USD = `1_000_000`).
    pub micro_usd: u64,
}

/// A routing decision, recorded after the router chooses a target.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingDecision {
    /// Chosen target (provider:model or symbolic name).
    pub target: String,
    /// Short human-readable reason (kept low-cardinality for labels).
    pub reason: String,
}

/// Cache lookup outcome.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheEvent {
    /// Kind of cache (e.g. `"semantic"`, `"exact"`).
    pub kind: String,
    /// Whether this lookup hit.
    pub hit: bool,
}

/// A latency measurement in milliseconds, scoped to a logical operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatencyEvent {
    /// What was measured (e.g. `"llm.request"`, `"request"`).
    pub operation: String,
    /// Elapsed time in milliseconds.
    pub millis: u64,
    /// Outcome label.
    pub outcome: Outcome,
}

/// Coarse-grained outcome label.
///
/// Kept low-cardinality on purpose: a metric with `outcome=success/error/timeout`
/// is queryable, whereas a free-form string label would explode dashboards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The operation completed successfully.
    Success,
    /// The operation failed with a non-timeout error.
    Error,
    /// The operation timed out.
    Timeout,
}

impl Outcome {
    /// Stable string form for use as a metric label value.
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Error => "error",
            Self::Timeout => "timeout",
        }
    }
}

// ---------- Conversions from core types ----------
//
// We implement these here, in `observability`, NOT on `core` types directly.
// This keeps `core` independent of any observability concern.

impl TokenEvent {
    /// Build a [`TokenEvent`] from a `core::TokenUsage` plus context.
    ///
    /// `provider` and `model` are supplied by the caller because they are not
    /// part of the bare token accounting in `core`.
    #[must_use]
    pub fn from_usage(
        provider: impl Into<String>,
        model: impl Into<String>,
        usage: &openorchestra_core::cost::TokenUsage,
    ) -> Self {
        Self {
            provider: provider.into(),
            model: model.into(),
            tokens_in: usage.prompt_tokens,
            tokens_out: usage.completion_tokens,
        }
    }
}

impl CostEvent {
    /// Build a [`CostEvent`] from a `core::Cost` plus context.
    ///
    /// `core::Cost` stores USD; we convert to micro-USD by multiplying by
    /// `1_000_000` (saturating to handle pathological inputs without panic).
    #[must_use]
    pub fn from_cost(
        provider: impl Into<String>,
        model: impl Into<String>,
        cost: &openorchestra_core::cost::Cost,
    ) -> Self {
        // Cast is intentional and safe:
        // - `.max(0.0)` guarantees a non-negative value, ruling out sign loss.
        // - `.round()` snaps to the nearest integer, avoiding the systematic
        //   downward bias that plain truncation would introduce when costs
        //   accumulate across many calls.
        // - The final `as u64` truncation is a no-op on an already-rounded value.
        #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
        let micro_usd = (cost.usd * 1_000_000.0).max(0.0).round() as u64;
        Self {
            provider: provider.into(),
            model: model.into(),
            micro_usd,
        }
    }
}
