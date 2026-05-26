//! Ollama provider — local inference via the Ollama HTTP API.
//!
//! See <https://ollama.com> for installation and model management. The
//! provider talks to the Ollama daemon over HTTP, hitting the chat
//! endpoint at `POST /api/chat`. Streaming is disabled in this
//! implementation; the daemon returns a single response message with
//! the full content and token counters.
//!
//! Ollama is also a [`LocalProvider`]: it runs on the host machine, no
//! network round-trip to a third-party service.
//!
//! ## Example
//!
//! ```no_run
//! use openorchestra_core::{
//!     message::Message,
//!     provider::{CompletionRequest, Provider},
//! };
//! use openorchestra_llm::providers::ollama::Ollama;
//!
//! # #[tokio::main]
//! # async fn main() -> openorchestra_core::Result<()> {
//! let ollama = Ollama::new("http://localhost:11434", "llama3.1:8b")?;
//! let response = ollama
//!     .complete(CompletionRequest {
//!         messages: vec![Message::user("Say hi.")],
//!         max_tokens: Some(10),
//!         temperature: Some(0.0),
//!         stop: vec![],
//!     })
//!     .await?;
//! println!("{}", response.content);
//! # Ok(())
//! # }
//! ```

use std::time::Duration;

use async_trait::async_trait;
use openorchestra_core::{
    cost::TokenUsage,
    message::Role,
    provider::{
        CompletionRequest, CompletionResponse, LocalProvider, Provider, SupportsAgenticToolCalling,
        SupportsStreaming,
    },
    OrchestratorError, Result,
};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

/// Default per-request timeout. Local inference can be slow on cold
/// caches or large models, so the bound is generous; tighten via a
/// future config knob if needed.
const DEFAULT_TIMEOUT_SECS: u64 = 120;

/// Endpoint path on the Ollama daemon.
const CHAT_PATH: &str = "/api/chat";

/// Errors produced by the Ollama provider.
///
/// These wrap external causes (URL parsing, HTTP transport, JSON
/// deserialization) and are surfaced through
/// [`OrchestratorError::Provider`] via [`OrchestratorError::provider`]
/// or the `?`-friendly [`From`] implementation below.
#[derive(Debug, Error)]
pub enum OllamaError {
    /// The host URL passed to [`Ollama::new`] could not be parsed.
    #[error("invalid Ollama host URL")]
    InvalidHost(#[source] url::ParseError),
    /// The HTTP request failed: network error, non-2xx status, or
    /// malformed response body.
    #[error("Ollama HTTP request failed")]
    Http(#[source] reqwest::Error),
    /// The HTTP client could not be constructed (e.g. invalid TLS
    /// configuration).
    #[error("Ollama HTTP client setup failed")]
    ClientSetup(#[source] reqwest::Error),
}

impl From<OllamaError> for OrchestratorError {
    fn from(err: OllamaError) -> Self {
        Self::provider(err)
    }
}

/// Ollama provider client.
///
/// Holds a connection-pooled [`reqwest::Client`], the base URL of the
/// daemon, and the model identifier to request. Cheap to clone: the
/// client uses an `Arc` internally.
#[derive(Debug, Clone)]
pub struct Ollama {
    client: Client,
    base_url: Url,
    model: String,
}

impl Ollama {
    /// Build a new Ollama client. Returns an [`OllamaError`] if the
    /// host URL is malformed or the HTTP client cannot be constructed.
    ///
    /// The `host` is typically `"http://localhost:11434"`; the `model`
    /// is an Ollama model identifier such as `"llama3.1:8b"`.
    pub fn new(
        host: impl AsRef<str>,
        model: impl Into<String>,
    ) -> std::result::Result<Self, OllamaError> {
        let base_url = Url::parse(host.as_ref()).map_err(OllamaError::InvalidHost)?;
        let client = Client::builder()
            .timeout(Duration::from_secs(DEFAULT_TIMEOUT_SECS))
            .build()
            .map_err(OllamaError::ClientSetup)?;
        Ok(Self {
            client,
            base_url,
            model: model.into(),
        })
    }

    /// Borrow the model identifier this client is bound to.
    #[must_use]
    pub fn model(&self) -> &str {
        &self.model
    }
}

// ---------------------- wire types ---------------------------------

#[derive(Debug, Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<ChatRequestMessage>,
    stream: bool,
    options: ChatOptions,
}

#[derive(Debug, Serialize)]
struct ChatRequestMessage {
    role: &'static str,
    content: String,
}

#[derive(Debug, Serialize, Default)]
struct ChatOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    num_predict: Option<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    stop: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct ChatResponse {
    model: String,
    message: ChatResponseMessage,
    #[serde(default)]
    prompt_eval_count: u64,
    #[serde(default)]
    eval_count: u64,
}

#[derive(Debug, Deserialize)]
struct ChatResponseMessage {
    #[allow(dead_code)] // Present in the wire schema; not surfaced yet.
    role: String,
    content: String,
}

const fn role_to_wire(role: Role) -> &'static str {
    match role {
        Role::System => "system",
        Role::User => "user",
        Role::Assistant => "assistant",
        Role::Tool => "tool",
    }
}

// ---------------------- Provider impl ------------------------------

#[async_trait]
impl Provider for Ollama {
    fn name(&self) -> &'static str {
        "ollama"
    }

    async fn complete(&self, req: CompletionRequest) -> Result<CompletionResponse> {
        let url = self
            .base_url
            .join(CHAT_PATH)
            .map_err(OllamaError::InvalidHost)?;

        let body = ChatRequest {
            model: self.model.clone(),
            messages: req
                .messages
                .into_iter()
                .map(|m| ChatRequestMessage {
                    role: role_to_wire(m.role),
                    content: m.content,
                })
                .collect(),
            stream: false,
            options: ChatOptions {
                temperature: req.temperature,
                num_predict: req.max_tokens,
                stop: req.stop,
            },
        };

        let parsed: ChatResponse = self
            .client
            .post(url)
            .json(&body)
            .send()
            .await
            .map_err(OllamaError::Http)?
            .error_for_status()
            .map_err(OllamaError::Http)?
            .json()
            .await
            .map_err(OllamaError::Http)?;

        Ok(CompletionResponse {
            content: parsed.message.content,
            usage: TokenUsage {
                prompt_tokens: parsed.prompt_eval_count,
                completion_tokens: parsed.eval_count,
            },
            model: parsed.model,
        })
    }
}

// Capability marker implementations.
impl LocalProvider for Ollama {}
impl SupportsStreaming for Ollama {}
impl SupportsAgenticToolCalling for Ollama {}

#[cfg(test)]
mod tests {
    use super::*;
    use openorchestra_core::message::Message;
    use serde_json::json;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn sample_request() -> CompletionRequest {
        CompletionRequest {
            messages: vec![Message::system("Be terse."), Message::user("Say hi.")],
            max_tokens: Some(16),
            temperature: Some(0.0),
            stop: vec!["\n\n".into()],
        }
    }

    #[test]
    fn role_to_wire_maps_all_variants() {
        assert_eq!(role_to_wire(Role::System), "system");
        assert_eq!(role_to_wire(Role::User), "user");
        assert_eq!(role_to_wire(Role::Assistant), "assistant");
        assert_eq!(role_to_wire(Role::Tool), "tool");
    }

    #[test]
    fn new_rejects_malformed_host() {
        let err = Ollama::new("not a url", "llama3.1:8b").unwrap_err();
        assert!(matches!(err, OllamaError::InvalidHost(_)));
    }

    // Compile-time capability bound assertions, hoisted to module scope to
    // satisfy `clippy::items_after_statements`. The functions only accept a
    // provider that implements the marker trait, so if `Ollama` stopped
    // implementing one of these, the test below would fail to compile.
    fn require_local<P: LocalProvider>(_p: &P) {}
    fn require_streaming<P: SupportsStreaming>(_p: &P) {}
    fn require_tool_calling<P: SupportsAgenticToolCalling>(_p: &P) {}

    #[test]
    fn ollama_advertises_expected_capabilities() {
        let ollama = Ollama::new("http://localhost:11434", "llama3.1:8b").unwrap();
        assert_eq!(Provider::name(&ollama), "ollama");
        require_local(&ollama);
        require_streaming(&ollama);
        require_tool_calling(&ollama);
    }

    #[tokio::test]
    async fn complete_round_trips_through_chat_endpoint() {
        let mock = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .and(header("content-type", "application/json"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "model": "llama3.1:8b",
                "message": {
                    "role": "assistant",
                    "content": "Hello.",
                },
                "done": true,
                "prompt_eval_count": 11,
                "eval_count": 3,
            })))
            .expect(1)
            .mount(&mock)
            .await;

        let ollama = Ollama::new(mock.uri(), "llama3.1:8b").unwrap();
        let response = ollama.complete(sample_request()).await.unwrap();

        assert_eq!(response.content, "Hello.");
        assert_eq!(response.model, "llama3.1:8b");
        assert_eq!(response.usage.prompt_tokens, 11);
        assert_eq!(response.usage.completion_tokens, 3);
        assert_eq!(response.usage.total(), 14);
    }

    #[tokio::test]
    async fn complete_handles_missing_token_counters_gracefully() {
        // Older Ollama versions omit `prompt_eval_count` / `eval_count`
        // entirely when the call is trivial. The provider must default
        // these to zero rather than failing to deserialize.
        let mock = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "model": "tinyllama",
                "message": { "role": "assistant", "content": "ok" },
                "done": true,
            })))
            .mount(&mock)
            .await;

        let ollama = Ollama::new(mock.uri(), "tinyllama").unwrap();
        let response = ollama.complete(sample_request()).await.unwrap();

        assert_eq!(response.usage, TokenUsage::default());
    }

    #[tokio::test]
    async fn complete_maps_http_5xx_to_provider_error() {
        let mock = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&mock)
            .await;

        let ollama = Ollama::new(mock.uri(), "llama3.1:8b").unwrap();
        let err = ollama.complete(sample_request()).await.unwrap_err();
        assert!(matches!(err, OrchestratorError::Provider { .. }));
    }

    #[tokio::test]
    async fn complete_serializes_options_as_ollama_expects() {
        // Capture and assert the request body actually sent by the
        // client. Ollama options live in `body.options` (not as
        // top-level fields), and `stop` is omitted when empty thanks
        // to `skip_serializing_if`.
        let mock = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .and(wiremock::matchers::body_partial_json(json!({
                "model": "llama3.1:8b",
                "stream": false,
                "options": {
                    "temperature": 0.0,
                    "num_predict": 16,
                    "stop": ["\n\n"],
                },
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "model": "llama3.1:8b",
                "message": { "role": "assistant", "content": "" },
                "done": true,
            })))
            .expect(1)
            .mount(&mock)
            .await;

        let ollama = Ollama::new(mock.uri(), "llama3.1:8b").unwrap();
        ollama.complete(sample_request()).await.unwrap();
    }

    #[test]
    fn ollama_error_converts_into_orchestrator_error_with_source() {
        use std::error::Error as _;
        let url_err = Url::parse("not a url").unwrap_err();
        let oe: OrchestratorError = OllamaError::InvalidHost(url_err).into();
        assert!(matches!(oe, OrchestratorError::Provider { .. }));
        // The boxed source chain reaches back to the typed inner error.
        let source = oe.source().expect("Provider variant has a source");
        assert!(source.to_string().contains("invalid Ollama host URL"));
    }
}
