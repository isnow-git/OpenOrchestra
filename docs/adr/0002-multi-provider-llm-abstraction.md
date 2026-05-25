# ADR-0002: Multi-provider LLM abstraction

- **Status**: Accepted
- **Date**: 2026-05-25
- **Deciders**: @isnow-git

## Context and problem statement

OpenOrchestra's value proposition is intelligent routing between LLM
providers — cheap local models for classification, premium cloud models for
reasoning. To make that meaningful, the project must support multiple
providers from the first phase, not "support Ollama now, add others later".
The question is *how* to express that support: a single trait, multiple
traits, a sum type, a feature-flagged set of structs?

The forces at play:

- **Different providers have different capabilities** (streaming,
  multimodal input, tool use, structured output, prompt caching).
  A single trait risks being a lowest-common-denominator that hides
  the very capabilities the router needs to exploit.
- **Compile-time vs runtime cost**: every cloud provider crate adds
  dependencies (`reqwest`, provider-specific SDKs, tokenizers). Forcing
  users to pull all of them when they only want Ollama is unfriendly.
- **API discoverability**: a user wanting to add a new provider must be
  able to find the contract quickly. The trait surface must be small
  enough to implement in a single sitting.

## Decision

Define a unified `Provider` trait in `crates/core` that captures the minimal
contract every provider must satisfy. Implement each concrete provider in
`crates/llm/src/providers/{ollama,anthropic,openai}.rs`, gated behind Cargo
feature flags. The `ollama` feature is enabled by default; cloud providers
are opt-in.

Provider-specific capabilities (streaming, prompt caching, tool use) are
exposed via **capability traits** that extend `Provider` and that consumers
can require via trait bounds.

## Rationale

- **A single core trait is non-negotiable** for the routing logic. The
  `Router` must be able to hold a `Box<dyn Provider>` and call it
  uniformly. Splitting into per-provider types would require sum types
  everywhere, which scales poorly.
- **Feature flags isolate compile-time cost.** Users who only need Ollama
  do not pay the cost of pulling in Anthropic and OpenAI SDKs. The
  default configuration is local-first, matching the project's stated
  philosophy.
- **Capability traits handle the heterogeneity.** Not every provider
  supports tool use or prompt caching. Instead of bloating the base
  trait with `Option<...>` returns, capability traits (`SupportsStreaming`,
  `SupportsPromptCaching`, etc.) let the router or executor require a
  capability explicitly when it needs one, and fall back gracefully when
  it does not.
- **Three providers from Phase 1 forces real abstraction.** Designing
  the trait against three concrete implementations from day one
  (Ollama, Anthropic, OpenAI) reveals leaks that two implementations
  would hide. This is the "Rule of Three" applied to abstraction.

## Alternatives considered

### Option A: One trait, all features as `Option<...>` returns

- **Pros**: Simple, single trait to learn.
- **Cons**: Lowest-common-denominator. `complete()` returns
  `Option<Stream>`, `Option<ToolCall>`, etc. Consumers must check every
  `Option` at every call site. The type system stops enforcing
  capability requirements.
- **Why rejected**: Defeats the point of having a type system. A router
  that requires streaming should fail to compile against a non-streaming
  provider, not crash at runtime.

### Option B: One concrete type per provider, no shared trait, sum type in the router

- **Pros**: Each provider exposes its full native API. No abstraction
  leak.
- **Cons**: The router becomes an `enum { Ollama(...), Anthropic(...),
  OpenAI(...) }`. Adding a fourth provider requires touching the router.
  No way for users to plug in their own provider without forking.
- **Why rejected**: Closes the abstraction. OpenOrchestra is explicitly
  designed to let users add providers without forking.

### Option C: Single trait, no feature flags, all providers always compiled

- **Pros**: Simpler Cargo configuration. No feature-flag matrix.
- **Cons**: Every user pulls in dependencies for providers they do not
  use. Compile time and binary size suffer. The local-first philosophy
  becomes a fiction once `reqwest` and three cloud SDKs are always in
  the dependency graph.
- **Why rejected**: Violates the local-first design intent.

### Option D: Trait object + dynamic dispatch only (no generic-based routing)

- **Pros**: Dead simple. `Vec<Box<dyn Provider>>` in the router.
- **Cons**: Forces all calls through dynamic dispatch even when the
  concrete type is known. Closes the door to monomorphization in hot
  paths. Makes capability checks runtime-only.
- **Why rejected**: Premature loss of optimization headroom. The hybrid
  approach (a base trait usable as `dyn` *and* capability traits usable
  as bounds) keeps both options open.

## Consequences

### Positive

- New providers are added by implementing the `Provider` trait and any
  applicable capability traits. No core code needs to change.
- The router can express requirements like "this strategy requires a
  provider that supports prompt caching" as a trait bound, caught at
  compile time.
- The default build is small and offline-capable (Ollama only).

### Negative / trade-offs

- The capability-traits pattern means there is no single source of
  truth for "what can this provider do?". A consumer who wants to
  enumerate capabilities at runtime needs explicit support — either
  a `Capabilities` struct exposed by the provider, or a registration
  mechanism.
- Adding a new capability after the fact requires deciding whether it
  goes on the base `Provider` trait (breaking change for implementors)
  or as a new capability trait (additive, no break). The default
  posture is the latter.
- Cloud provider crates evolve their APIs at their own pace. OpenOrchestra
  must absorb that churn behind the `Provider` impl, which means
  occasional non-trivial refactors of `crates/llm/src/providers/`.

### Follow-up actions

- The concrete shape of the `Provider` trait is defined in `crates/core`
  during implementation of issue tracking the core types.
- The Ollama, Anthropic, and OpenAI implementations are scheduled as
  separate Phase 1 issues.
- A future ADR will likely cover the streaming model (poll-based vs
  push-based) once we have hands-on experience with all three.

## References

- The Rust API Guidelines on trait design:
  <https://rust-lang.github.io/api-guidelines/future-proofing.html>
- Discussion of the "Niveau C" multi-provider strategy in the project
  context transfer document.
