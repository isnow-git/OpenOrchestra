//! Plan and step types for the [`Planner`] subsystem.
//!
//! A [`Plan`] is a directed acyclic graph of [`Step`]s. The executor walks
//! the DAG, running independent steps in parallel.

use crate::budget::Budget;
use crate::Result;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

/// Identifier of a step within a plan. Unique per plan.
pub type StepId = String;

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

/// Contract for any planner implementation.
#[async_trait]
pub trait Planner: Send + Sync {
    /// Produce a plan for the given user prompt.
    async fn plan(&self, prompt: &str) -> Result<Plan>;
}
