//! Play events (start, skip, complete, error) wait in a buffer and go to `POST /events` in
//! batches of at most 50.

use api_types::PlayEventInput;

pub const MAX_BATCH: usize = 50;
/// Events kept while the server is unreachable; older ones are dropped first.
pub const MAX_PENDING: usize = 500;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct EventBuffer {
    pending: Vec<PlayEventInput>,
}

impl EventBuffer {
    pub fn push(&mut self, event: PlayEventInput) {
        self.pending.push(event);
        if self.pending.len() > MAX_PENDING {
            let over = self.pending.len() - MAX_PENDING;
            self.pending.drain(..over);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    pub fn len(&self) -> usize {
        self.pending.len()
    }

    /// Takes the oldest batch to send.
    pub fn take_batch(&mut self) -> Vec<PlayEventInput> {
        let n = self.pending.len().min(MAX_BATCH);
        self.pending.drain(..n).collect()
    }

    /// Puts a batch that failed to send back in front, keeping order.
    pub fn restore(&mut self, batch: Vec<PlayEventInput>) {
        self.pending.splice(0..0, batch);
        if self.pending.len() > MAX_PENDING {
            let over = self.pending.len() - MAX_PENDING;
            self.pending.drain(..over);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::{PlayEventKind, PlaySource, TrackId};

    fn ev(ms: u32) -> PlayEventInput {
        PlayEventInput { track_id: TrackId::default(), event: PlayEventKind::Start, position_ms: ms, source: PlaySource::Other }
    }

    #[test]
    fn batches_cap_at_fifty_and_keep_order() {
        let mut b = EventBuffer::default();
        for i in 0..120 {
            b.push(ev(i));
        }
        let first = b.take_batch();
        assert_eq!(first.len(), 50);
        assert_eq!(first[0].position_ms, 0);
        assert_eq!(b.len(), 70);
        b.restore(first);
        assert_eq!(b.take_batch()[49].position_ms, 49, "a failed batch goes back in front");
    }

    #[test]
    fn oldest_events_drop_when_offline_too_long() {
        let mut b = EventBuffer::default();
        for i in 0..(MAX_PENDING as u32 + 10) {
            b.push(ev(i));
        }
        assert_eq!(b.len(), MAX_PENDING);
        assert_eq!(b.take_batch()[0].position_ms, 10);
    }
}
