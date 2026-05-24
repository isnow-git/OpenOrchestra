//! # Example 01 — Minimal pipeline skeleton
//!
//! This example does not yet run a real pipeline. It exists to:
//!
//! 1. Prove the workspace structure compiles end-to-end.
//! 2. Show the import paths consumers will use.
//! 3. Serve as the scaffolding into which phase-1 logic will be plugged.
//!
//! Run with: `cargo run --example 01_summarize_minimal`

use openorchestra_core::{RequestId, Result};
use openorchestra_llm::providers::ollama::Ollama;
use openorchestra_llm::router::Router;
use openorchestra_planner::TemplatePlanner;

#[tokio::main]
async fn main() -> Result<()> {
    let request_id = RequestId::new();
    println!("Starting OpenOrchestra example — request_id={request_id}");

    // Construct an Ollama provider pointing at the default local host.
    let _ollama = Ollama::new("http://localhost:11434", "llama3.1:8b");

    // Empty router for now. Phase 1 will wire providers into it.
    let _router = Router::new();

    // Template-based planner stub. Phase 1 will implement actual templates.
    let _planner = TemplatePlanner::new();

    println!("Pipeline components initialized. Phase 1 will hook them up.");

    Ok(())
}
