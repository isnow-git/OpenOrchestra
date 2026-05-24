//! Error type hierarchy and the workspace-wide [`Result`] alias.
//!
//! Every fallible function in the workspace returns
//! [`Result<T>`](crate::Result), which is shorthand for
//! `std::result::Result<T, OrchestratorError>`.
//!
//! Variants of [`OrchestratorError`] are kept high-level. Concrete crates
//! (e.g. `openorchestra-llm`) may define their own internal error types that
//! convert into the appropriate variant via `From` implementations.

use thiserror::Error;

/// The root error type for the OpenOrchestra workspace.
///
/// Variants represent broad failure categories. The `source` of each variant
/// preserves the underlying error for inspection by the caller and for
/// structured logging by [`tracing`](https://docs.rs/tracing).
#[derive(Debug, Error)]
pub enum OrchestratorError {
    /// The configured budget (tokens, latency, or currency) was exceeded
    /// during execution.
    #[error("budget exceeded: {0}")]
    BudgetExceeded(String),

    /// A provider call failed (network, timeout, malformed response, etc.).
    #[error("provider error: {0}")]
    Provider(String),

    /// A retrieval step failed (vector store down, embedding error, etc.).
    #[error("retrieval error: {0}")]
    Retrieval(String),

    /// A cache operation failed.
    #[error("cache error: {0}")]
    Cache(String),

    /// The planner produced an invalid plan, or planning itself failed.
    #[error("planner error: {0}")]
    Planner(String),

    /// The executor failed to run a step.
    #[error("executor error: {0}")]
    Executor(String),

    /// A required configuration value was missing or invalid.
    #[error("configuration error: {0}")]
    Config(String),

    /// An unexpected error that does not fit other variants. Use sparingly.
    #[error("internal error: {0}")]
    Internal(String),
}

/// Workspace-wide [`Result`](std::result::Result) alias.
pub type Result<T> = std::result::Result<T, OrchestratorError>;
