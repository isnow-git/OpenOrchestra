//! The [`Retriever`] trait — contract for retrieval-augmented generation.
//!
//! Detailed implementation comes in phase 2. This module currently defines
//! the minimal types and trait shape so other crates can compile against it.

use crate::Result;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

/// A retrieved passage that may be injected into the prompt context.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Passage {
    /// Stable identifier of the source document this chunk came from.
    pub document_id: String,
    /// The chunk text itself.
    pub text: String,
    /// Retrieval score (higher = more relevant). Scale is implementation-defined.
    pub score: f32,
}

/// A retrieval query.
#[derive(Debug, Clone)]
pub struct RetrievalQuery {
    /// The natural-language query.
    pub text: String,
    /// Maximum number of passages to return.
    pub top_k: usize,
}

/// Contract for any retrieval implementation (hybrid, dense-only, BM25-only…).
#[async_trait]
pub trait Retriever: Send + Sync {
    /// Search the underlying corpus and return the top passages.
    async fn search(&self, query: RetrievalQuery) -> Result<Vec<Passage>>;
}
