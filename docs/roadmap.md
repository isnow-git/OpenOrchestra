# Roadmap

OpenOrchestra is built in four explicit phases. Each phase has a clear
deliverable, a defined scope, and — crucially — an *out-of-scope* section
that documents what is deliberately deferred.

The phases are sequential. Each builds on the foundations of the previous
one. Skipping ahead is tempting but tends to produce systems that demo
well and break under realistic load.

## Phase 1 — Foundations

> **Goal**: a minimal, working, end-to-end pipeline. A user can run an
> example, get a summarized text back from at least one LLM provider, and
> see the token usage, latency, and (when applicable) cost printed.

### In scope

- **Workspace scaffolding**: seven crates, lints, formatter, CI, issue
  templates, contributing docs. _(done — initial setup PRs)_
- **Docker infrastructure**: Redis and Qdrant via `docker-compose.yml`.
  _(done — chore/docker-compose-infra)_
- **Documentation**: `/docs` structure, ADRs covering the foundational
  decisions, this roadmap. _(this PR)_
- **Core types and traits** in `crates/core`: `TokenUsage`, `Cost`,
  `Budget`, `Provider`, `Retriever`, `Cache`, `Planner`,
  `OrchestratorError`.
- **Three provider implementations**: Ollama, Anthropic, OpenAI — all
  three behind feature flags, all three implementing the same `Provider`
  trait so the routing abstraction is real, not hypothetical.
- **A basic router** in `crates/llm` with `First` and `CostThenQuality`
  strategies.
- **A template-based planner** in `crates/planner` capable of producing
  a one-step plan for the `summarize` intent.
- **A minimal synchronous executor** in `crates/executor` that walks a
  one-step plan, calls the chosen provider, records token usage.
- **A first observability layer** in `crates/observability`: structured
  tracing setup, an append-only cost ledger, per-request totals.
- **An end-to-end example** in `crates/examples/examples/01_summarize_minimal.rs`
  that wires all of the above together.

### Out of scope (deferred to later phases)

- **Retrieval**. The `Retriever` trait exists in `core` but
  `crates/retrieval` is a skeleton. No documents are indexed, no
  searches are performed. This is intentional — Phase 1 is about the
  routing and accounting story.
- **Semantic cache**. The `Cache` trait exists but only exact-match
  caching is implemented (or even left unimplemented in Phase 1 if it
  is not on the critical path).
- **DAG execution**. The executor handles linear, one-step plans.
  Branching, parallelism, and partial-result handling come in Phase 4.
- **Multi-turn conversations / memory**. Phase 1 sees prompts as
  independent, atomic requests.
- **An HTTP server**. The `examples/05_actix_server.rs` is reserved for
  Phase 2 or later, once there is enough functionality to justify
  exposing it.
- **A web playground UI**. Scheduled for an intermediate "Phase 1.5"
  (see below).

### Success criteria

- `cargo run --example 01_summarize_minimal` runs end-to-end on Ollama.
- The same example runs against Anthropic or OpenAI by changing the
  router configuration.
- The cost ledger correctly reports token usage and cost for cloud
  providers (zero cost for Ollama).
- All workspace lints pass; all tests pass.
- The README's "Phase 1 progress" table is fully checked off.

### Tracking

- GitHub milestone: `v0.1 — Phase 1: Foundations`
- Issues: see the live list at the milestone page.

---

## Phase 1.5 — Web playground (intermediate)

> **Goal**: a SvelteKit-based web UI that makes the Phase 1 capabilities
> demonstrable in a browser, with a real-time observability panel.

This phase is **not** part of Phase 1 proper because it depends on Phase 1
being complete (at least one provider, the router, the executor, the
observability layer, the example pipeline). It is inserted before Phase 2
because the playground will then double as a debugging tool while building
the retrieval subsystem.

### In scope

- A generic `crates/api` crate exposing the pipeline over HTTP and
  WebSocket. **Not** a playground-specific crate — designed to be
  reusable for the Phase 4 reference server and for any user wanting
  to expose their own pipeline over a network.
- A SvelteKit + TypeScript playground in `playground/`:
  - Chat interface with streaming output.
  - Real-time observability panel: per-step tokens in/out, cost USD,
    routing decision and its justification, cache hit/miss, latency.
  - DAG visualizer (Mermaid.js for V1, possibly upgraded to a more
    interactive solution later).
  - Read-only configuration viewer (which providers are active).
- A thin `playground/server.rs` that wires `core` + `api` + serves the
  built SvelteKit assets.

### Out of scope

- Editing API keys from the UI. Configuration stays in `.env` for
  security and simplicity.
- Authentication. The playground is a local-only tool by default.
- Multi-user sessions or persistence of conversations.

### Why not in Phase 1

A web UI before having anything to display would be a hollow demo.
Phase 1 must produce a working pipeline first.

### Why not in Phase 4

A web UI is the fastest way to make the routing and cost story tangible:
hand-running examples on the CLI tells you whether the pipeline works,
but a live observability panel with streaming output is what makes the
decisions inspectable in real time. The same UI also doubles as a
debugging tool while Phase 2 retrieval is built, so the value compounds.
Saving it for "the end" forfeits both of those benefits during the
phases when they matter most.

---

## Phase 2 — Real RAG

> **Goal**: retrieval that is actually good. Hybrid search, semantic
> chunking, reranking, query rewriting, conversational memory.

### In scope

- **Document ingestion** in `crates/retrieval`: chunking strategies
  (fixed-size, semantic boundary, structural for markdown/code).
- **Embedding generation**, either via Ollama or via `candle` for pure
  Rust local embeddings.
- **Hybrid search**: BM25 (sparse) + dense vector retrieval over
  Qdrant, fused via Reciprocal Rank Fusion or similar.
- **Reranking**: cross-encoder reranking of the top-K results.
- **Query rewriting**: an LLM-driven step that turns the user prompt
  into a better-shaped retrieval query.
- **Short-term memory**: conversational state across N turns,
  summarized as it grows.
- **Context compression**: dropping low-relevance tokens before sending
  context to the LLM.

### Out of scope

- **Long-term semantic memory** across sessions. Phase 4.
- **Multi-modal retrieval** (images, PDFs with diagrams). Phase 4 if
  ever — the project's scope is text.
- **Custom retrieval indexes**. Qdrant is the default; pgvector remains
  a documented alternative but is not implemented in this phase.

### Success criteria

- A `02_rag_qa.rs` example demonstrates question-answering grounded in
  a corpus of markdown documents.
- Retrieval quality is measurable: an evaluation harness reports
  recall@k on a small held-out set.
- Query rewriting and reranking are observable as distinct steps in
  the cost ledger.

### Tracking

- GitHub milestone: `v0.2 — Phase 2: Real RAG`

---

## Phase 3 — Cost optimization

> **Goal**: budget discipline. Semantic caching, prompt caching, cascading
> routers, prompt compression, and explicit budget enforcement.

### In scope

- **Semantic similarity cache**: cached responses retrieved by embedding
  similarity, with configurable thresholds.
- **Prompt caching**: leveraging Anthropic's prompt caching feature
  (and OpenAI's where available) to reduce repeated-context cost.
- **Cascading router**: try the cheapest model first; fall back to a
  more expensive one only if the cheap response fails quality checks.
- **Prompt compression**: lossy token reduction with a measurable
  quality floor.
- **Budget enforcement**: a request that would exceed the budget fails
  fast at executor pre-flight, not after spending the money.

### Out of scope

- **Reinforcement-learning-tuned routers**. Phase 4.
- **Cross-tenant cost accounting**. Out of scope entirely (single-user
  project).

### Success criteria

- A measurable cost reduction on a benchmark scenario, with no
  significant quality degradation.
- Cache hit rates are visible in the observability ledger.
- Budgets are enforced — a request with `max_cost_usd = 0.001` against
  a workload that would cost more fails cleanly with a typed error.

### Tracking

- GitHub milestone: `v0.3 — Phase 3: Cost Optimization`

---

## Phase 4 — Scale and agents

> **Goal**: production-grade. Dynamic plans, self-correction, distributed
> execution, continuous evaluation. The optional `apps/reference-server`
> binary.

### In scope

- **Dynamic plans**: planners that can re-plan based on intermediate
  results, not just up-front templates.
- **Self-correction**: detection of bad outputs (low confidence, schema
  violations) and automated retry with adjusted prompts.
- **Distributed execution**: workers that pick up steps from a queue,
  enabling horizontal scaling.
- **Continuous evaluation**: a feedback loop where outputs are scored
  (by another LLM, by heuristics, by humans) and used to update routing
  decisions.
- **Optional `apps/reference-server` binary**: a production-shaped HTTP
  server, separate from the playground, designed as a deployment
  reference.

### Out of scope

- **Multi-region, multi-cloud orchestration**. Out of scope entirely.
- **Custom model fine-tuning pipelines**. OpenOrchestra is about
  orchestration, not training.

### Tracking

- GitHub milestone: `v0.4 — Phase 4: Scale & Agents`

---

## Cross-cutting concerns

These are not phases but themes that run across all phases:

- **Documentation discipline**. Every significant decision gets an ADR.
  Every public item is documented. The roadmap is updated when its
  scope changes.
- **Observability**. Every new subsystem emits structured events. No
  silent execution paths.
- **Test coverage**. Unit tests in every crate, integration tests in
  `crates/examples`. Property-based tests where the domain admits it
  (cost arithmetic, token counting, plan equivalence).
- **Performance hygiene**. Allocation patterns and async cancellation
  safety are reviewed at every phase boundary. No premature
  optimization, but no premature pessimization either.
