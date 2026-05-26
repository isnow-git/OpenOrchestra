//! Token usage and currency cost accounting.
//!
//! Every interaction with a [`Provider`](crate::provider::Provider) yields a
//! [`TokenUsage`] and an associated [`Cost`]. These types are aggregated by
//! the executor and observability layer to produce per-request and
//! per-pipeline reports.
//!
//! Cost is stored internally as an integer count of **micro-cents** (a
//! micro-cent is one millionth of a US dollar, i.e. `1 USD = 1_000_000`
//! micro-cents). Integer arithmetic guarantees exact accumulation across
//! arbitrary numbers of provider calls — a property that would not hold
//! with a floating-point representation.

use serde::{Deserialize, Serialize};
use std::ops::{Add, AddAssign};

/// Token usage report for a single provider call.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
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

/// Currency cost of a provider call, stored as an integer count of
/// micro-cents (`1 USD = 1_000_000 micro-cents`).
///
/// Local providers (such as Ollama) report zero cost; cloud providers compute
/// cost from their published per-token pricing. Using an integer
/// representation removes the float-accumulation drift that would otherwise
/// make per-request sums diverge over thousands of calls.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Cost {
    /// Cost expressed in micro-cents.
    micros: u64,
}

/// Number of micro-cents in one US dollar.
const MICROS_PER_USD: u64 = 1_000_000;

/// Errors produced when constructing a [`Cost`] from a floating-point USD
/// value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CostFromUsdError {
    /// The input was negative, `NaN`, or infinite.
    #[error("cost must be a finite, non-negative number")]
    InvalidValue,
    /// The input was finite and non-negative but did not fit in `u64`
    /// micro-cents.
    #[error("cost is too large to represent as micro-cents")]
    Overflow,
}

impl Cost {
    /// A zero-cost call (e.g. local inference, cache hit).
    pub const ZERO: Self = Self { micros: 0 };

    /// Build a cost directly from a count of micro-cents. This is the
    /// canonical constructor — pricing tables that already store integer
    /// rates should hit this path.
    #[must_use]
    pub const fn from_micros(micros: u64) -> Self {
        Self { micros }
    }

    /// Build a cost from a USD floating-point amount. Half-to-even rounding
    /// is applied at the micro-cent boundary. Negative, `NaN`, and infinite
    /// inputs are rejected; finite values that would overflow `u64`
    /// micro-cents return [`CostFromUsdError::Overflow`].
    ///
    /// Provided as a convenience for parsing pricing tables expressed in
    /// dollars. Internal arithmetic always operates on the integer form.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        clippy::cast_possible_truncation
    )]
    pub fn from_usd_f64(usd: f64) -> Result<Self, CostFromUsdError> {
        if !usd.is_finite() || usd < 0.0 {
            return Err(CostFromUsdError::InvalidValue);
        }
        let scaled = usd * (MICROS_PER_USD as f64);
        if scaled > (u64::MAX as f64) {
            return Err(CostFromUsdError::Overflow);
        }
        // `f64::round_ties_even` is the IEEE-754 "round half to even" mode,
        // which avoids the small upward bias of `round()` over many samples.
        Ok(Self {
            micros: scaled.round_ties_even() as u64,
        })
    }

    /// Raw micro-cent count.
    #[must_use]
    pub const fn micros(self) -> u64 {
        self.micros
    }

    /// USD value as a floating-point approximation. Lossy for very large
    /// amounts; prefer [`Self::micros`] for arithmetic and persistence.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn as_usd_f64(self) -> f64 {
        (self.micros as f64) / (MICROS_PER_USD as f64)
    }
}

impl Add for Cost {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            micros: self.micros + other.micros,
        }
    }
}

impl AddAssign for Cost {
    fn add_assign(&mut self, other: Self) {
        self.micros += other.micros;
    }
}

impl std::fmt::Display for Cost {
    /// Renders the cost in canonical USD form with six decimal places, e.g.
    /// `0.001234`. Suitable for logs, dashboards, and JSON metadata.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let dollars = self.micros / MICROS_PER_USD;
        let fraction = self.micros % MICROS_PER_USD;
        write!(f, "{dollars}.{fraction:06}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_usage_total_sums_prompt_and_completion() {
        let usage = TokenUsage {
            prompt_tokens: 100,
            completion_tokens: 25,
        };
        assert_eq!(usage.total(), 125);
    }

    #[test]
    fn token_usage_add_is_commutative_and_associative() {
        let a = TokenUsage {
            prompt_tokens: 10,
            completion_tokens: 2,
        };
        let b = TokenUsage {
            prompt_tokens: 5,
            completion_tokens: 3,
        };
        let c = TokenUsage {
            prompt_tokens: 1,
            completion_tokens: 7,
        };
        assert_eq!(a + b, b + a);
        assert_eq!((a + b) + c, a + (b + c));
    }

    #[test]
    fn cost_zero_is_identity_for_addition() {
        let some = Cost::from_micros(12_345);
        assert_eq!(Cost::ZERO + some, some);
        assert_eq!(some + Cost::ZERO, some);
    }

    #[test]
    fn cost_from_micros_round_trips() {
        for n in [0_u64, 1, 999_999, 1_000_000, u64::MAX / 2] {
            assert_eq!(Cost::from_micros(n).micros(), n);
        }
    }

    #[test]
    fn cost_from_usd_rejects_invalid() {
        assert_eq!(
            Cost::from_usd_f64(-1.0),
            Err(CostFromUsdError::InvalidValue)
        );
        assert_eq!(
            Cost::from_usd_f64(f64::NAN),
            Err(CostFromUsdError::InvalidValue)
        );
        assert_eq!(
            Cost::from_usd_f64(f64::INFINITY),
            Err(CostFromUsdError::InvalidValue)
        );
    }

    #[test]
    fn cost_from_usd_rejects_overflow() {
        // 2e13 USD = 2e19 micros — exceeds u64::MAX (~1.8e19).
        assert_eq!(Cost::from_usd_f64(2.0e13), Err(CostFromUsdError::Overflow));
    }

    #[test]
    fn cost_from_usd_round_half_to_even_at_micro_boundary() {
        // 0.5 micro-cent rounds to even (0); 1.5 micros rounds to 2; 2.5 rounds to 2.
        assert_eq!(
            Cost::from_usd_f64(0.000_000_5).unwrap().micros(),
            0,
            "0.5 rounds to even = 0"
        );
        assert_eq!(
            Cost::from_usd_f64(0.000_001_5).unwrap().micros(),
            2,
            "1.5 rounds to even = 2"
        );
        assert_eq!(
            Cost::from_usd_f64(0.000_002_5).unwrap().micros(),
            2,
            "2.5 rounds to even = 2"
        );
    }

    #[test]
    fn token_usage_addassign_accumulates_across_loop() {
        // Property-style: 1000 separate AddAssign calls must equal the
        // multiplied sum, regardless of intermediate state.
        let mut total = TokenUsage::default();
        let step = TokenUsage {
            prompt_tokens: 7,
            completion_tokens: 3,
        };
        for _ in 0..1_000 {
            total += step;
        }
        assert_eq!(total.prompt_tokens, 7_000);
        assert_eq!(total.completion_tokens, 3_000);
        assert_eq!(total.total(), 10_000);
    }

    #[test]
    fn cost_as_usd_f64_round_trips_small_amounts() {
        // Small amounts that fit cleanly in f64 should round-trip.
        for micros in [0_u64, 1, 999, 1_000_000, 12_345_678] {
            let c = Cost::from_micros(micros);
            let dollars = c.as_usd_f64();
            let recovered = Cost::from_usd_f64(dollars)
                .expect("non-negative finite f64 round-trips back to a Cost");
            assert_eq!(
                recovered.micros(),
                micros,
                "{micros} micros lost precision through f64 round-trip",
            );
        }
    }

    #[test]
    fn cost_sum_of_many_microcents_is_exact() {
        // 1_000_000 separate one-micro-cent calls must sum to exactly 1 USD.
        // A float accumulator would drift; the integer accumulator does not.
        let mut total = Cost::ZERO;
        for _ in 0..MICROS_PER_USD {
            total += Cost::from_micros(1);
        }
        assert_eq!(total.micros(), MICROS_PER_USD);
        assert_eq!(total.to_string(), "1.000000");
    }

    #[test]
    fn cost_display_formats_canonical_usd() {
        assert_eq!(Cost::ZERO.to_string(), "0.000000");
        assert_eq!(Cost::from_micros(1).to_string(), "0.000001");
        assert_eq!(Cost::from_micros(1_234_567).to_string(), "1.234567");
        assert_eq!(Cost::from_micros(MICROS_PER_USD).to_string(), "1.000000");
    }

    #[test]
    fn cost_implements_ord_for_threshold_comparisons() {
        let a = Cost::from_micros(100);
        let b = Cost::from_micros(200);
        assert!(a < b);
        assert!(b > a);
        assert_eq!(a.min(b), a);
        assert_eq!(a.max(b), b);
    }

    #[test]
    fn cost_serde_round_trip_is_transparent_integer() {
        let c = Cost::from_micros(12_345);
        let json = serde_json::to_string(&c).unwrap();
        // `serde(transparent)` flattens the wrapper: the JSON is just the
        // integer.
        assert_eq!(json, "12345");
        let round_tripped: Cost = serde_json::from_str(&json).unwrap();
        assert_eq!(round_tripped, c);
    }
}
