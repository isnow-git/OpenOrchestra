# openorchestra-retrieval

Hybrid search, chunking, reranking, and context compression for [OpenOrchestra](https://github.com/isnow-git/openorchestra).

This crate gathers the context an LLM step needs before the call is made — documents, conversational memory, tool outputs. It is opaque to the planner: the planner declares a step needs "relevant context up to N tokens", and the retrieval layer decides how to satisfy that with the corpora and indexes available.

## Subsystems

- **Chunking** — splits source documents into retrieval units. Strategies include fixed-size, semantic-boundary, and structural (markdown headings, code symbols).
- **Embedding generation** — produces dense vectors either through a remote provider (Ollama, Anthropic, OpenAI) or locally via [`candle`](https://github.com/huggingface/candle) for a fully offline pipeline.
- **Hybrid search** — BM25 (sparse) and dense vector retrieval over [Qdrant](https://qdrant.tech), fused with Reciprocal Rank Fusion (or a configured equivalent).
- **Reranking** — a cross-encoder pass over the top-K results to lift precision before the context bundle is built.
- **Query rewriting** — an LLM-driven step that turns the raw user prompt into a better-shaped retrieval query (acronym expansion, synonym injection, disambiguation).
- **Context compression** — drops low-relevance tokens before the bundle is sent to the LLM, with a measurable quality floor.

The `Retriever` trait lives in [`openorchestra-core`](../core); concrete strategies are composed in this crate.

## Phase-by-phase rollout

| Phase | Capability |
|---|---|
| Phase 1 | Skeleton only — trait exists in `core`, no concrete implementation |
| Phase 2 | Chunking, embeddings, BM25 + dense fusion, reranking, query rewriting, short-term memory, context compression |
| Phase 3+ | Long-term semantic memory across sessions (deferred to a later phase) |

## Status

Work-in-progress. Implementation lands progressively across the project phases. See the [roadmap](../../docs/roadmap.md).

## License

MIT — see [LICENSE](../../LICENSE).
