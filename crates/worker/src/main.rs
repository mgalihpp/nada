//! `cargo run -p worker`: the job runner on its own, for deployments that start the API with
//! `NADA_WORKER=off`. Reads DATABASE_URL, MEDIA_DIR, FFMPEG_PATH, FFPROBE_PATH, WORKER_CONCURRENCY.
#![forbid(unsafe_code)]

use std::sync::Arc;

use anyhow::{bail, Context};
use nada_storage::LocalDiskStorage;
use nada_worker::WorkerConfig;
use tracing_subscriber::EnvFilter;

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // .env wins over the DATABASE_URL that .cargo/config.toml injects for tests; deployments ship no .env.
    dotenvy::dotenv_override().ok();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,sqlx=warn".into()))
        .init();

    let database_url = var("DATABASE_URL").context("Variabel DATABASE_URL wajib diisi di .env")?;
    let media_dir = var("MEDIA_DIR").unwrap_or_else(|| "./data/media".into());
    let ffmpeg = var("FFMPEG_PATH").unwrap_or_else(|| "ffmpeg".into());
    let ffprobe = var("FFPROBE_PATH").unwrap_or_else(|| "ffprobe".into());
    let concurrency = match var("WORKER_CONCURRENCY") {
        Some(v) => v.parse().with_context(|| format!("Nilai WORKER_CONCURRENCY tidak valid: {v}"))?,
        None => 2,
    };
    if !nada_media::tools_available(&ffmpeg, &ffprobe).await {
        bail!("ffmpeg dan ffprobe tidak ditemukan ({ffmpeg} / {ffprobe}). Pasang ffmpeg atau isi FFMPEG_PATH dan FFPROBE_PATH.");
    }
    let db = nada_db::connect(&database_url, (concurrency as u32).max(1) + 2)
        .await
        .context("tidak bisa terhubung ke PostgreSQL (DATABASE_URL)")?;
    let storage = Arc::new(LocalDiskStorage::new(&media_dir).with_context(|| format!("MEDIA_DIR tidak bisa dipakai: {media_dir}"))?);
    let config = WorkerConfig { db, storage, ffmpeg, ffprobe, concurrency };
    tokio::select! {
        () = nada_worker::run(config) => {}
        _ = tokio::signal::ctrl_c() => tracing::info!("worker stopping"),
    }
    Ok(())
}
