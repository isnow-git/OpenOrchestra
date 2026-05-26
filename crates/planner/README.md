# openorchestra-planner

Intent classification and DAG plan generation for [OpenOrchestra](https://github.com/isnow-git/openorchestra).

This crate turns a raw user prompt into a structured [`Plan`](https://docs.rs/openorchestra-core) — a directed acyclic graph of steps that the executor can run. Plans always pass [`Plan::validate`] before they leave the planner, so the executor can trust their structural invariants.

## How a prompt becomes a plan

```text
user prompt
   ↓
IntentClassifier   ← KeywordClassifier (Phase 1)
   ↓
Intent             ← Summarize | Unknown
   ↓
TemplatePlanner    ← maps Intent to a hardcoded plan template
   ↓
Plan               ← validated, ready for the executor
```

Phase 1 ships exactly two intents — `Summarize` and `Unknown`. Both produce a two-step plan: `load_input` followed by `llm.complete`. The summarize template wraps the user's text in a "Summarize the following text" prompt; the unknown template passes the prompt through verbatim with a generic system message.

## Operation names

Plan steps reference operations by stable string identifiers exported from the crate root, so the executor and the planner agree on the contract without typo drift:

| Constant | Wire value | Meaning |
|---|---|---|
| [`OP_LOAD_INPUT`] | `"load_input"` | The executor copies the request prompt into the step's output slot. No I/O, no LLM call. |
| [`OP_LLM_COMPLETE`] | `"llm.complete"` | The executor sends the step's `prompt` and `system_prompt` to the router, records token usage in the cost ledger, returns the response. |

## Intent classification cascade (planned)

| Tier | Implementation | Status |
|---|---|---|
| 1 | Keyword / regex substring matching | ✅ `KeywordClassifier` (Phase 1) |
| 2 | Embedding similarity against curated intent exemplars | 🚧 planned (Phase 2, via `candle`) |
| 3 | LLM-based fallback for ambiguous prompts | 🚧 planned (Phase 3) |
| 4 | Learned classifier fine-tuned on traffic | 🚧 planned (Phase 4) |

The [`IntentClassifier`] trait is the seam — every tier above plugs in through it without touching the rest of the planner.

## Why orchestrator-side, not agentic

This crate implements the orchestrator-side (Tier 1) path of OpenOrchestra's two-tier strategy. The classifier and the templates pick deterministic steps **before** any LLM call; the LLM never decides what tool to invoke. See [ADR-0008](../../docs/adr/0008-two-tier-tool-invocation.md) for the rationale.

## Example

```rust,no_run
use openorchestra_core::planner::Planner;
use openorchestra_planner::TemplatePlanner;

# tokio_test::block_on(async {
let planner = TemplatePlanner::new();
let plan = planner
    .plan("Please summarize the following article: ...")
    .await
    .expect("plan validates by construction");

assert_eq!(plan.steps.len(), 2);
assert_eq!(plan.final_step_id.as_str(), "llm_complete");
# });
```

## Status

Phase 1 complete: keyword classifier, summarize + unknown templates, plan validation. See the [roadmap](../../docs/roadmap.md) for the upgrade path.

## License

MIT — see [LICENSE](../../LICENSE).
