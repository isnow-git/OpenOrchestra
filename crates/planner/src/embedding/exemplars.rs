//! Built-in exemplar prompts per [`Intent`].
//!
//! These are the seed prompts whose embeddings form the per-intent
//! centroid in [`super::EmbeddingClassifier::with_default_exemplars`].
//! Curated by hand to span common phrasings of each intent without
//! redundancy. Add a new exemplar when the bench corpus surfaces a
//! recurring phrasing that the current set misses, **not** when you
//! want to silence a single hard test case (that is what threshold
//! tuning is for).

use crate::intent::Intent;

/// Phrasings of the *summarize* intent across English and French, with
/// a deliberate mix of imperative, question, and idiomatic forms.
const SUMMARIZE: &[&str] = &[
    "Summarize this article in two sentences.",
    "Give me a short summary of the document below.",
    "TL;DR of the meeting transcript follows.",
    "In short, what is the main argument?",
    "Provide a concise summary of the text.",
    "Boil this paragraph down to its key points.",
    "Résume ce document en deux phrases.",
    "Un résumé en quelques phrases du texte suivant.",
    "En bref, quel est le sujet principal ?",
    "Donne-moi un résumé court de l'article.",
];

/// Return the table of `(Intent, &[exemplar])` pairs used by
/// [`super::EmbeddingClassifier::with_default_exemplars`].
///
/// Only intents with non-empty exemplar lists appear here; the rest
/// fall through to [`Intent::Unknown`] by absence.
#[must_use]
pub const fn default_exemplars() -> &'static [(Intent, &'static [&'static str])] {
    &[(Intent::Summarize, SUMMARIZE)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_intent_has_at_least_three_exemplars() {
        for (intent, exemplars) in default_exemplars() {
            assert!(
                exemplars.len() >= 3,
                "intent {intent:?} has too few exemplars ({})",
                exemplars.len()
            );
        }
    }

    #[test]
    fn exemplars_are_unique_per_intent() {
        for (intent, exemplars) in default_exemplars() {
            let mut seen = std::collections::HashSet::new();
            for ex in *exemplars {
                assert!(
                    seen.insert(*ex),
                    "duplicate exemplar in intent {intent:?}: {ex:?}"
                );
            }
        }
    }

    #[test]
    fn summarize_exemplars_cover_french_and_english() {
        let summarize = default_exemplars()
            .iter()
            .find(|(i, _)| *i == Intent::Summarize)
            .expect("Summarize must be registered");
        let has_english = summarize
            .1
            .iter()
            .any(|s| s.to_lowercase().contains("summar"));
        let has_french = summarize
            .1
            .iter()
            .any(|s| s.to_lowercase().contains("résum"));
        assert!(has_english, "no English exemplar found");
        assert!(has_french, "no French exemplar found");
    }
}
