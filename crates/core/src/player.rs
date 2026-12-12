//! Synced player state: what a device may store, and how a stored queue survives tracks that
//! are no longer viewable.

use api_types::validate;
use api_types::{FieldError, PlayerStateDto, QueueEntry};

use crate::error::{AppError, AppResult};

pub const QUEUE_MAX: usize = 500;
pub const DEVICE_ID_MAX: usize = 100;
pub const CONTEXT_LABEL_MAX: usize = 200;

pub fn check_state(state: &PlayerStateDto) -> AppResult<()> {
    let idx_ok = if state.queue.is_empty() { state.idx == 0 } else { (state.idx as usize) < state.queue.len() };
    AppError::check(validate::collect([
        (state.queue.len() > QUEUE_MAX).then(|| FieldError::new("queue", format!("Antrean maksimal {QUEUE_MAX} lagu"))),
        (!idx_ok).then(|| FieldError::new("idx", "Posisi antrean di luar daftar")),
        validate::optional_text("device_id", &state.device_id, DEVICE_ID_MAX),
        state.context.as_ref().and_then(|c| validate::optional_text("context", &c.label, CONTEXT_LABEL_MAX)),
    ]))
}

/// Drops entries `keep` rejects. `idx` keeps pointing at the same song, or at the song that
/// followed it when the current one was dropped.
pub fn prune_queue(queue: Vec<QueueEntry>, idx: u32, keep: impl Fn(&QueueEntry) -> bool) -> (Vec<QueueEntry>, u32) {
    let idx = idx as usize;
    let mut removed_before = 0;
    let mut kept = Vec::with_capacity(queue.len());
    for (i, entry) in queue.into_iter().enumerate() {
        if keep(&entry) {
            kept.push(entry);
        } else if i < idx {
            removed_before += 1;
        }
    }
    let new_idx = idx.saturating_sub(removed_before).min(kept.len().saturating_sub(1));
    (kept, u32::try_from(new_idx).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::{PlayContext, PlaySource, RepeatMode, TrackId};
    use uuid::Uuid;

    fn entry() -> QueueEntry {
        QueueEntry { track_id: TrackId(Uuid::now_v7()), user_added: false, context_pos: None }
    }

    fn state(n: usize, idx: u32) -> PlayerStateDto {
        PlayerStateDto {
            queue: (0..n).map(|_| entry()).collect(),
            idx,
            position_ms: 0,
            shuffle: false,
            repeat: RepeatMode::Off,
            device_id: "hp".into(),
            context: Some(PlayContext { source: PlaySource::Playlist, label: "Galau".into(), href: None }),
            updated_at: None,
        }
    }

    #[test]
    fn idx_must_point_inside_queue() {
        assert!(check_state(&state(0, 0)).is_ok());
        assert!(check_state(&state(3, 2)).is_ok());
        assert!(check_state(&state(3, 3)).is_err());
        assert!(check_state(&state(0, 1)).is_err());
    }

    #[test]
    fn queue_is_capped() {
        assert!(check_state(&state(QUEUE_MAX, 0)).is_ok());
        assert!(matches!(check_state(&state(QUEUE_MAX + 1, 0)), Err(AppError::Validation(_))));
    }

    #[test]
    fn prune_keeps_current_song_in_focus() {
        let q: Vec<QueueEntry> = (0..5).map(|_| entry()).collect();
        let ids: Vec<TrackId> = q.iter().map(|e| e.track_id).collect();

        let gone = [ids[0], ids[1]];
        let (kept, idx) = prune_queue(q.clone(), 3, |e| !gone.contains(&e.track_id));
        assert_eq!((kept.len(), kept[idx as usize].track_id), (3, ids[3]));

        let gone = [ids[3]];
        let (kept, idx) = prune_queue(q.clone(), 3, |e| !gone.contains(&e.track_id));
        assert_eq!(kept[idx as usize].track_id, ids[4]);

        let gone = [ids[4]];
        let (kept, idx) = prune_queue(q.clone(), 4, |e| !gone.contains(&e.track_id));
        assert_eq!(kept[idx as usize].track_id, ids[3]);

        let (kept, idx) = prune_queue(q, 2, |_| false);
        assert_eq!((kept.len(), idx), (0, 0));
    }
}
