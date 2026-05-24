//! LLM provider router — selects a provider for each request.
//!
//! The full routing logic (cost-aware selection, classifier-based difficulty
//! estimation) lands in phase 3.

/// Strategy guiding provider selection.
#[derive(Debug, Clone, Copy)]
pub enum RoutingStrategy {
    /// Always pick the first provider that matches the required capabilities.
    First,
    /// Pick the cheapest provider that meets the required capabilities,
    /// subject to a maximum cost cap.
    CostThenQuality {
        /// Maximum acceptable cost in USD for this call.
        max_cost_usd: f64,
    },
}

/// Router that dispatches calls across multiple providers.
/// Implementation lands in phase 1 (basic) and phase 3 (cost-aware).
#[derive(Debug, Default)]
pub struct Router {
    _private: (),
}

impl Router {
    /// Construct an empty router. Builder API arrives in phase 1.
    #[must_use]
    pub const fn new() -> Self {
        Self { _private: () }
    }
}
