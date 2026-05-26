# openorchestra-core

Shared types, traits, and error definitions for the [OpenOrchestra](https://github.com/isnow-git/openorchestra) workspace.

This crate is the foundation of the workspace. Every other crate depends on it; it depends on none of them. That dependency rule is what makes `core` the natural home for the vocabulary — types and traits — that the workspace speaks.

## What lives here

| Module | Contents |
|---|---|
| [`error`](src/error.rs) | `OrchestratorError` enum, `Result<T>` alias |
| [`ids`](src/ids.rs) | `RequestId`, `TraceId` — strongly-typed identifiers |
| [`cost`](src/cost.rs) | `TokenUsage`, `Cost` (integer micro-cents), `CostFromUsdError` |
| [`budget`](src/budget.rs) | `Budget` — per-request resource caps (tokens, cost, wall-clock) |
| [`message`](src/message.rs) | `Message`, `Role` — chat-style conversation primitives |
| [`provider`](src/provider.rs) | `Provider` trait, `CompletionRequest`/`Response`, capability marker traits |
| [`pricing`](src/pricing.rs) | `Pricing` trait, `StaticPricing`, `ModelRate` — per-(provider, model) rates |
| [`retriever`](src/retriever.rs) | `Retriever` trait, `RetrievalQuery`, `Passage` |
| [`cache`](src/cache.rs) | `Cache` trait |
| [`planner`](src/planner.rs) | `Plan`, `Step`, `StepId`, `Planner` trait |

The most commonly used types are re-exported at the crate root for ergonomic downstream usage:

```rust
use openorchestra_core::{Result, OrchestratorError, RequestId, TraceId};
```

## Design rules

- **No I/O in this crate.** No HTTP, no file system, no database. Implementations of these traits live in their respective sibling crates.
- **No workspace dependencies.** `core` depends on `serde`, `thiserror`, `async-trait`, and a handful of small utilities — nothing else from the workspace.
- **No `unsafe` code.** Enforced workspace-wide via `unsafe_code = "forbid"`.
- **All public items are documented.** `#![warn(missing_docs)]` is on, and CI builds rustdoc with `-D warnings`.
- **Errors are `thiserror`-based** and preserve their source chain at API boundaries.

## Notable design choices

- **`Cost` is stored as integer micro-cents** (`1 USD = 1_000_000`). Float-based currency drifts under accumulation — integer math does not. See [ADR-implicit] in PR #56.
- **Capability traits, not a `Capabilities` struct.** Optional provider features (`SupportsStreaming`, `SupportsAgenticToolCalling`, `LocalProvider`) are marker traits extending `Provider`. A router that needs streaming requires it as a trait bound at compile time. See [ADR-0002](../../docs/adr/0002-multi-provider-llm-abstraction.md).
- **Two-tier tool invocation.** Orchestrator-side rules (deterministic, pre-LLM) are the default path; LLM-native agentic tool calling (`SupportsAgenticToolCalling`) is the Phase 4 fallback for queries the classifier cannot route. See [ADR-0008](../../docs/adr/0008-two-tier-tool-invocation.md).
- **Cost computation is separated from providers.** `CompletionResponse` reports `(content, usage, model)`; the `Pricing` trait turns that into a `Cost`. Providers no longer have to track upstream rate changes. See [ADR-0006](../../docs/adr/0006-decouple-cost-from-provider-response.md).
- **`OrchestratorError` follows a three-shape convention** — source-bearing for foreign-error chains, typed for in-crate enums callers want to pattern-match (`BudgetExceeded(BudgetViolation)`, `PlanInvalid(PlanError)`), descriptive `String` for human-readable conditions (`Config`). See [ADR-0007](../../docs/adr/0007-orchestrator-error-shape.md).

## Status

Work-in-progress. APIs are not yet stable. See the [project roadmap](../../docs/roadmap.md).

## License

MIT — see [LICENSE](../../LICENSE).
