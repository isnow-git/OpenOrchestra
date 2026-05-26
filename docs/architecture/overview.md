# Architecture overview

This document describes how OpenOrchestra is organized at a high level: the
subsystems, how a request flows through them, and which architectural
decisions shape the design.

For the *why* behind these decisions, see [`docs/adr/`](../adr/).

## Mental model

OpenOrchestra is a **pipeline of decisions about a prompt** more than it is
a pipeline of transformations of a prompt.

At each stage, the system decides:

- *What does this prompt need?* (intent classification)
- *What plan will satisfy it?* (planner)
- *What context is needed for the plan?* (retrieval)
- *Which model should answer?* (router)
- *Have we already answered this?* (cache)
- *Did we stay within budget?* (executor + observability)

Each decision is explicit, measurable, and replaceable. This is the
through-line of the project.

## Request lifecycle

```mermaid
flowchart TD
    Input([User prompt]) --> Classifier[Intent classifier]
    Classifier --> Planner[Planner]
    Planner --> Retrieval[Retrieval]
    Planner --> Memory[Memory]
    Planner --> Tools[Tools]
    Retrieval --> Router[LLM Router]
    Memory --> Router
    Tools --> Router
    Router --> CacheCheck{Cache hit?}
    CacheCheck -->|yes| Output([Response])
    CacheCheck -->|no| Executor[Executor]
    Executor --> Providers{Provider router}
    Providers -->|local| Ollama[Ollama]
    Providers -->|cloud| Anthropic[Anthropic / OpenAI]
    Ollama --> Observability[Observability]
    Anthropic --> Observability
    Observability --> Output

    classDef entry fill:#E1F5EE,stroke:#0F6E56,color:#04342C
    classDef logic fill:#EEEDFE,stroke:#534AB7,color:#26215C
    classDef io fill:#E6F1FB,stroke:#185FA5,color:#042C53
    classDef provider fill:#FAEEDA,stroke:#854F0B,color:#412402
    class Input,Output entry
    class Classifier,Planner,Router,Executor,CacheCheck,Providers logic
    class Retrieval,Memory,Tools,Observability io
    class Ollama,Anthropic provider
```

### Stage-by-stage walkthrough

**1. Intent classifier** _(Planner crate, Phase 1)_

A cheap call — ideally to a small local model — that maps the raw user
prompt to a known intent (summarize, answer, classify, transform, etc.).
The cost of this classification must be a small fraction of the cost of
the eventual response, otherwise the routing is not worth it.

**2. Planner**

Given the intent, produces a **plan** — a directed acyclic graph (DAG)
of steps to execute. A trivial plan has one node ("call the LLM with the
prompt"). A non-trivial plan might be: "retrieve documents, rerank,
compress, then call the LLM with the compressed context".

The planner is template-driven in Phase 1, learning-driven in later phases.

**3. Retrieval / Memory / Tools** _(Phase 2 and beyond)_

If the plan requires context (documents, prior conversation, tool outputs),
those subsystems gather it. Each is opaque to the planner: it asks for
"relevant context up to N tokens" and gets it back, regardless of how
the retrieval was performed.

The **Tools** stage here is OpenOrchestra's default
*orchestrator-side* tool invocation path: the planner classifies the
prompt, the executor runs deterministic local functions (date math,
lookups, format conversion, etc.) before any LLM call, and stuffs the
results into the prompt. This is distinct from LLM-native agentic
tool calling (the model deciding which tool to call mid-loop), which
is the Phase 4 fallback advertised by the
[`SupportsAgenticToolCalling`](../../crates/core/src/provider.rs)
marker trait. See [ADR-0008](../adr/0008-two-tier-tool-invocation.md)
for the rationale.

**4. LLM Router**

Chooses which provider (and which model on that provider) handles each
step of the plan. The router is the heart of cost optimization: cheap
local models for classification and filtering, premium cloud models for
reasoning that justifies the cost. Routing strategies are pluggable
(`First`, `CostThenQuality`, learned routers in Phase 4).

**5. Cache**

A two-tier check happens before any LLM call:
- **Exact-match cache**: deterministic hash of the request → response.
- **Semantic cache** _(Phase 3)_: embedding similarity above a threshold
  reuses a prior response.

A cache hit short-circuits the executor entirely.

**6. Executor**

Walks the DAG, calling providers and tools as nodes, enforcing the budget,
collecting per-step token and cost data. The executor is the single point
that interacts with the provider trait — everything else operates on
abstract `Plan` and `Step` types.

**7. Observability**

Wraps every call with tracing, records token usage, latency, and cost,
and emits structured events to a ledger. The cost ledger is *the* primary
deliverable of the project: every response can be explained in terms of
its component costs.

## Crate layout

| Crate | Responsibility | Knows about |
|---|---|---|
| `core` | Shared types and traits: `TokenUsage`, `Cost`, `Budget`, `Provider`, `Retriever`, `Cache`, `Planner`, `OrchestratorError`. | Nothing else in the workspace. |
| `planner` | Intent classification, DAG construction. | `core` |
| `retrieval` | Hybrid search, chunking, reranking, compression. | `core` |
| `llm` | Provider implementations (Ollama, Anthropic, OpenAI), routing strategies, prompt compilation, token accounting. | `core` |
| `cache` | Exact-match and semantic caches. | `core` |
| `executor` | DAG execution with parallelism, retries, budget enforcement. | `core`, `llm` |
| `observability` | Structured tracing, cost ledger, evaluation hooks. | `core` |
| `examples` (non-published) | End-to-end runnable scenarios. | All of the above. |

See [crates.md](crates.md) for detailed conventions per crate (what each
must own, what each must not depend on, public API rules).

## Architectural invariants

These invariants are enforced by code review and the workspace lint set.
Violations are treated as bugs:

1. **No subsystem talks to a provider directly except through `core::Provider`.**
   The `executor` is the only crate allowed to hold concrete provider
   instances; everything else operates on abstract traits.
2. **The `core` crate depends on nothing in the workspace.** It is the
   universal vocabulary; introducing a dependency from `core` to any
   other crate creates a cycle.
3. **No `unsafe` code anywhere.** Enforced by `unsafe_code = "forbid"`
   workspace-wide.
4. **No `.unwrap()` outside tests.** Enforced by
   `#![cfg_attr(not(test), warn(clippy::unwrap_used))]`.
5. **Every public item is documented.** Enforced by
   `#![warn(missing_docs)]`.
6. **Cost and token tracking are not optional.** Every `Provider::complete`
   call returns a `TokenUsage` alongside its response. The executor
   accumulates them into a budget. There is no "untracked" code path.

## What is *not* in this architecture (intentionally)

- **No background workers in Phase 1.** Pipelines run synchronously within
  one `tokio` task. Async streams are exposed at the executor boundary,
  but the work itself is not pushed to a queue. Distributed work is
  Phase 4 territory.
- **No persistent state in the core types.** `TokenUsage`, `Cost`, etc.
  are plain `Copy` structs. Persistence (to the cost ledger, to the
  cache) is the responsibility of the `observability` and `cache` crates,
  not of the types themselves.
- **No prompt template DSL.** Prompts are plain Rust string formatting.
  A DSL adds power but also adds learning cost, maintenance burden, and
  the risk of becoming the project's identity. OpenOrchestra is about
  routing and cost, not prompt engineering aesthetics.
- **No agent autonomy.** Multi-step agentic loops are explicitly Phase 4.
  Earlier phases produce deterministic plans, executed once.

## See also

- [Crate conventions](crates.md) — what lives in each crate.
- [Roadmap](../roadmap.md) — phased delivery plan.
- [Architecture Decision Records](../adr/) — the *why* behind these choices.
