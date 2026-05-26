# ADR-0003: Workspace Cargo structure

- **Status**: Accepted
- **Date**: 2026-05-25
- **Deciders**: @isnow-git

## Context and problem statement

Once OpenOrchestra is committed to a library-first architecture
([ADR-0001](0001-library-first-architecture.md)), the concrete shape of
the codebase needs to be settled: a single crate with internal modules,
or a Cargo workspace with multiple member crates? And if a workspace, how
should the boundaries be drawn?

The shape chosen has long-term consequences for compile times,
dependency hygiene, public API discoverability, and how independently
each subsystem can evolve.

## Decision

Organize OpenOrchestra as a Cargo workspace with **one crate per
subsystem**, all under `crates/`:

```
crates/
├── core/            shared types, traits, errors
├── planner/         intent classification, DAG plan generation
├── retrieval/       hybrid search, chunking, reranking
├── llm/             provider abstraction and implementations
├── cache/           exact-match and semantic caches
├── executor/        DAG execution with budget enforcement
├── observability/   structured tracing, cost ledger, eval hooks
└── examples/        non-published crate hosting `examples/*.rs`
```

Shared dependencies, lints, and version are declared once in the
workspace root `Cargo.toml` and inherited via `version.workspace = true`,
`tokio.workspace = true`, `[lints] workspace = true`, etc.

## Rationale

- **One crate per subsystem matches the public-API boundaries.** Each
  crate has its own `Cargo.toml`, its own feature flags, its own
  dependency closure, and its own `#![warn(missing_docs)]` discipline.
  Users who want only the cache or only the planner can depend on just
  that crate.
- **Workspace inheritance kills duplication.** Without `workspace = true`,
  every crate would redeclare its `tokio = "..."`, its `serde`, its
  `version = "..."`. With inheritance, bumping a version means touching
  one line in the root manifest.
- **Compile-time parallelism.** Cargo compiles workspace members in
  parallel where dependency graphs allow. With seven crates this gives
  a tangible warm-build speedup over a monolithic single-crate project.
- **Forces minimal coupling.** Every cross-crate dependency must be
  declared explicitly in a `Cargo.toml`. This makes accidental coupling
  visible — adding a dep from `cache` to `executor` is a code-review
  signal that something might be wrong with the layering.
- **The `examples/` member is non-published.** It exists to host runnable
  examples that depend on multiple other workspace crates, without
  cluttering the published crates' `[dev-dependencies]`.

## Alternatives considered

### Option A: Single crate with internal modules (`src/cache.rs`, `src/llm.rs`, etc.)

- **Pros**: Simpler. One `Cargo.toml`. No workspace ceremony. Fastest
  cold compile for a small codebase.
- **Cons**: All modules see all dependencies. Cannot publish or release
  one subsystem independently. Cannot enable feature flags per-subsystem
  cleanly. The "every component replaceable" promise of the project
  becomes a fiction — users have to take the whole crate or nothing.
- **Why rejected**: The library-first architecture in ADR-0001 explicitly
  requires that subsystems be independently consumable. A single crate
  defeats that.

### Option B: Two-tier workspace (`crates/lib/*` and `crates/apps/*`)

- **Pros**: Anticipates the future binary in Phase 4.
- **Cons**: Adds a directory layer with no current content. Premature.
  Forces a decision now about what is "lib" vs "app" before any binary
  exists.
- **Why rejected**: Premature structure. When Phase 4's reference server
  is built, `apps/reference-server/` can be added at the top level next
  to `crates/`; no nested folder needed.

### Option C: Trait-only `core` crate + implementations in separate workspaces

- **Pros**: Maximum decoupling. `core` becomes a contract-only crate.
- **Cons**: Forces synchronized releases across multiple repositories.
  Issue tracking, CI, dependency updates all multiply. Massive overhead
  for the project's current scale.
- **Why rejected**: Overkill. A single workspace with separate published
  crates achieves the same decoupling at a fraction of the operational
  cost.

### Option D: Domain-driven crate names (`tokens`, `pipelines`, `routing`)

- **Pros**: Names describe the domain, not the implementation.
- **Cons**: Less greppable. A reader searching for "where is the cache
  implemented" needs to know cache lives in `pipelines` or wherever.
- **Why rejected**: For a library where consumers reach for crates by
  capability (`I need a cache → openorchestra-cache`), implementation-
  oriented names are clearer.

## Consequences

### Positive

- Each crate's public API is a separately reviewable surface. A PR
  changing the `Provider` trait obviously touches `llm`, and reviewers
  know to scrutinize the API there specifically.
- Feature flags compose well: `llm` has `ollama`, `anthropic`, `openai`
  features; `cache` will have `redis`, `in-memory` features; etc.
- Workspace lints (`unsafe_code = "forbid"`,
  `clippy::pedantic = "warn"`, etc.) are uniformly enforced across all
  crates without per-crate boilerplate.

### Negative / trade-offs

- The dependency graph between crates must stay acyclic. `core` may not
  depend on anything else; every other crate may depend on `core`;
  cross-dependencies between siblings are scrutinized. This is healthy
  but takes discipline.
- Initial CI configuration is slightly more complex (must run jobs at
  the workspace level: `cargo test --workspace`).
- Publishing to crates.io (if and when that happens) requires publishing
  crates in topological order. Documented in CONTRIBUTING when the time
  comes.

### Follow-up actions

- The shape of cross-crate boundaries is enforced by code review and by
  the workspace's strict lint set, not by tooling. If coupling becomes a
  problem, consider adopting `cargo-deny` or a similar tool.
- [docs/architecture/crates.md](../architecture/crates.md) documents
  what lives in each crate and what each crate must *not* depend on.

## References

- The Cargo Book on workspaces:
  <https://doc.rust-lang.org/cargo/reference/workspaces.html>
- The `tokio` workspace as a reference for a mature multi-crate Rust
  library: <https://github.com/tokio-rs/tokio>
