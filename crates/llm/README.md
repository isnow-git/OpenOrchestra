# openorchestra-llm

Provider abstraction, routing, and prompt compilation for [OpenOrchestra](https://github.com/isnow-git/openorchestra).

This crate implements the [`Provider`](https://docs.rs/openorchestra-core/latest/openorchestra_core/provider/trait.Provider.html) trait for several backends, and provides a `Router` that decides which provider to use for a given step.

## Supported providers

- **[Ollama](https://ollama.com)** (default) — local inference, zero per-request cost. Enabled by the `ollama` feature.
- **[Anthropic](https://www.anthropic.com)** — Claude family. Enabled by the `anthropic` feature.
- **[OpenAI](https://openai.com)** — GPT family. Enabled by the `openai` feature.

Providers are gated behind Cargo features so a binary that only needs local inference does not pull cloud-provider code at build time.

```toml
# Default: Ollama only
openorchestra-llm = "0.1"

# Local + Anthropic
openorchestra-llm = { version = "0.1", features = ["anthropic"] }

# Everything
openorchestra-llm = { version = "0.1", features = ["all-providers"] }
```

## Routing

The `Router` selects a provider per request based on a configurable strategy: cost-first, latency-first, or capability-required. See [docs/architecture/llm-router.md](../../docs/architecture/llm-router.md) for the design.

## License

MIT — see [LICENSE](../../LICENSE).
