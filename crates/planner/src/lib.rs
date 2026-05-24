//! # openorchestra-planner
//!
//! Intent classification and DAG plan generation for OpenOrchestra.
//!
//! Implementations of [`Planner`](openorchestra_core::planner::Planner) live
//! here. Phase 1 ships a [`TemplatePlanner`] that maps inferred intents to
//! hardcoded plan templates; later phases will introduce a dynamic
//! LLM-driven planner.

#![warn(missing_docs)]
#![warn(clippy::all)]
#![warn(clippy::pedantic)]
#![warn(clippy::nursery)]
#![allow(clippy::module_name_repetitions)]
#![allow(clippy::missing_errors_doc)]
#![cfg_attr(not(test), warn(clippy::unwrap_used))]
#![cfg_attr(not(test), warn(clippy::expect_used))]

/// Placeholder for the template-based planner. Implementation lands in phase 1.
#[derive(Debug, Default)]
pub struct TemplatePlanner {
    _private: (),
}

impl TemplatePlanner {
    /// Create a new template planner with default settings.
    #[must_use]
    pub const fn new() -> Self {
        Self { _private: () }
    }
}
