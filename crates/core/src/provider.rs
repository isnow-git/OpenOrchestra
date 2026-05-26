//! The [`Provider`] trait — the contract every LLM backend implements.
//!
//! Implementations live in `openorchestra-llm` (Ollama, Anthropic, OpenAI,
//! and so on). The base [`Provider`] trait captures the minimal completion
//! contract; optional capabilities (streaming, tool calling, locality)
//! are expressed as **capability marker traits** that extend [`Provider`].
//!
//! Per [ADR-0002], consumers that need a specific capability require it via
//! a trait bound rather than inspecting a runtime flag. A router that
//! requires streaming, for example, takes `P: Provider + SupportsStreaming`
//! and fails to compile against a provider that does not advertise it.
//!
//! New capabilities can be added by introducing a new marker trait without
//! breaking existing provider implementations.
//!
//! [ADR-0002]: https://github.com/isnow-git/openorchestra/blob/main/docs/adr/0002-multi-provider-llm-abstraction.md

use crate::cost::TokenUsage;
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
///
/// The response intentionally does **not** carry a `Cost`. Pricing is a
/// separate concern owned by the [`Pricing`](crate::pricing::Pricing)
/// trait: providers report `(usage, model)`, and the executor (or any
/// other consumer that cares) consults a [`Pricing`](crate::pricing::Pricing)
/// implementation to turn that into a [`Cost`](crate::cost::Cost). This
/// keeps provider implementations free of per-token rate tables that drift
/// month over month.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompletionResponse {
    /// The generated text.
    pub content: String,
    /// Token usage reported by the provider.
    pub usage: TokenUsage,
    /// Model identifier as reported by the provider. Pair this with
    /// [`Provider::name`] when looking up a per-(provider, model) rate.
    pub model: String,
}

/// Contract implemented by every LLM backend.
///
/// Optional capabilities are advertised by also implementing one of the
/// capability marker traits ([`SupportsStreaming`],
/// [`SupportsAgenticToolCalling`], [`LocalProvider`], ...). A
/// `Box<dyn Provider>` is sufficient for the uniform routing path;
/// consumers that need a specific capability bound take a generic
/// parameter `P: Provider + <Capability>` instead.
#[async_trait]
pub trait Provider: Send + Sync {
    /// Human-readable name for logging and metrics (e.g. `"ollama"`,
    /// `"anthropic"`).
    ///
    /// Returns `&'static str` because every provider's name is a stable
    /// label used as a low-cardinality metric/log tag, not a piece of
    /// configurable text. Implementations that genuinely need a dynamic
    /// name should `Box::leak` once at construction.
    fn name(&self) -> &'static str;

    /// Run a single completion request and return the full response.
    async fn complete(&self, req: CompletionRequest) -> Result<CompletionResponse>;
}

/// Capability marker: provider can return responses incrementally.
///
/// Methods such as `complete_stream(...)` will be added to this trait when
/// the streaming wire format is settled. For now the marker is enough for
/// router code to require streaming-capable providers at compile time.
pub trait SupportsStreaming: Provider {}

/// Capability marker: provider supports **agentic** LLM-native tool /
/// function calling — the model declares which tool to call, the
/// orchestrator runs it, the model continues with the result, repeat.
///
/// This is *not* the orchestrator-side tool invocation that
/// OpenOrchestra defaults to (deterministic local functions invoked
/// before the LLM call, results stuffed into the prompt). For the
/// design distinction and the two-tier strategy, see
/// [ADR-0008](https://github.com/isnow-git/openorchestra/blob/main/docs/adr/0008-two-tier-tool-invocation.md).
///
/// Tool-call request and response shapes will be added to this trait
/// when the first agentic flow ships (Phase 4). The marker exists
/// today so the abstraction is available to consumers that want to
/// require it.
pub trait SupportsAgenticToolCalling: Provider {}

/// Capability marker: provider runs locally, with no network round-trip.
///
/// Useful when the router prefers to keep PII on-device, or when an offline
/// fallback chain is required.
pub trait LocalProvider: Provider {}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stub Provider implementing only the base contract. Compiles, which
    /// proves that capability marker traits are genuinely optional.
    struct BareBackend;

    #[async_trait]
    impl Provider for BareBackend {
        fn name(&self) -> &'static str {
            "bare"
        }

        async fn complete(&self, _req: CompletionRequest) -> Result<CompletionResponse> {
            unimplemented!("stub for capability-trait tests")
        }
    }

    /// Stub local provider — implements `Provider + LocalProvider`.
    struct LocalBackend;

    #[async_trait]
    impl Provider for LocalBackend {
        fn name(&self) -> &'static str {
            "local"
        }

        async fn complete(&self, _req: CompletionRequest) -> Result<CompletionResponse> {
            unimplemented!("stub for capability-trait tests")
        }
    }

    impl LocalProvider for LocalBackend {}

    /// Stub cloud provider — implements `Provider + SupportsAgenticToolCalling +
    /// SupportsStreaming`. The two capability markers can be composed
    /// freely.
    struct CloudBackend;

    #[async_trait]
    impl Provider for CloudBackend {
        fn name(&self) -> &'static str {
            "cloud"
        }

        async fn complete(&self, _req: CompletionRequest) -> Result<CompletionResponse> {
            unimplemented!("stub for capability-trait tests")
        }
    }

    impl SupportsAgenticToolCalling for CloudBackend {}
    impl SupportsStreaming for CloudBackend {}

    /// Function requiring local execution at compile time.
    fn require_local<P: Provider + LocalProvider>(_p: &P) {}

    /// Function requiring streaming at compile time.
    fn require_streaming<P: Provider + SupportsStreaming>(_p: &P) {}

    #[test]
    fn capability_traits_are_optional_and_composable() {
        let bare = BareBackend;
        let local = LocalBackend;
        let cloud = CloudBackend;

        // Base trait works for all three.
        assert_eq!(Provider::name(&bare), "bare");
        assert_eq!(Provider::name(&local), "local");
        assert_eq!(Provider::name(&cloud), "cloud");

        // `require_local` only accepts providers implementing `LocalProvider`.
        require_local(&local);
        // `require_streaming` only accepts providers implementing `SupportsStreaming`.
        require_streaming(&cloud);

        // The lines below would fail to compile if uncommented — exactly the
        // property we want from capability marker traits:
        //
        //     require_local(&bare);
        //     require_streaming(&local);
    }

    #[test]
    fn provider_is_object_safe_for_uniform_routing() {
        // The base trait must remain object-safe so the router can hold a
        // heterogeneous set of providers as `Box<dyn Provider>`.
        let providers: Vec<Box<dyn Provider>> = vec![
            Box::new(BareBackend),
            Box::new(LocalBackend),
            Box::new(CloudBackend),
        ];
        let names: Vec<&str> = providers.iter().map(|p| p.name()).collect();
        assert_eq!(names, vec!["bare", "local", "cloud"]);
    }
}
