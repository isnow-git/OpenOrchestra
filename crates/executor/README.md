# openorchestra-executor

DAG executor with parallelism, retries, and budget enforcement for [OpenOrchestra](https://github.com/isnow-git/openorchestra).

This crate turns a [`Plan`](../core) produced by the planner into a sequence of provider calls and tool invocations, threading token usage, latency, and cost through the observability ledger as it goes. The executor is the single crate that holds concrete provider instances; every other crate operates on abstract traits.

## Responsibilities

- **DAG traversal** — walk the plan in topological order, running independent steps concurrently when the dependency graph allows.
- **Cache coordination** — consult the [`openorchestra-cache`](../cache) layer before each provider call and short-circuit on a hit.
- **Budget enforcement** — refuse to start a step that would push the running cost past the `Budget` configured on the request, before spending any tokens.
- **Retry policies** — retry transient provider failures with exponential backoff and respect provider-specific error semantics (rate limits, 5xx classes, malformed responses).
- **Observability integration** — emit structured events around every step so the cost ledger can reconstruct the request after the fact.

## What it does not do

- It does not choose between providers. Routing is the job of [`openorchestra-llm`](../llm) and the `Router` it exposes.
- It does not retrieve documents or compute embeddings. Retrieval steps in a plan are delegated to [`openorchestra-retrieval`](../retrieval).
- It does not parse natural language input. Intent classification and plan construction belong to [`openorchestra-planner`](../planner).

Keeping these boundaries strict is what makes the executor replaceable: a consumer with stricter latency requirements can substitute a custom executor without rewriting the planner or the router.

## Phase-by-phase rollout

| Phase | Capability |
|---|---|
| Phase 1 | Linear one-step plans, single provider per step, basic retry, simple budget check |
| Phase 2 | Multi-step plans including retrieval nodes |
| Phase 3 | Cache pre-flight checks, lossy compression in the prompt-prep step |
| Phase 4 | Parallel branches, partial-result handling, distributed worker mode |

## Status

Work-in-progress. Implementation lands progressively across the project phases. See the [roadmap](../../docs/roadmap.md).

## License

MIT — see [LICENSE](../../LICENSE).
