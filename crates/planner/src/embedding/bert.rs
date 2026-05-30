//! Candle-backed BERT embedder (feature `embedding-classifier`).
//!
//! Loads [`bge-small-en-v1.5`](https://huggingface.co/BAAI/bge-small-en-v1.5)
//! from the `HuggingFace` Hub on first construction, caches the weights
//! under the standard `~/.cache/huggingface/` location (via the
//! `hf-hub` crate), and runs a CPU-only BERT forward pass through
//! [`candle-transformers`](https://github.com/huggingface/candle).
//!
//! The embedder produces a 384-dim vector per input by **CLS-pooling**
//! (taking the hidden state of the `[CLS]` sentinel token) and then
//! L2-normalizing the result. CLS pooling is what the
//! `bge-small-en-v1.5` model card recommends; mean pooling is left as
//! a possible follow-up if the bench corpus surfaces a regression
//! that points to it.
//!
//! # Determinism
//!
//! The forward pass is deterministic for a given (model weights,
//! tokenizer, input) triple on CPU. Embedding the same prompt twice
//! within a single process yields byte-identical floats.
//!
//! # Cost
//!
//! - **First construction**: downloads `config.json`, `tokenizer.json`,
//!   and `model.safetensors` (~33 MB total). Subsequent constructions
//!   read from the on-disk cache and are sub-second.
//! - **Per-prompt forward**: dominated by the BERT matmul; ~5–20 ms
//!   on a modern x86 CPU for typical (< 64-token) prompts. Above the
//!   ADR-0009 p50 ≤ 5 ms ceiling for very short prompts on slow
//!   hardware; tune by caching embeddings of frequent exemplars or by
//!   moving the classifier off the hot path.

use anyhow::{anyhow, bail, Context, Result};
use candle_core::{Device, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::bert::{BertModel, Config, DTYPE};
use hf_hub::{api::sync::Api, Repo, RepoType};
use tokenizers::{Tokenizer, TruncationParams};

use super::Embedder;

/// `HuggingFace` repository ID of the default model used by
/// [`CandleBertEmbedder::default_model`]. Pinned in ADR-0010 *Decision*.
pub const DEFAULT_MODEL_ID: &str = "BAAI/bge-small-en-v1.5";

/// Default upper bound on the number of tokens fed to BERT. Longer
/// inputs are truncated; shorter inputs are padded inside the
/// tokenizer. 256 tokens covers the prompts the bench corpus throws at
/// the classifier today with significant headroom.
const DEFAULT_MAX_TOKENS: usize = 256;

/// BERT-based [`Embedder`] running locally on CPU through `candle`.
///
/// Build with [`CandleBertEmbedder::default_model`] for the default
/// model (`bge-small-en-v1.5`), or with [`CandleBertEmbedder::from_hf_hub`]
/// to load a different repository.
pub struct CandleBertEmbedder {
    model: BertModel,
    tokenizer: Tokenizer,
    device: Device,
    dim: usize,
}

impl std::fmt::Debug for CandleBertEmbedder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The `model` and `tokenizer` fields are deliberately omitted:
        // they are large, opaque, and useless in logs. The
        // user-visible information is the embedding dimension and the
        // backing device.
        f.debug_struct("CandleBertEmbedder")
            .field("dim", &self.dim)
            .field("device", &format_args!("{:?}", self.device))
            .finish_non_exhaustive()
    }
}

impl CandleBertEmbedder {
    /// Construct the embedder using the default model
    /// ([`DEFAULT_MODEL_ID`]). Downloads weights on first run; caches
    /// them under the standard `HuggingFace` cache directory.
    pub fn default_model() -> Result<Self> {
        Self::from_hf_hub(DEFAULT_MODEL_ID)
    }

    /// Construct the embedder from an arbitrary `HuggingFace` repository
    /// ID (e.g. `"BAAI/bge-small-en-v1.5"`). Expects the repo to
    /// contain `config.json`, `tokenizer.json`, and either
    /// `model.safetensors` (preferred) or `pytorch_model.bin`.
    pub fn from_hf_hub(model_id: &str) -> Result<Self> {
        let api = Api::new().context("initializing HuggingFace Hub client")?;
        let repo = api.repo(Repo::new(model_id.to_owned(), RepoType::Model));
        let config_path = repo
            .get("config.json")
            .with_context(|| format!("downloading config.json for {model_id}"))?;
        let tokenizer_path = repo
            .get("tokenizer.json")
            .with_context(|| format!("downloading tokenizer.json for {model_id}"))?;
        let weights_path = repo
            .get("model.safetensors")
            .with_context(|| format!("downloading model.safetensors for {model_id}"))?;
        Self::from_paths(&config_path, &tokenizer_path, &weights_path)
    }

    /// Construct the embedder from already-downloaded files. Used by
    /// tests and by callers managing their own caching strategy.
    pub fn from_paths(
        config_path: &std::path::Path,
        tokenizer_path: &std::path::Path,
        weights_path: &std::path::Path,
    ) -> Result<Self> {
        let config_raw = std::fs::read(config_path)
            .with_context(|| format!("reading {}", config_path.display()))?;
        let config: Config = serde_json::from_slice(&config_raw)
            .with_context(|| format!("parsing BERT config at {}", config_path.display()))?;

        let mut tokenizer = Tokenizer::from_file(tokenizer_path)
            .map_err(|e| anyhow!("loading tokenizer from {}: {e}", tokenizer_path.display()))?;
        // Disable padding: we embed one prompt at a time, so padding
        // to a fixed length would waste 90+ % of the BERT forward
        // pass on the bench corpus (short prompts).
        let _ = tokenizer.with_padding(None);
        tokenizer
            .with_truncation(Some(TruncationParams {
                max_length: DEFAULT_MAX_TOKENS,
                ..Default::default()
            }))
            .map_err(|e| anyhow!("configuring tokenizer truncation: {e}"))?;

        let device = Device::Cpu;
        // Read the whole file rather than mmap it: the safe
        // `from_buffered_safetensors` ctor is enough for the ~33 MB
        // weight file we ship today, and avoids the workspace-wide
        // `unsafe_code = forbid` lint that `from_mmaped_safetensors`
        // would trip.
        let weights = std::fs::read(weights_path)
            .with_context(|| format!("reading safetensors at {}", weights_path.display()))?;
        let vb =
            VarBuilder::from_buffered_safetensors(weights, DTYPE, &device).with_context(|| {
                format!("deserializing safetensors from {}", weights_path.display())
            })?;
        let model = BertModel::load(vb, &config).context("instantiating BertModel")?;
        let dim = config.hidden_size;
        Ok(Self {
            model,
            tokenizer,
            device,
            dim,
        })
    }

    /// Run BERT on a single input string and return the CLS-pooled,
    /// L2-normalized hidden state as a `Vec<f32>` of length
    /// [`Embedder::dim`]. The error path bubbles up tokenizer/model
    /// failures with context; callers that need an infallible
    /// [`Embedder`] handle errors in [`Embedder::embed`] by returning a
    /// zero vector (treated as "unembeddable" by the classifier).
    fn embed_fallible(&self, text: &str) -> Result<Vec<f32>> {
        if text.is_empty() {
            bail!("empty input");
        }
        let encoding = self
            .tokenizer
            .encode(text, true)
            .map_err(|e| anyhow!("tokenizing prompt of length {}: {e}", text.len()))?;

        let token_ids = encoding.get_ids();
        let attention_mask = encoding.get_attention_mask();

        let input_ids = Tensor::new(token_ids, &self.device)?.unsqueeze(0)?;
        let token_type_ids = input_ids.zeros_like()?;
        let attn_mask_tensor = Tensor::new(attention_mask, &self.device)?.unsqueeze(0)?;

        // Forward pass. Shape: (batch=1, seq_len, hidden_size).
        let embeddings = self
            .model
            .forward(&input_ids, &token_type_ids, Some(&attn_mask_tensor))
            .context("BertModel::forward")?;

        // CLS pooling: take the hidden state at the first token (the
        // [CLS] sentinel). bge-small-en-v1.5 is trained for CLS
        // pooling — using mean pooling here hurts retrieval scores.
        let cls = embeddings.narrow(1, 0, 1)?.squeeze(1)?;

        // L2-normalize.
        let norm = cls.sqr()?.sum_keepdim(1)?.sqrt()?;
        let normalized = cls.broadcast_div(&norm)?;

        let flat: Vec<f32> = normalized.squeeze(0)?.to_vec1()?;
        if flat.len() != self.dim {
            bail!(
                "BERT output dim {} did not match expected dim {}",
                flat.len(),
                self.dim
            );
        }
        Ok(flat)
    }
}

impl Embedder for CandleBertEmbedder {
    fn dim(&self) -> usize {
        self.dim
    }

    fn embed(&self, text: &str) -> Vec<f32> {
        match self.embed_fallible(text) {
            Ok(v) => v,
            Err(err) => {
                tracing::warn!(error = %err, prompt_len = text.len(), "BERT embed failed; returning zero vector");
                vec![0.0; self.dim]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Integration test: downloads the default model from
    /// `HuggingFace` Hub, embeds two prompts, and asserts that
    /// summarize-like prompts are closer to each other than to an
    /// unrelated prompt.
    ///
    /// Marked `#[ignore]` because it touches the network and pulls
    /// ~33 MB on first run. Invoke explicitly with:
    ///
    /// ```text
    /// cargo test -p openorchestra-planner --features embedding-classifier \
    ///     -- --ignored bert_embedder_roundtrip
    /// ```
    #[test]
    #[ignore = "downloads ~33 MB of model weights on first run"]
    fn bert_embedder_roundtrip() {
        use crate::embedding::cosine_similarity;

        let e = CandleBertEmbedder::default_model().expect("model load");
        assert_eq!(e.dim(), 384, "bge-small-en-v1.5 is 384-dim");

        let a = e.embed("Summarize this article in two sentences.");
        let b = e.embed("Give me a short summary of the document.");
        let c = e.embed("What is the capital of Belgium?");

        let related = cosine_similarity(&a, &b);
        let unrelated = cosine_similarity(&a, &c);
        assert!(
            related > unrelated,
            "related={related} should exceed unrelated={unrelated}",
        );
    }
}
