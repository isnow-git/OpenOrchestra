# ADR-0001: Library-first architecture

- **Status**: Accepted
- **Date**: 2026-05-25
- **Deciders**: @isnow-git

## Context and problem statement

OpenOrchestra needs a top-level shape: is it a library that other applications
embed, an end-user binary they run, or both? The choice cascades into many
others — directory structure, dependency policy, how examples are organized,
how the project is consumed, and what kind of stability guarantees are made.

Three forces are in tension:

- **API discipline**: an LLM orchestration *library* forces clean public
  surfaces — typed traits, feature flags, explicit dependency boundaries —
  that an internal-only binary architecture lets slide. The library shape
  is the one that produces the design feedback the project benefits from.
- **Demo-ability**: a library alone is hard to demonstrate without
  something that calls it. Anyone cloning the repo expects to be able to
  *run* something concrete, not just read trait definitions.
- **Scope discipline**: building both a polished binary AND a polished
  library doubles the work and dilutes both. Phase 1 must converge fast.

## Decision

OpenOrchestra is structured as a **library**, exposed as a Cargo workspace
of independent crates under `crates/`. Demos and reference implementations
live in `examples/` and are *not* shipped as binaries. There is no top-level
`apps/` directory in Phase 1.

A reference server binary may be added in Phase 4 (`apps/reference-server`),
but only after the library APIs are stable.

## Rationale

- **A library forces good API design.** When the only consumer is your own
  binary, it is easy to leak implementation details across module
  boundaries. When the consumer is an unknown future user, every public
  type and trait must be deliberate. This discipline is the design property
  the library shape is chosen for.
- **Examples replace a default binary.** A well-organized `examples/`
  directory (one per scenario: minimal pipeline, RAG, multi-provider,
  custom DAG, HTTP server) gives readers something to *run* without
  requiring a separate application crate.
- **Composability is the product.** Users of OpenOrchestra should be able
  to take the `cache` crate without the `executor`, or replace the
  `planner` with their own. This is impossible to express cleanly in a
  monolithic binary architecture.
- **It aligns with the Rust ecosystem.** The most-admired Rust projects
  in this space — `tokio`, `axum`, `sqlx`, `serde` — are libraries. A
  library-first OpenOrchestra reads as native to that ecosystem.
- **Phase 4 retains optionality.** Nothing in this decision prevents
  shipping a polished binary later. The `apps/reference-server` slot is
  reserved in the roadmap precisely so the library-first stance is not
  read as "never an application".

## Alternatives considered

### Option A: Application-first (binary at the root, internal modules)

- **Pros**: Easiest to demonstrate. `cargo run` shows something working
  immediately. No multi-crate complexity.
- **Cons**: Encourages a monolith. APIs across modules become informal.
  No way to consume parts of the project independently. Defeats the
  purpose of demonstrating library design.
- **Why rejected**: The API discipline of a clean library design is
  worth more than the convenience of `cargo run`. Anyone running
  `cargo run --example 01_summarize_minimal` gets the same convenience.

### Option B: Hybrid from day one (`crates/` + `apps/cli` + `apps/server`)

- **Pros**: Both consumer-facing (binaries) and library-facing.
- **Cons**: Doubles the surface area to maintain. Forces decisions about
  CLI argument parsing, server configuration, deployment shape, etc.
  before the library APIs are stable. High risk of churn in Phase 1.
- **Why rejected**: Premature. The library APIs will change. Building
  binaries on top of moving APIs is wasted work. Phase 4 can revisit
  this once the library is stable.

### Option C: Framework with mandatory orchestrator binary (LangChain-style)

- **Pros**: Familiar to users coming from Python LLM frameworks.
- **Cons**: Hides the cost economics that OpenOrchestra is specifically
  designed to expose. Forces a runtime model on consumers. Defeats the
  "every component explicit, measurable, replaceable" stated value.
- **Why rejected**: Contradicts the project thesis.

## Consequences

### Positive

- The public API of every crate is documented and reviewed as a first-class
  artifact. `#![warn(missing_docs)]` is enforced workspace-wide.
- Users can pull in `openorchestra-llm` without pulling in
  `openorchestra-retrieval`, etc. Feature flags and crate boundaries are
  the unit of composability.
- The `examples/` directory becomes the primary onboarding surface, which
  has its own benefit: examples are easier to discover and read than CLI
  flags or YAML configs.

### Negative / trade-offs

- New contributors must understand the multi-crate structure before they
  can meaningfully contribute. This is documented in
  [docs/architecture/crates.md](../architecture/crates.md).
- Adding a new feature often means touching 2-3 crates (the abstraction
  in `core`, the implementation in the relevant crate, and an example
  in `examples/`). This is a feature, not a bug — it forces clean layering
  — but it increases the surface area of changes.
- There is no "default binary" a user can install with
  `cargo install openorchestra`. Users either write a small driver, or
  wait for Phase 4's reference server.

### Follow-up actions

- [ADR-0003](0003-workspace-cargo-structure.md) details the concrete
  crate breakdown.
- The roadmap ([docs/roadmap.md](../roadmap.md)) reserves the
  `apps/reference-server` slot for Phase 4.
- Examples must demonstrate end-to-end scenarios, not just trait
  invocations. They are the de facto integration tests.

## References

- The Rust API Guidelines: <https://rust-lang.github.io/api-guidelines/>
- Discussion that led to this decision is preserved in the project
  context transfer document (Option D in the original framing).
