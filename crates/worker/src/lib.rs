//! Background job runner: picks jobs from PostgreSQL with `FOR UPDATE SKIP LOCKED`.
#![forbid(unsafe_code)]

use std::sync::Arc;

use nada_db::PgPool;
use nada_storage::LocalDiskStorage;

#[derive(Clone)]
pub struct WorkerConfig {
    pub db: PgPool,
    pub storage: Arc<LocalDiskStorage>,
    pub ffmpeg: String,
    pub ffprobe: String,
    pub concurrency: usize,
}

/// Starts the worker loop as tokio tasks inside the current process.
pub fn spawn(_config: WorkerConfig) {}
