# Architecture Decision Records

This directory contains the Architecture Decision Records (ADRs) for OpenOrchestra.

An ADR captures a single architecturally significant decision: the context that
forced it, the option chosen, the alternatives considered, and the consequences
accepted in exchange. The goal is not to document *what* the code does — the
code does that — but to preserve *why* it does it that way, so that future
contributors (including future me) can challenge or extend decisions with full
context.

## Reading order

If you are new to the project, the recommended reading order is:

1. [ADR-0000 — Use Architecture Decision Records](0000-use-architecture-decision-records.md) — meta, explains the process itself
2. [ADR-0001 — Library-first architecture](0001-library-first-architecture.md) — the core philosophical choice
3. [ADR-0002 — Multi-provider LLM abstraction](0002-multi-provider-llm-abstraction.md) — the strategy for LLM integration
4. [ADR-0003 — Workspace Cargo structure](0003-workspace-cargo-structure.md) — how the code is physically organized
5. [ADR-0004 — Rust toolchain version policy](0004-rust-toolchain-version-policy.md) — versioning discipline
6. [ADR-0005 — Hybrid issue tracking](0005-hybrid-issue-tracking.md) — how the work is tracked on GitHub
7. [ADR-0006 — Decouple cost computation from Provider response](0006-decouple-cost-from-provider-response.md) — pricing lives outside providers
8. [ADR-0007 — Structure of `OrchestratorError`](0007-orchestrator-error-shape.md) — three-shape convention for the root error type
9. [ADR-0008 — Two-tier tool invocation](0008-two-tier-tool-invocation.md) — orchestrator-side rules default, agentic fallback
10. [ADR-0009 — Validation gate criteria for entering Phase 2](0009-validation-gate-for-phase-2.md) — quantitative + qualitative bar for Phase 1.5 → Phase 2
11. [ADR-0010 — Embedding-based intent classifier design](0010-embedding-based-intent-classifier.md) — `candle` + `bge-small-en-v1.5`, centroid+cosine, threshold tuned on bench corpus

## Index

| # | Title | Status | Date |
|---|---|---|---|
| 0000 | [Use Architecture Decision Records](0000-use-architecture-decision-records.md) | Accepted | 2026-05-25 |
| 0001 | [Library-first architecture](0001-library-first-architecture.md) | Accepted | 2026-05-25 |
| 0002 | [Multi-provider LLM abstraction](0002-multi-provider-llm-abstraction.md) | Accepted | 2026-05-25 |
| 0003 | [Workspace Cargo structure](0003-workspace-cargo-structure.md) | Accepted | 2026-05-25 |
| 0004 | [Rust toolchain version policy](0004-rust-toolchain-version-policy.md) | Accepted | 2026-05-25 |
| 0005 | [Hybrid issue tracking](0005-hybrid-issue-tracking.md) | Accepted | 2026-05-25 |
| 0006 | [Decouple cost computation from Provider response](0006-decouple-cost-from-provider-response.md) | Accepted | 2026-05-26 |
| 0007 | [Structure of `OrchestratorError`](0007-orchestrator-error-shape.md) | Accepted | 2026-05-26 |
| 0008 | [Two-tier tool invocation](0008-two-tier-tool-invocation.md) | Accepted | 2026-05-26 |
| 0009 | [Validation gate criteria for entering Phase 2](0009-validation-gate-for-phase-2.md) | Accepted | 2026-05-26 |
| 0010 | [Embedding-based intent classifier design](0010-embedding-based-intent-classifier.md) | Accepted | 2026-05-27 |

## Process

### When to write an ADR

Write an ADR when the decision:

- Has cross-cutting consequences (touches multiple crates or affects how
  contributors work)
- Is hard to reverse later (architectural debt would compound)
- Has plausible alternatives that were seriously considered
- Will be questioned by future contributors who lack the context

Do **not** write an ADR for:

- Implementation details that fit inside a single function or module
- Choices already covered by an existing ADR
- Reversible preferences (formatter rules, lint config) — those live in
  config files with comments

### How to write one

1. Copy [`template.md`](template.md) to a new file numbered sequentially:
   `NNNN-short-kebab-case-title.md`.
2. Fill it in with **honest** alternatives. An ADR with no rejected option
   is suspicious — it suggests the decision was not actually made.
3. Open a pull request. The ADR is part of the change it documents (the
   ADR and the code that implements it should be in the same PR, or the
   ADR PR should precede the implementation).
4. Update the index above and the reading-order list when appropriate.

### Statuses

| Status | Meaning |
|---|---|
| **Proposed** | Under discussion, not yet acted upon. |
| **Accepted** | Decision is in force. |
| **Superseded by ADR-XXXX** | Replaced by a later ADR. Keep the file; do not delete history. |
| **Deprecated** | No longer in force, with no replacement (rare; usually means the problem went away). |

Decisions are never deleted, only superseded. The history of why a choice
was made — and later reversed — is itself valuable context.
