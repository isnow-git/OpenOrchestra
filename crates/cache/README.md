# openorchestra-cache

Exact-match and semantic-similarity caching for [OpenOrchestra](https://github.com/isnow-git/openorchestra).

This crate stores prior provider responses so that an identical or sufficiently similar request can be answered without an LLM round-trip. It is the single largest lever for cost reduction in a routing system that talks to paid providers.

## Two tiers of cache

- **Exact-match cache** (Phase 1) — deterministic hash of the canonical request (prompt + model + relevant parameters) keyed against the prior response. A hit is byte-identical to a fresh call, so the cache is transparent to consumers.
- **Semantic similarity cache** (Phase 3) — embedding the request and reusing a prior response when cosine similarity passes a configurable threshold. A hit is *not* identical; the threshold and the eviction policy are tunable per use case.

Both tiers implement the same `Cache` trait defined in [`openorchestra-core`](../core), so consumers wire them in interchangeably.

## Backends

| Backend | Tier | Status |
|---|---|---|
| In-memory (HashMap) | Exact-match | Phase 1 — default for tests and ephemeral pipelines |
| Redis | Exact-match | Phase 1 — production-shaped backend for shared caches |
| Qdrant | Semantic | Phase 3 — vector store backing similarity search |

The Redis and Qdrant services used during development are provisioned by the workspace [`docker-compose.yml`](../../docker-compose.yml).

## Invalidation

Caches are append-only by default. Explicit invalidation is exposed through the `Cache` trait (`invalidate(key)`, `clear()`) so consumers can react to upstream events such as a corpus refresh or a model swap.

## Status

Work-in-progress. Implementation lands progressively across the project phases. See the [roadmap](../../docs/roadmap.md).

## License

MIT — see [LICENSE](../../LICENSE).
