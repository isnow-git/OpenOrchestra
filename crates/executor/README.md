# openorchestra-executor

DAG executor for [OpenOrchestra](https://github.com/isnow-git/openorchestra) — runs a [`Plan`](../core), dispatches LLM steps through the [`Router`](../llm), and produces a per-step cost ledger.

Phase 1 ships a **linear** executor: steps run in declaration order, one at a time. `TemplatePlanner` (the only Phase 1 planner) emits linear plans, so this is exhaustive coverage today. Parallel branches and partial-result handling are Phase 4 territory.

## What runs in a step

The executor matches on the `op` field of each step against constants exported by [`openorchestra-planner`](../planner):

| Op | Behavior |
|---|---|
| `load_input` | Copy `inputs.prompt` into the step's output. References of the form `"$<step_id>.output"` resolve against prior step outputs. No I/O, no LLM. |
| `llm.complete` | Build a `CompletionRequest` from `inputs.prompt` plus optional `inputs.system_prompt` (both support step-output references), route through `Router::complete`, attribute cost via the `Pricing` trait, record the response. |

Unknown op names produce a typed `OrchestratorError::Executor` with a source carrying the offending name.

## Budget enforcement

After every step the executor calls `Budget::check` on the running totals. A violation aborts execution immediately with the typed `BudgetViolation` reason, propagated as `OrchestratorError::BudgetExceeded`. The variant carries the axis (tokens / cost / deadline) plus the limit and observed values, so observability records the structured reason.

## Cost attribution

The executor holds a `Pricing` instance (typically `StaticPricing`). For each `llm.complete` step it calls `pricing.cost(provider_name, model, usage)` and adds the result to the running cost. Unknown `(provider, model)` pairs return `Cost::ZERO` by convention — local providers naturally cost zero unless a rate is registered for them.

## Example

```rust,no_run
use openorchestra_core::planner::Planner;
use openorchestra_core::pricing::StaticPricing;
use openorchestra_executor::Executor;
use openorchestra_llm::{
    providers::mock::MockProvider,
    router::Router,
};
use openorchestra_planner::TemplatePlanner;

# tokio_test::block_on(async {
let mock = MockProvider::new().returning_text("a short summary");
let router = Router::builder().add_local_provider(mock).build();
let executor = Executor::new(router, StaticPricing::new());

let plan = TemplatePlanner::new()
    .plan("Summarize: ...")
    .await
    .unwrap();
let result = executor.execute(plan).await.unwrap();

println!("output:  {}", result.content);
println!("tokens:  {} in + {} out", result.usage.prompt_tokens, result.usage.completion_tokens);
println!("cost:    {}", result.cost);
println!("latency: {:?}", result.latency);
# });
```

## ExecutionResult and per-step events

Every run returns an `ExecutionResult` with:

- `content` — the final step's output (typically the LLM response).
- `usage` and `cost` — aggregated across all steps.
- `latency` — wall-clock total.
- `events: Vec<StepEvent>` — per-step ledger entries with `step_id`, `op`, `usage`, `cost`, `latency`, `outcome`, `provider`. The observability layer consumes these to emit token / cost / latency events through the `MetricsRecorder` trait.

## Phase-by-phase rollout

| Phase | Capability |
|---|---|
| Phase 1 ✅ | Linear walk, `load_input` + `llm.complete`, budget check, cost attribution via `Pricing` |
| Phase 2 | Retrieval / tool steps inserted alongside `load_input` |
| Phase 3 | Cache pre-flight (skip LLM call on hit), lossy prompt compression |
| Phase 4 | Parallel branches, partial-result handling, distributed worker mode, retry policies |

## License

MIT — see [LICENSE](../../LICENSE).
