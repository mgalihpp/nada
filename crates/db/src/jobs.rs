//! Repository: jobs. A PostgreSQL-backed queue; `status = 'running'` is the claim, so a
//! crashed worker's jobs are found by their stale `locked_at` and requeued.

use api_types::JobKind;
use nada_core::AppResult;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::db_err;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct JobRow {
    pub id: Uuid,
    pub kind: String,
    pub payload: serde_json::Value,
    /// Including the attempt just claimed.
    pub attempts: i32,
}

impl JobRow {
    pub fn kind(&self) -> Option<JobKind> {
        JobKind::parse(&self.kind)
    }
}

pub async fn enqueue(conn: &mut PgConnection, kind: JobKind, payload: serde_json::Value) -> AppResult<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO jobs (id, kind, payload) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(kind.as_str())
        .bind(payload)
        .execute(conn)
        .await
        .map_err(db_err)?;
    Ok(id)
}

/// For periodic jobs: skips when one of the same kind is already waiting or running.
pub async fn enqueue_unless_pending(db: &PgPool, kind: JobKind) -> AppResult<bool> {
    let res = sqlx::query(
        "INSERT INTO jobs (id, kind) SELECT $1, $2
         WHERE NOT EXISTS (SELECT 1 FROM jobs WHERE kind = $2 AND status IN ('queued', 'running'))",
    )
    .bind(Uuid::now_v7())
    .bind(kind.as_str())
    .execute(db)
    .await
    .map_err(db_err)?;
    Ok(res.rows_affected() == 1)
}

/// Claims the oldest due job in one statement, so two workers never take the same row.
pub async fn claim(db: &PgPool) -> AppResult<Option<JobRow>> {
    sqlx::query_as::<_, JobRow>(
        "UPDATE jobs SET status = 'running', attempts = attempts + 1, locked_at = now()
         WHERE id = (
             SELECT id FROM jobs WHERE status = 'queued' AND run_after <= now()
             ORDER BY run_after LIMIT 1 FOR UPDATE SKIP LOCKED
         )
         RETURNING id, kind, payload, attempts",
    )
    .fetch_optional(db)
    .await
    .map_err(db_err)
}

pub async fn mark_done(db: &PgPool, id: Uuid) -> AppResult<()> {
    sqlx::query("UPDATE jobs SET status = 'done', locked_at = NULL, last_error = NULL WHERE id = $1")
        .bind(id)
        .execute(db)
        .await
        .map_err(db_err)?;
    Ok(())
}

pub async fn retry_later(db: &PgPool, id: Uuid, error: &str, delay: std::time::Duration) -> AppResult<()> {
    sqlx::query(
        "UPDATE jobs SET status = 'queued', locked_at = NULL, last_error = $2,
                run_after = now() + make_interval(secs => $3)
         WHERE id = $1",
    )
    .bind(id)
    .bind(error)
    .bind(delay.as_secs_f64())
    .execute(db)
    .await
    .map_err(db_err)?;
    Ok(())
}

pub async fn mark_failed(db: &PgPool, id: Uuid, error: &str) -> AppResult<()> {
    sqlx::query("UPDATE jobs SET status = 'failed', locked_at = NULL, last_error = $2 WHERE id = $1")
        .bind(id)
        .bind(error)
        .execute(db)
        .await
        .map_err(db_err)?;
    Ok(())
}

/// Puts jobs whose worker died mid-run back in the queue. The attempt they used still counts:
/// a job that already used `max_attempts` fails instead, with its track, so a job that keeps
/// killing the worker cannot loop forever.
pub async fn requeue_stale(db: &PgPool, older_than: std::time::Duration, max_attempts: i32, track_reason: &str) -> AppResult<u64> {
    let mut tx = db.begin().await.map_err(db_err)?;
    sqlx::query(
        "WITH dead AS (
             UPDATE jobs SET status = 'failed', locked_at = NULL, last_error = 'worker stopped during the job'
             WHERE status = 'running' AND locked_at < now() - make_interval(secs => $1) AND attempts >= $2
             RETURNING kind, payload
         )
         UPDATE tracks SET status = 'failed', fail_reason = $3
         WHERE status <> 'ready' AND id IN (SELECT (payload->>'track_id')::uuid FROM dead WHERE kind = 'process_track')",
    )
    .bind(older_than.as_secs_f64())
    .bind(max_attempts)
    .bind(track_reason)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    let res = sqlx::query(
        "UPDATE jobs SET status = 'queued', locked_at = NULL
         WHERE status = 'running' AND locked_at < now() - make_interval(secs => $1)",
    )
    .bind(older_than.as_secs_f64())
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(res.rows_affected())
}

pub async fn refresh_stats(db: &PgPool) -> AppResult<()> {
    sqlx::query("REFRESH MATERIALIZED VIEW CONCURRENTLY track_stats_7d").execute(db).await.map_err(db_err)?;
    Ok(())
}
