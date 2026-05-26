# openorchestra-llm

Provider abstraction, routing, and prompt compilation for [OpenOrchestra](https://github.com/isnow-git/openorchestra).

This crate implements the `Provider` trait (defined in [`openorchestra-core`](../core)) for several backends, and provides a `Router` that decides which provider to use for a given step.

## Supported providers

- **[Ollama](https://ollama.com)** (default) — local inference, zero per-request cost. Enabled by the `ollama` feature.
- **[Anthropic](https://www.anthropic.com)** — Claude family. Enabled by the `anthropic` feature.
- **[OpenAI](https://openai.com)** — GPT family. Enabled by the `openai` feature.

Providers are gated behind Cargo features so a workspace consumer that only needs local inference does not pull cloud-provider code at build time.

The crate is consumed in-workspace today via `path = "../llm"`; it is not yet published to crates.io. Publication will be reconsidered once the public API stabilizes (see the [roadmap](../../docs/roadmap.md)).

## Routing

The `Router` selects a provider per request based on a configurable strategy: cost-first, latency-first, or capability-required. See the [stage-by-stage walkthrough](../../docs/architecture/overview.md#stage-by-stage-walkthrough) in the architecture overview for how the router fits into the pipeline.

## Status

Work-in-progress. Implementation lands progressively across the project phases. See the [roadmap](../../docs/roadmap.md).

## License

MIT — see [LICENSE](../../LICENSE).
