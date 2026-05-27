# ADR-0010: Embedding-based intent classifier design

- **Status**: Accepted
- **Date**: 2026-05-27
- **Deciders**: @isnow-git

## Context and problem statement

The Phase 1 [`KeywordClassifier`](../../crates/planner/src/intent.rs) matches a
prompt against a small list of substring triggers (`"summarize"`, `"tl;dr"`,
`"résume"`, …). It is fast and transparent but does not generalize: a prompt
like *"Give me the gist of this article"* contains none of the triggers and
silently falls through to `Intent::Unknown`, defeating the Tier 1 routing
story laid out in [ADR-0008](0008-two-tier-tool-invocation.md).

As the intent space grows beyond `Summarize`, the trigger list will fragment
across phrasings, languages, and synonyms, and false positives will creep in
(a prompt that *mentions* summarization while asking for something else).
[ADR-0009](0009-validation-gate-for-phase-2.md) sets the accuracy bar at
≥80 % on the bench corpus before Phase 2; the keyword classifier is not the
mechanism that gets us there.

This ADR locks the design of the embedding-based classifier **before**
implementation (issue #78) so the model choice, runtime, and threshold
strategy are reviewed in isolation from the wiring code.

## Decision

Ship a `EmbeddingClassifier` that:

1. Loads **`bge-small-en-v1.5`** (384-dim, ~33 MB quantized) at startup via
   the [`candle`](https://github.com/huggingface/candle) pure-Rust runtime.
2. Pre-computes embeddings for a small set of **per-intent exemplar prompts**
   (5 – 10 per intent, curated by hand).
3. Classifies an incoming prompt by computing its embedding, taking the
   cosine similarity against each intent's exemplar centroid, and returning
   the highest-scoring intent whose similarity clears a per-intent
   **threshold** — otherwise `Intent::Unknown`.
4. Tunes thresholds **from the bench corpus** (`crates/examples/corpus/*.json`):
   for each intent, pick the threshold that maximizes accuracy on that
   corpus, with ties broken in favor of higher precision (false-positives
   are worse than false-negatives because Unknown has a safe fallback).

Multilingual coverage (French in particular) is deferred to a follow-up: see
*Follow-up actions* below.

## Rationale

- **Pure Rust via `candle`.** No Python runtime, no PyO3 bridge, no extra
  build complexity. Matches the library-first stance of
  [ADR-0001](0001-library-first-architecture.md): consumers embed
  OpenOrchestra as a crate, not as a service with a sidecar.
- **`bge-small-en-v1.5` is the right size envelope.** ~33 MB quantized
  fits comfortably in the binary distribution story (downloaded on first
  run, cached under the user's data dir). 384 dimensions keep cosine
  similarity cheap (~1 µs per comparison on commodity hardware), well
  inside the p50 ≤ 5 ms gate of ADR-0009 even with dozens of exemplars.
- **Centroid + cosine is the simplest classifier that beats keywords.**
  No training loop, no labeled dataset beyond the exemplar prompts the
  author writes by hand. Easy to debug: when an intent misfires, the
  triage is *"look at the exemplars."*
- **Threshold tuning is grounded in a real corpus.** The bench harness
  (PR #81) already produces per-prompt labels and JSONL output. The
  threshold-picker is a small offline script that reads the same corpus,
  not a hand-waved constant. This makes the gate criterion of
  [ADR-0009](0009-validation-gate-for-phase-2.md) self-consistent: the
  same corpus that *validates* the classifier also *tunes* it (with the
  understanding that a held-out corpus must follow before Phase 2 — see
  *Follow-up actions*).
- **Async-adapter shape, sync core.** The `IntentClassifier` trait stays
  synchronous (the embedding forward pass is CPU-bound and short). An
  async wrapper exists only if a future implementation calls out to a
  network — out of scope here.

## Alternatives considered

### Option A: `multilingual-e5-small`

- **Pros**: Native multilingual support (covers French, the second
  language already in the corpus). 384-dim, similar inference cost.
- **Cons**: ~118 MB quantized, ~4× the size of `bge-small`. Slower
  first-run download. English-only accuracy is reportedly a notch below
  `bge-small-en-v1.5` on retrieval benchmarks.
- **Why rejected**: French is currently a *coverage nice-to-have*, not
  the headline use case. Shipping the smaller English-only model first
  lets us prove the embedding pipeline end-to-end and re-evaluate the
  multilingual upgrade as a discrete change, with the corpus extended to
  measure the regression honestly.

### Option B: `nomic-embed-text-v1.5`

- **Pros**: Strong retrieval scores. 768-dim, configurable to 256/512.
- **Cons**: ~250 MB. Heavier dependency. Overkill for binary
  classification with ≤ 10 intents.
- **Why rejected**: Cost (binary size, RAM) does not pay for itself at
  the intent-classifier scale. This model is a better fit for the
  retrieval crate (Phase 2 RAG) than for an intent classifier on the
  hot path.

### Option C: LLM-based classifier (call out to an LLM with a
short prompt like *"Classify: summarize | unknown"*)

- **Pros**: Zero exemplar curation, zero model bundling. Generalizes to
  new intents by editing the prompt.
- **Cons**: Latency in the hundreds of milliseconds (network +
  inference) — blows the p50 ≤ 5 ms gate of ADR-0009 by two orders of
  magnitude. Costs money on every prompt. Non-deterministic on
  borderline cases unless temperature is pinned to 0, and even then
  drifts across model versions.
- **Why rejected**: Defeats the whole point of Tier 1 routing
  (ADR-0008): make the cheap, fast, deterministic call cheap, fast, and
  deterministic. LLM classification is the Tier 2 fallback, not a Tier 1
  replacement.

### Option D: Fine-tuned BERT (DistilBERT or similar)

- **Pros**: Higher accuracy ceiling than centroid+cosine. Established
  pattern.
- **Cons**: Requires a labeled dataset and a training pipeline; neither
  exists today. The bench corpus is ~12 prompts — orders of magnitude
  smaller than what fine-tuning needs. Adds a training-time toolchain
  that contributors must reproduce.
- **Why rejected**: Premature for a project with one intent and a
  twelve-prompt corpus. Re-open if the centroid+cosine ceiling is hit.

### Option E: Sentence-transformers via PyO3

- **Pros**: Direct access to the broader ecosystem (more models, more
  recipes).
- **Cons**: Python interpreter at runtime; complicates packaging,
  cross-compilation, and the "no service, just a crate" story. PyO3 GIL
  considerations on the hot path.
- **Why rejected**: Violates the pure-Rust posture without proportional
  benefit — `candle` already runs the models we care about.

### Option F: Keep the keyword classifier, expand the trigger list

- **Pros**: Zero new dependencies. Trivial to extend.
- **Cons**: Does not actually solve the generalization problem; only
  pushes the failure mode one phrasing further. Maintenance burden
  grows with intent count, and false-positives compound (a prompt
  *mentioning* summarization without *asking for one*).
- **Why rejected**: The whole point of this work is to graduate past
  keyword matching. The keyword classifier remains in tree as the
  baseline the bench harness compares against (PR #81).

## Consequences

### Positive

- Accuracy headroom past the keyword ceiling, measurable on the bench
  corpus — feeding directly into the ADR-0009 gate.
- A reusable embedding plumbing (model load, forward pass, cosine
  similarity) that the Phase 2 retrieval crate can share without
  duplicating model loading.
- Adding a new intent becomes a 5-line change (an `Intent::*` variant +
  a short list of exemplar prompts) rather than a triggers-list
  scavenger hunt.
- Pure-Rust posture preserved: no Python, no service, no sidecar.

### Negative / trade-offs

- ~33 MB model weight bundled with (or downloaded by) any binary using
  the classifier. Acceptable for a CLI / server, less so for a tiny
  embedded use case — those callers can opt out via the
  `KeywordClassifier` (the trait abstracts both).
- First-run startup spends a few hundred ms loading the model. Mitigate
  with a warm-up call during binary init; the doc-tests already
  hand-build a classifier so we have a check-point.
- Multilingual coverage regresses vs. the keyword classifier's hard-coded
  French triggers until the multilingual follow-up lands. The bench
  corpus must reflect this so the regression is visible.
- Cosine similarity against centroids is not state-of-the-art; the
  ceiling is real. Captured in *Alternatives → Option D* as a future
  escape valve.

### Follow-up actions

- Issue #78 — implement `EmbeddingClassifier` per this ADR.
- New issue (post-#78) — extend the bench corpus to a **held-out** set
  used for evaluation only (the existing corpus is dual-purpose:
  threshold tuning *and* gate measurement, which is a known weakness
  to fix before Phase 2).
- New issue (post-#78) — multilingual variant via `multilingual-e5-small`
  with the French corpus subset as the regression baseline.
- New issue — model-download path (on-disk cache location, checksum
  verification, offline mode, bundled-weights vs. download flag).
- Re-open Option D if `EmbeddingClassifier` plateaus below the
  ADR-0009 gate on a meaningfully larger corpus.

## References

- [ADR-0001 — Library-first architecture](0001-library-first-architecture.md)
- [ADR-0008 — Two-tier tool invocation](0008-two-tier-tool-invocation.md)
- [ADR-0009 — Validation gate criteria for entering Phase 2](0009-validation-gate-for-phase-2.md)
- Issue [#77 — docs(adr): ADR-0010 — embedding-based intent classifier design](https://github.com/isnow-git/openorchestra/issues/77)
- Issue [#78 — feat(planner): embedding-based intent classifier via candle](https://github.com/isnow-git/openorchestra/issues/78)
- PR [#81 — pipeline benchmark harness](https://github.com/isnow-git/openorchestra/pull/81)
- [`candle`](https://github.com/huggingface/candle) — pure-Rust ML runtime
- [`bge-small-en-v1.5`](https://huggingface.co/BAAI/bge-small-en-v1.5) — model card
