//! Budget enforcement primitives.
//!
//! A [`Budget`] caps the resources a single request may consume. The
//! executor checks remaining budget after every step and aborts execution
//! with [`OrchestratorError::BudgetExceeded`](crate::OrchestratorError::BudgetExceeded)
//! when a cap is reached.
//!
//! Budget checks return a typed [`BudgetViolation`] on failure rather
//! than a bare `bool`, so callers know which axis tripped and observability
//! can record the exact limit and observed value.

use crate::cost::{Cost, TokenUsage};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use thiserror::Error;

/// Resource cap for a single pipeline run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Budget {
    /// Maximum total tokens (prompt + completion across all steps).
    pub max_tokens: u64,
    /// Maximum monetary cost for the entire run.
    pub max_cost: Cost,
    /// Maximum wall-clock time for the entire pipeline run.
    #[serde(with = "duration_secs")]
    pub max_duration: Duration,
}

/// Reason a [`Budget::check`] call failed.
///
/// Each variant carries both the configured limit and the observed value
/// so observability and error paths can record the exact gap. Variants
/// are checked in a fixed order (tokens → cost → deadline); when more
/// than one axis is over budget, the first one in that order is
/// returned. This makes the violation reproducible and avoids deciding
/// at every call site which axis to surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum BudgetViolation {
    /// Total token usage exceeded [`Budget::max_tokens`].
    #[error("token budget exceeded: limit {limit}, actual {actual}")]
    TokensExceeded {
        /// The configured token cap.
        limit: u64,
        /// The observed token total.
        actual: u64,
    },
    /// Accumulated monetary cost exceeded [`Budget::max_cost`].
    #[error("cost budget exceeded: limit {limit}, actual {actual}")]
    CostExceeded {
        /// The configured cost cap.
        limit: Cost,
        /// The observed cost.
        actual: Cost,
    },
    /// Elapsed wall-clock time exceeded [`Budget::max_duration`].
    #[error("deadline budget exceeded: limit {limit:?}, actual {actual:?}")]
    DeadlineExceeded {
        /// The configured deadline.
        limit: Duration,
        /// The observed elapsed time.
        actual: Duration,
    },
}

impl Budget {
    /// A liberal default budget, suitable for development and exploration.
    /// Production code should set explicit budgets matching the user tier.
    #[must_use]
    pub const fn generous() -> Self {
        Self {
            max_tokens: 100_000,
            // 1.00 USD expressed as 1_000_000 micro-cents.
            max_cost: Cost::from_micros(1_000_000),
            max_duration: Duration::from_secs(60),
        }
    }

    /// Check whether the given accumulated usage, cost, and elapsed time
    /// fit in this budget. Returns the first violation in the order
    /// tokens → cost → deadline, or `Ok(())` if every axis is within
    /// budget.
    pub const fn check(
        &self,
        usage: TokenUsage,
        cost: Cost,
        elapsed: Duration,
    ) -> Result<(), BudgetViolation> {
        let used_tokens = usage.total();
        if used_tokens > self.max_tokens {
            return Err(BudgetViolation::TokensExceeded {
                limit: self.max_tokens,
                actual: used_tokens,
            });
        }
        if cost.micros() > self.max_cost.micros() {
            return Err(BudgetViolation::CostExceeded {
                limit: self.max_cost,
                actual: cost,
            });
        }
        if elapsed.as_nanos() > self.max_duration.as_nanos() {
            return Err(BudgetViolation::DeadlineExceeded {
                limit: self.max_duration,
                actual: elapsed,
            });
        }
        Ok(())
    }

    /// Boolean shorthand for [`Self::check`]. Useful in tests and
    /// quick-check sites that do not need the typed reason.
    #[must_use]
    pub const fn allows(&self, usage: TokenUsage, cost: Cost, elapsed: Duration) -> bool {
        matches!(self.check(usage, cost, elapsed), Ok(()))
    }
}

// Serde helper: serialize `Duration` as integer seconds.
mod duration_secs {
    use serde::{Deserialize, Deserializer, Serializer};
    use std::time::Duration;

    pub fn serialize<S: Serializer>(d: &Duration, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u64(d.as_secs())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Duration, D::Error> {
        let secs = u64::deserialize(d)?;
        Ok(Duration::from_secs(secs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn baseline() -> Budget {
        Budget {
            max_tokens: 1_000,
            max_cost: Cost::from_micros(500_000),
            max_duration: Duration::from_secs(10),
        }
    }

    #[test]
    fn generous_budget_has_sane_defaults() {
        let b = Budget::generous();
        assert_eq!(b.max_tokens, 100_000);
        assert_eq!(b.max_cost, Cost::from_micros(1_000_000));
        assert_eq!(b.max_duration, Duration::from_secs(60));
    }

    #[test]
    fn check_ok_when_all_axes_within_limits() {
        let b = baseline();
        let usage = TokenUsage {
            prompt_tokens: 100,
            completion_tokens: 50,
        };
        assert_eq!(
            b.check(usage, Cost::from_micros(100), Duration::from_secs(1)),
            Ok(())
        );
    }

    #[test]
    fn check_reports_tokens_exceeded() {
        let b = baseline();
        let usage = TokenUsage {
            prompt_tokens: 800,
            completion_tokens: 300,
        };
        assert_eq!(
            b.check(usage, Cost::ZERO, Duration::ZERO),
            Err(BudgetViolation::TokensExceeded {
                limit: 1_000,
                actual: 1_100,
            })
        );
    }

    #[test]
    fn check_reports_cost_exceeded() {
        let b = baseline();
        let usage = TokenUsage::default();
        let cost = Cost::from_micros(500_001);
        assert_eq!(
            b.check(usage, cost, Duration::from_secs(1)),
            Err(BudgetViolation::CostExceeded {
                limit: Cost::from_micros(500_000),
                actual: cost,
            })
        );
    }

    #[test]
    fn check_reports_deadline_exceeded() {
        let b = baseline();
        let usage = TokenUsage::default();
        let elapsed = Duration::from_millis(10_001);
        assert_eq!(
            b.check(usage, Cost::ZERO, elapsed),
            Err(BudgetViolation::DeadlineExceeded {
                limit: Duration::from_secs(10),
                actual: elapsed,
            })
        );
    }

    #[test]
    fn check_returns_first_violation_in_fixed_order() {
        // All three axes are over budget at once. The check must return
        // `TokensExceeded` first because tokens come first in the order.
        let b = baseline();
        let usage = TokenUsage {
            prompt_tokens: 2_000,
            completion_tokens: 0,
        };
        let cost = Cost::from_micros(900_000);
        let elapsed = Duration::from_secs(99);
        match b.check(usage, cost, elapsed) {
            Err(BudgetViolation::TokensExceeded { .. }) => {}
            other => panic!("expected TokensExceeded, got {other:?}"),
        }
    }

    #[test]
    fn allows_matches_check_is_ok() {
        let b = baseline();
        let usage_ok = TokenUsage {
            prompt_tokens: 10,
            completion_tokens: 5,
        };
        let usage_over = TokenUsage {
            prompt_tokens: 2_000,
            completion_tokens: 0,
        };
        assert!(b.allows(usage_ok, Cost::ZERO, Duration::ZERO));
        assert!(!b.allows(usage_over, Cost::ZERO, Duration::ZERO));
    }

    #[test]
    fn budget_serde_round_trips_through_json() {
        let b = baseline();
        let json = serde_json::to_string(&b).unwrap();
        let restored: Budget = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, b);
    }

    #[test]
    fn budget_duration_serialized_as_integer_seconds() {
        let b = baseline();
        let json = serde_json::to_string(&b).unwrap();
        // `max_duration` should appear as the bare number `10`, not as a
        // struct, thanks to the custom `duration_secs` serde module.
        assert!(json.contains("\"max_duration\":10"));
    }

    #[test]
    fn violation_display_strings_are_descriptive() {
        assert_eq!(
            BudgetViolation::TokensExceeded {
                limit: 100,
                actual: 150,
            }
            .to_string(),
            "token budget exceeded: limit 100, actual 150"
        );
        let cost_msg = BudgetViolation::CostExceeded {
            limit: Cost::from_micros(1_000_000),
            actual: Cost::from_micros(1_234_567),
        }
        .to_string();
        assert!(cost_msg.starts_with("cost budget exceeded:"));
    }
}
