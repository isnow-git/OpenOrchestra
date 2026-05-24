//! # openorchestra-llm
//!
//! Provider abstraction, routing, and prompt compilation for OpenOrchestra.
//!
//! ## Available providers
//!
//! - [`providers::ollama`] (always available with the default `ollama` feature)
//! - [`providers::anthropic`] (requires the `anthropic` feature)
//! - [`providers::openai`] (requires the `openai` feature)
//!
//! ## Router
//!
//! The [`router`] module exposes a [`router::Router`] that selects a provider
//! for each call based on a configurable [`router::RoutingStrategy`].

#![warn(missing_docs)]
#![warn(clippy::all)]
#![warn(clippy::pedantic)]
#![warn(clippy::nursery)]
#![allow(clippy::module_name_repetitions)]
#![allow(clippy::missing_errors_doc)]
#![cfg_attr(not(test), warn(clippy::unwrap_used))]
#![cfg_attr(not(test), warn(clippy::expect_used))]

pub mod providers;
pub mod router;
