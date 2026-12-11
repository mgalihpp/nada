//! Play event batches: size limit and the rows worth storing.

use api_types::validate::EVENTS_PER_BATCH_MAX;
use api_types::EventBatch;

use crate::error::{AppError, AppResult};

pub fn check_batch(batch: &EventBatch) -> AppResult<()> {
    if batch.events.len() > EVENTS_PER_BATCH_MAX {
        return Err(AppError::field("events", format!("Maksimal {EVENTS_PER_BATCH_MAX} event sekali kirim")));
    }
    Ok(())
}

/// Postgres `int` for a client position; absurd values saturate instead of failing the batch.
pub fn position_ms(raw: u32) -> i32 {
    i32::try_from(raw).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::{PlayEventInput, PlayEventKind, PlaySource, TrackId};
    use uuid::Uuid;

    fn batch(n: usize) -> EventBatch {
        let event = PlayEventInput {
            track_id: TrackId(Uuid::now_v7()),
            event: PlayEventKind::Start,
            position_ms: 0,
            source: PlaySource::Search,
        };
        EventBatch { events: vec![event; n] }
    }

    #[test]
    fn batch_limit_is_inclusive() {
        assert!(check_batch(&batch(0)).is_ok());
        assert!(check_batch(&batch(EVENTS_PER_BATCH_MAX)).is_ok());
        assert!(matches!(check_batch(&batch(EVENTS_PER_BATCH_MAX + 1)), Err(AppError::Validation(_))));
    }

    #[test]
    fn position_saturates() {
        assert_eq!(position_ms(1500), 1500);
        assert_eq!(position_ms(u32::MAX), i32::MAX);
    }
}
