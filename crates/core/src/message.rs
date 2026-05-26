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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_constructor_sets_role_and_content() {
        let m = Message::user("hello");
        assert_eq!(m.role, Role::User);
        assert_eq!(m.content, "hello");
    }

    #[test]
    fn system_constructor_sets_role_and_content() {
        let m = Message::system("be brief");
        assert_eq!(m.role, Role::System);
        assert_eq!(m.content, "be brief");
    }

    #[test]
    fn assistant_constructor_sets_role_and_content() {
        let m = Message::assistant("acknowledged");
        assert_eq!(m.role, Role::Assistant);
        assert_eq!(m.content, "acknowledged");
    }

    #[test]
    fn constructors_accept_both_str_and_string() {
        // `impl Into<String>` must work for both common input shapes.
        let from_str = Message::user("a");
        let from_string = Message::user(String::from("a"));
        assert_eq!(from_str, from_string);
    }

    #[test]
    fn role_serializes_as_lowercase() {
        // `#[serde(rename_all = "lowercase")]` is part of the public wire
        // contract — providers downstream rely on these literals.
        assert_eq!(serde_json::to_string(&Role::System).unwrap(), "\"system\"");
        assert_eq!(serde_json::to_string(&Role::User).unwrap(), "\"user\"");
        assert_eq!(
            serde_json::to_string(&Role::Assistant).unwrap(),
            "\"assistant\""
        );
        assert_eq!(serde_json::to_string(&Role::Tool).unwrap(), "\"tool\"");
    }

    #[test]
    fn role_deserializes_from_lowercase() {
        let cases: [(&str, Role); 4] = [
            ("\"system\"", Role::System),
            ("\"user\"", Role::User),
            ("\"assistant\"", Role::Assistant),
            ("\"tool\"", Role::Tool),
        ];
        for (json, expected) in cases {
            let decoded: Role = serde_json::from_str(json).expect("decodes");
            assert_eq!(decoded, expected, "json {json}");
        }
    }

    #[test]
    fn role_rejects_uppercase_or_unknown_values() {
        assert!(serde_json::from_str::<Role>("\"User\"").is_err());
        assert!(serde_json::from_str::<Role>("\"developer\"").is_err());
    }

    #[test]
    fn message_round_trips_through_json() {
        let original = Message::user("ping");
        let json = serde_json::to_string(&original).unwrap();
        // The wire shape pins both keys and the lowercase role value.
        assert_eq!(json, r#"{"role":"user","content":"ping"}"#);
        let back: Message = serde_json::from_str(&json).unwrap();
        assert_eq!(back, original);
    }
}
