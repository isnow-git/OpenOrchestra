//! # Example 02 — End-to-end summarize pipeline (offline, `MockProvider`)
//!
//! Same pipeline shape as `01_summarize_minimal`, but the LLM call is
//! served by [`MockProvider`] — a deterministic in-process provider —
//! so the example runs on any machine without Ollama or a cloud API
//! key.
//!
//! Use this example to:
//!
//! - smoke-test the planner / router / executor wiring after a
//!   refactor without spinning up a real model;
//! - demonstrate the OpenOrchestra cost-accounting story without
//!   spending any tokens;
//! - benchmark the orchestration overhead independent of network
//!   latency.
//!
//! ## Run
//!
//! ```bash
//! cargo run --example 02_summarize_mock
//! ```
//!
//! No prerequisites.

use std::time::Duration;

use anyhow::Result;
use openorchestra_core::{
    cost::TokenUsage,
    planner::Planner as _,
    pricing::{ModelRate, StaticPricing},
    RequestId,
};
use openorchestra_executor::{ExecutionResult, Executor};
use openorchestra_llm::{providers::mock::MockProvider, router::Router};
use openorchestra_planner::TemplatePlanner;

const MOCK_REPLY: &str = "OpenOrchestra is a Rust workspace for cost-aware LLM orchestration with explicit, measurable, and replaceable components.";

const TEXT_TO_SUMMARIZE: &str = "
OpenOrchestra is a Rust workspace for LLM orchestration. It separates intent
classification, plan generation, routing, execution, caching, and observability
into independent library crates. Every component is explicit, measurable, and
replaceable. The project's defining constraint is cost: every operation tracks
tokens, latency, and currency cost, and budgets are enforced at execution time
rather than after the bill arrives.
";

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt::init();
    let request_id = RequestId::new();

    // Mock provider returns a canned summary and reports synthetic
    // token usage; the executor still computes cost through the
    // pricing trait as if these were real Anthropic-style rates.
    let mock = MockProvider::new()
        .with_name("router") // router::name() echoes "router"; pricing lookup uses that.
        .with_model("mock-sonnet-4")
        .returning_text(MOCK_REPLY)
        .with_usage(TokenUsage {
            prompt_tokens: 87,
            completion_tokens: 23,
        });

    // Anthropic Claude Sonnet-style pricing: $3 per 1M input tokens,
    // $15 per 1M output tokens. Lookup keyed on (provider name,
    // model id).
    let pricing = StaticPricing::new().with_rate(
        "router",
        "mock-sonnet-4",
        ModelRate {
            prompt_micros_per_million: 3_000_000,
            completion_micros_per_million: 15_000_000,
        },
    );

    let router = Router::builder().add_local_provider(mock).build();
    let executor = Executor::new(router, pricing);
    let planner = TemplatePlanner::new();

    let prompt = format!("Please summarize the following text:\n{TEXT_TO_SUMMARIZE}");
    let plan = planner.plan(&prompt).await?;

    println!("Request: {request_id}");
    println!("Plan:    {} steps", plan.steps.len());

    let result = executor.execute(plan).await?;
    print_execution_result(&result);
    Ok(())
}

fn print_execution_result(result: &ExecutionResult) {
    for (idx, event) in result.events.iter().enumerate() {
        let n = idx + 1;
        let total = result.events.len();
        let provider = event.provider.unwrap_or("local");
        println!(
            "Step {n}/{total}: {op} via {provider} ({lat}, {tokens} tokens, ${cost})",
            op = event.op,
            lat = format_duration(event.latency),
            tokens = event.usage.total(),
            cost = event.cost,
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
