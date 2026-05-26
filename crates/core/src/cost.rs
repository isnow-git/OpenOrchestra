//! Token usage and currency cost accounting.
//!
//! Every interaction with a [`Provider`](crate::provider::Provider) yields a
//! [`TokenUsage`] and an associated [`Cost`]. These types are aggregated by
//! the executor and observability layer to produce per-request and
//! per-pipeline reports.

use serde::{Deserialize, Serialize};
use std::ops::{Add, AddAssign};

/// Token usage report for a single provider call.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenUsage {
    /// Tokens in the prompt (input).
    pub prompt_tokens: u64,
    /// Tokens in the completion (output).
    pub completion_tokens: u64,
}

impl TokenUsage {
    /// Total tokens consumed by this call (prompt + completion).
    #[must_use]
    pub const fn total(&self) -> u64 {
        self.prompt_tokens + self.completion_tokens
    }
}

impl Add for TokenUsage {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            prompt_tokens: self.prompt_tokens + other.prompt_tokens,
            completion_tokens: self.completion_tokens + other.completion_tokens,
        }
    }
}

impl AddAssign for TokenUsage {
    fn add_assign(&mut self, other: Self) {
        self.prompt_tokens += other.prompt_tokens;
        self.completion_tokens += other.completion_tokens;
    }
}

/// Currency cost of a provider call, expressed in USD.
///
/// Local providers (such as Ollama) report zero cost. Cloud providers
/// compute cost from their published per-token pricing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Cost {
    /// Cost in US dollars.
    pub usd: f64,
}

impl Cost {
    /// A zero-cost call (e.g. local inference, cache hit).
    pub const ZERO: Self = Self { usd: 0.0 };

    /// Build a cost from a raw USD amount.
    #[must_use]
    pub const fn from_usd(usd: f64) -> Self {
        Self { usd }
    }
}

impl Add for Cost {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            usd: self.usd + other.usd,
        }
    }
}

impl AddAssign for Cost {
    fn add_assign(&mut self, other: Self) {
        self.usd += other.usd;
    }
}
