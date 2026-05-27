//! Hashing n-gram embedder.
//!
//! Deterministic, no-ML baseline implementation of [`Embedder`].
//! Splits the input into character n-grams (default `n = 3`),
//! lower-cased and surrounded by space padding so leading and trailing
//! letters still contribute n-grams. Each n-gram is hashed with FNV-1a
//! and accumulated into a fixed-dimension count vector.
//!
//! Why ship this if [ADR-0010](https://github.com/isnow-git/openorchestra/blob/main/docs/adr/0010-embedding-based-intent-classifier.md)
//! locks in `bge-small-en-v1.5` via `candle`?
//!
//! 1. **The architectural seam needs an embedder *now*.** The
//!    [`EmbeddingClassifier`](super::EmbeddingClassifier) is generic
//!    over [`Embedder`]; without a concrete implementation it is
//!    untestable and unbenchable.
//! 2. **`candle` + `tokenizers` + `hf-hub` is heavy.** Pulling them in
//!    is a discrete change tracked in a follow-up issue (see ADR-0010
//!    *Follow-up actions*); shipping it inside the same PR conflates
//!    "wire embedding classifier" with "wire BERT runtime."
//! 3. **The n-gram baseline already moves the bench accuracy needle.**
//!    Substring matches on `"summary"` miss `"summaries"`, fail on
//!    diacritic-stripped `"resume"` for the summarize intent, and miss
//!    paraphrases like *"give me the gist"*. Hashed trigrams overlap
//!    enough to catch most of those without an ML dependency.
//!
//! When the candle BERT embedder lands behind the `embedding-classifier`
//! feature, callers swap it in with a one-line constructor change; the
//! [`EmbeddingClassifier`](super::EmbeddingClassifier) and the
//! exemplars stay unchanged.

use super::Embedder;

/// Default character n-gram size. Trigrams are short enough to fire on
/// short prompts (e.g. `"tl;dr"`) and long enough to discriminate
/// between common short words.
const DEFAULT_N: usize = 3;

/// Default output dimension. 256 buckets is enough for the
/// small-vocabulary intent classification we do today; larger corpora
/// would push this up to reduce hash collisions.
const DEFAULT_DIM: usize = 256;

/// FNV-1a 32-bit offset basis.
const FNV_OFFSET: u32 = 0x811c_9dc5;
/// FNV-1a 32-bit prime.
const FNV_PRIME: u32 = 0x0100_0193;

/// Deterministic FNV-1a hash of a byte slice. Inlined to avoid pulling
/// a hashing crate just for this single use site.
const fn fnv1a(bytes: &[u8]) -> u32 {
    let mut h = FNV_OFFSET;
    let mut i = 0;
    while i < bytes.len() {
        h ^= bytes[i] as u32;
        h = h.wrapping_mul(FNV_PRIME);
        i += 1;
    }
    h
}

/// Hashing character n-gram embedder.
///
/// See the module docs for the algorithm.
///
/// Build one with [`Self::new`] (sensible defaults) or
/// [`Self::with_dim`] / [`Self::with_n`] for tuning.
///
/// # Determinism
///
/// The output is byte-identical across processes on the same Rust
/// version: FNV-1a has no randomized seed (unlike `std::hash`), and
/// the n-gram iteration order is stable. This is required for the
/// bench harness's reproducibility criterion (ADR-0009).
#[derive(Debug, Clone, Copy)]
pub struct HashingNgramEmbedder {
    n: usize,
    dim: usize,
}

impl Default for HashingNgramEmbedder {
    fn default() -> Self {
        Self::new()
    }
}

impl HashingNgramEmbedder {
    /// Default embedder: trigrams, 256 buckets.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            n: DEFAULT_N,
            dim: DEFAULT_DIM,
        }
    }

    /// Override the output dimension. Larger values reduce hash
    /// collisions at the cost of memory; the cosine similarity cost
    /// scales linearly with this.
    #[must_use]
    pub const fn with_dim(mut self, dim: usize) -> Self {
        self.dim = dim;
        self
    }

    /// Override the n-gram size.
    #[must_use]
    pub const fn with_n(mut self, n: usize) -> Self {
        self.n = n;
        self
    }
}

impl Embedder for HashingNgramEmbedder {
    fn dim(&self) -> usize {
        self.dim
    }

    fn embed(&self, text: &str) -> Vec<f32> {
        let mut v = vec![0.0_f32; self.dim];
        if text.is_empty() || self.n == 0 || self.dim == 0 {
            return v;
        }

        // Lower-case + space-pad so leading/trailing chars still
        // contribute n-grams. We work in `char` units, not bytes, so
        // multi-byte UTF-8 (French accents) is one position, not
        // several.
        let lowered = text.to_lowercase();
        let pad = self.n - 1;
        let mut padded: Vec<char> = Vec::with_capacity(lowered.chars().count() + 2 * pad);
        padded.resize(pad, ' ');
        padded.extend(lowered.chars());
        padded.resize(padded.len() + pad, ' ');

        if padded.len() < self.n {
            return v;
        }
        let mut buf = String::with_capacity(self.n * 4);
        for window in padded.windows(self.n) {
            buf.clear();
            for c in window {
                buf.push(*c);
            }
            let h = fnv1a(buf.as_bytes());
            let idx = (h as usize) % self.dim;
            v[idx] += 1.0;
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embedding::{cosine_similarity, l2_normalize};

    #[test]
    fn default_dim_is_256() {
        assert_eq!(HashingNgramEmbedder::new().dim(), 256);
    }

    #[test]
    fn empty_input_returns_zero_vector() {
        let e = HashingNgramEmbedder::new();
        assert!(e.embed("").iter().all(|x| *x == 0.0));
    }

    #[test]
    fn identical_inputs_yield_identical_embeddings() {
        let e = HashingNgramEmbedder::new();
        assert_eq!(e.embed("hello world"), e.embed("hello world"));
    }

    #[test]
    fn case_does_not_change_embedding() {
        let e = HashingNgramEmbedder::new();
        assert_eq!(e.embed("Summarize"), e.embed("summarize"));
    }

    #[test]
    fn related_terms_have_higher_similarity_than_unrelated() {
        let e = HashingNgramEmbedder::new();
        let mut a = e.embed("summarize");
        let mut b = e.embed("summary");
        let mut c = e.embed("translate to German");
        l2_normalize(&mut a);
        l2_normalize(&mut b);
        l2_normalize(&mut c);
        let related = cosine_similarity(&a, &b);
        let unrelated = cosine_similarity(&a, &c);
        assert!(
            related > unrelated,
            "expected sim(summarize, summary)={related} > sim(summarize, translate…)={unrelated}",
        );
    }

    #[test]
    fn french_diacritics_treated_as_single_chars() {
        // The lower-cased "résume" and "resume" should share n-grams
        // (notably "sum", "ume") so their similarity is materially
        // above zero. We don't equate them — that would be a strong
        // claim about diacritic handling — only that they share signal.
        let e = HashingNgramEmbedder::new();
        let mut a = e.embed("Résume ce texte");
        let mut b = e.embed("Resume this text");
        l2_normalize(&mut a);
        l2_normalize(&mut b);
        assert!(
            cosine_similarity(&a, &b) > 0.1,
            "expected non-trivial similarity between French and English summarize prompts",
        );
    }

    #[test]
    fn shorter_than_n_still_produces_nonzero() {
        // Padding adds (n-1) spaces on each side, so even a single
        // character produces at least one trigram via the padding.
        let e = HashingNgramEmbedder::new();
        let v = e.embed("a");
        assert!(v.iter().any(|x| *x > 0.0));
    }

    #[test]
    fn dim_override_takes_effect() {
        let e = HashingNgramEmbedder::new().with_dim(64);
        assert_eq!(e.embed("hello").len(), 64);
    }

    #[test]
    fn n_override_takes_effect() {
        let e1 = HashingNgramEmbedder::new().with_n(2);
        let e2 = HashingNgramEmbedder::new().with_n(4);
        // Different n produces different feature sets and thus
        // different vectors (overwhelmingly so given the hashing).
        assert_ne!(e1.embed("benchmark"), e2.embed("benchmark"));
    }
}
