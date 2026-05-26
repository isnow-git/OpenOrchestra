//! # openorchestra-core
//!
//! Shared types, traits, and error definitions for the OpenOrchestra workspace.
//!
//! This crate is intentionally minimal and free of I/O: it provides the
//! vocabulary that the rest of the workspace speaks. Every other crate in
//! the workspace depends on it; this crate depends on none of them.
//!
//! ## Module overview
//!
//! - [`error`] — error type hierarchy and [`Result`] alias
//! - [`ids`] — strongly-typed identifiers ([`RequestId`], [`TraceId`])
//! - [`cost`] — token usage and currency cost accounting
//! - [`budget`] — budget enforcement primitives
//! - [`provider`] — the [`Provider`](provider::Provider) trait that LLM clients implement
//! - [`pricing`] — the [`Pricing`](pricing::Pricing) trait for per-(provider, model) rates
//! - [`retriever`] — the [`Retriever`](retriever::Retriever) trait for RAG implementations
//! - [`cache`] — the [`Cache`](cache::Cache) trait for caching layers
//! - [`planner`] — types for plans, steps, and DAGs
//! - [`message`] — chat-style messages and roles
//!
//! ## Design principles
//!
//! 1. **No I/O in this crate.** No HTTP, no file system, no database.
//! 2. **Async via [`async_trait`].** Until Rust stabilizes async fn in traits
//!    for all use cases, `async_trait` is the pragmatic choice.
//! 3. **All public types implement [`Debug`] and [`Clone`] where reasonable.**
//! 4. **Errors are [`thiserror`]-based and never `Box<dyn Error>`** at API
//!    boundaries.
//!
//! [`Debug`]: std::fmt::Debug
//! [`Clone`]: std::clone::Clone

#![warn(missing_docs)]
#![warn(clippy::all)]
#![warn(clippy::pedantic)]
#![warn(clippy::nursery)]
#![warn(clippy::cargo)]
#![allow(clippy::module_name_repetitions)]
#![allow(clippy::missing_errors_doc)]
#![allow(clippy::multiple_crate_versions)]
#![cfg_attr(not(test), warn(clippy::unwrap_used))]
#![cfg_attr(not(test), warn(clippy::expect_used))]

pub mod budget;
pub mod cache;
pub mod cost;
pub mod error;
pub mod ids;
pub mod message;
pub mod planner;
pub mod pricing;
pub mod provider;
pub mod retriever;

// Re-export the most commonly used types at the crate root for ergonomic
// downstream usage: `use openorchestra_core::{Result, RequestId, Provider};`
pub use error::{OrchestratorError, Result};
pub use ids::{RequestId, TraceId};
