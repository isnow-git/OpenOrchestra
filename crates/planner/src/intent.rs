//! Intent classification: prompt → [`Intent`].
//!
//! The classifier is intentionally small and rule-based in Phase 1.
//! `Intent::Summarize` is the only intent the project routes today;
//! every other prompt resolves to [`Intent::Unknown`] and the
//! [`TemplatePlanner`](crate::TemplatePlanner) falls back to a
//! generic single-step LLM call.
//!
//! Future phases will replace the keyword classifier with:
//! - **embedding similarity** against a curated set of intent
//!   exemplars (Phase 2, via `candle`);
//! - **LLM fallback** for ambiguous prompts (Phase 3);
//! - **learned classifier** fine-tuned on real traffic (Phase 4).
//!
//! The [`IntentClassifier`] trait stays as the seam between these
//! implementations and the rest of the planner.

use serde::{Deserialize, Serialize};

/// A classified intent for a single user prompt.
///
/// `Intent` is intentionally a closed enum in Phase 1 — adding a new
/// case is a breaking change that forces every classifier and every
/// plan template to be updated together. When the intent space grows
/// beyond what a closed enum can express, this becomes a typed
/// `IntentKind` plus a free-form descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Intent {
    /// Produce a shorter version of the input text.
    Summarize,
    /// The classifier did not recognize a specific intent; fall back
    /// to a generic completion.
    Unknown,
}

impl Intent {
    /// Stable string label for logs, metrics, and the cost ledger.
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Summarize => "summarize",
            Self::Unknown => "unknown",
        }
    }
}

impl std::fmt::Display for Intent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Contract for any intent classifier.
///
/// Synchronous on purpose: the classifier sits on the hot path before
/// any LLM call, and a fast deterministic decision is the whole point
/// of Tier 1 routing (see [ADR-0008]). Async classifiers (embedding
/// model lookups, network calls) can wrap a synchronous classifier
/// behind an async adapter when they ship.
///
/// [ADR-0008]: https://github.com/isnow-git/openorchestra/blob/main/docs/adr/0008-two-tier-tool-invocation.md
pub trait IntentClassifier: Send + Sync {
    /// Map a raw user prompt to an [`Intent`].
    fn classify(&self, prompt: &str) -> Intent;
}

/// Keyword-substring classifier — the default Phase 1 implementation.
///
/// Matches case-insensitively against an internal list of triggers
/// per intent. Fast, deterministic, transparent. Easy to extend with
/// more intents, easy to outgrow once the keyword set fragments.
#[derive(Debug, Clone, Default)]
pub struct KeywordClassifier {
    _private: (),
}

impl KeywordClassifier {
    /// Build a new keyword classifier with the default trigger list.
    #[must_use]
    pub const fn new() -> Self {
        Self { _private: () }
    }
}

/// Triggers for [`Intent::Summarize`]. Lower-case, no leading/trailing
/// whitespace. Substring match against the lower-cased prompt.
const SUMMARIZE_TRIGGERS: &[&str] = &[
    "summarize",
    "summarise",
    "summary",
    "résume",
    "résumé",
    "resume",
    "tl;dr",
    "tldr",
    "in short",
    "en bref",
];

impl IntentClassifier for KeywordClassifier {
    fn classify(&self, prompt: &str) -> Intent {
        let lower = prompt.to_lowercase();
        if SUMMARIZE_TRIGGERS.iter().any(|t| lower.contains(t)) {
            Intent::Summarize
        } else {
            Intent::Unknown
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intent_display_matches_as_str() {
        assert_eq!(Intent::Summarize.to_string(), "summarize");
        assert_eq!(Intent::Unknown.to_string(), "unknown");
    }

    #[test]
    fn intent_serde_uses_lowercase() {
        let json = serde_json::to_string(&Intent::Summarize).unwrap();
        assert_eq!(json, "\"summarize\"");
        let back: Intent = serde_json::from_str(&json).unwrap();
        assert_eq!(back, Intent::Summarize);
    }

    #[test]
    fn keyword_classifier_matches_english_triggers() {
        let c = KeywordClassifier::new();
        for prompt in [
            "Please summarize the following text.",
            "TL;DR of the article below.",
            "Give me a SUMMARY of the meeting.",
            "In short, what did we decide?",
        ] {
            assert_eq!(c.classify(prompt), Intent::Summarize, "prompt: {prompt}");
        }
    }

    #[test]
    fn keyword_classifier_matches_french_triggers() {
        let c = KeywordClassifier::new();
        for prompt in [
            "Résume-moi ce document.",
            "Un résumé en deux phrases.",
            "En bref, quel est l'objectif ?",
        ] {
            assert_eq!(c.classify(prompt), Intent::Summarize, "prompt: {prompt}");
        }
    }

    #[test]
    fn keyword_classifier_falls_back_to_unknown_when_no_trigger() {
        let c = KeywordClassifier::new();
        for prompt in [
            "What is the capital of France?",
            "Write a haiku about the sea.",
            "Translate this paragraph to German.",
        ] {
            assert_eq!(c.classify(prompt), Intent::Unknown, "prompt: {prompt}");
        }
    }

    #[test]
    fn keyword_classifier_is_object_safe() {
        let c: Box<dyn IntentClassifier> = Box::new(KeywordClassifier::new());
        assert_eq!(c.classify("summarize this"), Intent::Summarize);
    }
}
