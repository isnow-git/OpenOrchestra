//! Template-based [`Planner`] implementation.
//!
//! [`TemplatePlanner`] turns a classified [`Intent`] into a hardcoded
//! [`Plan`]. The plans it emits are minimal in Phase 1 — typically a
//! single LLM call — but they go through
//! [`Plan::validate`](openorchestra_core::planner::Plan::validate) so
//! the executor can trust their structural invariants.
//!
//! ## How a plan is built
//!
//! 1. The configured [`IntentClassifier`] resolves the raw prompt into
//!    an [`Intent`].
//! 2. The planner looks up the template for that intent (see
//!    [`TemplatePlanner::plan_for_intent`] for the mapping).
//! 3. The template is expanded into a [`Plan`] carrying the original
//!    prompt as the input to the LLM step.
//! 4. The plan is validated; a structural defect surfaces as
//!    [`PlanError`](openorchestra_core::planner::PlanError) before
//!    the executor sees the plan.
//!
//! ## Operation names
//!
//! Plan steps reference operations by stable string identifiers
//! exported from this module. Phase 1 emits two:
//!
//! - [`OP_LOAD_INPUT`] — the executor copies the request's raw text
//!   into the step's output slot. No I/O, no LLM.
//! - [`OP_LLM_COMPLETE`] — the executor calls the router with the
//!   given prompt and records token usage.
//!
//! Centralising these strings here prevents typos from drifting the
//! contract between the planner and the executor.

use async_trait::async_trait;
use openorchestra_core::{
    budget::Budget,
    planner::{Plan, Planner, Step, StepId},
    OrchestratorError, Result,
};
use serde_json::json;

use crate::intent::{Intent, IntentClassifier, KeywordClassifier};

/// Step operation: copy the request prompt into the step's output.
///
/// Used as the entry node for plans that wrap the raw user prompt
/// before passing it to an LLM step. The executor reads
/// `inputs.prompt` and stores it as the step's output verbatim.
pub const OP_LOAD_INPUT: &str = "load_input";

/// Step operation: call the configured router with a prompt and
/// return its [`CompletionResponse`](openorchestra_core::provider::CompletionResponse).
///
/// The executor builds a [`CompletionRequest`](openorchestra_core::provider::CompletionRequest)
/// from `inputs.prompt` plus the optional `inputs.system_prompt`, hands
/// it to the router, and records token usage in the cost ledger.
pub const OP_LLM_COMPLETE: &str = "llm.complete";

/// Default identifier of the first step in every plan.
const STEP_LOAD_INPUT_ID: &str = "load_input";

/// Default identifier of the LLM step in every Phase 1 plan.
const STEP_LLM_ID: &str = "llm_complete";

/// Maps an [`Intent`] to a hardcoded [`Plan`] template.
///
/// The classifier is pluggable via [`Self::with_classifier`]; the
/// templates themselves are not — they live in this struct so the
/// mapping from intent to plan stays auditable. When intent-specific
/// templating becomes a hot spot, this is the type that grows a
/// registry.
pub struct TemplatePlanner {
    classifier: Box<dyn IntentClassifier>,
    budget: Budget,
}

impl std::fmt::Debug for TemplatePlanner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TemplatePlanner")
            .field("classifier", &"<dyn IntentClassifier>")
            .field("budget", &self.budget)
            .finish()
    }
}

impl Default for TemplatePlanner {
    fn default() -> Self {
        Self::new()
    }
}

impl TemplatePlanner {
    /// Build a [`TemplatePlanner`] with the default
    /// [`KeywordClassifier`] and a [`Budget::generous`] budget.
    #[must_use]
    pub fn new() -> Self {
        Self {
            classifier: Box::new(KeywordClassifier::new()),
            budget: Budget::generous(),
        }
    }

    /// Override the intent classifier. Useful when an embedding-based
    /// or LLM-based classifier replaces the keyword default.
    #[must_use]
    pub fn with_classifier(mut self, classifier: Box<dyn IntentClassifier>) -> Self {
        self.classifier = classifier;
        self
    }

    /// Override the budget attached to every plan this planner emits.
    #[must_use]
    pub const fn with_budget(mut self, budget: Budget) -> Self {
        self.budget = budget;
        self
    }

    /// Build the plan template for a given intent, without running
    /// the classifier. Exposed primarily for tests and for callers
    /// that already know the intent.
    pub fn plan_for_intent(
        &self,
        intent: Intent,
        prompt: &str,
    ) -> std::result::Result<Plan, openorchestra_core::planner::PlanError> {
        let (system, user_template) = match intent {
            Intent::Summarize => (
                "You are a terse summarizer. Reply with a short paragraph capturing only the essential information from the input.",
                "Summarize the following text:\n\n<<PROMPT>>",
            ),
            Intent::Unknown => (
                "You are a helpful assistant.",
                "<<PROMPT>>",
            ),
        };
        let user_prompt = user_template.replace("<<PROMPT>>", prompt);

        let load = Step {
            id: StepId::new(STEP_LOAD_INPUT_ID),
            op: OP_LOAD_INPUT.to_owned(),
            inputs: json!({ "prompt": prompt }),
            depends_on: vec![],
        };
        let llm = Step {
            id: StepId::new(STEP_LLM_ID),
            op: OP_LLM_COMPLETE.to_owned(),
            inputs: json!({
                "intent": intent.as_str(),
                "system_prompt": system,
                "prompt": user_prompt,
            }),
            depends_on: vec![StepId::new(STEP_LOAD_INPUT_ID)],
        };

        Plan::new(vec![load, llm], STEP_LLM_ID, self.budget)
    }
}

#[async_trait]
impl Planner for TemplatePlanner {
    async fn plan(&self, prompt: &str) -> Result<Plan> {
        let intent = self.classifier.classify(prompt);
        tracing::debug!(intent = %intent, "classified prompt");
        self.plan_for_intent(intent, prompt).map_err(|e| {
            // `From<PlanError> for OrchestratorError` exists (via
            // ADR-0007 / PR #64), so this could be written as
            // `?`. Wrapping explicitly here gives a tracing
            // breadcrumb on the failure path.
            tracing::warn!(error = %e, "plan template failed validation");
            OrchestratorError::from(e)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openorchestra_core::planner::PlanError;

    // Compile-time assertion hoisted to module scope (clippy
    // `items_after_statements`). Demonstrates `PlanError` propagation
    // via `?` into `OrchestratorError::PlanInvalid`.
    fn _plan_error_propagates() -> std::result::Result<(), OrchestratorError> {
        Err(PlanError::MissingFinalStep(StepId::new("x")))?
    }

    #[tokio::test]
    async fn summarize_prompt_yields_summarize_template() {
        let planner = TemplatePlanner::new();
        let plan = planner
            .plan("Summarize the following text: ...")
            .await
            .expect("plan should validate");
        assert_eq!(plan.steps.len(), 2);
        assert_eq!(plan.steps[0].op, OP_LOAD_INPUT);
        assert_eq!(plan.steps[1].op, OP_LLM_COMPLETE);
        assert_eq!(plan.final_step_id.as_str(), STEP_LLM_ID);

        // The LLM step's prompt is the summarize template, with the
        // raw user prompt interpolated in.
        let inputs = &plan.steps[1].inputs;
        let user_prompt = inputs
            .get("prompt")
            .and_then(serde_json::Value::as_str)
            .expect("inputs.prompt is a string");
        assert!(user_prompt.starts_with("Summarize the following text:"));
        assert!(user_prompt.contains("Summarize the following text: ..."));

        // Intent tag is recorded for observability.
        assert_eq!(
            inputs.get("intent").and_then(serde_json::Value::as_str),
            Some("summarize"),
        );
    }

    #[tokio::test]
    async fn unknown_prompt_yields_generic_template() {
        let planner = TemplatePlanner::new();
        let plan = planner
            .plan("What is the capital of Belgium?")
            .await
            .expect("plan should validate");
        let inputs = &plan.steps[1].inputs;
        assert_eq!(
            inputs.get("intent").and_then(serde_json::Value::as_str),
            Some("unknown"),
        );
        // Generic template passes the prompt through verbatim.
        assert_eq!(
            inputs.get("prompt").and_then(serde_json::Value::as_str),
            Some("What is the capital of Belgium?"),
        );
    }

    #[tokio::test]
    async fn emitted_plan_always_passes_validate() {
        let planner = TemplatePlanner::new();
        for prompt in [
            "Summarize this",
            "Random unrelated question",
            "",
            "TL;DR please",
            "Translate to German",
        ] {
            let plan = planner.plan(prompt).await.unwrap();
            assert_eq!(plan.validate(), Ok(()), "prompt: {prompt:?}");
        }
    }

    #[test]
    fn plan_for_intent_summarize_uses_summarize_template() {
        let planner = TemplatePlanner::new();
        let plan = planner
            .plan_for_intent(Intent::Summarize, "raw text")
            .unwrap();
        let llm_step = &plan.steps[1];
        let system = llm_step
            .inputs
            .get("system_prompt")
            .and_then(serde_json::Value::as_str)
            .unwrap();
        assert!(system.to_lowercase().contains("summariz"));
    }

    #[test]
    fn with_classifier_routes_through_custom_implementation() {
        struct AlwaysSummarize;
        impl IntentClassifier for AlwaysSummarize {
            fn classify(&self, _prompt: &str) -> Intent {
                Intent::Summarize
            }
        }
        let planner = TemplatePlanner::new().with_classifier(Box::new(AlwaysSummarize));
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let plan = rt.block_on(planner.plan("anything")).unwrap();
        let intent_tag = plan.steps[1]
            .inputs
            .get("intent")
            .and_then(serde_json::Value::as_str);
        assert_eq!(intent_tag, Some("summarize"));
    }

    #[test]
    fn with_budget_propagates_to_emitted_plan() {
        let mut budget = Budget::generous();
        budget.max_tokens = 42;
        let planner = TemplatePlanner::new().with_budget(budget);
        let plan = planner.plan_for_intent(Intent::Unknown, "x").unwrap();
        assert_eq!(plan.budget.max_tokens, 42);
    }

    #[test]
    fn op_constants_match_step_op_values() {
        let planner = TemplatePlanner::new();
        let plan = planner.plan_for_intent(Intent::Summarize, "x").unwrap();
        assert_eq!(plan.steps[0].op, OP_LOAD_INPUT);
        assert_eq!(plan.steps[1].op, OP_LLM_COMPLETE);
    }

    #[test]
    fn plan_for_intent_handles_degenerate_empty_prompt() {
        // Even with an empty prompt the plan still validates (no
        // cycles, all IDs unique). Guards against accidentally
        // producing a plan that needs special care from the caller.
        let planner = TemplatePlanner::new();
        let plan = planner.plan_for_intent(Intent::Unknown, "").unwrap();
        assert!(plan.validate().is_ok());
    }
}
