//! Ollama provider — local inference via the Ollama HTTP API.
//!
//! See <https://ollama.com> for installation and model management.

/// Configuration and client for the Ollama provider.
/// Implementation lands in phase 1.
#[derive(Debug)]
pub struct Ollama {
    _host: String,
    _model: String,
}

impl Ollama {
    /// Build a new Ollama client pointing at the given host and using the
    /// given model name (e.g. `"llama3.1:8b"`).
    #[must_use]
    pub fn new(host: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            _host: host.into(),
            _model: model.into(),
        }
    }
}
