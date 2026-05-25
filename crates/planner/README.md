# openorchestra-planner

Intent classification and DAG plan generation for [OpenOrchestra](https://github.com/isnow-git/openorchestra).

This crate turns a raw user prompt into a structured [`Plan`](https://docs.rs/openorchestra-core/latest/openorchestra_core/planner/struct.Plan.html) — a directed acyclic graph of steps that the executor can run.

## Two planning modes

- **Template planner** (the default and primary mode) — maps an inferred intent to a hardcoded plan template. Deterministic, debuggable, free.
- **Dynamic planner** (later phases) — asks an LLM to emit a plan as JSON. More flexible, more expensive, harder to debug.

## Intent classification cascade

The intent classifier proceeds through three tiers and stops at the first confident answer:

1. **Regex / keyword matching** — handles common prefixes (`summarize`, `translate`, …).
2. **Embedding similarity** — small local embedding model, compared against a curated set of intent exemplars.
3. **LLM fallback** — used only when the first two tiers are ambiguous.

See the [architecture overview](../../docs/architecture/overview.md) for the full design.

## License

MIT — see [LICENSE](../../LICENSE).
