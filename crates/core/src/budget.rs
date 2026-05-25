//! Budget enforcement primitives.
//!
//! A [`Budget`] caps the resources a single request may consume. The
//! executor checks remaining budget after every step and aborts execution
//! with [`OrchestratorError::BudgetExceeded`](crate::OrchestratorError::BudgetExceeded)
//! when a cap is reached.

use crate::cost::{Cost, TokenUsage};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Resource cap for a single pipeline run.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Budget {
    /// Maximum total tokens (prompt + completion across all steps).
    pub max_tokens: u64,
    /// Maximum monetary cost in USD.
    pub max_cost_usd: f64,
    /// Maximum wall-clock time for the entire pipeline run.
    #[serde(with = "duration_secs")]
    pub max_duration: Duration,
}

impl Budget {
    /// A liberal default budget, suitable for development and exploration.
    /// Production code should set explicit budgets matching the user tier.
    #[must_use]
    pub const fn generous() -> Self {
        Self {
            max_tokens: 100_000,
            max_cost_usd: 1.0,
            max_duration: Duration::from_secs(60),
        }
    }

    /// Whether the given accumulated usage and cost still fit in this budget.
    #[must_use]
    pub fn allows(&self, usage: TokenUsage, cost: Cost, elapsed: Duration) -> bool {
        usage.total() <= self.max_tokens
            && cost.usd <= self.max_cost_usd
            && elapsed <= self.max_duration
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
