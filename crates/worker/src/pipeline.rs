//! `process_track`: probe, tags, transcode, waveform, cover, metadata, then `ready`.
//! Re-runnable: every output is overwritten and artists/albums are upserted.

use std::path::{Path, PathBuf};

use anyhow::Context;
use api_types::{TrackId, TrackMetadataInput, TrackStatus, UserId};
use nada_core::media::{audio_key, cover_prefix, cover_size_key};
use nada_core::uploads::{self as rules, TagDefaults, NOT_AUDIO};
use nada_db::tracks::{self as repo, ReadyTrack};
use nada_media::tags::Tags;
use nada_media::{probe, transcode, waveform, MediaError};
use nada_storage::Storage;
use uuid::Uuid;

use crate::WorkerConfig;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Ready,
    /// The file itself is the problem; the track is marked failed with this reason.
    Rejected(&'static str),
    /// The track was deleted or is not waiting for processing.
    Skipped,
}

const ORIGINAL_MISSING: &str = "File aslinya hilang dari server. Upload ulang ya";

/// Runs the pipeline for one track. `Err` means a transient failure worth retrying; input
/// problems end as `Ok(Outcome::Rejected)` with the track already marked failed.
pub async fn process_track(config: &WorkerConfig, track: TrackId) -> anyhow::Result<Outcome> {
    let Some(input) = repo::process_input(&config.db, track).await? else {
        return Ok(Outcome::Skipped);
    };
    if TrackStatus::parse(&input.status) != Some(TrackStatus::Processing) {
        return Ok(Outcome::Skipped);
    }
    let original = match input.original_key.as_deref().map(|k| config.storage.local_path(k)) {
        Some(Ok(path)) if tokio::fs::try_exists(&path).await.unwrap_or(false) => path,
        _ => return reject(config, track, ORIGINAL_MISSING).await,
    };

    let probe = match probe::probe(&config.ffprobe, &original).await {
        Ok(p) => p,
        Err(MediaError::NotAudio) => return reject(config, track, NOT_AUDIO).await,
        Err(err) => return Err(err).context("ffprobe"),
    };
    if let Some(reason) = rules::duration_problem(probe.duration_ms) {
        return reject(config, track, reason).await;
    }

    let tags = {
        let path = original.clone();
        tokio::task::spawn_blocking(move || nada_media::tags::read(&path)).await.unwrap_or_default()
    };
    let (k128, k256) = (audio_key(track, 128), audio_key(track, 256));
    let peaks = encode(config, &original, &k128, &k256).await?;
    let cover = match (&input.cover_key, tags.picture.clone()) {
        (None, Some(picture)) => embedded_cover(config, track, picture).await,
        _ => None,
    };

    let pending: TrackMetadataInput =
        input.pending_meta.clone().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
    let meta = resolve(&pending, &tags, input.filename.as_deref().unwrap_or_default());
    let owner = UserId(input.uploader_id);

    let mut tx = config.db.begin().await?;
    let artist_id = repo::resolve_artist(&mut tx, &meta.artist, owner).await?;
    let album_id = match &meta.album {
        Some(title) => Some(repo::resolve_album(&mut tx, artist_id, title).await?),
        None => None,
    };
    let category_id = match nada_core::normalize::non_empty(pending.category.as_deref()) {
        Some(slug) => repo::category_id(&mut tx, &slug).await.ok(),
        None => None,
    };
    let lyrics = pending.lyrics_lrc.as_deref().map(str::trim).filter(|l| !l.is_empty());
    repo::mark_ready(
        &mut tx,
        track,
        &ReadyTrack {
            title: &meta.title,
            artist_id,
            album_id,
            category_id,
            track_no: meta.track_no,
            duration_ms: probe.duration_ms,
            audio_128_key: &k128,
            audio_256_key: &k256,
            waveform: &peaks,
            cover: cover.as_ref().map(|(p, c)| (p.as_str(), c.as_str())),
            lyrics_lrc: lyrics,
            visibility: pending.visibility,
            rights_confirmed: pending.rights_confirmed,
        },
    )
    .await?;
    repo::refresh_search(&mut tx, track).await?;
    tx.commit().await?;
    Ok(Outcome::Ready)
}

async fn reject(config: &WorkerConfig, track: TrackId, reason: &'static str) -> anyhow::Result<Outcome> {
    repo::mark_failed(&config.db, track, reason).await?;
    Ok(Outcome::Rejected(reason))
}

fn resolve(pending: &TrackMetadataInput, tags: &Tags, filename: &str) -> rules::ResolvedMeta {
    rules::resolve_meta(
        pending.title.as_deref(),
        pending.artist.as_deref(),
        pending.album.as_deref().map(|a| Some(a).filter(|a| !a.trim().is_empty())),
        pending.track_no,
        &TagDefaults {
            title: tags.title.as_deref(),
            artist: tags.artist.as_deref(),
            album: tags.album.as_deref(),
            track_no: tags.track_no,
        },
        filename,
    )
}

/// Transcodes both renditions and computes peaks concurrently. Renditions are written to
/// `.part` files and renamed, so a crash never leaves a truncated file under a final key.
async fn encode(config: &WorkerConfig, original: &Path, k128: &str, k256: &str) -> anyhow::Result<Vec<u8>> {
    let final_128 = config.storage.local_path(k128)?;
    let final_256 = config.storage.local_path(k256)?;
    if let Some(dir) = final_128.parent() {
        tokio::fs::create_dir_all(dir).await?;
    }
    let part = |p: &PathBuf| p.with_extension("m4a.part");
    let (part_128, part_256) = (part(&final_128), part(&final_256));
    let outputs = [(128, part_128.as_path()), (256, part_256.as_path())];
    let (encoded, peaks) = tokio::join!(
        transcode::aac(&config.ffmpeg, original, &outputs),
        waveform::peaks(&config.ffmpeg, original),
    );
    encoded.context("transcode")?;
    let peaks = peaks.context("waveform")?;
    tokio::fs::rename(&part_128, &final_128).await?;
    tokio::fs::rename(&part_256, &final_256).await?;
    Ok(peaks)
}

/// Cover from the file's embedded picture. Best effort: a broken picture means no cover.
async fn embedded_cover(config: &WorkerConfig, track: TrackId, picture: Vec<u8>) -> Option<(String, String)> {
    let processed = match tokio::task::spawn_blocking(move || nada_media::cover::process(&picture)).await {
        Ok(Ok(p)) => p,
        Ok(Err(err)) => {
            tracing::info!(%track, %err, "embedded cover skipped");
            return None;
        }
        Err(err) => {
            tracing::warn!(%track, %err, "cover task panicked");
            return None;
        }
    };
    let prefix = cover_prefix("tracks", track.0, Uuid::now_v7());
    for (size, bytes) in &processed.sizes {
        if let Err(err) = config.storage.save(&cover_size_key(&prefix, *size), bytes).await {
            tracing::warn!(%track, %err, "embedded cover not saved");
            return None;
        }
    }
    Some((prefix, processed.color))
}
