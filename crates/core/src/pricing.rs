//! Per-(provider, model) pricing.
//!
//! `openorchestra-core` keeps cost computation separate from provider
//! implementations. A [`Provider`](crate::provider::Provider) reports the
//! tokens it consumed and the model it used; a [`Pricing`] implementation
//! turns that into a [`Cost`].
//!
//! ## Why the split
//!
//! Per-token rates for cloud providers change monthly, vary per model, and
//! sometimes differ between the same model accessed through different
//! gateways. Coupling rate tables to provider implementations would force
//! every provider crate to track upstream pricing — a maintenance load
//! unrelated to the actual provider integration. Keeping `Pricing` as a
//! standalone trait means:
//!
//! - Pricing tables can be updated independently of provider code.
//! - The executor can swap pricing strategies (e.g. a [`StaticPricing`]
//!   in tests, a remote rate-card lookup in production) without touching
//!   the providers.
//! - Local providers ([`Ollama`](https://ollama.com), on-device models)
//!   simply lack rate entries and naturally report zero cost.
//!
//! ## Rate units
//!
//! [`ModelRate`] stores per-token rates as **micros per million tokens**
//! (`u64`). This matches the format every major cloud provider publishes
//! its pricing in (`$X per 1M input tokens` / `$Y per 1M output tokens`)
//! and avoids fractional units. Cost computation is integer arithmetic:
//!
//! ```text
//!   cost_micros = (tokens * micros_per_million) / 1_000_000
//! ```
//!
//! Integer division truncates toward zero; for the small per-call usage
//! typical in this workspace, the truncation error is bounded above by
//! the per-million rate, which is negligible against the cost itself.

use crate::cost::{Cost, TokenUsage};
use std::collections::HashMap;

/// Per-token rate for a single `(provider, model)` pair.
///
/// Values are expressed as **micros per million tokens** (i.e. integer
/// micro-cents per `1_000_000` tokens) to match the format published by
/// cloud providers and to avoid floating-point arithmetic.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ModelRate {
    /// Cost of one million prompt tokens, in micro-cents.
    pub prompt_micros_per_million: u64,
    /// Cost of one million completion tokens, in micro-cents.
    pub completion_micros_per_million: u64,
}

impl ModelRate {
    /// Apply this rate to a usage report and return the resulting cost.
    ///
    /// Returns [`Cost::ZERO`] when usage is zero. Integer arithmetic; no
    /// rounding step is required (the integer division truncates toward
    /// zero by definition).
    #[must_use]
    pub const fn apply(&self, usage: TokenUsage) -> Cost {
        let prompt_micros = (usage.prompt_tokens * self.prompt_micros_per_million) / 1_000_000;
        let completion_micros =
            (usage.completion_tokens * self.completion_micros_per_million) / 1_000_000;
        Cost::from_micros(prompt_micros + completion_micros)
    }
}

/// Contract for any pricing lookup.
///
/// Implementations resolve a `(provider, model, usage)` triple into a
/// [`Cost`]. Unknown `(provider, model)` pairs return [`Cost::ZERO`] by
/// convention; consumers that need to distinguish "free" from "unknown"
/// can interrogate the implementation directly (e.g. [`StaticPricing::rate`]).
pub trait Pricing: Send + Sync {
    /// Compute the cost of the given usage for `(provider, model)`.
    fn cost(&self, provider: &str, model: &str, usage: TokenUsage) -> Cost;
}

/// In-memory pricing table backed by a `HashMap`.
///
/// Use for tests, for development pipelines that want to hardcode rates,
/// or as the default implementation behind a more dynamic loader (config
/// file, remote rate card) that builds a [`StaticPricing`] at startup.
#[derive(Debug, Default, Clone)]
pub struct StaticPricing {
    rates: HashMap<(String, String), ModelRate>,
}

impl StaticPricing {
    /// Build an empty pricing table. Local-only pipelines may leave it
    /// empty: unknown `(provider, model)` pairs report zero cost.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a rate for a `(provider, model)` pair. Chainable builder
    /// style so callers can configure several models in one expression.
    #[must_use]
    pub fn with_rate(
        mut self,
        provider: impl Into<String>,
        model: impl Into<String>,
        rate: ModelRate,
    ) -> Self {
        self.rates.insert((provider.into(), model.into()), rate);
        self
    }

    /// Look up the registered rate for a `(provider, model)` pair, if any.
    /// Useful when a caller needs to distinguish "free" from "unknown".
    #[must_use]
    pub fn rate(&self, provider: &str, model: &str) -> Option<ModelRate> {
        self.rates
            .get(&(provider.to_string(), model.to_string()))
            .copied()
    }
}

impl Pricing for StaticPricing {
    fn cost(&self, provider: &str, model: &str, usage: TokenUsage) -> Cost {
        self.rate(provider, model)
            .map_or(Cost::ZERO, |rate| rate.apply(usage))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_rate_applies_to_usage() {
        // Anthropic Claude Sonnet-style: $3/M input, $15/M output.
        let rate = ModelRate {
            prompt_micros_per_million: 3_000_000,
            completion_micros_per_million: 15_000_000,
        };
        let usage = TokenUsage {
            prompt_tokens: 1_000_000,
            completion_tokens: 200_000,
        };
        // 1M * $3/M + 200k * $15/M = $3 + $3 = $6 = 6_000_000 micros.
        assert_eq!(rate.apply(usage), Cost::from_micros(6_000_000));
    }

    #[test]
    fn model_rate_zero_usage_yields_zero_cost() {
        let rate = ModelRate {
            prompt_micros_per_million: 3_000_000,
            completion_micros_per_million: 15_000_000,
        };
        assert_eq!(rate.apply(TokenUsage::default()), Cost::ZERO);
    }

    #[test]
    fn static_pricing_unknown_model_returns_zero() {
        let p = StaticPricing::new();
        let usage = TokenUsage {
            prompt_tokens: 1000,
            completion_tokens: 500,
        };
        assert_eq!(p.cost("ollama", "llama3.1:8b", usage), Cost::ZERO);
    }

    #[test]
    fn static_pricing_dispatches_per_provider_and_model() {
        let p = StaticPricing::new()
            .with_rate(
                "anthropic",
                "claude-sonnet-4",
                ModelRate {
                    prompt_micros_per_million: 3_000_000,
                    completion_micros_per_million: 15_000_000,
                },
            )
            .with_rate(
                "openai",
                "gpt-4o",
                ModelRate {
                    prompt_micros_per_million: 2_500_000,
                    completion_micros_per_million: 10_000_000,
                },
            );

        let usage = TokenUsage {
            prompt_tokens: 1_000_000,
            completion_tokens: 1_000_000,
        };

        // Anthropic: $3 + $15 = $18 = 18_000_000 micros.
        assert_eq!(
            p.cost("anthropic", "claude-sonnet-4", usage),
            Cost::from_micros(18_000_000)
        );
        // OpenAI: $2.5 + $10 = $12.5 = 12_500_000 micros.
        assert_eq!(
            p.cost("openai", "gpt-4o", usage),
            Cost::from_micros(12_500_000)
        );
        // Same model, different provider — not registered, free.
        assert_eq!(p.cost("anthropic", "gpt-4o", usage), Cost::ZERO);
    }

    #[test]
    fn static_pricing_rate_returns_registered_entries() {
        let rate = ModelRate {
            prompt_micros_per_million: 1,
            completion_micros_per_million: 2,
        };
        let p = StaticPricing::new().with_rate("p", "m", rate);
        assert_eq!(p.rate("p", "m"), Some(rate));
        assert_eq!(p.rate("p", "other"), None);
        assert_eq!(p.rate("other", "m"), None);
    }

    #[test]
    fn pricing_trait_object_safe_for_runtime_swap() {
        // Verifies `Pricing` can be stored as `Box<dyn Pricing>`, which the
        // executor needs to swap pricing strategies at runtime.
        let p: Box<dyn Pricing> = Box::new(StaticPricing::new());
        assert_eq!(p.cost("any", "any", TokenUsage::default()), Cost::ZERO);
    }
}
