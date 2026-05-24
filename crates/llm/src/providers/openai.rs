//! OpenAI provider — GPT family via the OpenAI Chat Completions API.

/// Configuration and client for the OpenAI provider.
/// Implementation lands in phase 1.
#[derive(Debug)]
pub struct OpenAi {
    _api_key: String,
}

impl OpenAi {
    /// Read the API key from the `OPENAI_API_KEY` environment variable.
    pub fn from_env() -> Result<Self, std::env::VarError> {
        Ok(Self {
            _api_key: std::env::var("OPENAI_API_KEY")?,
        })
    }
}
