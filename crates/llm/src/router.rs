//! LLM provider router.
//!
//! The router holds a heterogeneous set of providers and picks one
//! per request according to a configurable [`RoutingStrategy`]. Plans
//! that include an [`OP_LLM_COMPLETE`](https://docs.rs/openorchestra-planner)
//! step delegate to the router; the router does **not** itself walk
//! plans or accumulate cost — that is the executor's job.
//!
//! ## Strategies
//!
//! Phase 1 ships two simple strategies:
//!
//! - [`RoutingStrategy::First`] — always pick the first registered
//!   provider.
//! - [`RoutingStrategy::PreferLocal`] — pick the first provider that
//!   was registered through [`RouterBuilder::add_local_provider`], falling back
//!   to the first non-local provider if none is available.
//!
//! Per-token cost-aware routing (the original `CostThenQuality` plan)
//! lands in Phase 3 once the [`Pricing`](https://docs.rs/openorchestra-core)
//! trait is plumbed through the executor and a real cost ledger
//! exists to compare against. Until then, `PreferLocal` is the
//! cheapest meaningful proxy for the cost-aware default.
//!
//! ## Locality is captured at registration time
//!
//! `dyn Provider` cannot be introspected for which capability marker
//! traits its concrete type implements. Rather than carry a runtime
//! capabilities struct (the design ADR-0002 rejected), the builder
//! has typed methods per capability:
//!
//! - [`RouterBuilder::add_provider`] — accepts any `Provider`, flags it as
//!   non-local.
//! - [`RouterBuilder::add_local_provider`] — accepts a `Provider + LocalProvider`,
//!   flags it as local.
//!
//! A caller trying to add a non-local backend through `add_local_provider`
//! fails to compile. The capability information is preserved without
//! relying on `Any` downcasts.

use std::sync::Arc;

use async_trait::async_trait;
use openorchestra_core::{
    provider::{CompletionRequest, CompletionResponse, LocalProvider, Provider},
    OrchestratorError, Result,
};

/// Strategy guiding provider selection.
///
/// `Copy` so it can be stored alongside the providers without
/// borrowing concerns. Default: [`Self::PreferLocal`] — the
/// cost-aware default until per-token pricing-aware routing lands in
/// Phase 3.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum RoutingStrategy {
    /// Always pick the first registered provider, regardless of
    /// locality or capability.
    First,
    /// Pick the first provider registered through
    /// [`RouterBuilder::add_local_provider`]. If no local provider is
    /// available, fall back to the first non-local one.
    #[default]
    PreferLocal,
}

/// One registered provider plus the capabilities the builder
/// captured at registration time.
#[derive(Clone)]
struct Entry {
    provider: Arc<dyn Provider>,
    local: bool,
}

impl std::fmt::Debug for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Entry")
            .field("provider", &self.provider.name())
            .field("local", &self.local)
            .finish()
    }
}

/// A router that dispatches `complete` calls across multiple
/// registered providers.
#[derive(Debug, Clone)]
pub struct Router {
    entries: Vec<Entry>,
    strategy: RoutingStrategy,
}

impl Router {
    /// Begin building a router. See [`RouterBuilder`] for the
    /// available knobs.
    #[must_use]
    pub fn builder() -> RouterBuilder {
        RouterBuilder::default()
    }

    /// The routing strategy this router was built with.
    #[must_use]
    pub const fn strategy(&self) -> RoutingStrategy {
        self.strategy
    }

    /// Number of providers registered with this router.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the router has any provider registered.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Select a provider according to the configured strategy.
    /// Returns `None` when the router has no providers.
    fn select(&self) -> Option<&Arc<dyn Provider>> {
        match self.strategy {
            RoutingStrategy::First => self.entries.first().map(|e| &e.provider),
            RoutingStrategy::PreferLocal => self
                .entries
                .iter()
                .find(|e| e.local)
                .or_else(|| self.entries.first())
                .map(|e| &e.provider),
        }
    }

    /// Dispatch a completion request to the selected provider.
    pub async fn complete(&self, req: CompletionRequest) -> Result<CompletionResponse> {
        let provider = self.select().ok_or_else(|| {
            OrchestratorError::Config(
                "router has no registered providers — call RouterBuilder::add_provider(...) or add_local_provider(...) before build()"
                    .into(),
            )
        })?;
        provider.complete(req).await
    }
}

/// Fluent builder for [`Router`].
#[derive(Default)]
pub struct RouterBuilder {
    entries: Vec<Entry>,
    strategy: Option<RoutingStrategy>,
}

impl std::fmt::Debug for RouterBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RouterBuilder")
            .field("entries", &self.entries)
            .field("strategy", &self.strategy)
            .finish()
    }
}

impl RouterBuilder {
    /// Register a non-local provider (cloud, remote, anything that
    /// crosses a network boundary).
    #[must_use]
    pub fn add_provider<P>(mut self, provider: P) -> Self
    where
        P: Provider + 'static,
    {
        self.entries.push(Entry {
            provider: Arc::new(provider),
            local: false,
        });
        self
    }

    /// Register a provider that runs locally. Accepts only types that
    /// implement the [`LocalProvider`] capability marker, so the
    /// `local` flag cannot be forged by mistake.
    #[must_use]
    pub fn add_local_provider<P>(mut self, provider: P) -> Self
    where
        P: Provider + LocalProvider + 'static,
    {
        self.entries.push(Entry {
            provider: Arc::new(provider),
            local: true,
        });
        self
    }

    /// Override the routing strategy. Defaults to
    /// [`RoutingStrategy::PreferLocal`].
    #[must_use]
    pub const fn strategy(mut self, strategy: RoutingStrategy) -> Self {
        self.strategy = Some(strategy);
        self
    }

    /// Finalize the builder into a [`Router`].
    #[must_use]
    pub fn build(self) -> Router {
        Router {
            entries: self.entries,
            strategy: self.strategy.unwrap_or_default(),
        }
    }
}

#[async_trait]
impl Provider for Router {
    fn name(&self) -> &'static str {
        "router"
    }

    async fn complete(&self, req: CompletionRequest) -> Result<CompletionResponse> {
        Self::complete(self, req).await
    }
}

#[cfg(all(test, feature = "mock"))]
mod tests {
    use super::*;
    use crate::providers::mock::MockProvider;
    use openorchestra_core::message::Message;

    fn request(text: &str) -> CompletionRequest {
        CompletionRequest {
            messages: vec![Message::user(text)],
            max_tokens: None,
            temperature: None,
            stop: vec![],
        }
    }

    #[test]
    fn empty_router_reports_zero_size() {
        let router = Router::builder().build();
        assert_eq!(router.len(), 0);
        assert!(router.is_empty());
    }

    #[tokio::test]
    async fn empty_router_fails_with_typed_config_error() {
        let router = Router::builder().build();
        let err = router.complete(request("x")).await.unwrap_err();
        assert!(matches!(err, OrchestratorError::Config(_)));
    }

    #[tokio::test]
    async fn first_strategy_always_picks_first_registered() {
        let alpha = MockProvider::new()
            .with_name("alpha")
            .returning_text("from alpha");
        let beta = MockProvider::new()
            .with_name("beta")
            .returning_text("from beta");

        let alpha_handle = alpha.clone();
        let beta_handle = beta.clone();

        let router = Router::builder()
            .add_provider(alpha)
            .add_provider(beta)
            .strategy(RoutingStrategy::First)
            .build();

        let response = router.complete(request("ping")).await.unwrap();
        assert_eq!(response.content, "from alpha");
        assert_eq!(alpha_handle.call_count(), 1);
        assert_eq!(beta_handle.call_count(), 0);
    }

    #[tokio::test]
    async fn prefer_local_picks_local_when_available() {
        let cloud = MockProvider::new()
            .with_name("cloud")
            .returning_text("from cloud");
        let local = MockProvider::new()
            .with_name("local")
            .returning_text("from local");

        let cloud_handle = cloud.clone();
        let local_handle = local.clone();

        // Cloud is registered FIRST. PreferLocal must still pick
        // local, ignoring registration order.
        let router = Router::builder()
            .add_provider(cloud)
            .add_local_provider(local)
            .strategy(RoutingStrategy::PreferLocal)
            .build();

        let response = router.complete(request("ping")).await.unwrap();
        assert_eq!(response.content, "from local");
        assert_eq!(local_handle.call_count(), 1);
        assert_eq!(cloud_handle.call_count(), 0);
    }

    #[tokio::test]
    async fn prefer_local_falls_back_to_first_when_no_local_provider() {
        let only_cloud = MockProvider::new()
            .with_name("cloud-only")
            .returning_text("cloud");
        let handle = only_cloud.clone();

        let router = Router::builder()
            .add_provider(only_cloud)
            .strategy(RoutingStrategy::PreferLocal)
            .build();
        let response = router.complete(request("x")).await.unwrap();
        assert_eq!(response.content, "cloud");
        assert_eq!(handle.call_count(), 1);
    }

    #[tokio::test]
    async fn default_strategy_is_prefer_local() {
        // Same shape as the previous test but no explicit strategy:
        // the default selects the local provider.
        let cloud = MockProvider::new().with_name("cloud").returning_text("c");
        let local = MockProvider::new().with_name("local").returning_text("l");
        let local_handle = local.clone();

        let router = Router::builder()
            .add_provider(cloud)
            .add_local_provider(local)
            .build();
        assert_eq!(router.strategy(), RoutingStrategy::PreferLocal);

        let response = router.complete(request("x")).await.unwrap();
        assert_eq!(response.content, "l");
        assert_eq!(local_handle.call_count(), 1);
    }

    #[tokio::test]
    async fn router_implements_provider_for_uniform_composition() {
        // The router IS a Provider, so it can be embedded inside
        // another router (or anything else expecting Provider).
        let inner_local = MockProvider::new().returning_text("nested");
        let inner = Router::builder().add_local_provider(inner_local).build();

        // Use it via `dyn Provider` to confirm object safety.
        let as_dyn: Box<dyn Provider> = Box::new(inner);
        let response = as_dyn.complete(request("x")).await.unwrap();
        assert_eq!(response.content, "nested");
        assert_eq!(as_dyn.name(), "router");
    }

    #[tokio::test]
    async fn provider_errors_propagate_unchanged() {
        let failing = MockProvider::new()
            .returning_text("never reached")
            .failing_with(OrchestratorError::Config("inner failure".into()));
        let router = Router::builder().add_provider(failing).build();
        let err = router.complete(request("x")).await.unwrap_err();
        match err {
            OrchestratorError::Config(msg) => assert_eq!(msg, "inner failure"),
            other => panic!("expected Config(inner failure), got {other:?}"),
        }
    }
}
