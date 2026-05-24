//! Anthropic provider — Claude family via the Anthropic Messages API.

/// Configuration and client for the Anthropic provider.
/// Implementation lands in phase 1.
#[derive(Debug)]
pub struct Anthropic {
    _api_key: String,
}

impl Anthropic {
    /// Read the API key from the `ANTHROPIC_API_KEY` environment variable.
    pub fn from_env() -> Result<Self, std::env::VarError> {
        Ok(Self {
            _api_key: std::env::var("ANTHROPIC_API_KEY")?,
        })
    }
}
