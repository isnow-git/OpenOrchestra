# Crate conventions

This document specifies what each workspace crate owns, what it must depend
on, and what it must *not* depend on. The goal is to make the layering
explicit so that violations show up in code review.

For the big picture, see [overview.md](overview.md).
For the rationale behind the multi-crate structure, see
[ADR-0003](../adr/0003-workspace-cargo-structure.md).

## Dependency rules

A directed dependency from crate A to crate B means A's `Cargo.toml`
contains B as a dependency. Cycles are forbidden by Cargo itself, but the
rules below are stricter than what Cargo enforces:

```
core           ← (no in-workspace deps)
  ↑
  ├── planner
  ├── retrieval
  ├── llm
  ├── cache
  ├── observability
  └── executor (also depends on llm)

examples (non-published) ← may depend on any of the above
```

**Allowed**: any crate may depend on `core`.
**Allowed**: `executor` may depend on `llm`.
**Forbidden**: any other cross-crate dependency in the main set
(`planner` must not depend on `retrieval`, `cache` must not depend on
`observability`, etc.). If you find yourself wanting one, the abstraction
in `core` is probably incomplete and should be extended instead.

## Per-crate specification

### `core`

The vocabulary of the project. Everything else speaks this vocabulary.

**Owns**:
- Domain types: `TokenUsage`, `Cost`, `Budget`, `Latency`, `RequestId`.
- Core traits: `Provider`, `Retriever`, `Cache`, `Planner`.
- Capability traits (extending `Provider`): `SupportsStreaming`,
  `SupportsPromptCaching`, etc. (added incrementally as needed).
- Plan/step types: `Plan`, `Step`, `StepKind`.
- The root error type: `OrchestratorError` and its `Result` alias.

**Must not depend on**: any other workspace crate.

**External deps**: minimal — `serde`, `thiserror`, `async-trait` (if used),
nothing else by default.

**Special rules**:
- All public items are documented.
- `Cost` and `TokenUsage` implement `std::ops::Add` and `AddAssign`, not
  ad-hoc `add()` methods (this is enforced by clippy via the workspace
  lint set).
- No `unsafe`. No `unwrap()` outside tests.

### `planner`

Turns user intent into an executable `Plan`.

**Owns**:
- Intent classification logic (template-based in Phase 1).
- `Plan` construction strategies.
- `TemplatePlanner` and any future learned-planner implementations.

**Must not depend on**: any provider concretely. The planner can *describe*
that a step needs an LLM call, but it does not call one itself.

### `retrieval`

Document ingestion, search, reranking, compression.

**Owns** _(Phase 2)_:
- Chunking strategies.
- Embedding generation (via local or remote embeddings).
- BM25 + dense hybrid search.
- Reranking.
- Context compression.

**Phase 1**: skeleton only. The `Retriever` trait lives in `core`; concrete
implementations come later.

### `llm`

Provider abstraction and concrete provider implementations.

**Owns**:
- Concrete `Provider` impls in `src/providers/{ollama,anthropic,openai}.rs`,
  each behind a Cargo feature.
- Routing strategies: `First`, `CostThenQuality`, etc.
- `Router` builder.
- Prompt compilation (turning a `Step` into a provider-shaped request).
- Token accounting per provider.

**Features**:
- `ollama` (default)
- `anthropic`
- `openai`

### `cache`

Reusing prior responses to skip redundant LLM calls.

**Owns** _(Phase 1 minimal, Phase 3 full)_:
- Exact-match cache via Redis (Phase 1: in-memory fallback also acceptable).
- Semantic similarity cache (Phase 3).
- Invalidation contract.

### `executor`

The DAG runner. The only crate that calls providers.

**Owns**:
- DAG traversal.
- Step parallelism where independent.
- Budget enforcement (refuse to start a step that would exceed the budget).
- Retry policies.
- Coordination with the cache (check before executing).
- Coordination with observability (emit events around every step).

**May depend on**: `core` and `llm`.

### `observability`

The cost ledger and tracing layer.

**Owns**:
- Structured tracing setup (`tracing` + OpenTelemetry).
- Cost ledger: append-only record of every step's cost, latency, and
  provider choice, with a stable request ID.
- Evaluation hooks (Phase 4): emitting events to an external eval store.

**Must not depend on**: anything other than `core`. Observability is
write-mostly; it does not influence execution.

### `examples` (non-published)

Runnable scenarios. Each `.rs` file under `examples/` is a `cargo run --example`
target.

**Phase 1 set**:
- `01_summarize_minimal.rs` — single-provider summarization end-to-end.

**Future**:
- `02_rag_qa.rs` — retrieval-augmented Q&A (Phase 2).
- `03_multi_provider.rs` — routing between Ollama and a cloud provider
  (Phase 1, once #6 and #7 land).
- `04_custom_pipeline.rs` — building a DAG by hand.
- `05_actix_server.rs` — exposing the pipeline over HTTP.

## Adding a new crate

If a future change does not fit any existing crate, a new one may be added.
Before doing so, check:

1. Can the new responsibility live as a submodule of an existing crate
   without leaking into its public API?
2. Is there a clean dependency story (no cycle, minimal deps on the new
   crate)?
3. Is the boundary likely to be stable, or is it a speculative
   abstraction?

If the answer to 1 is "yes", do that instead. If 2 or 3 is shaky, write
an ADR before adding the crate.
