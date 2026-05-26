//! Deterministic in-process provider for tests, demos, and offline
//! development.
//!
//! `MockProvider` implements [`Provider`] without doing any I/O. Each
//! call returns whichever response (or error) the builder configured,
//! and every incoming [`CompletionRequest`] is recorded so tests can
//! assert what the orchestrator actually sent.
//!
//! ## Why a mock lives in the production crate
//!
//! Mocks pinned to `#[cfg(test)]` cannot be reused by sibling crates,
//! by examples, or by downstream consumers writing their own pipeline
//! tests. Exposing the mock behind a Cargo feature (`mock`, off by
//! default) gives the workspace one canonical, well-documented
//! `Provider` test double instead of three slightly-different copies.
//!
//! ## Example
//!
//! ```
//! use openorchestra_core::{
//!     cost::TokenUsage,
//!     message::Message,
//!     provider::{CompletionRequest, Provider},
//! };
//! use openorchestra_llm::providers::mock::MockProvider;
//!
//! # tokio_test::block_on(async {
//! let provider = MockProvider::new()
//!     .with_name("mock")
//!     .with_model("mock-1")
//!     .returning_text("hello back")
//!     .with_usage(TokenUsage { prompt_tokens: 5, completion_tokens: 2 });
//!
//! let response = provider
//!     .complete(CompletionRequest {
//!         messages: vec![Message::user("hi")],
//!         max_tokens: None,
//!         temperature: None,
//!         stop: vec![],
//!     })
//!     .await
//!     .unwrap();
//!
//! assert_eq!(response.content, "hello back");
//! assert_eq!(provider.call_count(), 1);
//! # });
//! ```

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use openorchestra_core::{
    cost::TokenUsage,
    provider::{CompletionRequest, CompletionResponse, LocalProvider, Provider},
    OrchestratorError, Result,
};

/// Default name reported by [`MockProvider::name`]. Override with
/// [`MockProvider::with_name`].
pub const DEFAULT_NAME: &str = "mock";

/// Default model identifier reported in [`CompletionResponse::model`].
/// Override with [`MockProvider::with_model`].
pub const DEFAULT_MODEL: &str = "mock-model";

/// Deterministic provider for tests, demos, and offline development.
///
/// Every behavior knob is set via the builder methods; the resulting
/// provider is `Clone` (cheap — shared inner state via `Arc<Mutex<..>>`)
/// so multiple parts of a pipeline can hold a reference and inspect the
/// captured calls.
#[derive(Debug, Clone)]
pub struct MockProvider {
    inner: Arc<Mutex<MockState>>,
    name: &'static str,
}

#[derive(Debug)]
struct MockState {
    response_text: String,
    response_usage: TokenUsage,
    model: String,
    next_error: Option<OrchestratorError>,
    calls: Vec<CompletionRequest>,
}

impl Default for MockProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl MockProvider {
    /// Lock the inner state, recovering automatically from poisoning.
    ///
    /// Poisoning here would mean a previous `complete` call panicked
    /// while holding the mutex. Since `MockProvider` is test
    /// infrastructure and the inner state is plain data, recovering
    /// the inner value and continuing is the right call — propagating
    /// the panic would mask the original failure with a second one.
    fn lock_state(&self) -> std::sync::MutexGuard<'_, MockState> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Build a new `MockProvider` with neutral defaults: empty response
    /// text, zero token usage, model `"mock-model"`, no error injected.
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(MockState {
                response_text: String::new(),
                response_usage: TokenUsage::default(),
                model: DEFAULT_MODEL.to_owned(),
                next_error: None,
                calls: Vec::new(),
            })),
            name: DEFAULT_NAME,
        }
    }

    /// Override the provider name (the one returned by [`Provider::name`]).
    /// Useful when a test needs to assert which provider the router
    /// dispatched to.
    #[must_use]
    pub const fn with_name(mut self, name: &'static str) -> Self {
        self.name = name;
        self
    }

    /// Override the model identifier echoed back in the
    /// [`CompletionResponse::model`] field of every reply.
    #[must_use]
    pub fn with_model(self, model: impl Into<String>) -> Self {
        self.lock_state().model = model.into();
        self
    }

    /// Replace the canned response payload with the given full
    /// [`CompletionResponse`]. The model name on the response wins over
    /// any previous [`Self::with_model`] call.
    #[must_use]
    pub fn returning(self, response: CompletionResponse) -> Self {
        {
            let mut state = self.lock_state();
            state.response_text = response.content;
            state.response_usage = response.usage;
            state.model = response.model;
        }
        self
    }

    /// Set the textual content to return on each `complete` call.
    #[must_use]
    pub fn returning_text(self, text: impl Into<String>) -> Self {
        self.lock_state().response_text = text.into();
        self
    }

    /// Set the token usage to report on each `complete` call.
    #[must_use]
    pub fn with_usage(self, usage: TokenUsage) -> Self {
        self.lock_state().response_usage = usage;
        self
    }

    /// Make the next `complete` call fail with the given error.
    /// Consumed after one call; subsequent calls return the canned
    /// success response again.
    #[must_use]
    pub fn failing_with(self, err: OrchestratorError) -> Self {
        self.lock_state().next_error = Some(err);
        self
    }

    /// Snapshot of every [`CompletionRequest`] this provider has
    /// received so far, in chronological order.
    #[must_use]
    pub fn calls(&self) -> Vec<CompletionRequest> {
        self.lock_state().calls.clone()
    }

    /// Number of `complete` calls this provider has received so far.
    #[must_use]
    pub fn call_count(&self) -> usize {
        self.lock_state().calls.len()
    }
}

#[async_trait]
impl Provider for MockProvider {
    fn name(&self) -> &'static str {
        self.name
    }

    async fn complete(&self, req: CompletionRequest) -> Result<CompletionResponse> {
        let mut state = self.lock_state();
        state.calls.push(req);
        if let Some(err) = state.next_error.take() {
            return Err(err);
        }
        Ok(CompletionResponse {
            content: state.response_text.clone(),
            usage: state.response_usage,
            model: state.model.clone(),
        })
    }
}

impl LocalProvider for MockProvider {}

#[cfg(test)]
mod tests {
    use super::*;
    use openorchestra_core::message::Message;

    fn request(text: &str) -> CompletionRequest {
        CompletionRequest {
            messages: vec![Message::user(text)],
            max_tokens: None,
            temperature: None,
            stop: vec![],
        }
    }

    #[tokio::test]
    async fn returns_canned_text_and_usage() {
        let provider = MockProvider::new()
            .returning_text("canned answer")
            .with_usage(TokenUsage {
                prompt_tokens: 10,
                completion_tokens: 4,
            });

        let response = provider.complete(request("hi")).await.unwrap();
        assert_eq!(response.content, "canned answer");
        assert_eq!(response.usage.prompt_tokens, 10);
        assert_eq!(response.usage.completion_tokens, 4);
        assert_eq!(response.model, DEFAULT_MODEL);
    }

    #[tokio::test]
    async fn with_model_overrides_default() {
        let provider = MockProvider::new().with_model("claude-haiku-test");
        let response = provider.complete(request("x")).await.unwrap();
        assert_eq!(response.model, "claude-haiku-test");
    }

    #[tokio::test]
    async fn with_name_overrides_default() {
        let provider = MockProvider::new().with_name("alt-mock");
        assert_eq!(Provider::name(&provider), "alt-mock");
    }

    #[tokio::test]
    async fn returning_replaces_text_usage_and_model_at_once() {
        let provider = MockProvider::new().returning(CompletionResponse {
            content: "full canned payload".into(),
            usage: TokenUsage {
                prompt_tokens: 11,
                completion_tokens: 2,
            },
            model: "explicit-model".into(),
        });
        let response = provider.complete(request("x")).await.unwrap();
        assert_eq!(response.content, "full canned payload");
        assert_eq!(response.usage.total(), 13);
        assert_eq!(response.model, "explicit-model");
    }

    #[tokio::test]
    async fn failing_with_short_circuits_one_call_then_succeeds() {
        let provider = MockProvider::new()
            .returning_text("recovered")
            .failing_with(OrchestratorError::Config("forced".into()));

        // First call: typed error returned, no canned response produced.
        let err = provider.complete(request("a")).await.unwrap_err();
        assert!(matches!(err, OrchestratorError::Config(_)));
        // Second call: the canned success response is back.
        let ok = provider.complete(request("b")).await.unwrap();
        assert_eq!(ok.content, "recovered");
    }

    #[tokio::test]
    async fn calls_are_recorded_in_order() {
        let provider = MockProvider::new();
        let _ = provider.complete(request("first")).await.unwrap();
        let _ = provider.complete(request("second")).await.unwrap();
        let _ = provider.complete(request("third")).await.unwrap();

        let captured = provider.calls();
        assert_eq!(captured.len(), 3);
        assert_eq!(captured[0].messages[0].content, "first");
        assert_eq!(captured[1].messages[0].content, "second");
        assert_eq!(captured[2].messages[0].content, "third");
        assert_eq!(provider.call_count(), 3);
    }

    #[tokio::test]
    async fn clones_share_state() {
        // Two handles to the "same" provider: both must observe the
        // calls and both must report the same canned response. Used by
        // pipelines where the router holds one handle and a test
        // harness holds another for assertions.
        let provider = MockProvider::new().returning_text("ack");
        let twin = provider.clone();

        let _ = provider.complete(request("seen by twin")).await.unwrap();
        assert_eq!(twin.call_count(), 1);
        assert_eq!(twin.calls()[0].messages[0].content, "seen by twin");
    }

    #[test]
    fn mock_provider_is_local_provider() {
        fn require_local<P: LocalProvider>(_p: &P) {}
        require_local(&MockProvider::new());
    }

    #[test]
    fn mock_provider_is_object_safe() {
        let providers: Vec<Box<dyn Provider>> =
            vec![Box::new(MockProvider::new()), Box::new(MockProvider::new())];
        assert_eq!(providers.len(), 2);
    }
}
