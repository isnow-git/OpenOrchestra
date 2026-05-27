//! Embedding-based intent classifier.
//!
//! Implements the design locked in
//! [ADR-0010](https://github.com/isnow-git/openorchestra/blob/main/docs/adr/0010-embedding-based-intent-classifier.md):
//!
//! 1. Each registered intent has a small set of **exemplar prompts**.
//! 2. At construction time, the configured [`Embedder`] turns every
//!    exemplar into a unit-length vector. The arithmetic mean of those
//!    vectors (renormalized to unit length) is the intent's
//!    **centroid**.
//! 3. To classify a new prompt, embed it, compute cosine similarity
//!    against every centroid, and return the highest-scoring intent
//!    whose similarity clears the configured **threshold**. Otherwise
//!    [`Intent::Unknown`].
//!
//! The classifier is generic over the [`Embedder`] trait so callers can
//! plug in either the no-ML baseline shipped here
//! ([`HashingNgramEmbedder`]) or a heavyweight BERT embedder behind the
//! `embedding-classifier` feature flag (follow-up issue — see ADR-0010
//! *Follow-up actions*).

use crate::intent::{Intent, IntentClassifier};

#[cfg(feature = "embedding-classifier")]
pub mod bert;
mod exemplars;
mod ngram;

#[cfg(feature = "embedding-classifier")]
pub use bert::{CandleBertEmbedder, DEFAULT_MODEL_ID};
pub use exemplars::default_exemplars;
pub use ngram::HashingNgramEmbedder;

/// Sentinel cosine similarity returned when an input cannot be embedded
/// (empty string, zero norm). Below every reasonable threshold, so the
/// classifier falls through to [`Intent::Unknown`].
const NO_SIMILARITY: f32 = f32::NEG_INFINITY;

/// Abstract embedder: takes a text and produces a fixed-dimension vector.
///
/// Implementations must be deterministic — the same input always yields
/// the same vector — and should return vectors of the same dimension
/// across calls.
///
/// Synchronous on purpose: the classifier sits on the hot path before
/// any LLM call (see ADR-0008 Tier 1 routing). Embedders that need to
/// do I/O (e.g. RPC) should wrap themselves in an async adapter rather
/// than make the trait async.
pub trait Embedder: Send + Sync {
    /// Embedding dimension. Used to allocate centroid buffers up front
    /// and to assert dimensional consistency across exemplars.
    fn dim(&self) -> usize;

    /// Embed `text`. Returned vector length must equal [`Self::dim`].
    /// Implementations are free to return a zero vector if `text` is
    /// empty — the classifier handles that case explicitly.
    fn embed(&self, text: &str) -> Vec<f32>;
}

/// L2-normalize a vector in place.
///
/// Vectors with zero norm are left untouched; the classifier treats
/// them as "unembeddable" via the [`NO_SIMILARITY`] sentinel.
pub(crate) fn l2_normalize(v: &mut [f32]) {
    let norm: f32 = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        for x in v.iter_mut() {
            *x /= norm;
        }
    }
}

/// Cosine similarity between two equally sized vectors.
///
/// Returns [`NO_SIMILARITY`] if either vector is zero-norm or if the
/// dimensions disagree (defensive — the classifier guarantees matching
/// dimensions at construction time, but stay safe).
pub(crate) fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return NO_SIMILARITY;
    }
    let mut dot = 0.0_f32;
    let mut na = 0.0_f32;
    let mut nb = 0.0_f32;
    for (x, y) in a.iter().zip(b.iter()) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    if na < f32::EPSILON || nb < f32::EPSILON {
        return NO_SIMILARITY;
    }
    dot / (na.sqrt() * nb.sqrt())
}

/// A registered intent: its label and the centroid of its exemplar
/// embeddings.
#[derive(Debug, Clone)]
struct IntentCentroid {
    intent: Intent,
    /// L2-normalized centroid vector. Same dimension as the embedder.
    centroid: Vec<f32>,
}

/// Embedding-based [`IntentClassifier`].
///
/// See the module docs for the algorithm. Build one with
/// [`EmbeddingClassifier::builder`] and add intents with
/// [`EmbeddingClassifierBuilder::with_intent`].
pub struct EmbeddingClassifier<E: Embedder> {
    embedder: E,
    centroids: Vec<IntentCentroid>,
    threshold: f32,
}

impl<E: Embedder> std::fmt::Debug for EmbeddingClassifier<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EmbeddingClassifier")
            .field("dim", &self.embedder.dim())
            .field(
                "intents",
                &self
                    .centroids
                    .iter()
                    .map(|c| c.intent.as_str())
                    .collect::<Vec<_>>(),
            )
            .field("threshold", &self.threshold)
            .finish()
    }
}

impl<E: Embedder> EmbeddingClassifier<E> {
    /// Default similarity threshold. Tuned empirically on the Phase
    /// 1.5 bench corpus for the [`HashingNgramEmbedder`]; callers
    /// using a different embedder (e.g. BERT) should tune their own.
    pub const DEFAULT_THRESHOLD: f32 = 0.45;

    /// Start a builder. Use this together with
    /// [`EmbeddingClassifierBuilder::with_intent`] to register intents
    /// from their exemplars, then call
    /// [`EmbeddingClassifierBuilder::build`].
    #[must_use]
    #[allow(clippy::missing_const_for_fn)] // generic; `Vec::new()` is not const-generic-friendly
    pub fn builder(embedder: E) -> EmbeddingClassifierBuilder<E> {
        EmbeddingClassifierBuilder {
            embedder,
            centroids: Vec::new(),
            threshold: Self::DEFAULT_THRESHOLD,
        }
    }

    /// Build a classifier preloaded with the built-in exemplars from
    /// [`default_exemplars`]. Convenience for the common case.
    pub fn with_default_exemplars(embedder: E) -> Self {
        let mut builder = Self::builder(embedder);
        for (intent, exemplars) in default_exemplars() {
            builder = builder.with_intent(*intent, exemplars);
        }
        builder.build()
    }

    /// Configured threshold below which a prompt falls back to
    /// [`Intent::Unknown`].
    #[must_use]
    pub const fn threshold(&self) -> f32 {
        self.threshold
    }

    /// Score a prompt against every registered intent and return the
    /// pair `(picked_intent, similarity)`. Useful for offline
    /// threshold tuning and for the bench harness to inspect borderline
    /// cases. The decision rule is: return the highest-scoring intent
    /// whose similarity clears [`Self::threshold`], otherwise
    /// `(Intent::Unknown, top_similarity)`.
    pub fn score(&self, prompt: &str) -> (Intent, f32) {
        if self.centroids.is_empty() {
            return (Intent::Unknown, NO_SIMILARITY);
        }
        let mut q = self.embedder.embed(prompt);
        if q.len() != self.embedder.dim() {
            return (Intent::Unknown, NO_SIMILARITY);
        }
        l2_normalize(&mut q);

        let mut best: (Intent, f32) = (Intent::Unknown, NO_SIMILARITY);
        for c in &self.centroids {
            let sim = cosine_similarity(&q, &c.centroid);
            if sim > best.1 {
                best = (c.intent, sim);
            }
        }
        if best.1 >= self.threshold {
            best
        } else {
            (Intent::Unknown, best.1)
        }
    }
}

impl<E: Embedder> IntentClassifier for EmbeddingClassifier<E> {
    fn classify(&self, prompt: &str) -> Intent {
        self.score(prompt).0
    }
}

/// Builder for [`EmbeddingClassifier`].
pub struct EmbeddingClassifierBuilder<E: Embedder> {
    embedder: E,
    centroids: Vec<IntentCentroid>,
    threshold: f32,
}

impl<E: Embedder> EmbeddingClassifierBuilder<E> {
    /// Register an intent with its exemplar prompts. Exemplars that
    /// embed to zero are skipped (they would otherwise drag the
    /// centroid toward zero norm). If *all* exemplars for an intent
    /// embed to zero, the intent is dropped entirely.
    #[must_use]
    pub fn with_intent(mut self, intent: Intent, exemplars: &[&str]) -> Self {
        let dim = self.embedder.dim();
        let mut sum = vec![0.0_f32; dim];
        let mut count = 0_u32;
        for ex in exemplars {
            let mut v = self.embedder.embed(ex);
            if v.len() != dim {
                continue;
            }
            l2_normalize(&mut v);
            // Skip exemplars that ended up zero-norm after embedding.
            if v.iter().all(|x| x.abs() < f32::EPSILON) {
                continue;
            }
            for (s, x) in sum.iter_mut().zip(v.iter()) {
                *s += *x;
            }
            count += 1;
        }
        if count == 0 {
            return self;
        }
        // Average then renormalize — keeps the centroid on the unit
        // sphere so cosine similarity is comparable across intents.
        #[allow(clippy::cast_precision_loss)] // exemplar counts are small (≤ thousands)
        let inv = 1.0_f32 / count as f32;
        for s in &mut sum {
            *s *= inv;
        }
        l2_normalize(&mut sum);
        self.centroids.push(IntentCentroid {
            intent,
            centroid: sum,
        });
        self
    }

    /// Override the similarity threshold. Default is
    /// [`EmbeddingClassifier::DEFAULT_THRESHOLD`].
    #[must_use]
    pub const fn with_threshold(mut self, threshold: f32) -> Self {
        self.threshold = threshold;
        self
    }

    /// Consume the builder and produce the classifier.
    #[must_use]
    pub fn build(self) -> EmbeddingClassifier<E> {
        EmbeddingClassifier {
            embedder: self.embedder,
            centroids: self.centroids,
            threshold: self.threshold,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l2_normalize_unit_length() {
        let mut v = vec![3.0_f32, 4.0];
        l2_normalize(&mut v);
        let norm: f32 = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-6);
    }

    #[test]
    fn l2_normalize_zero_vector_is_unchanged() {
        let mut v = vec![0.0_f32; 4];
        l2_normalize(&mut v);
        assert_eq!(v, vec![0.0; 4]);
    }

    #[test]
    fn cosine_similarity_orthogonal_is_zero() {
        let a = [1.0_f32, 0.0];
        let b = [0.0_f32, 1.0];
        assert!(cosine_similarity(&a, &b).abs() < 1e-6);
    }

    #[test]
    fn cosine_similarity_identical_is_one() {
        let a = [1.0_f32, 2.0, 3.0];
        assert!((cosine_similarity(&a, &a) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn cosine_similarity_dim_mismatch_returns_sentinel() {
        // Sentinel is f32::NEG_INFINITY — use is_infinite() to dodge
        // the clippy float-comparison lint on direct equality.
        let s = cosine_similarity(&[1.0], &[1.0, 2.0]);
        assert!(s.is_infinite() && s.is_sign_negative());
    }

    /// Trivial 2-D embedder for unit tests: maps each character class
    /// to one of two axes so we can verify the classifier wires the
    /// math correctly without depending on n-gram heuristics.
    struct TwoAxis;

    impl Embedder for TwoAxis {
        fn dim(&self) -> usize {
            2
        }
        fn embed(&self, text: &str) -> Vec<f32> {
            let mut v = vec![0.0_f32; 2];
            for c in text.chars() {
                if c.is_ascii_digit() {
                    v[0] += 1.0;
                } else if c.is_ascii_alphabetic() {
                    v[1] += 1.0;
                }
            }
            v
        }
    }

    #[test]
    fn empty_classifier_returns_unknown() {
        let clf = EmbeddingClassifier::builder(TwoAxis).build();
        assert_eq!(clf.classify("anything"), Intent::Unknown);
    }

    #[test]
    fn classifier_routes_to_intent_above_threshold() {
        let clf = EmbeddingClassifier::builder(TwoAxis)
            .with_intent(Intent::Summarize, &["letters only abc"])
            .with_threshold(0.5)
            .build();
        // Pure-alpha input lines up with the centroid; similarity = 1.
        assert_eq!(clf.classify("hello world"), Intent::Summarize);
    }

    #[test]
    fn classifier_falls_back_to_unknown_below_threshold() {
        // Centroid is the "alpha" axis; a pure-digit prompt is
        // orthogonal (similarity 0) — should fall through.
        let clf = EmbeddingClassifier::builder(TwoAxis)
            .with_intent(Intent::Summarize, &["abc"])
            .with_threshold(0.5)
            .build();
        assert_eq!(clf.classify("12345"), Intent::Unknown);
    }

    #[test]
    fn classifier_picks_highest_scoring_intent() {
        // The Intent enum has only two variants today (Summarize,
        // Unknown), and Unknown is the sentinel — not a registered
        // intent. So "pick the highest scorer among registered
        // intents" reduces, on this two-variant world, to "Summarize
        // wins when it clears the threshold." Verify the wiring:
        // alpha input matches the alpha centroid with similarity 1.0.
        let clf = EmbeddingClassifier::builder(TwoAxis)
            .with_intent(Intent::Summarize, &["abcdef"])
            .with_threshold(0.5)
            .build();
        assert_eq!(clf.classify("hello"), Intent::Summarize);
    }

    #[test]
    fn score_exposes_similarity_for_tuning() {
        let clf = EmbeddingClassifier::builder(TwoAxis)
            .with_intent(Intent::Summarize, &["abc"])
            .with_threshold(0.5)
            .build();
        let (intent, sim) = clf.score("xyz");
        assert_eq!(intent, Intent::Summarize);
        assert!((sim - 1.0).abs() < 1e-6);
    }

    #[test]
    fn unembeddable_prompt_falls_back_to_unknown() {
        // Empty input → zero vector → normalizing yields a zero
        // vector → cosine returns NO_SIMILARITY → classifier returns
        // Unknown.
        let clf = EmbeddingClassifier::builder(TwoAxis)
            .with_intent(Intent::Summarize, &["abc"])
            .build();
        assert_eq!(clf.classify(""), Intent::Unknown);
    }

    #[test]
    fn intent_with_all_zero_exemplars_is_dropped() {
        // The embedder produces zero for inputs without alpha/digit,
        // so all-punctuation exemplars produce zero centroids — the
        // builder must skip the intent rather than register a
        // degenerate centroid.
        let clf = EmbeddingClassifier::builder(TwoAxis)
            .with_intent(Intent::Summarize, &["!!!", "???"])
            .build();
        assert_eq!(clf.classify("anything"), Intent::Unknown);
    }

    #[test]
    fn debug_format_includes_intents_and_threshold() {
        let clf = EmbeddingClassifier::builder(TwoAxis)
            .with_intent(Intent::Summarize, &["abc"])
            .with_threshold(0.42)
            .build();
        let s = format!("{clf:?}");
        assert!(s.contains("summarize"));
        assert!(s.contains("0.42"));
    }
}
