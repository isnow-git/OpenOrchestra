//! # Example 01 — End-to-end summarize pipeline (Ollama)
//!
//! Runs the full Phase 1 pipeline against a local Ollama daemon:
//!
//! 1. Classify the prompt (`KeywordClassifier`).
//! 2. Build the plan (`TemplatePlanner`).
//! 3. Route through the `Router` configured with one `LocalProvider` (Ollama).
//! 4. Execute the plan via `Executor`, accumulating tokens, cost, and latency.
//! 5. Print the per-step ledger and the final summary.
//!
//! ## Prerequisites
//!
//! - Ollama running on `http://localhost:11434` (the default).
//! - The model `llama3.1:8b` available locally. Pull it with
//!   `ollama pull llama3.1:8b` if needed.
//!
//! ## Run
//!
//! ```bash
//! cargo run --example 01_summarize_minimal
//! ```
//!
//! For an offline equivalent that does not require Ollama, see
//! `02_summarize_mock`.

use std::time::Duration;

use anyhow::Context;
use openorchestra_core::{planner::Planner as _, pricing::StaticPricing, RequestId};
use openorchestra_executor::{ExecutionResult, Executor};
use openorchestra_llm::{providers::ollama::Ollama, router::Router};
use openorchestra_planner::TemplatePlanner;

const OLLAMA_HOST: &str = "http://localhost:11434";
const OLLAMA_MODEL: &str = "llama3.1:8b";

const TEXT_TO_SUMMARIZE: &str = "
OpenOrchestra is a Rust workspace for LLM orchestration. It separates intent
classification, plan generation, routing, execution, caching, and observability
into independent library crates. Every component is explicit, measurable, and
replaceable. The project's defining constraint is cost: every operation tracks
tokens, latency, and currency cost, and budgets are enforced at execution time
rather than after the bill arrives.
";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let request_id = RequestId::new();

    let ollama =
        Ollama::new(OLLAMA_HOST, OLLAMA_MODEL).context("constructing the Ollama client")?;

    let router = Router::builder().add_local_provider(ollama).build();
    let executor = Executor::new(router, StaticPricing::new());
    let planner = TemplatePlanner::new();

    // Build the plan: classifier picks the summarize template, planner
    // returns a 2-step DAG.
    let prompt = format!("Please summarize the following text:\n{TEXT_TO_SUMMARIZE}");
    let plan = planner.plan(&prompt).await.context("building the plan")?;

    print_pipeline_header(&request_id, plan.steps.len());

    let result = executor
        .execute(plan)
        .await
        .context("executing the plan via Ollama — is the daemon running?")?;

    print_execution_result(&result);
    Ok(())
}

fn print_pipeline_header(request_id: &RequestId, step_count: usize) {
    println!("Request: {request_id}");
    println!("Plan:    {step_count} steps");
}

fn print_execution_result(result: &ExecutionResult) {
    for (idx, event) in result.events.iter().enumerate() {
        let n = idx + 1;
        let total = result.events.len();
        let provider = event.provider.unwrap_or("local");
        println!(
            "Step {n}/{total}: {op} via {provider} ({lat}, {tokens} tokens)",
            op = event.op,
            lat = format_duration(event.latency),
            tokens = event.usage.total(),
        );
    }
    println!(
        "Total:   {lat}, ${cost} ({tokens} tokens)",
        lat = format_duration(result.latency),
        cost = result.cost,
        tokens = result.usage.total(),
    );
    println!("\nSummary:\n{}", result.content.trim());
}

fn format_duration(d: Duration) -> String {
    let secs = d.as_secs_f64();
    if secs < 1.0 {
        format!("{:.0}ms", secs * 1000.0)
    } else {
        format!("{secs:.1}s")
    }
}
