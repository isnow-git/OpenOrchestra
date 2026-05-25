//! High-level metrics recording API used by all OpenOrchestra crates.
//!
//! Downstream crates (`llm`, `router`, `executor`, ...) depend on this trait
//! rather than calling `::metrics::counter!` directly. This achieves three things:
//!
//! 1. Centralizes metric name and label conventions in one place.
//! 2. Makes it trivial to substitute a [`NoopRecorder`] in tests.
//! 3. Decouples business code from the concrete metrics backend.

use crate::conventions::{
    LABEL_CACHE_KIND, LABEL_MODEL, LABEL_OUTCOME, LABEL_PROVIDER, LABEL_TARGET, METRIC_CACHE_HITS,
    METRIC_CACHE_MISSES, METRIC_COST_MICRO_USD, METRIC_LLM_LATENCY_MS, METRIC_REQUEST_LATENCY_MS,
    METRIC_ROUTING_DECISIONS, METRIC_TOKENS_IN, METRIC_TOKENS_OUT,
};
use crate::events::{CacheEvent, CostEvent, LatencyEvent, RoutingDecision, TokenEvent};

/// Records observability events to the active metrics backend.
///
/// Implementations are expected to be cheap to clone (typically empty structs
/// since `metrics` macros resolve through the global recorder).
pub trait MetricsRecorder: Send + Sync {
    /// Record token usage from an LLM call.
    fn record_tokens(&self, event: &TokenEvent);

    /// Record incurred cost.
    fn record_cost(&self, event: &CostEvent);

    /// Record a routing decision.
    fn record_routing(&self, decision: &RoutingDecision);

    /// Record a cache lookup outcome.
    fn record_cache(&self, event: &CacheEvent);

    /// Record a latency measurement.
    fn record_latency(&self, event: &LatencyEvent);
}

/// No-op recorder. Useful in unit tests and when observability is disabled.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopRecorder;

impl MetricsRecorder for NoopRecorder {
    fn record_tokens(&self, _event: &TokenEvent) {}
    fn record_cost(&self, _event: &CostEvent) {}
    fn record_routing(&self, _decision: &RoutingDecision) {}
    fn record_cache(&self, _event: &CacheEvent) {}
    fn record_latency(&self, _event: &LatencyEvent) {}
}

/// Default recorder: emits tracing events AND increments `metrics` counters.
///
/// The `metrics` calls dispatch to whatever recorder is globally installed
/// (Prometheus, OTLP, or no-op), so this is the only recorder most callers
/// need.
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultRecorder;

impl MetricsRecorder for DefaultRecorder {
    fn record_tokens(&self, event: &TokenEvent) {
        ::tracing::info!(
            provider = %event.provider,
            model = %event.model,
            tokens_in = event.tokens_in,
            tokens_out = event.tokens_out,
            "tokens recorded"
        );
        ::metrics::counter!(
            METRIC_TOKENS_IN,
            LABEL_PROVIDER => event.provider.clone(),
            LABEL_MODEL => event.model.clone(),
        )
        .increment(event.tokens_in);
        ::metrics::counter!(
            METRIC_TOKENS_OUT,
            LABEL_PROVIDER => event.provider.clone(),
            LABEL_MODEL => event.model.clone(),
        )
        .increment(event.tokens_out);
    }

    fn record_cost(&self, event: &CostEvent) {
        ::tracing::info!(
            provider = %event.provider,
            model = %event.model,
            micro_usd = event.micro_usd,
            "cost recorded"
        );
        ::metrics::counter!(
            METRIC_COST_MICRO_USD,
            LABEL_PROVIDER => event.provider.clone(),
            LABEL_MODEL => event.model.clone(),
        )
        .increment(event.micro_usd);
    }

    fn record_routing(&self, decision: &RoutingDecision) {
        ::tracing::info!(
            target = %decision.target,
            reason = %decision.reason,
            "routing decision"
        );
        ::metrics::counter!(
            METRIC_ROUTING_DECISIONS,
            LABEL_TARGET => decision.target.clone(),
        )
        .increment(1);
    }

    fn record_cache(&self, event: &CacheEvent) {
        ::tracing::debug!(kind = %event.kind, hit = event.hit, "cache lookup");
        let metric = if event.hit {
            METRIC_CACHE_HITS
        } else {
            METRIC_CACHE_MISSES
        };
        ::metrics::counter!(metric, LABEL_CACHE_KIND => event.kind.clone()).increment(1);
    }

    fn record_latency(&self, event: &LatencyEvent) {
        ::tracing::debug!(
            operation = %event.operation,
            millis = event.millis,
            outcome = event.outcome.as_str(),
            "latency recorded"
        );
        // We pick the metric name based on the operation. Unknown operations
        // fall through to the generic request-latency metric.
        let metric_name = match event.operation.as_str() {
            "llm.request" => METRIC_LLM_LATENCY_MS,
            _ => METRIC_REQUEST_LATENCY_MS,
        };
        // `metrics` histograms take f64.
        #[allow(clippy::cast_precision_loss)]
        let value = event.millis as f64;
        ::metrics::histogram!(
            metric_name,
            LABEL_OUTCOME => event.outcome.as_str(),
        )
        .record(value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::Outcome;

    #[test]
    fn noop_recorder_does_nothing() {
        let r = NoopRecorder;
        r.record_tokens(&TokenEvent {
            provider: "x".into(),
            model: "y".into(),
            tokens_in: 1,
            tokens_out: 2,
        });
        r.record_latency(&LatencyEvent {
            operation: "test".into(),
            millis: 10,
            outcome: Outcome::Success,
        });
    }

    #[test]
    fn default_recorder_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<DefaultRecorder>();
        assert_send_sync::<NoopRecorder>();
    }
}
