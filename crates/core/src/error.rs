//! Error type hierarchy and the workspace-wide [`Result`] alias.
//!
//! Every fallible function in the workspace returns
//! [`Result<T>`](crate::Result), which is shorthand for
//! `std::result::Result<T, OrchestratorError>`.
//!
//! Variants of [`OrchestratorError`] preserve the underlying error as a
//! boxed source whenever they wrap a failure from another layer
//! (provider HTTP, cache backend, serialization). This keeps the chain
//! walkable through `Error::source()` — `tracing` can log the full
//! cause chain, downstream code can downcast to inspect the original
//! type, and the high-level variant gives a stable category for
//! pattern matching.
//!
//! ## Constructing an error
//!
//! Each "source-bearing" variant has a constructor helper that boxes the
//! underlying error for the caller. Prefer these helpers over the
//! struct literal form — they keep call sites tight and centralize the
//! boxing pattern.
//!
//! ```
//! use openorchestra_core::OrchestratorError;
//!
//! let io = std::io::Error::other("connect failed");
//! let err = OrchestratorError::provider(io);
//! assert!(err.source().is_some());
//! # use std::error::Error;
//! ```

use thiserror::Error;

/// The root error type for the OpenOrchestra workspace.
///
/// Variants follow the three-shape convention documented in
/// [ADR-0007](https://github.com/isnow-git/openorchestra/blob/main/docs/adr/0007-orchestrator-error-shape.md).
/// Each new variant must fit one of the three shapes, picked by the
/// payload semantics:
///
/// - **Source-bearing** (`{ #[source] source: BoxedError }`) — the
///   failure originates in another layer (external crate, sibling
///   subsystem) and its value is its source chain. Today:
///   `Provider`, `Retrieval`, `Cache`, `Executor`, `Planner` (runtime
///   planner failures).
/// - **Typed** (`#[from] ConcreteError` with `#[error(transparent)]`)
///   — the failure has a small in-crate enum of distinct cases the
///   caller wants to pattern-match. Today:
///   `BudgetExceeded(BudgetViolation)`, `PlanInvalid(PlanError)`.
/// - **Descriptive `String`** — the failure is, by nature, a
///   description (missing env var, malformed config value); no source
///   chain to preserve, no enum cases to switch on. Today: `Config`.
///
/// New failure modes choose a shape based on those payload semantics;
/// see ADR-0007 for the rationale and rejected alternatives.
#[derive(Debug, Error)]
pub enum OrchestratorError {
    /// The configured budget (tokens, latency, or currency) was exceeded
    /// during execution. The typed
    /// [`BudgetViolation`](crate::budget::BudgetViolation) variant
    /// identifies which axis tripped and carries both the limit and the
    /// observed value.
    #[error(transparent)]
    BudgetExceeded(#[from] crate::budget::BudgetViolation),

    /// A provider call failed (network, timeout, malformed response, etc.).
    /// The underlying error is reachable through
    /// [`std::error::Error::source`].
    #[error("provider error")]
    Provider {
        /// The underlying provider error.
        #[source]
        source: BoxedError,
    },

    /// A retrieval step failed (vector store down, embedding error, etc.).
    /// The underlying error is reachable through
    /// [`std::error::Error::source`].
    #[error("retrieval error")]
    Retrieval {
        /// The underlying retrieval error.
        #[source]
        source: BoxedError,
    },

    /// A cache operation failed.
    /// The underlying error is reachable through
    /// [`std::error::Error::source`].
    #[error("cache error")]
    Cache {
        /// The underlying cache error.
        #[source]
        source: BoxedError,
    },

    /// A runtime planner failure (e.g. an LLM call from a dynamic
    /// planner failed). The underlying error is reachable through
    /// [`std::error::Error::source`].
    ///
    /// Structural validation failures from
    /// [`Plan::validate`](crate::planner::Plan::validate) use
    /// [`PlanInvalid`](Self::PlanInvalid) instead — they have a typed
    /// payload the caller may want to pattern-match.
    #[error("planner error")]
    Planner {
        /// The underlying planner error.
        #[source]
        source: BoxedError,
    },

    /// Structural validation of a [`Plan`](crate::planner::Plan)
    /// failed. The typed
    /// [`PlanError`](crate::planner::PlanError) variant identifies the
    /// defect (duplicate ID, unknown reference, missing final step,
    /// cycle) and the involved step IDs. Built from `?` via `#[from]`.
    #[error(transparent)]
    PlanInvalid(#[from] crate::planner::PlanError),

    /// The executor failed to run a step.
    /// The underlying error is reachable through
    /// [`std::error::Error::source`].
    #[error("executor error")]
    Executor {
        /// The underlying executor error.
        #[source]
        source: BoxedError,
    },

    /// A required configuration value was missing or invalid. Carries a
    /// description because the condition is, by nature, descriptive
    /// (missing env var, malformed value) — there is no underlying error
    /// to preserve.
    #[error("configuration error: {0}")]
    Config(String),
}

/// Type alias for the boxed source errors held by `OrchestratorError` variants.
///
/// The `'static` bound is what allows `Error::source` to keep the chain
/// walkable; `Send + Sync` makes the error type itself `Send + Sync`,
/// which downstream code (e.g. `anyhow::Error`, `tokio` task results)
/// routinely requires.
pub type BoxedError = Box<dyn std::error::Error + Send + Sync + 'static>;

impl OrchestratorError {
    /// Build a [`Provider`](Self::Provider) error wrapping the given
    /// underlying failure.
    pub fn provider<E>(source: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self::Provider {
            source: Box::new(source),
        }
    }

    /// Build a [`Retrieval`](Self::Retrieval) error wrapping the given
    /// underlying failure.
    pub fn retrieval<E>(source: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self::Retrieval {
            source: Box::new(source),
        }
    }

    /// Build a [`Cache`](Self::Cache) error wrapping the given underlying
    /// failure.
    pub fn cache<E>(source: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self::Cache {
            source: Box::new(source),
        }
    }

    /// Build a [`Planner`](Self::Planner) error wrapping the given
    /// underlying failure.
    pub fn planner<E>(source: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self::Planner {
            source: Box::new(source),
        }
    }

    /// Build an [`Executor`](Self::Executor) error wrapping the given
    /// underlying failure.
    pub fn executor<E>(source: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self::Executor {
            source: Box::new(source),
        }
    }
}

/// Workspace-wide [`Result`](std::result::Result) alias.
pub type Result<T> = std::result::Result<T, OrchestratorError>;

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error as _;

    /// Synthetic inner error used to verify the source chain.
    #[derive(Debug, Error)]
    #[error("inner error message")]
    struct Inner;

    #[test]
    fn provider_helper_preserves_source_chain() {
        let err = OrchestratorError::provider(Inner);
        assert_eq!(err.to_string(), "provider error");
        let src = err.source().expect("source must be present");
        assert_eq!(src.to_string(), "inner error message");
    }

    #[test]
    fn retrieval_helper_preserves_source_chain() {
        let err = OrchestratorError::retrieval(Inner);
        let src = err.source().expect("source must be present");
        assert_eq!(src.to_string(), "inner error message");
    }

    #[test]
    fn cache_helper_preserves_source_chain() {
        let err = OrchestratorError::cache(Inner);
        let src = err.source().expect("source must be present");
        assert_eq!(src.to_string(), "inner error message");
    }

    #[test]
    fn planner_helper_preserves_source_chain() {
        let err = OrchestratorError::planner(Inner);
        let src = err.source().expect("source must be present");
        assert_eq!(src.to_string(), "inner error message");
    }

    #[test]
    fn executor_helper_preserves_source_chain() {
        let err = OrchestratorError::executor(Inner);
        let src = err.source().expect("source must be present");
        assert_eq!(src.to_string(), "inner error message");
    }

    #[test]
    fn descriptive_variants_have_no_source() {
        assert!(OrchestratorError::Config("missing X".into())
            .source()
            .is_none());
    }

    #[test]
    fn budget_violation_propagates_through_question_mark() {
        // `OrchestratorError` accepts a `BudgetViolation` via `#[from]`, so
        // executor-level code can `?`-propagate a violation produced by
        // `Budget::check`.
        fn step_check() -> Result<()> {
            Err(crate::budget::BudgetViolation::TokensExceeded {
                limit: 100,
                actual: 250,
            })?
        }

        let err = step_check().unwrap_err();
        assert!(matches!(err, OrchestratorError::BudgetExceeded(_)));
        // `#[error(transparent)]` forwards Display to the inner violation.
        assert_eq!(
            err.to_string(),
            "token budget exceeded: limit 100, actual 250"
        );
    }

    #[test]
    fn plan_error_propagates_through_question_mark() {
        // `?` carries a `PlanError` into `OrchestratorError::PlanInvalid`
        // — the typed shape per ADR-0007.
        fn run_validation() -> Result<()> {
            Err(crate::planner::PlanError::MissingFinalStep(
                crate::planner::StepId::new("nope"),
            ))?
        }

        let err = run_validation().unwrap_err();
        assert!(matches!(err, OrchestratorError::PlanInvalid(_)));
        assert_eq!(
            err.to_string(),
            "final_step_id nope does not exist among the plan's steps"
        );

        // Pattern-matching at the top level reaches the inner variant
        // without `downcast_ref`.
        if let OrchestratorError::PlanInvalid(crate::planner::PlanError::MissingFinalStep(id)) = err
        {
            assert_eq!(id.as_str(), "nope");
        } else {
            panic!("expected PlanInvalid(MissingFinalStep)");
        }
    }

    #[test]
    fn source_chain_walks_through_nested_errors() {
        // A two-level chain: io::Error inside Inner-like wrapper inside our variant.
        #[derive(Debug, Error)]
        #[error("middle layer")]
        struct Middle(#[source] std::io::Error);

        let inner = std::io::Error::other("connect refused");
        let middle = Middle(inner);
        let top = OrchestratorError::provider(middle);

        // Walk: top.source() -> "middle layer"; that .source() -> "connect refused".
        let first = top.source().expect("first source");
        assert_eq!(first.to_string(), "middle layer");

        let second = first.source().expect("second source");
        assert_eq!(second.to_string(), "connect refused");
    }

    #[test]
    fn error_is_send_sync_static_for_async_propagation() {
        // Compile-time assertion: `OrchestratorError` must be `Send + Sync +
        // 'static` so it can flow through `tokio::spawn` and `anyhow::Error`.
        fn assert_send_sync_static<T: Send + Sync + 'static>() {}
        assert_send_sync_static::<OrchestratorError>();
    }
}
