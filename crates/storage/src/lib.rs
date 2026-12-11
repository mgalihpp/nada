//! Media storage behind one trait, plus HMAC-signed media URLs.
#![forbid(unsafe_code)]

mod local;
mod signer;

pub use local::LocalDiskStorage;
pub use signer::{SignError, Signer};

use std::path::PathBuf;

use async_trait::async_trait;

/// Everything else calls only these methods, so an S3-compatible backend can replace the disk later.
#[async_trait]
pub trait Storage: Send + Sync {
    async fn save(&self, key: &str, bytes: &[u8]) -> std::io::Result<()>;
    async fn open(&self, key: &str) -> std::io::Result<tokio::fs::File>;
    async fn delete(&self, key: &str) -> std::io::Result<()>;
    /// Removes every key under a prefix, e.g. all cover sizes of one version.
    async fn delete_prefix(&self, prefix: &str) -> std::io::Result<()>;
    /// Absolute path for a key, rejecting `..`, absolute paths, and anything outside the root.
    fn local_path(&self, key: &str) -> std::io::Result<PathBuf>;
}
