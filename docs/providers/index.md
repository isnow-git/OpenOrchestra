# LLM providers

> **Status**: placeholder. This page will be filled in alongside the Phase 1
> issues that implement the Ollama, Anthropic, and OpenAI providers.

OpenOrchestra is provider-agnostic by design: every concrete LLM
integration implements the `Provider` trait in
[`crates/core`](../../crates/core), and lives in
[`crates/llm/src/providers/`](../../crates/llm/src/providers/) behind
its own Cargo feature flag.

## Planned coverage

| Provider | Crate path | Cargo feature | Status |
|---|---|---|---|
| Ollama | `crates/llm/src/providers/ollama.rs` | `ollama` (default) | Planned |
| Anthropic | `crates/llm/src/providers/anthropic.rs` | `anthropic` | Planned |
| OpenAI | `crates/llm/src/providers/openai.rs` | `openai` | Planned |

For the design rationale, see
[ADR-0002 — Multi-provider LLM abstraction](../adr/0002-multi-provider-llm-abstraction.md).

## Configuration

Provider configuration happens via environment variables, loaded by the
example binaries from a `.env` file. The `.env.example` file at the repo
root will document the full set once the providers are implemented.

| Variable | Required for | Description |
|---|---|---|
| `OLLAMA_HOST` | Ollama | URL of the Ollama daemon, e.g. `http://localhost:11434` |
| `ANTHROPIC_API_KEY` | Anthropic | API key from <https://console.anthropic.com> |
| `OPENAI_API_KEY` | OpenAI | API key from <https://platform.openai.com> |

## Adding a new provider

When the time comes to add a fourth provider (Mistral, Gemini, Groq, ...),
the steps will be:

1. Add a new module `crates/llm/src/providers/<name>.rs`.
2. Implement the `Provider` trait (and any applicable capability traits).
3. Gate the module behind a new Cargo feature in `crates/llm/Cargo.toml`.
4. Document the required environment variables in this file.
5. Add an integration test exercising the basic completion path.

This page will be expanded into a full how-to once the first three
providers exist and the contract is concrete.
