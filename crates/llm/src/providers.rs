//! Provider implementations of [`Provider`](openorchestra_core::provider::Provider).
//!
//! Each provider lives in its own submodule and is gated behind a Cargo
//! feature so consumers only compile the backends they need.

#[cfg(feature = "ollama")]
pub mod ollama;

#[cfg(feature = "anthropic")]
pub mod anthropic;

#[cfg(feature = "openai")]
pub mod openai;

#[cfg(feature = "mock")]
pub mod mock;
