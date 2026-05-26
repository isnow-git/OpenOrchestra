//! Standardized names for spans, metrics, and label keys.
//!
//! All instrumented code in OpenOrchestra crates SHOULD reference these
//! constants rather than typing string literals. This makes grep-ability,
//! dashboard wiring, and renames trivial.

// ---------- Span names ----------

/// Top-level span wrapping an end-to-end orchestration request.
pub const SPAN_REQUEST: &str = "openorchestra.request";

/// Span around an LLM provider call.
pub const SPAN_LLM_REQUEST: &str = "llm.request";

/// Span around a routing decision.
pub const SPAN_ROUTER_DECIDE: &str = "router.decide";

/// Span around a planner step.
pub const SPAN_PLANNER_PLAN: &str = "planner.plan";

/// Span around an executor invocation of a single step.
pub const SPAN_EXECUTOR_STEP: &str = "executor.step";

/// Span around a cache lookup.
pub const SPAN_CACHE_LOOKUP: &str = "cache.lookup";

// ---------- Metric names ----------

/// Counter: input tokens consumed.
pub const METRIC_TOKENS_IN: &str = "openorchestra.tokens.in";

/// Counter: output tokens produced.
pub const METRIC_TOKENS_OUT: &str = "openorchestra.tokens.out";

/// Counter: cost in micro-USD (integer, to avoid float aggregation drift).
pub const METRIC_COST_MICRO_USD: &str = "openorchestra.cost.micro_usd";

/// Histogram: end-to-end request latency in milliseconds.
pub const METRIC_REQUEST_LATENCY_MS: &str = "openorchestra.request.latency_ms";

/// Histogram: per-provider call latency in milliseconds.
pub const METRIC_LLM_LATENCY_MS: &str = "openorchestra.llm.latency_ms";

/// Counter: cache hits.
pub const METRIC_CACHE_HITS: &str = "openorchestra.cache.hits";

/// Counter: cache misses.
pub const METRIC_CACHE_MISSES: &str = "openorchestra.cache.misses";

/// Counter: routing decisions, with `target` label.
pub const METRIC_ROUTING_DECISIONS: &str = "openorchestra.router.decisions";

// ---------- Label keys ----------

/// Provider name (e.g. `"ollama"`, `"anthropic"`, `"openai"`).
pub const LABEL_PROVIDER: &str = "provider";

/// Model identifier (e.g. `"claude-sonnet-4-20250514"`).
pub const LABEL_MODEL: &str = "model";

/// Routing target chosen by the router.
pub const LABEL_TARGET: &str = "target";

/// Outcome label (e.g. `"success"`, `"error"`, `"timeout"`).
pub const LABEL_OUTCOME: &str = "outcome";

/// Cache key kind label.
pub const LABEL_CACHE_KIND: &str = "kind";
