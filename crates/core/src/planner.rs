//! Plan and step types for the [`Planner`] subsystem.
//!
//! A [`Plan`] is a directed acyclic graph of [`Step`]s. The executor walks
//! the DAG, running independent steps in parallel.
//!
//! Structural defects in a plan are caught up front by [`Plan::validate`],
//! which checks four invariants:
//!
//! - Step IDs are unique within the plan.
//! - Every [`Step::depends_on`] entry resolves to a step that exists.
//! - The [`Plan::final_step_id`] resolves to a step that exists.
//! - The dependency graph is acyclic.
//!
//! Callers building a `Plan` programmatically should use [`Plan::new`],
//! which runs `validate` and returns the typed [`PlanError`] on failure.
//! Callers deserializing a `Plan` from JSON can call `validate` after
//! `serde_json::from_*` if they want the same guarantees on input data.

use crate::budget::Budget;
use crate::Result;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use thiserror::Error;

/// Identifier of a step within a plan. Unique per plan.
///
/// Wraps a `String` rather than aliasing it so the type system rejects
/// accidental swaps with other string-typed identifiers (operation names,
/// JSON keys, etc.). Compare with [`RequestId`](crate::ids::RequestId)
/// and [`TraceId`](crate::ids::TraceId) for the same pattern.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StepId(pub String);

impl StepId {
    /// Build a new [`StepId`] from any value that can be turned into a
    /// `String`. Equivalent to `StepId::from(...)`.
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Borrow the underlying string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for StepId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl From<&str> for StepId {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl From<String> for StepId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

/// A single step in a plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Step {
    /// Unique identifier within the plan.
    pub id: StepId,
    /// Operation name (resolved to a concrete handler by the executor).
    pub op: String,
    /// Inputs as a JSON object. May reference outputs of other steps using
    /// the convention `"$<step_id>.output"`.
    pub inputs: serde_json::Value,
    /// Identifiers of steps that must complete before this one may run.
    pub depends_on: Vec<StepId>,
}

/// A complete execution plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    /// All steps making up the plan.
    pub steps: Vec<Step>,
    /// Identifier of the step whose output is the plan's final output.
    pub final_step_id: StepId,
    /// Resource cap for the entire plan.
    pub budget: Budget,
}

/// Reason a [`Plan::validate`] call failed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PlanError {
    /// Two or more steps share the same [`StepId`].
    #[error("duplicate step id: {0}")]
    DuplicateStepId(StepId),
    /// A [`Step::depends_on`] entry references a [`StepId`] that does
    /// not exist among the plan's steps.
    #[error("unknown step id referenced: {0}")]
    UnknownStepId(StepId),
    /// [`Plan::final_step_id`] does not exist among the plan's steps.
    #[error("final_step_id {0} does not exist among the plan's steps")]
    MissingFinalStep(StepId),
    /// The dependency graph contains at least one cycle. The `involved`
    /// list contains every step that remains after Kahn's topological
    /// sort completes — i.e. every step that participates in or is
    /// downstream of a cycle.
    #[error("plan has cycle involving steps: {involved:?}")]
    Cycle {
        /// Step IDs that participate in or are downstream of a cycle.
        involved: Vec<StepId>,
    },
}

impl Plan {
    /// Build a [`Plan`] from validated parts. Returns [`PlanError`] if
    /// the resulting plan would violate any structural invariant.
    pub fn new(
        steps: Vec<Step>,
        final_step_id: impl Into<StepId>,
        budget: Budget,
    ) -> std::result::Result<Self, PlanError> {
        let plan = Self {
            steps,
            final_step_id: final_step_id.into(),
            budget,
        };
        plan.validate()?;
        Ok(plan)
    }

    /// Check the structural invariants of this plan. Returns the first
    /// violation encountered, or `Ok(())` if the plan is well-formed.
    ///
    /// Checks (in order):
    /// 1. Step IDs are unique.
    /// 2. [`Self::final_step_id`] is one of the step IDs.
    /// 3. Every [`Step::depends_on`] entry resolves to a known step ID.
    /// 4. The dependency graph is acyclic.
    pub fn validate(&self) -> std::result::Result<(), PlanError> {
        // 1. Unique IDs.
        let mut ids: HashSet<&StepId> = HashSet::with_capacity(self.steps.len());
        for step in &self.steps {
            if !ids.insert(&step.id) {
                return Err(PlanError::DuplicateStepId(step.id.clone()));
            }
        }

        // 2. final_step_id resolves.
        if !ids.contains(&self.final_step_id) {
            return Err(PlanError::MissingFinalStep(self.final_step_id.clone()));
        }

        // 3. depends_on entries resolve.
        for step in &self.steps {
            for dep in &step.depends_on {
                if !ids.contains(dep) {
                    return Err(PlanError::UnknownStepId(dep.clone()));
                }
            }
        }

        // 4. Acyclic via Kahn's algorithm, using indices to avoid lookups
        //    that would force `unwrap()`.
        let n = self.steps.len();
        let id_to_idx: HashMap<&StepId, usize> = self
            .steps
            .iter()
            .enumerate()
            .map(|(i, s)| (&s.id, i))
            .collect();

        let mut in_degree: Vec<usize> = self.steps.iter().map(|s| s.depends_on.len()).collect();
        let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (i, step) in self.steps.iter().enumerate() {
            for dep in &step.depends_on {
                if let Some(&dep_idx) = id_to_idx.get(dep) {
                    dependents[dep_idx].push(i);
                }
            }
        }

        let mut queue: VecDeque<usize> = in_degree
            .iter()
            .enumerate()
            .filter_map(|(i, deg)| (*deg == 0).then_some(i))
            .collect();
        let mut visited = 0;
        while let Some(i) = queue.pop_front() {
            visited += 1;
            for &child in &dependents[i] {
                if let Some(deg) = in_degree.get_mut(child) {
                    *deg -= 1;
                    if *deg == 0 {
                        queue.push_back(child);
                    }
                }
            }
        }

        if visited != n {
            let involved: Vec<StepId> = self
                .steps
                .iter()
                .enumerate()
                .filter(|(i, _)| in_degree[*i] > 0)
                .map(|(_, s)| s.id.clone())
                .collect();
            return Err(PlanError::Cycle { involved });
        }

        Ok(())
    }
}

/// Contract for any planner implementation.
#[async_trait]
pub trait Planner: Send + Sync {
    /// Produce a plan for the given user prompt.
    async fn plan(&self, prompt: &str) -> Result<Plan>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(id: &str, depends_on: &[&str]) -> Step {
        Step {
            id: StepId::new(id),
            op: "noop".to_owned(),
            inputs: serde_json::Value::Null,
            depends_on: depends_on.iter().map(|d| StepId::new(*d)).collect(),
        }
    }

    fn linear_plan() -> Plan {
        Plan {
            steps: vec![step("a", &[]), step("b", &["a"]), step("c", &["b"])],
            final_step_id: StepId::new("c"),
            budget: Budget::generous(),
        }
    }

    fn diamond_plan() -> Plan {
        // a -> b, a -> c, b + c -> d
        Plan {
            steps: vec![
                step("a", &[]),
                step("b", &["a"]),
                step("c", &["a"]),
                step("d", &["b", "c"]),
            ],
            final_step_id: StepId::new("d"),
            budget: Budget::generous(),
        }
    }

    // ---------- positive cases ----------

    #[test]
    fn linear_plan_is_valid() {
        assert_eq!(linear_plan().validate(), Ok(()));
    }

    #[test]
    fn diamond_plan_is_valid() {
        assert_eq!(diamond_plan().validate(), Ok(()));
    }

    #[test]
    fn new_constructor_returns_validated_plan() {
        let plan = Plan::new(
            vec![step("a", &[]), step("b", &["a"])],
            "b",
            Budget::generous(),
        )
        .expect("valid plan");
        assert_eq!(plan.final_step_id, StepId::new("b"));
    }

    // ---------- negative cases ----------

    #[test]
    fn duplicate_step_id_is_rejected() {
        let mut plan = linear_plan();
        plan.steps.push(step("a", &[])); // duplicate of the first step
        assert_eq!(
            plan.validate(),
            Err(PlanError::DuplicateStepId(StepId::new("a")))
        );
    }

    #[test]
    fn unknown_step_id_in_depends_on_is_rejected() {
        let mut plan = linear_plan();
        plan.steps[1].depends_on.push(StepId::new("does-not-exist"));
        assert_eq!(
            plan.validate(),
            Err(PlanError::UnknownStepId(StepId::new("does-not-exist")))
        );
    }

    #[test]
    fn missing_final_step_is_rejected() {
        let mut plan = linear_plan();
        plan.final_step_id = StepId::new("z");
        assert_eq!(
            plan.validate(),
            Err(PlanError::MissingFinalStep(StepId::new("z")))
        );
    }

    #[test]
    fn self_cycle_is_rejected() {
        let plan = Plan {
            steps: vec![step("a", &["a"])],
            final_step_id: StepId::new("a"),
            budget: Budget::generous(),
        };
        match plan.validate() {
            Err(PlanError::Cycle { involved }) => {
                assert_eq!(involved, vec![StepId::new("a")]);
            }
            other => panic!("expected Cycle, got {other:?}"),
        }
    }

    #[test]
    fn two_node_cycle_is_rejected() {
        // a -> b, b -> a
        let plan = Plan {
            steps: vec![step("a", &["b"]), step("b", &["a"])],
            final_step_id: StepId::new("a"),
            budget: Budget::generous(),
        };
        match plan.validate() {
            Err(PlanError::Cycle { mut involved }) => {
                involved.sort_by(|x, y| x.0.cmp(&y.0));
                assert_eq!(involved, vec![StepId::new("a"), StepId::new("b")]);
            }
            other => panic!("expected Cycle, got {other:?}"),
        }
    }

    #[test]
    fn cycle_with_a_clean_prefix_still_detected() {
        // Linear prefix: x -> y. Cycle suffix: a -> b -> a. final = y.
        let plan = Plan {
            steps: vec![
                step("x", &[]),
                step("y", &["x"]),
                step("a", &["b"]),
                step("b", &["a"]),
            ],
            final_step_id: StepId::new("y"),
            budget: Budget::generous(),
        };
        match plan.validate() {
            Err(PlanError::Cycle { mut involved }) => {
                involved.sort_by(|x, y| x.0.cmp(&y.0));
                assert_eq!(involved, vec![StepId::new("a"), StepId::new("b")]);
            }
            other => panic!("expected Cycle, got {other:?}"),
        }
    }

    // ---------- StepId niceties ----------

    #[test]
    fn step_id_display_and_conversions() {
        let from_str: StepId = "abc".into();
        let from_string: StepId = String::from("abc").into();
        assert_eq!(from_str, from_string);
        assert_eq!(from_str.as_str(), "abc");
        assert_eq!(from_str.to_string(), "abc");
    }

    #[test]
    fn step_id_serde_is_transparent() {
        let id = StepId::new("step-1");
        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(json, "\"step-1\"");
        let back: StepId = serde_json::from_str(&json).unwrap();
        assert_eq!(back, id);
    }

    #[test]
    fn plan_round_trips_through_json() {
        // Build a valid plan, serialize it, deserialize it, and confirm
        // both the structure and the embedded budget survive the trip.
        let plan = linear_plan();
        let json = serde_json::to_string(&plan).expect("plan serializes");
        let restored: Plan = serde_json::from_str(&json).expect("plan deserializes");

        assert_eq!(restored.steps.len(), plan.steps.len());
        for (a, b) in restored.steps.iter().zip(plan.steps.iter()) {
            assert_eq!(a.id, b.id);
            assert_eq!(a.op, b.op);
            assert_eq!(a.depends_on, b.depends_on);
            assert_eq!(a.inputs, b.inputs);
        }
        assert_eq!(restored.final_step_id, plan.final_step_id);
        assert_eq!(restored.budget, plan.budget);
        // The restored plan still passes validation — proves the wire
        // shape preserves structural invariants.
        assert_eq!(restored.validate(), Ok(()));
    }
}
