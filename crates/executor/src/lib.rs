//! # openorchestra-executor
//!
//! Walks a [`Plan`] step by step, dispatches LLM steps through the
//! [`Router`], and produces a full [`ExecutionResult`] with the final
//! content, accumulated token usage, cost, latency, and a per-step
//! event ledger.
//!
//! Phase 1 is **linear**: steps run in topological order, one at a
//! time. Parallelism for independent branches is Phase 4 territory
//! (see [`docs/architecture/crates.md`]).
//!
//! ## Operation handlers
//!
//! The executor matches on the `op` string of each step against the
//! constants exported from `openorchestra-planner`:
//!
//! - [`OP_LOAD_INPUT`] — copy `inputs.prompt` into the step's output
//!   slot. No I/O, no LLM call.
//! - [`OP_LLM_COMPLETE`] — build a [`CompletionRequest`] from
//!   `inputs.prompt` plus an optional `inputs.system_prompt`, hand
//!   it to the router, record token usage and cost.
//!
//! Unknown op names produce an `OrchestratorError::Executor` with a
//! source describing which step failed.
//!
//! ## Budget enforcement
//!
//! After every step the executor calls [`Budget::check`] on the
//! running totals. A violation aborts execution immediately with the
//! typed [`BudgetViolation`] reason (per ADR-0007 + PR #60).
//!
//! [`docs/architecture/crates.md`]: https://github.com/isnow-git/openorchestra/blob/main/docs/architecture/crates.md
//! [`Budget::check`]: openorchestra_core::budget::Budget::check
//! [`BudgetViolation`]: openorchestra_core::budget::BudgetViolation
//! [`Plan`]: openorchestra_core::planner::Plan

#![warn(missing_docs)]
#![warn(clippy::all)]
#![warn(clippy::pedantic)]
#![warn(clippy::nursery)]
#![allow(clippy::module_name_repetitions)]
#![allow(clippy::missing_errors_doc)]
#![cfg_attr(not(test), warn(clippy::unwrap_used))]
#![cfg_attr(not(test), warn(clippy::expect_used))]

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use openorchestra_core::{
    cost::{Cost, TokenUsage},
    message::Message,
    planner::{Plan, Step, StepId},
    pricing::Pricing,
    provider::{CompletionRequest, Provider},
    OrchestratorError, Result,
};
use openorchestra_llm::router::Router;
use openorchestra_planner::{OP_LLM_COMPLETE, OP_LOAD_INPUT};

/// Outcome of a single step.
///
/// Low-cardinality on purpose: matches the
/// [`observability::events::Outcome`] convention so dashboards can
/// share labels across the workspace without explicit translation.
///
/// [`observability::events::Outcome`]: https://github.com/isnow-git/openorchestra/blob/main/crates/observability/src/events.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepOutcome {
    /// Step completed successfully.
    Success,
    /// Step failed with a typed error.
    Failure,
}

/// Per-step ledger entry produced during a run.
#[derive(Debug, Clone)]
pub struct StepEvent {
    /// Identifier of the step inside the plan.
    pub step_id: StepId,
    /// Operation name the step ran (`load_input`, `llm.complete`, ...).
    pub op: String,
    /// Token usage attributed to this step (zero for non-LLM ops).
    pub usage: TokenUsage,
    /// Monetary cost attributed to this step (zero for non-LLM ops
    /// and for unregistered local providers).
    pub cost: Cost,
    /// Wall-clock duration for this step.
    pub latency: Duration,
    /// Coarse outcome label.
    pub outcome: StepOutcome,
    /// Provider name (if the step routed to one), for the ledger.
    pub provider: Option<&'static str>,
}

/// Aggregated result of an `Executor::execute` call.
#[derive(Debug, Clone)]
pub struct ExecutionResult {
    /// Final step's `content` output (typically the LLM response).
    pub content: String,
    /// Sum of token usage across every step that produced any.
    pub usage: TokenUsage,
    /// Sum of cost across every step that produced any.
    pub cost: Cost,
    /// Total wall-clock duration of the run.
    pub latency: Duration,
    /// Per-step ledger in execution order.
    pub events: Vec<StepEvent>,
}

/// Synchronous-style DAG executor.
///
/// Holds the router used for `OP_LLM_COMPLETE` steps and the pricing
/// table used to attribute cost to each call. `Clone` so the same
/// executor instance can be reused across requests without rebuilding.
#[derive(Clone)]
pub struct Executor {
    router: Arc<Router>,
    pricing: Arc<dyn Pricing>,
}

impl std::fmt::Debug for Executor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Executor")
            .field("router", &"<Router>")
            .field("pricing", &"<dyn Pricing>")
            .finish()
    }
}

impl Executor {
    /// Build an executor that dispatches LLM calls through `router`
    /// and attributes cost through `pricing`.
    pub fn new<P>(router: Router, pricing: P) -> Self
    where
        P: Pricing + 'static,
    {
        Self {
            router: Arc::new(router),
            pricing: Arc::new(pricing),
        }
    }

    /// Execute a plan and return the aggregated [`ExecutionResult`].
    ///
    /// Walks `plan.steps` in declaration order. Phase 1 assumes the
    /// planner emits a topologically-sorted vector — true for
    /// `TemplatePlanner` whose plans are linear chains. When dynamic
    /// planners ship, this method becomes the natural place to insert
    /// a real Kahn topological sort.
    pub async fn execute(&self, plan: Plan) -> Result<ExecutionResult> {
        let started = Instant::now();
        let mut totals_usage = TokenUsage::default();
        let mut totals_cost = Cost::ZERO;
        let mut events: Vec<StepEvent> = Vec::with_capacity(plan.steps.len());
        let mut outputs: HashMap<StepId, String> = HashMap::with_capacity(plan.steps.len());

        for step in &plan.steps {
            let step_started = Instant::now();
            let outcome = self.run_step(step, &outputs).await;
            let latency = step_started.elapsed();

            match outcome {
                Ok(StepOutput {
                    content,
                    usage,
                    cost,
                    provider,
                }) => {
                    totals_usage += usage;
                    totals_cost += cost;
                    outputs.insert(step.id.clone(), content);
                    events.push(StepEvent {
                        step_id: step.id.clone(),
                        op: step.op.clone(),
                        usage,
                        cost,
                        latency,
                        outcome: StepOutcome::Success,
                        provider,
                    });

                    // Budget guard runs against the running totals
                    // AFTER the step. A violation here aborts execution
                    // with the typed reason.
                    plan.budget
                        .check(totals_usage, totals_cost, started.elapsed())?;
                }
                Err(err) => {
                    events.push(StepEvent {
                        step_id: step.id.clone(),
                        op: step.op.clone(),
                        usage: TokenUsage::default(),
                        cost: Cost::ZERO,
                        latency,
                        outcome: StepOutcome::Failure,
                        provider: None,
                    });
                    return Err(err);
                }
            }
        }

        let final_content = outputs.remove(&plan.final_step_id).ok_or_else(|| {
            // `Plan::validate` guarantees final_step_id exists, so
            // this is unreachable on a validated plan. Surface it as
            // an Executor error if a future code path somehow trips
            // the invariant.
            OrchestratorError::Executor {
                source: Box::new(MissingFinalStepOutput(plan.final_step_id.clone())),
            }
        })?;

        Ok(ExecutionResult {
            content: final_content,
            usage: totals_usage,
            cost: totals_cost,
            latency: started.elapsed(),
            events,
        })
    }

    async fn run_step(&self, step: &Step, outputs: &HashMap<StepId, String>) -> Result<StepOutput> {
        match step.op.as_str() {
            OP_LOAD_INPUT => Self::run_load_input(step, outputs),
            OP_LLM_COMPLETE => self.run_llm_complete(step, outputs).await,
            other => Err(OrchestratorError::Executor {
                source: Box::new(UnknownOperation(other.to_owned())),
            }),
        }
    }

    fn run_load_input(step: &Step, outputs: &HashMap<StepId, String>) -> Result<StepOutput> {
        let prompt = resolve_string_or_ref(step, "prompt", outputs)?;
        Ok(StepOutput {
            content: prompt,
            usage: TokenUsage::default(),
            cost: Cost::ZERO,
            provider: None,
        })
    }

    async fn run_llm_complete(
        &self,
        step: &Step,
        outputs: &HashMap<StepId, String>,
    ) -> Result<StepOutput> {
        // Resolve inputs. The planner's templates always populate
        // `prompt`; `system_prompt` is optional.
        let user = resolve_string_or_ref(step, "prompt", outputs)?;
        let system = optional_string_or_ref(step, "system_prompt", outputs)?;

        let mut messages: Vec<Message> = Vec::with_capacity(2);
        if let Some(system) = system {
            messages.push(Message::system(system));
        }
        messages.push(Message::user(user));

        let req = CompletionRequest {
            messages,
            max_tokens: None,
            temperature: Some(0.0),
            stop: vec![],
        };

        let response = self.router.complete(req).await?;
        let cost = self
            .pricing
            .cost(self.router.name(), &response.model, response.usage);

        Ok(StepOutput {
            content: response.content,
            usage: response.usage,
            cost,
            provider: Some(self.router.name()),
        })
    }
}

struct StepOutput {
    content: String,
    usage: TokenUsage,
    cost: Cost,
    provider: Option<&'static str>,
}

fn string_input(step: &Step, key: &'static str) -> Result<String> {
    step.inputs
        .get(key)
        .and_then(serde_json::Value::as_str)
        .map(ToOwned::to_owned)
        .ok_or_else(|| OrchestratorError::Executor {
            source: Box::new(MissingInput(step.id.clone(), key)),
        })
}

/// Resolve a step input that can either be a literal string or a
/// reference of the form `"$<step_id>.output"` pointing at a
/// previously executed step.
fn resolve_string_or_ref(
    step: &Step,
    key: &'static str,
    outputs: &HashMap<StepId, String>,
) -> Result<String> {
    let raw = string_input(step, key)?;
    let Some(target) = raw
        .strip_prefix('$')
        .and_then(|s| s.strip_suffix(".output"))
    else {
        return Ok(raw);
    };
    let id = StepId::new(target);
    outputs
        .get(&id)
        .cloned()
        .ok_or_else(|| OrchestratorError::Executor {
            source: Box::new(UnresolvedStepReference {
                referencing: step.id.clone(),
                target: id,
            }),
        })
}

fn optional_string_or_ref(
    step: &Step,
    key: &'static str,
    outputs: &HashMap<StepId, String>,
) -> Result<Option<String>> {
    if step.inputs.get(key).is_none() {
        return Ok(None);
    }
    resolve_string_or_ref(step, key, outputs).map(Some)
}

// ----------------------------- typed sub-errors ------------------------

#[derive(Debug, thiserror::Error)]
#[error("unknown operation: {0}")]
struct UnknownOperation(String);

#[derive(Debug, thiserror::Error)]
#[error("step {0} is missing required input {1:?}")]
struct MissingInput(StepId, &'static str);

#[derive(Debug, thiserror::Error)]
#[error("step {referencing} references the output of {target}, but no such step has executed yet")]
struct UnresolvedStepReference {
    referencing: StepId,
    target: StepId,
}

#[derive(Debug, thiserror::Error)]
#[error("final_step_id {0} produced no output (Plan::validate should have caught this)")]
struct MissingFinalStepOutput(StepId);

#[cfg(test)]
mod tests {
    use super::*;
    use openorchestra_core::{
        budget::{Budget, BudgetViolation},
        pricing::{ModelRate, StaticPricing},
    };
    use openorchestra_llm::{providers::mock::MockProvider, router::Router};
    use openorchestra_planner::{Intent, TemplatePlanner};
    use std::error::Error as _;

    fn build_executor_with(mock: MockProvider, pricing: StaticPricing) -> Executor {
        let router = Router::builder().add_local_provider(mock).build();
        Executor::new(router, pricing)
    }

    #[tokio::test]
    async fn executes_summarize_plan_end_to_end() {
        let mock = MockProvider::new()
            .returning_text("This is the summary.")
            .with_usage(TokenUsage {
                prompt_tokens: 30,
                completion_tokens: 7,
            });
        let mock_handle = mock.clone();

        let pricing = StaticPricing::new();
        let executor = build_executor_with(mock, pricing);

        let planner = TemplatePlanner::new();
        let plan = planner
            .plan_for_intent(Intent::Summarize, "lorem ipsum dolor sit amet")
            .unwrap();
        let result = executor.execute(plan).await.expect("plan runs");

        assert_eq!(result.content, "This is the summary.");
        assert_eq!(result.usage.prompt_tokens, 30);
        assert_eq!(result.usage.completion_tokens, 7);
        assert_eq!(result.cost, Cost::ZERO);
        assert_eq!(result.events.len(), 2);
        assert_eq!(result.events[0].op, OP_LOAD_INPUT);
        assert_eq!(result.events[1].op, OP_LLM_COMPLETE);
        assert!(matches!(result.events[1].outcome, StepOutcome::Success));
        assert_eq!(mock_handle.call_count(), 1);
    }

    #[tokio::test]
    async fn pricing_attributes_cost_to_llm_step() {
        let mock = MockProvider::new()
            .with_name("router") // Router::name() === "router"; that's the lookup key
            .with_model("mock-model")
            .returning_text("ok")
            .with_usage(TokenUsage {
                prompt_tokens: 1_000_000,
                completion_tokens: 500_000,
            });

        // Rate: $3 per 1M input, $15 per 1M output.
        // 1M * $3 + 0.5M * $15 = $3 + $7.5 = $10.5 = 10_500_000 micros.
        let pricing = StaticPricing::new().with_rate(
            "router",
            "mock-model",
            ModelRate {
                prompt_micros_per_million: 3_000_000,
                completion_micros_per_million: 15_000_000,
            },
        );
        let executor = build_executor_with(mock, pricing);

        let mut plan = TemplatePlanner::new()
            .plan_for_intent(Intent::Unknown, "expensive")
            .unwrap();
        // Default budget caps tokens at 100k; this synthetic test
        // exceeds that on purpose, so relax the cap. Real consumers
        // would either tighten the budget or run smaller calls.
        plan.budget.max_tokens = 10_000_000;
        plan.budget.max_cost = Cost::from_micros(1_000_000_000); // $1000 ceiling
        let result = executor.execute(plan).await.unwrap();
        assert_eq!(result.cost, Cost::from_micros(10_500_000));
    }

    #[tokio::test]
    async fn budget_exceeded_returns_typed_violation() {
        let mock = MockProvider::new()
            .returning_text("ok")
            .with_usage(TokenUsage {
                prompt_tokens: 5_000,
                completion_tokens: 0,
            });
        let executor = build_executor_with(mock, StaticPricing::new());

        // Plan with a tiny token budget; the mock blows through it.
        let mut plan = TemplatePlanner::new()
            .plan_for_intent(Intent::Unknown, "x")
            .unwrap();
        plan.budget.max_tokens = 100;

        let err = executor.execute(plan).await.unwrap_err();
        match err {
            OrchestratorError::BudgetExceeded(BudgetViolation::TokensExceeded {
                limit,
                actual,
            }) => {
                assert_eq!(limit, 100);
                assert_eq!(actual, 5_000);
            }
            other => panic!("expected TokensExceeded, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn provider_failure_propagates_through_executor() {
        let mock = MockProvider::new().failing_with(OrchestratorError::Config("upstream".into()));
        let executor = build_executor_with(mock, StaticPricing::new());

        let plan = TemplatePlanner::new()
            .plan_for_intent(Intent::Unknown, "x")
            .unwrap();
        let err = executor.execute(plan).await.unwrap_err();
        assert!(matches!(err, OrchestratorError::Config(_)));
    }

    #[tokio::test]
    async fn unknown_operation_surfaces_executor_error_with_source() {
        let mock = MockProvider::new();
        let executor = build_executor_with(mock, StaticPricing::new());

        // Hand-crafted plan with an unknown op.
        let plan = Plan::new(
            vec![Step {
                id: StepId::new("rogue"),
                op: "no.such.operation".into(),
                inputs: serde_json::json!({}),
                depends_on: vec![],
            }],
            "rogue",
            Budget::generous(),
        )
        .unwrap();

        let err = executor.execute(plan).await.unwrap_err();
        assert!(matches!(err, OrchestratorError::Executor { .. }));
        let source = err.source().expect("Executor variant carries a source");
        assert!(source.to_string().contains("no.such.operation"));
    }

    #[tokio::test]
    async fn step_event_ledger_records_one_entry_per_step() {
        let mock = MockProvider::new()
            .returning_text("done")
            .with_usage(TokenUsage {
                prompt_tokens: 8,
                completion_tokens: 2,
            });
        let executor = build_executor_with(mock, StaticPricing::new());

        let plan = TemplatePlanner::new()
            .plan_for_intent(Intent::Summarize, "any text")
            .unwrap();
        let result = executor.execute(plan).await.unwrap();
        assert_eq!(result.events.len(), 2);
        // load_input has zero token usage and no provider attribution.
        assert_eq!(result.events[0].usage, TokenUsage::default());
        assert!(result.events[0].provider.is_none());
        // llm.complete reports the mock's usage and the router name.
        assert_eq!(result.events[1].usage.total(), 10);
        assert_eq!(result.events[1].provider, Some("router"));
    }

    #[tokio::test]
    async fn step_reference_is_resolved_against_prior_outputs() {
        // Hand-crafted plan: step `b` references `$a.output`.
        let plan = Plan::new(
            vec![
                Step {
                    id: StepId::new("a"),
                    op: OP_LOAD_INPUT.into(),
                    inputs: serde_json::json!({ "prompt": "the literal input" }),
                    depends_on: vec![],
                },
                Step {
                    id: StepId::new("b"),
                    op: OP_LOAD_INPUT.into(),
                    inputs: serde_json::json!({ "prompt": "$a.output" }),
                    depends_on: vec![StepId::new("a")],
                },
            ],
            "b",
            Budget::generous(),
        )
        .unwrap();

        let mock = MockProvider::new();
        let executor = build_executor_with(mock, StaticPricing::new());
        let result = executor.execute(plan).await.unwrap();
        assert_eq!(result.content, "the literal input");
    }
}
