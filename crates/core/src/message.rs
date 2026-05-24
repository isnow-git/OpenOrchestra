//! Chat-style messages and roles, shared across providers.
//!
//! Providers convert these into their own wire format. Keeping a single,
//! provider-agnostic representation in `core` means downstream crates and
//! consumers do not have to know about provider-specific quirks.

use serde::{Deserialize, Serialize};

/// The author of a message in a conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Instructions setting the assistant's behavior. Sent first, optional.
    System,
    /// A turn from the end user.
    User,
    /// A turn from the model.
    Assistant,
    /// A tool call result, fed back into the conversation.
    Tool,
}

/// A single chat message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    /// Who authored this message.
    pub role: Role,
    /// The message text. Multi-modal content is not yet supported.
    pub content: String,
}

impl Message {
    /// Convenience: build a user message.
    #[must_use]
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: Role::User,
            content: content.into(),
        }
    }

    /// Convenience: build a system message.
    #[must_use]
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: Role::System,
            content: content.into(),
        }
    }

    /// Convenience: build an assistant message.
    #[must_use]
    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: Role::Assistant,
            content: content.into(),
        }
    }
}
