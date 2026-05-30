//! # openorchestra-planner
//!
//! Intent classification and DAG plan generation for OpenOrchestra.
//!
//! Phase 1 ships [`TemplatePlanner`], which routes through a fixed set
//! of plan templates keyed by [`Intent`]. The intent classifier today
//! is a [`KeywordClassifier`] using simple substring matching;
//! embedding-based and LLM-based classifiers are planned for later
//! phases.
//!
//! Plans produced here always pass
//! [`Plan::validate`](openorchestra_core::planner::Plan::validate), so
//! the executor can trust the structural invariants without
//! re-checking.
//!
//! ## Operation names
//!
//! Plan steps reference operations by stable string identifiers
//! exported as module constants ([`OP_LLM_COMPLETE`],
//! [`OP_LOAD_INPUT`], ...). The executor matches on these names; the
//! planner emits them. Centralizing the strings here prevents typos
//! from drifting the contract.

#![warn(missing_docs)]
#![warn(clippy::all)]
#![warn(clippy::pedantic)]
#![warn(clippy::nursery)]
#![allow(clippy::module_name_repetitions)]
#![allow(clippy::missing_errors_doc)]
#![cfg_attr(not(test), warn(clippy::unwrap_used))]
#![cfg_attr(not(test), warn(clippy::expect_used))]

pub mod embedding;
pub mod intent;
pub mod template;

pub use embedding::{
    default_exemplars, Embedder, EmbeddingClassifier, EmbeddingClassifierBuilder,
    HashingNgramEmbedder,
};
#[cfg(feature = "embedding-classifier")]
pub use embedding::{CandleBertEmbedder, DEFAULT_MODEL_ID};
pub use intent::{Intent, IntentClassifier, KeywordClassifier};
pub use template::{TemplatePlanner, OP_LLM_COMPLETE, OP_LOAD_INPUT};
