//! The [`Cache`] trait — contract for caching layers.
//!
//! Detailed implementations (exact-match, semantic) live in `openorchestra-cache`.

use crate::Result;
use async_trait::async_trait;
use std::time::Duration;

/// Contract for a single caching strategy. Composite caches (exact + semantic)
/// implement this trait by delegating to inner caches.
#[async_trait]
pub trait Cache: Send + Sync {
    /// Look up a previously stored value by key. Returns `None` on miss.
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>>;

    /// Store a value under the given key, with an optional time-to-live.
    async fn set(&self, key: &str, value: Vec<u8>, ttl: Option<Duration>) -> Result<()>;

    /// Remove a value. Idempotent.
    async fn invalidate(&self, key: &str) -> Result<()>;
}
