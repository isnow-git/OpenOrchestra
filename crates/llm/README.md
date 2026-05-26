# openorchestra-llm

Provider abstraction, routing, and prompt compilation for [OpenOrchestra](https://github.com/isnow-git/openorchestra).

This crate implements the `Provider` trait (defined in [`openorchestra-core`](../core)) for several backends, and provides a `Router` that decides which provider to use for a given step.

## Supported providers

| Provider | Status | Feature flag |
|---|---|---|
| [Ollama](https://ollama.com) | ✅ implemented — local inference, no API key required | `ollama` (default) |
| **Mock** | ✅ implemented — deterministic, in-process, for tests and offline development | `mock` |
| [Anthropic](https://www.anthropic.com) (Claude) | 🚧 skeleton | `anthropic` |
| [OpenAI](https://openai.com) (GPT) | 🚧 skeleton | `openai` |

Providers are gated behind Cargo features so a workspace consumer that only needs local inference does not pull cloud-provider code at build time.

The crate is consumed in-workspace today via `path = "../llm"`; it is not yet published to crates.io. Publication will be reconsidered once the public API stabilizes (see the [roadmap](../../docs/roadmap.md)).

### Ollama quick start

```rust,no_run
use openorchestra_core::{
    message::Message,
    provider::{CompletionRequest, Provider},
};
use openorchestra_llm::providers::ollama::Ollama;

# tokio_test::block_on(async {
let ollama = Ollama::new("http://localhost:11434", "llama3.1:8b").expect("valid host");
let response = ollama
    .complete(CompletionRequest {
        messages: vec![Message::user("Say hi.")],
        max_tokens: Some(32),
        temperature: Some(0.0),
        stop: vec![],
    })
    .await
    .expect("Ollama daemon reachable");
println!("{}", response.content);
# });
```

`Ollama` implements `Provider` plus three capability marker traits:
`LocalProvider`, `SupportsStreaming`, and `SupportsAgenticToolCalling`
(see [ADR-0008](../../docs/adr/0008-two-tier-tool-invocation.md) on
the distinction between LLM-native agentic tool calling and the
orchestrator-side tool invocation that is the project's default). Cost
is computed externally via the
[`Pricing`](https://docs.rs/openorchestra-core) trait — local
inference defaults to `Cost::ZERO` by simply not being registered in
the pricing table.

### Mock quick start

```rust,no_run
# #[cfg(feature = "mock")] {
use openorchestra_core::{
    cost::TokenUsage,
    message::Message,
    provider::{CompletionRequest, Provider},
};
use openorchestra_llm::providers::mock::MockProvider;

# tokio_test::block_on(async {
let provider = MockProvider::new()
    .returning_text("canned reply")
    .with_usage(TokenUsage { prompt_tokens: 5, completion_tokens: 2 });

let response = provider
    .complete(CompletionRequest {
        messages: vec![Message::user("hi")],
        max_tokens: None,
        temperature: None,
        stop: vec![],
    })
    .await
    .unwrap();

assert_eq!(response.content, "canned reply");
assert_eq!(provider.call_count(), 1);
# });
# }
```

`MockProvider` is gated behind the `mock` Cargo feature (off by
default). Enable it from your `Cargo.toml`:

```toml
[dev-dependencies]
openorchestra-llm = { path = "...", features = ["mock"] }
```

Tests, examples, and downstream consumers can construct it with a
fluent builder API to set canned responses, inject failures, and
inspect captured requests. No network, no LLM round-trip.

## Routing

The `Router` dispatches `complete` calls across registered providers according to a [`RoutingStrategy`](src/router.rs). Phase 1 ships two strategies:

| Strategy | Behavior |
|---|---|
| `First` | Always pick the first registered provider, regardless of capability. |
| `PreferLocal` (default) | Pick the first provider registered through `add_local_provider`; fall back to the first non-local one if no local provider is available. |

Capability awareness is captured at registration time: `RouterBuilder::add_local_provider` requires the type to implement `LocalProvider`, so the `local` flag cannot be forged. A type that only implements `Provider` goes through `add_provider` and is treated as non-local.

```rust,no_run
use openorchestra_llm::router::{Router, RoutingStrategy};
use openorchestra_llm::providers::ollama::Ollama;

let ollama = Ollama::new("http://localhost:11434", "llama3.1:8b").expect("valid host");
let router = Router::builder()
    .add_local_provider(ollama)
    .strategy(RoutingStrategy::PreferLocal)
    .build();
```

The router itself implements `Provider`, so it can be nested in another router or wired into any consumer that expects a `Provider`.

Per-token cost-aware routing (the old `CostThenQuality` strategy) lands in Phase 3 once the `Pricing` trait is plumbed through the executor and a real cost ledger exists. Until then, `PreferLocal` is the cheapest meaningful default.

## Status

Work-in-progress. Implementation lands progressively across the project phases. See the [roadmap](../../docs/roadmap.md).

## License

MIT — see [LICENSE](../../LICENSE).
