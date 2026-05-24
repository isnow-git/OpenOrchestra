//! Strongly-typed identifiers used across the workspace.
//!
//! Using newtypes instead of raw [`String`] or [`Uuid`] for identifiers
//! prevents accidental mixing (passing a `TraceId` where a `RequestId` is
//! expected) and makes call sites self-documenting.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A unique identifier for a single user-facing request flowing through the
/// pipeline. Generated at the entry point and propagated to every subsystem.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RequestId(pub Uuid);

impl RequestId {
    /// Generate a new random [`RequestId`].
    #[must_use]
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for RequestId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for RequestId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// A distributed-tracing identifier compatible with OpenTelemetry conventions.
///
/// Distinct from [`RequestId`]: a single trace may span multiple requests
/// (e.g. internal retries), and a single request may have multiple spans
/// within one trace.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TraceId(pub Uuid);

impl TraceId {
    /// Generate a new random [`TraceId`].
    #[must_use]
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for TraceId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for TraceId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_ids_are_unique() {
        let a = RequestId::new();
        let b = RequestId::new();
        assert_ne!(a, b);
    }

    #[test]
    fn trace_ids_are_unique() {
        let a = TraceId::new();
        let b = TraceId::new();
        assert_ne!(a, b);
    }
}
