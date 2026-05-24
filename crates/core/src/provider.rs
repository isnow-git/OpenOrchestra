//! The [`Provider`] trait — the contract every LLM backend implements.
//!
//! Implementations live in `openorchestra-llm` (Ollama, Anthropic, OpenAI,
//! and so on). This trait is the single seam between the orchestration logic
//! and the underlying inference engine.

use crate::cost::{Cost, TokenUsage};
use crate::message::Message;
use crate::Result;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

/// Parameters for a completion request.
///
/// Fields are intentionally a small, provider-neutral subset. Provider-
/// specific options should be exposed by the provider's own configuration
/// rather than by adding fields here.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompletionRequest {
    /// The conversation so far.
    pub messages: Vec<Message>,
    /// Maximum tokens the model may emit.
    pub max_tokens: Option<u32>,
    /// Sampling temperature (0.0 = deterministic, 1.0 = creative).
    pub temperature: Option<f32>,
    /// Stop sequences (model-defined; not all providers honor these).
    pub stop: Vec<String>,
}

/// Result of a completion call.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompletionResponse {
    /// The generated text.
    pub content: String,
    /// Token usage reported by the provider.
    pub usage: TokenUsage,
    /// Monetary cost computed from the provider's pricing.
    pub cost: Cost,
    /// Model identifier as reported by the provider.
    pub model: String,
}

/// Capabilities a provider implementation may advertise.
///
/// The router consults these to decide whether a provider can serve a given
/// step. Not every provider supports every capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capabilities {
    /// Whether the provider supports streaming responses.
    pub streaming: bool,
    /// Whether the provider supports OpenAI-style tool/function calling.
    pub tool_calling: bool,
    /// Whether the provider runs locally (no network round-trip).
    pub local: bool,
}

/// Contract implemented by every LLM backend.
#[async_trait]
pub trait Provider: Send + Sync {
    /// Human-readable name for logging and metrics (e.g. `"ollama"`,
    /// `"anthropic"`).
    fn name(&self) -> &str;

    /// What this provider can do. Inspected by the router.
    fn capabilities(&self) -> Capabilities;

    /// Run a single completion request and return the full response.
    async fn complete(&self, req: CompletionRequest) -> Result<CompletionResponse>;
}
