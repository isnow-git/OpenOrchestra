//! # Example 01 — Minimal pipeline
//!
//! Runs a one-shot completion through the Ollama provider. This is the
//! smallest path through the OpenOrchestra crates that actually talks
//! to an LLM:
//!
//! 1. Construct an [`Ollama`](openorchestra_llm::providers::ollama::Ollama)
//!    client pointing at the local daemon.
//! 2. Build a [`CompletionRequest`](openorchestra_core::provider::CompletionRequest)
//!    with one user message.
//! 3. Call `complete(...)` and print the response, the token usage, and
//!    the model the daemon reported back.
//!
//! ## Prerequisites
//!
//! - Ollama running on `http://localhost:11434` (the default).
//! - The model `llama3.1:8b` available locally. Pull it with
//!   `ollama pull llama3.1:8b` if needed. Adjust the constant below for
//!   any other model you have on disk.
//!
//! Run with: `cargo run --example 01_summarize_minimal`
//!
//! Later examples will combine this with the planner, router, and
//! executor. Today this is the bare provider call.

use anyhow::Context;
use openorchestra_core::{
    message::Message,
    provider::{CompletionRequest, Provider},
    RequestId,
};
use openorchestra_llm::providers::ollama::Ollama;

const OLLAMA_HOST: &str = "http://localhost:11434";
const OLLAMA_MODEL: &str = "llama3.1:8b";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    let request_id = RequestId::new();
    tracing::info!(%request_id, "starting minimal example");

    let ollama =
        Ollama::new(OLLAMA_HOST, OLLAMA_MODEL).context("failed to construct the Ollama client")?;

    let response = ollama
        .complete(CompletionRequest {
            messages: vec![
                Message::system("Be terse. Answer in one short sentence."),
                Message::user("Say hello."),
            ],
            max_tokens: Some(64),
            temperature: Some(0.0),
            stop: vec![],
        })
        .await
        .context("Ollama completion call failed — is the daemon running?")?;

    println!("model:  {}", response.model);
    println!("reply:  {}", response.content.trim());
    println!(
        "tokens: in={} out={} total={}",
        response.usage.prompt_tokens,
        response.usage.completion_tokens,
        response.usage.total(),
    );

    Ok(())
}
