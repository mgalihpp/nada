//! Fills in the dominant colour of images saved before it was stored, once at startup.
//! Idempotent: only rows still missing a colour are read.

use nada_core::media::cover_size_key;
use nada_db::colors::{self, Kind};
use tokio::io::AsyncReadExt;

use crate::AppState;

pub async fn backfill(state: AppState) {
    for kind in Kind::ALL {
        let rows = match colors::missing(&state.db, kind).await {
            Ok(rows) => rows,
            Err(err) => {
                tracing::warn!(?kind, %err, "image colours not backfilled");
                continue;
            }
        };
        if !rows.is_empty() {
            tracing::info!(?kind, count = rows.len(), "backfilling image colours");
        }
        for (id, prefix) in rows {
            match color_of(&state, &prefix).await {
                Ok(color) => {
                    if let Err(err) = colors::set(&state.db, kind, id, &prefix, &color).await {
                        tracing::warn!(?kind, %id, %err, "image colour not saved");
                    }
                }
                Err(err) => tracing::warn!(?kind, %id, %prefix, %err, "image colour not read"),
            }
        }
    }
}

/// Reads the 64 px copy; the colour is an average, so the smallest size gives the same result.
async fn color_of(state: &AppState, prefix: &str) -> anyhow::Result<String> {
    let mut bytes = Vec::new();
    state.store().open(&cover_size_key(prefix, 64)).await?.read_to_end(&mut bytes).await?;
    Ok(tokio::task::spawn_blocking(move || nada_media::cover::color_of(&bytes)).await??)
}
