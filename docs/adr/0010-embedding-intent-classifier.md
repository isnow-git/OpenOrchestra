# ADR-0010: Embedding-based intent classifier design

- **Status**: Accepted
- **Date**: 2026-05-27
- **Deciders**: @isnow-git

## Context and problem statement

[ADR-0008](0008-two-tier-tool-invocation.md) commits OpenOrchestra
to orchestrator-side tool invocation as the Tier 1 default. The
whole cost-aware thesis rests on the classifier being accurate
enough to route prompts to the right template *without* an LLM
round-trip. The current `KeywordClassifier` (PR #70) is a substring
match over a curated trigger list — easy to read, very limited:

- It cannot generalize. "Give me the gist" or "explique-moi en
  trois lignes" miss every trigger today.
- It cannot weigh confidence. Either a trigger matches or it does
  not; there is no graceful fallback for ambiguous prompts.
- It scales poorly with the intent space. Every new intent adds
  more triggers; pairwise interactions explode combinatorially.

[ADR-0009](0009-validation-gate-for-phase-2.md) sets the bar at
≥ 80 % classifier accuracy on the bench corpus before Phase 2.
Hitting that consistently across a growing corpus and a multilingual
prompt space needs a real classifier, not just more keywords.

This ADR locks the design of the embedding-based classifier before
its implementation lands (issue #78).

## Decision

Implement `EmbeddingClassifier` as a Phase 1.5 deliverable, plugging
into the existing `IntentClassifier` trait (PR #70). The classifier:

- Loads an embedding model at startup (or on first `classify` call).
- Embeds the incoming prompt to a fixed-dimension vector.
- Scores cosine similarity against a pre-computed embedding of each
  intent's exemplar set.
- Returns the highest-scoring intent if its similarity exceeds a
  configured threshold; otherwise returns `Intent::Unknown`.

### Concrete choices

| Decision | Choice |
|---|---|
| Embedding model | [`intfloat/multilingual-e5-small`](https://huggingface.co/intfloat/multilingual-e5-small) (~118 MB, 384-dim, multilingual) |
| Runtime | [`candle`](https://github.com/huggingface/candle) — pure Rust, no Python, no ONNX runtime dep |
| Weight packaging | **Download on first run** to `$XDG_CACHE_HOME/openorchestra/models/<sha>/` by default; override via `OPENORCHESTRA_EMBEDDING_MODEL_DIR` env var or a `with_model_dir` builder method |
| Tokenizer | [`tokenizers`](https://crates.io/crates/tokenizers) crate (HuggingFace, pure Rust) |
| Intent exemplars | Per-intent text files under `crates/planner/src/embedding/exemplars/<intent>.txt`, one prompt per line, checked into the repo and audited in PRs |
| Similarity metric | Cosine (E5 model is trained for it) |
| Threshold | Default `0.50`, tunable via builder. Tuned against the Phase 1.5 bench corpus during the issue-#78 PR |
| Caching | Exemplar embeddings computed once at startup, stored in memory. No per-call cache (per-call embedding is the hot path and is already cheap on CPU for E5-small) |
| Warmup | Optional `warmup()` method that performs a no-op embedding to trigger model load; otherwise lazy on first `classify` |
| Cargo feature | `embedding-classifier` (default: off). Pulls `candle-core`, `candle-nn`, `candle-transformers`, `tokenizers`, `hf-hub` |

### How `classify` works

```text
prompt: &str
  → tokenize → token ids
  → forward pass through E5-small → 384-dim embedding
  → L2-normalize
  → cosine similarity against each intent exemplar set
  → argmax over per-intent mean similarity
  → if max < threshold: Intent::Unknown
  → else: Intent at argmax
```

## Rationale

- **`multilingual-e5-small` over `bge-small-en-v1.5`.**
  `KeywordClassifier` already supports French triggers; the
  embedding classifier should match or exceed that. The model is
  4× the size of `bge-small` but still under 120 MB — small enough
  to download once on a developer machine without complaint. The
  monolingual `bge-small` is faster but would regress on every
  French prompt in the default corpus.
- **`candle` over alternatives.** The workspace is committed to a
  pure Rust stack with no Python dependency. `candle` is the only
  realistic option that meets that constraint while supporting
  modern transformer architectures. `ort`/`tract` would require
  ONNX export of the model; `candle` reads safetensors directly,
  which is what HuggingFace ships.
- **Download on first run, not bundled.** A 118 MB crate is a
  non-starter; embedding the weights in the binary would push
  every dependent crate over reasonable size. `hf-hub` downloads
  the weights once, caches them, and is the standard pattern in
  the Rust ML ecosystem.
- **Exemplar files, not hardcoded strings.** Auditing intent
  coverage in PRs is much easier when the exemplars are plain text
  files with one prompt per line. Hardcoded `&[&str]` in a Rust
  source file works but makes diffs noisier and discourages
  contributors from extending the set.
- **Threshold default 0.50.** Conservative; tuned empirically during
  the issue-#78 PR against the bench corpus. Below 0.40, false
  positives multiply (uncorrelated prompts start matching);
  above 0.60, recall drops sharply (the classifier becomes
  too strict for paraphrases). 0.50 is the midpoint and will
  likely move slightly once the corpus is exercised.
- **Lazy load by default.** The model load takes ~1-3 s on a cold
  cache. Tests and benches that don't need the classifier should
  not pay that cost; consumers that do can call `warmup()`
  explicitly at startup.
- **Cargo feature off by default.** Consistent with ADR-0002's
  feature-flagging discipline. A consumer that only needs
  `KeywordClassifier` should not pull `candle` into their build.

## Alternatives considered

### Option A: LLM-based classifier (small local model, e.g. Phi-3-mini)

- **Pros**: More flexible, can handle complex intents without an
  exemplar set, can return structured tool selections.
- **Cons**: 1-3 GB model. Per-call latency in tens of ms (vs sub-ms
  for embeddings). Defeats the whole point of Tier 1 being fast.
  Effectively an agentic loop with extra steps.
- **Why rejected**: Direct contradiction with ADR-0008 §Tier 1.
  An LLM-driven classifier IS the agentic mode (Tier 2). May land
  as a fallback once Tier 2 ships in Phase 4.

### Option B: Fine-tuned BERT for intent classification

- **Pros**: Maximum accuracy for a fixed intent set. Mature
  technique with abundant tooling.
- **Cons**: Requires a training corpus per intent (we have ~12
  prompts total). Requires retraining every time intents change.
  Fine-tuning infrastructure is out of scope for a Rust
  orchestration library.
- **Why rejected**: Premature. When the intent space stabilizes
  and the corpus grows past hundreds of prompts per intent,
  fine-tuning becomes viable. Until then, off-the-shelf embeddings
  + exemplars is the right tool.

### Option C: Sentence-transformers via PyO3

- **Pros**: Industry-standard tooling, every research result is
  reproducible.
- **Cons**: Pulls a Python interpreter into the workspace. Build
  complexity explodes. Cross-compilation becomes a nightmare. The
  project explicitly avoids Python in `Cargo.toml` and ADR-0001.
- **Why rejected**: Violates the pure-Rust stance.

### Option D: Keep `KeywordClassifier` only

- **Pros**: Zero new code, zero new dependency, deterministic.
- **Cons**: Cannot meet ADR-0009's 80 % accuracy bar on a corpus
  that grows beyond hand-curated trigger words. The whole project
  pitch falls apart once realistic prompts hit the classifier.
- **Why rejected**: The validation gate from ADR-0009 explicitly
  exists to force the classifier upgrade.

### Option E: Hybrid keyword + embedding (cascade)

- **Pros**: Free behavior on the keyword-trigger paths
  (sub-microsecond classification when a keyword matches); embedding
  cost only on the ambiguous paths.
- **Cons**: Two paths to debug. Keyword wins on cases where the
  embedding would have done better (false-positive matches that
  pre-empt the embedding).
- **Why rejected as default**: Adds a configuration knob without
  removing complexity. Can be revisited as an optimization in
  Phase 3 if embedding latency proves a problem at scale.

### Option F: ONNX runtime via `ort`

- **Pros**: Production-grade inference, broad model support.
- **Cons**: Native dep (`onnxruntime`) — breaks the pure-Rust
  story. Cross-compilation friction.
- **Why rejected**: `candle` covers the use case without the
  native dep.

## Consequences

### Positive

- The classifier can generalize past hand-curated triggers, hitting
  the 80 % bar across a multilingual corpus.
- Pure Rust stack preserved (no Python, no ONNX runtime).
- Threshold is data-tunable against the bench corpus — every
  change to it is measurable.
- Exemplar files make intent extension a contributor-friendly
  one-file edit, not a code change.

### Negative / trade-offs

- First run downloads ~118 MB. CI may need a cache for the
  embeddings cargo target (added to the CI cache key when issue
  #78 lands).
- Model load takes 1-3 s on cold cache; warmup needed for
  latency-sensitive deployments.
- `candle` is still pre-1.0 and breaks API occasionally; the
  project will need to track its releases more closely than the
  rest of the dependency tree.
- The exemplar set is small at the start (matching the bench
  corpus). Quality of the classifier depends entirely on the
  exemplar set quality; adding garbage exemplars degrades the
  classifier without any compile error.

### Follow-up actions

- Issue [#78](https://github.com/isnow-git/openorchestra/issues/78)
  implements `EmbeddingClassifier` per this ADR.
- The bench harness (issue [#76](https://github.com/isnow-git/openorchestra/issues/76))
  measures the classifier against the gate; the threshold default
  is tuned in the implementation PR using the bench output.
- A CI cache for the downloaded model weights lands alongside the
  implementation PR if cold-start CI latency proves a problem.
- If `candle` cross-compilation friction emerges on Windows or
  macOS, document the workarounds in `docs/development/setup.md`
  in the same PR.

## References

- ADR-0001 — Library-first architecture (pure Rust stance).
- ADR-0002 — Multi-provider LLM abstraction (feature-flagging
  discipline applied here to the `embedding-classifier` feature).
- [ADR-0008](0008-two-tier-tool-invocation.md) — Two-tier tool
  invocation; this ADR is the implementation tier of its Tier 1
  classifier.
- [ADR-0009](0009-validation-gate-for-phase-2.md) — Validation gate;
  this ADR is the design that the gate validates.
- [`candle`](https://github.com/huggingface/candle) — pure Rust
  inference framework.
- [`intfloat/multilingual-e5-small`](https://huggingface.co/intfloat/multilingual-e5-small) — chosen
  embedding model card.
