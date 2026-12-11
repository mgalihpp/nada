//! Background job runner: picks jobs from PostgreSQL with `FOR UPDATE SKIP LOCKED`.
#![forbid(unsafe_code)]

mod pipeline;

use std::sync::Arc;
use std::time::Duration;

use api_types::{JobKind, TrackId, UploadId};
use nada_core::uploads::{retry_delay, upload_temp_key, MAX_JOB_ATTEMPTS, PROCESSING_FAILED};
use nada_db::jobs::{self, JobRow};
use nada_db::PgPool;
use nada_storage::{LocalDiskStorage, Storage};
use tokio::sync::Semaphore;

pub use pipeline::{process_track, Outcome};

#[derive(Clone)]
pub struct WorkerConfig {
    pub db: PgPool,
    pub storage: Arc<LocalDiskStorage>,
    pub ffmpeg: String,
    pub ffprobe: String,
    pub concurrency: usize,
}

const IDLE_POLL: Duration = Duration::from_secs(1);
/// A running job older than this belonged to a worker that died. A 20-minute song takes
/// about 80 s to process, so this leaves wide margin.
const STALE_AFTER: Duration = Duration::from_secs(5 * 60);
const PERIODIC_EVERY: Duration = Duration::from_secs(60 * 60);

/// Starts the worker loop as tokio tasks inside the current process.
pub fn spawn(config: WorkerConfig) {
    tokio::spawn(run(config));
}

/// Runs forever: requeues jobs orphaned by a crash, schedules the hourly jobs, and works the
/// queue with at most `concurrency` jobs in flight.
pub async fn run(config: WorkerConfig) {
    tracing::info!(concurrency = config.concurrency, "worker started");
    tokio::spawn(schedule_periodic(config.db.clone()));
    let permits = Arc::new(Semaphore::new(config.concurrency.max(1)));
    let mut last_stale_check = None::<tokio::time::Instant>;
    loop {
        if last_stale_check.is_none_or(|t| t.elapsed() >= Duration::from_secs(60)) {
            match jobs::requeue_stale(&config.db, STALE_AFTER, MAX_JOB_ATTEMPTS, PROCESSING_FAILED).await {
                Ok(0) => {}
                Ok(n) => tracing::warn!(n, "requeued jobs left running by a stopped worker"),
                Err(err) => tracing::error!(%err, "requeue stale jobs"),
            }
            last_stale_check = Some(tokio::time::Instant::now());
        }
        let Ok(permit) = permits.clone().acquire_owned().await else { return };
        match jobs::claim(&config.db).await {
            Ok(Some(job)) => {
                let config = config.clone();
                tokio::spawn(async move {
                    run_job(&config, job).await;
                    drop(permit);
                });
            }
            Ok(None) => {
                drop(permit);
                tokio::time::sleep(IDLE_POLL).await;
            }
            Err(err) => {
                drop(permit);
                tracing::error!(%err, "claim job");
                tokio::time::sleep(IDLE_POLL * 5).await;
            }
        }
    }
}

async fn schedule_periodic(db: PgPool) {
    let mut tick = tokio::time::interval(PERIODIC_EVERY);
    loop {
        tick.tick().await;
        for kind in [JobKind::RefreshStats, JobKind::CleanupUploads] {
            if let Err(err) = jobs::enqueue_unless_pending(&db, kind).await {
                tracing::error!(%err, kind = kind.as_str(), "schedule periodic job");
            }
        }
    }
}

/// Executes one claimed job and records the result. Errors here are transient by
/// construction: input problems are resolved inside the job (e.g. the track marked failed).
pub async fn run_job(config: &WorkerConfig, job: JobRow) {
    let started = std::time::Instant::now();
    let result = match job.kind() {
        Some(JobKind::ProcessTrack) => match track_id(&job) {
            Some(track) => process_track(config, track).await.map(|o| tracing::info!(%track, ?o, "process_track")),
            None => Err(anyhow::anyhow!("payload has no track_id")),
        },
        Some(JobKind::RefreshStats) => jobs::refresh_stats(&config.db).await.map_err(anyhow::Error::from),
        Some(JobKind::CleanupUploads) => cleanup_uploads(config).await,
        None => Err(anyhow::anyhow!("unknown job kind {}", job.kind)),
    };
    let recorded = match result {
        Ok(()) => {
            tracing::debug!(job = %job.id, kind = %job.kind, ms = started.elapsed().as_millis() as u64, "job done");
            jobs::mark_done(&config.db, job.id).await
        }
        Err(err) => {
            let msg = format!("{err:#}");
            if job.attempts < MAX_JOB_ATTEMPTS {
                tracing::warn!(job = %job.id, attempt = job.attempts, error = %msg, "job failed, will retry");
                jobs::retry_later(&config.db, job.id, &msg, retry_delay(job.attempts)).await
            } else {
                tracing::error!(job = %job.id, error = %msg, "job failed for good");
                if let Some(track) = track_id(&job)
                    && let Err(e) = nada_db::tracks::mark_failed(&config.db, track, PROCESSING_FAILED).await {
                        tracing::error!(%e, "mark track failed");
                    }
                jobs::mark_failed(&config.db, job.id, &msg).await
            }
        }
    };
    if let Err(err) = recorded {
        tracing::error!(%err, job = %job.id, "record job result");
    }
}

fn track_id(job: &JobRow) -> Option<TrackId> {
    if job.kind() != Some(JobKind::ProcessTrack) {
        return None;
    }
    job.payload.get("track_id")?.as_str()?.parse().ok()
}

/// Removes uploads never finished within 24 hours, rows and files.
pub async fn cleanup_uploads(config: &WorkerConfig) -> anyhow::Result<()> {
    let expired = nada_db::uploads::delete_expired(&config.db).await?;
    for row in &expired {
        let files = [row.original_key.clone(), Some(upload_temp_key(UploadId(row.id)))];
        for key in files.into_iter().flatten() {
            if let Err(err) = config.storage.delete(&key).await {
                tracing::warn!(%key, %err, "expired upload file not removed");
            }
        }
        if let Some(prefix) = &row.cover_key
            && let Err(err) = config.storage.delete_prefix(prefix).await {
                tracing::warn!(%prefix, %err, "expired upload cover not removed");
            }
    }
    if !expired.is_empty() {
        tracing::info!(n = expired.len(), "removed expired uploads");
    }
    Ok(())
}
