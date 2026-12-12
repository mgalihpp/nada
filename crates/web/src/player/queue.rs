//! The play queue as plain data: what is playing, what the user added ("Kamu tambahkan"), and
//! what comes next from the context ("Berikutnya dari <label>"). No DOM, no signals, so every rule
//! here is covered by native tests.

use std::collections::HashMap;

use api_types::{PlayContext, PlayerStateDto, QueueEntry, RepeatMode, TrackId, TrackSummary};
use serde::{Deserialize, Serialize};

/// Restart instead of going back when the track has played longer than this.
pub const PREV_RESTART_MS: u32 = 3_000;

/// Stable key of one queue entry. The same track can sit in the queue twice, so reorder, remove
/// and undo address entries, never tracks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ItemId(pub u64);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QueueItem {
    pub id: ItemId,
    pub track: TrackSummary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Section {
    /// "Kamu tambahkan": play next / add to queue. Always plays before the context.
    Added,
    /// "Berikutnya dari ...": the list the user started playing from.
    Context,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Slot {
    item: QueueItem,
    from: Section,
}

/// Why the queue moves forward. Repeat-one only replays on a natural end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Advance {
    User,
    Ended,
}

/// What the audio engine should do after a queue operation.
// Steps are returned and consumed at once, never stored, so the larger variant costs nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Play(QueueItem),
    Restart,
    /// Nothing left to play. The current track stays so the UI keeps showing it.
    End,
}

/// Undo token for a removed entry.
#[derive(Debug, Clone, PartialEq)]
pub struct Removed {
    pub item: QueueItem,
    pub section: Section,
    pub index: usize,
    context_index: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Queue {
    next_id: u64,
    rng: u64,
    current: Option<Slot>,
    /// Played entries, most recent last.
    history: Vec<Slot>,
    added: Vec<QueueItem>,
    /// Context entries still to play, in play order (shuffled when shuffle is on).
    upcoming: Vec<QueueItem>,
    /// Context entries in their original order, kept to restore order when shuffle turns off
    /// and to refill the queue on repeat-all.
    context_items: Vec<QueueItem>,
    context: Option<PlayContext>,
    shuffle: bool,
    repeat: RepeatMode,
}

impl Default for Queue {
    fn default() -> Self {
        Self::new(0x9E37_79B9_7F4A_7C15)
    }
}

impl Queue {
    pub fn new(seed: u64) -> Self {
        Self {
            next_id: 1,
            rng: seed | 1,
            current: None,
            history: Vec::new(),
            added: Vec::new(),
            upcoming: Vec::new(),
            context_items: Vec::new(),
            context: None,
            shuffle: false,
            repeat: RepeatMode::Off,
        }
    }

    // ------------------------------------------------------------ reads

    pub fn current(&self) -> Option<&QueueItem> {
        self.current.as_ref().map(|s| &s.item)
    }

    pub fn current_section(&self) -> Option<Section> {
        self.current.as_ref().map(|s| s.from)
    }

    pub fn added(&self) -> &[QueueItem] {
        &self.added
    }

    pub fn upcoming(&self) -> &[QueueItem] {
        &self.upcoming
    }

    pub fn context(&self) -> Option<&PlayContext> {
        self.context.as_ref()
    }

    pub fn shuffle(&self) -> bool {
        self.shuffle
    }

    pub fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    pub fn has_previous(&self) -> bool {
        !self.history.is_empty()
    }

    pub fn is_empty(&self) -> bool {
        self.current.is_none() && self.added.is_empty() && self.upcoming.is_empty()
    }

    /// The entry a natural end would play next, for prefetching and "Berikutnya di antrean".
    pub fn peek_next(&self) -> Option<&QueueItem> {
        if self.repeat == RepeatMode::One {
            return self.current();
        }
        self.added
            .first()
            .or_else(|| self.upcoming.first())
            .or_else(|| (self.repeat == RepeatMode::All).then(|| self.context_items.first()).flatten())
    }

    /// Every track the queue references, for syncing like state.
    pub fn tracks_mut(&mut self) -> impl Iterator<Item = &mut TrackSummary> {
        self.current
            .iter_mut()
            .map(|s| &mut s.item.track)
            .chain(self.history.iter_mut().map(|s| &mut s.item.track))
            .chain(self.added.iter_mut().map(|i| &mut i.track))
            .chain(self.upcoming.iter_mut().map(|i| &mut i.track))
            .chain(self.context_items.iter_mut().map(|i| &mut i.track))
    }

    // ------------------------------------------------------------ starting playback

    /// Plays `tracks[index]` now and makes the rest of `tracks` the context. User-added entries
    /// survive, like in Spotify.
    pub fn play_now(&mut self, tracks: Vec<TrackSummary>, index: usize, context: PlayContext) -> Option<QueueItem> {
        if tracks.is_empty() {
            return None;
        }
        let index = index.min(tracks.len() - 1);
        let items: Vec<QueueItem> = tracks.into_iter().map(|t| self.item(t)).collect();
        let picked = items[index].clone();
        self.context_items = items.clone();
        self.context = Some(context);
        self.history.clear();
        if self.shuffle {
            let mut rest: Vec<QueueItem> = items.into_iter().filter(|i| i.id != picked.id).collect();
            self.shuffle_in_place(&mut rest);
            self.upcoming = rest;
        } else {
            let mut items = items;
            self.upcoming = items.split_off(index + 1);
            items.pop();
            self.history = items.into_iter().map(|item| Slot { item, from: Section::Context }).collect();
        }
        self.current = Some(Slot { item: picked.clone(), from: Section::Context });
        Some(picked)
    }

    /// "Putar berikutnya": the tracks play right after the current one, in the given order.
    pub fn play_next(&mut self, tracks: Vec<TrackSummary>) -> Vec<ItemId> {
        let items: Vec<QueueItem> = tracks.into_iter().map(|t| self.item(t)).collect();
        let ids = items.iter().map(|i| i.id).collect();
        self.added.splice(0..0, items);
        ids
    }

    /// "Tambah ke antrean": the tracks play after everything the user already added.
    pub fn add_to_queue(&mut self, tracks: Vec<TrackSummary>) -> Vec<ItemId> {
        let items: Vec<QueueItem> = tracks.into_iter().map(|t| self.item(t)).collect();
        let ids = items.iter().map(|i| i.id).collect();
        self.added.extend(items);
        ids
    }

    /// Appends tracks to the context, e.g. autoplay of similar songs when the queue runs out.
    pub fn extend_context(&mut self, tracks: Vec<TrackSummary>, context: PlayContext) {
        let items: Vec<QueueItem> = tracks.into_iter().map(|t| self.item(t)).collect();
        self.context_items.extend(items.iter().cloned());
        self.upcoming.extend(items);
        self.context = Some(context);
    }

    // ------------------------------------------------------------ moving

    pub fn advance(&mut self, why: Advance) -> Step {
        if why == Advance::Ended && self.repeat == RepeatMode::One && self.current.is_some() {
            return Step::Restart;
        }
        let next = if !self.added.is_empty() {
            Some(Slot { item: self.added.remove(0), from: Section::Added })
        } else if !self.upcoming.is_empty() {
            Some(Slot { item: self.upcoming.remove(0), from: Section::Context })
        } else if self.repeat != RepeatMode::Off && !self.context_items.is_empty() {
            let mut refill = self.context_items.clone();
            if self.shuffle {
                self.shuffle_in_place(&mut refill);
            }
            self.upcoming = refill;
            Some(Slot { item: self.upcoming.remove(0), from: Section::Context })
        } else {
            None
        };
        match next {
            Some(slot) => {
                let item = slot.item.clone();
                if let Some(old) = self.current.replace(slot) {
                    self.history.push(old);
                }
                Step::Play(item)
            }
            None => Step::End,
        }
    }

    /// Previous: restarts when more than 3 s have played or nothing was played before.
    pub fn previous(&mut self, position_ms: u32) -> Step {
        if position_ms > PREV_RESTART_MS || self.history.is_empty() || self.current.is_none() {
            return Step::Restart;
        }
        let prev = self.history.pop().expect("checked non-empty");
        let item = prev.item.clone();
        if let Some(cur) = self.current.replace(prev) {
            match cur.from {
                Section::Added => self.added.insert(0, cur.item),
                Section::Context => self.upcoming.insert(0, cur.item),
            }
        }
        Step::Play(item)
    }

    /// Plays an entry picked from the queue view. Entries in front of it in the same section
    /// are skipped.
    pub fn jump_to(&mut self, id: ItemId) -> Option<QueueItem> {
        let slot = if let Some(i) = self.added.iter().position(|x| x.id == id) {
            self.added.drain(..i);
            Slot { item: self.added.remove(0), from: Section::Added }
        } else {
            let i = self.upcoming.iter().position(|x| x.id == id)?;
            self.upcoming.drain(..i);
            Slot { item: self.upcoming.remove(0), from: Section::Context }
        };
        let item = slot.item.clone();
        if let Some(old) = self.current.replace(slot) {
            self.history.push(old);
        }
        Some(item)
    }

    // ------------------------------------------------------------ modes

    pub fn set_repeat(&mut self, mode: RepeatMode) {
        self.repeat = mode;
    }

    pub fn cycle_repeat(&mut self) -> RepeatMode {
        self.repeat = self.repeat.next();
        self.repeat
    }

    /// Shuffle keeps the current track and reshuffles only what is upcoming. Turning it off
    /// continues in the original order from the last context track played.
    pub fn set_shuffle(&mut self, on: bool) {
        if on == self.shuffle {
            return;
        }
        self.shuffle = on;
        if on {
            let mut up = std::mem::take(&mut self.upcoming);
            self.shuffle_in_place(&mut up);
            self.upcoming = up;
            return;
        }
        let anchor = self
            .current
            .iter()
            .chain(self.history.iter().rev())
            .find(|s| s.from == Section::Context)
            .map(|s| s.item.id);
        let current_id = self.current().map(|c| c.id);
        let start = anchor.and_then(|a| self.context_items.iter().position(|i| i.id == a)).map_or(0, |p| p + 1);
        self.upcoming =
            self.context_items[start..].iter().filter(|i| Some(i.id) != current_id).cloned().collect();
    }

    pub fn toggle_shuffle(&mut self) -> bool {
        self.set_shuffle(!self.shuffle);
        self.shuffle
    }

    // ------------------------------------------------------------ editing

    /// Removes a queued entry. The playing entry cannot be removed.
    pub fn remove(&mut self, id: ItemId) -> Option<Removed> {
        if let Some(index) = self.added.iter().position(|i| i.id == id) {
            let item = self.added.remove(index);
            return Some(Removed { item, section: Section::Added, index, context_index: None });
        }
        let index = self.upcoming.iter().position(|i| i.id == id)?;
        let item = self.upcoming.remove(index);
        let context_index = self.context_items.iter().position(|i| i.id == id);
        if let Some(ci) = context_index {
            self.context_items.remove(ci);
        }
        Some(Removed { item, section: Section::Context, index, context_index })
    }

    /// Puts a removed entry back where it was.
    pub fn undo_remove(&mut self, removed: Removed) {
        match removed.section {
            Section::Added => {
                let at = removed.index.min(self.added.len());
                self.added.insert(at, removed.item);
            }
            Section::Context => {
                if let Some(ci) = removed.context_index {
                    let at = ci.min(self.context_items.len());
                    self.context_items.insert(at, removed.item.clone());
                }
                let at = removed.index.min(self.upcoming.len());
                self.upcoming.insert(at, removed.item);
            }
        }
    }

    /// "Kosongkan": drops every user-added entry and returns them for Undo.
    pub fn clear_added(&mut self) -> Vec<QueueItem> {
        std::mem::take(&mut self.added)
    }

    /// Swaps in fresh copies of tracks we hold. The queue is persisted with full track snapshots,
    /// so without this a restored queue keeps stale covers, colours and signed URLs. Returns
    /// whether anything changed.
    pub fn refresh_tracks(&mut self, fresh: &[TrackSummary]) -> bool {
        let mut changed = false;
        for track in self.tracks_mut() {
            if let Some(t) = fresh.iter().find(|t| t.id == track.id)
                && t != track
            {
                *track = t.clone();
                changed = true;
            }
        }
        changed
    }

    pub fn restore_added(&mut self, items: Vec<QueueItem>) {
        self.added.splice(0..0, items);
    }

    /// Moves an entry to `index` of `to`, across sections if needed (drag in the queue view).
    pub fn move_item(&mut self, id: ItemId, to: Section, index: usize) -> bool {
        let (item, from) = if let Some(i) = self.added.iter().position(|x| x.id == id) {
            (self.added.remove(i), Section::Added)
        } else if let Some(i) = self.upcoming.iter().position(|x| x.id == id) {
            (self.upcoming.remove(i), Section::Context)
        } else {
            return false;
        };
        match to {
            Section::Added => {
                if from == Section::Context {
                    self.context_items.retain(|i| i.id != id);
                }
                let at = index.min(self.added.len());
                self.added.insert(at, item);
            }
            Section::Context => {
                let at = index.min(self.upcoming.len());
                self.upcoming.insert(at, item.clone());
                if self.shuffle {
                    if from == Section::Added {
                        self.context_items.push(item);
                    }
                } else {
                    // Unshuffled, the original order follows what the user arranged.
                    let upcoming_ids: Vec<ItemId> = self.upcoming.iter().map(|i| i.id).collect();
                    let mut ordered: Vec<QueueItem> =
                        self.context_items.iter().filter(|i| !upcoming_ids.contains(&i.id)).cloned().collect();
                    ordered.extend(self.upcoming.iter().cloned());
                    self.context_items = ordered;
                }
            }
        }
        true
    }

    // ------------------------------------------------------------ server sync

    /// Flattens the queue for `PUT /me/queue`: history, current, added, upcoming.
    pub fn to_dto(&self, position_ms: u32, device_id: &str) -> PlayerStateDto {
        let pos: HashMap<ItemId, u32> = self.context_items.iter().enumerate().map(|(i, it)| (it.id, i as u32)).collect();
        let context = |i: &QueueItem| QueueEntry { track_id: i.track.id, user_added: false, context_pos: pos.get(&i.id).copied() };
        let entry = |s: &Slot| match s.from {
            Section::Added => QueueEntry { track_id: s.item.track.id, user_added: true, context_pos: None },
            Section::Context => context(&s.item),
        };
        let mut queue: Vec<QueueEntry> = self.history.iter().map(entry).collect();
        let idx = queue.len() as u32;
        queue.extend(self.current.iter().map(entry));
        queue.extend(self.added.iter().map(|i| QueueEntry { track_id: i.track.id, user_added: true, context_pos: None }));
        queue.extend(self.upcoming.iter().map(context));
        PlayerStateDto {
            queue,
            idx,
            position_ms,
            shuffle: self.shuffle,
            repeat: self.repeat,
            device_id: device_id.to_string(),
            context: self.context.clone(),
            updated_at: None,
        }
    }

    /// Rebuilds a queue from `GET /me/queue`. Entries whose track is missing from `tracks`
    /// (deleted or no longer visible) are dropped.
    pub fn from_dto(dto: &PlayerStateDto, tracks: &[TrackSummary], seed: u64) -> Self {
        let by_id: HashMap<TrackId, &TrackSummary> = tracks.iter().map(|t| (t.id, t)).collect();
        let mut q = Queue::new(seed);
        q.shuffle = dto.shuffle;
        q.repeat = dto.repeat;
        q.context = dto.context.clone();
        let idx = dto.idx as usize;
        let mut context: Vec<(u32, QueueItem)> = Vec::new();
        for (i, entry) in dto.queue.iter().enumerate() {
            let Some(track) = by_id.get(&entry.track_id) else { continue };
            let item = q.item((*track).clone());
            let from = if entry.user_added { Section::Added } else { Section::Context };
            if from == Section::Context {
                context.push((entry.context_pos.unwrap_or(u32::MAX), item.clone()));
            }
            if i < idx {
                q.history.push(Slot { item, from });
            } else if i == idx {
                q.current = Some(Slot { item, from });
            } else if from == Section::Added {
                q.added.push(item);
            } else {
                q.upcoming.push(item);
            }
        }
        // Stable: entries saved before context_pos existed keep their queue order.
        context.sort_by_key(|(p, _)| *p);
        q.context_items = context.into_iter().map(|(_, it)| it).collect();
        if q.current.is_none() {
            q.advance(Advance::User);
        }
        q
    }

    // ------------------------------------------------------------ internals

    fn item(&mut self, track: TrackSummary) -> QueueItem {
        let id = ItemId(self.next_id);
        self.next_id += 1;
        QueueItem { id, track }
    }

    fn next_rand(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn shuffle_in_place(&mut self, items: &mut [QueueItem]) {
        for i in (1..items.len()).rev() {
            let j = (self.next_rand() % (i as u64 + 1)) as usize;
            items.swap(i, j);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use api_types::{ArtistId, ArtistRef, PlaySource, TrackStatus, UserId, UserRef, Visibility};

    pub(crate) fn track(n: u32) -> TrackSummary {
        TrackSummary {
            id: format!("00000000-0000-0000-0000-{n:012}").parse().unwrap(),
            title: format!("Lagu {n}"),
            artist: ArtistRef { id: ArtistId::default(), name: "Kala Biru".into() },
            album: None,
            duration_ms: 200_000,
            cover: None,
            category: None,
            uploader: UserRef { id: UserId::default(), username: "stunob".into(), display_name: "Stunob".into(), avatar_url: None },
            visibility: Visibility::Public,
            status: TrackStatus::Ready,
            liked: false,
            has_lyrics: false,
            play_count: 0,
            created_at: time::OffsetDateTime::UNIX_EPOCH,
        }
    }

    fn ctx() -> PlayContext {
        PlayContext { source: PlaySource::Playlist, label: "Senja Pulang Kantor".into(), href: None }
    }

    fn tracks(n: u32) -> Vec<TrackSummary> {
        (1..=n).map(track).collect()
    }

    #[test]
    fn refresh_tracks_replaces_stale_snapshots_everywhere() {
        let mut q = Queue::new(7);
        q.play_now(tracks(3), 0, ctx());
        q.play_next(vec![track(9)]);
        let mut fresh = track(1);
        fresh.cover = Some(api_types::Cover { small: "s".into(), medium: "m".into(), large: "l".into(), color: Some("#373129".into()) });
        let mut fresh3 = track(3);
        fresh3.title = "Lagu 3 baru".into();

        assert!(q.refresh_tracks(&[fresh.clone(), fresh3]));
        assert_eq!(q.current().unwrap().track, fresh);
        assert!(q.upcoming().iter().any(|i| i.track.title == "Lagu 3 baru"));
        assert!(!q.refresh_tracks(&[fresh]), "nothing new, nothing changed");
    }

    fn titles(items: &[QueueItem]) -> Vec<String> {
        items.iter().map(|i| i.track.title.clone()).collect()
    }

    fn cur(q: &Queue) -> String {
        q.current().unwrap().track.title.clone()
    }

    fn play(step: Step) -> String {
        match step {
            Step::Play(i) => i.track.title,
            other => panic!("expected Play, got {other:?}"),
        }
    }

    #[test]
    fn play_now_starts_at_index_and_queues_the_rest_of_the_context() {
        let mut q = Queue::new(7);
        q.play_now(tracks(5), 2, ctx());
        assert_eq!(cur(&q), "Lagu 3");
        assert_eq!(titles(q.upcoming()), ["Lagu 4", "Lagu 5"]);
        assert_eq!(q.context().unwrap().label, "Senja Pulang Kantor");
        assert_eq!(play(q.previous(0)), "Lagu 2", "earlier context tracks are reachable with prev");
    }

    #[test]
    fn user_added_plays_before_context_and_play_next_goes_first() {
        let mut q = Queue::new(7);
        q.play_now(tracks(3), 0, ctx());
        q.add_to_queue(vec![track(10)]);
        q.play_next(vec![track(11), track(12)]);
        assert_eq!(titles(q.added()), ["Lagu 11", "Lagu 12", "Lagu 10"]);
        assert_eq!(play(q.advance(Advance::User)), "Lagu 11");
        assert_eq!(play(q.advance(Advance::User)), "Lagu 12");
        assert_eq!(play(q.advance(Advance::User)), "Lagu 10");
        assert_eq!(play(q.advance(Advance::User)), "Lagu 2");
    }

    #[test]
    fn previous_restarts_after_three_seconds_and_goes_back_before() {
        let mut q = Queue::new(7);
        q.play_now(tracks(3), 0, ctx());
        q.advance(Advance::User);
        assert_eq!(q.previous(3_001), Step::Restart);
        assert_eq!(cur(&q), "Lagu 2", "restart keeps the track");
        assert_eq!(play(q.previous(3_000)), "Lagu 1");
        assert_eq!(titles(q.upcoming()), ["Lagu 2", "Lagu 3"], "the left track goes back to the front");
        assert_eq!(q.previous(0), Step::Restart, "nothing before the first track");
    }

    #[test]
    fn previous_returns_a_user_added_track_to_its_own_section() {
        let mut q = Queue::new(7);
        q.play_now(tracks(2), 0, ctx());
        q.add_to_queue(vec![track(9)]);
        q.advance(Advance::User);
        q.advance(Advance::User);
        assert_eq!(cur(&q), "Lagu 2");
        assert_eq!(play(q.previous(0)), "Lagu 9");
        assert_eq!(play(q.previous(0)), "Lagu 1");
        assert_eq!(titles(q.added()), ["Lagu 9"]);
        assert_eq!(titles(q.upcoming()), ["Lagu 2"]);
    }

    #[test]
    fn repeat_one_replays_on_end_but_next_advances() {
        let mut q = Queue::new(7);
        q.play_now(tracks(3), 0, ctx());
        q.set_repeat(RepeatMode::One);
        assert_eq!(q.advance(Advance::Ended), Step::Restart);
        assert_eq!(cur(&q), "Lagu 1");
        assert_eq!(play(q.advance(Advance::User)), "Lagu 2");
    }

    #[test]
    fn repeat_off_ends_and_repeat_all_wraps_to_the_context_start() {
        let mut q = Queue::new(7);
        q.play_now(tracks(2), 1, ctx());
        assert_eq!(q.advance(Advance::Ended), Step::End);
        assert_eq!(cur(&q), "Lagu 2", "the last track stays visible");
        q.set_repeat(RepeatMode::All);
        assert_eq!(play(q.advance(Advance::Ended)), "Lagu 1");
        assert_eq!(titles(q.upcoming()), ["Lagu 2"]);
    }

    #[test]
    fn repeat_cycles_off_all_one() {
        let mut q = Queue::new(7);
        assert_eq!(q.cycle_repeat(), RepeatMode::All);
        assert_eq!(q.cycle_repeat(), RepeatMode::One);
        assert_eq!(q.cycle_repeat(), RepeatMode::Off);
    }

    #[test]
    fn shuffle_keeps_current_reshuffles_upcoming_and_restores_order_when_off() {
        let mut q = Queue::new(42);
        q.play_now(tracks(10), 3, ctx());
        q.add_to_queue(vec![track(99)]);
        q.set_shuffle(true);
        assert_eq!(cur(&q), "Lagu 4", "current survives shuffle");
        assert_eq!(titles(q.added()), ["Lagu 99"], "user-added order is never shuffled");
        let shuffled = titles(q.upcoming());
        let mut sorted = shuffled.clone();
        sorted.sort();
        let mut expected: Vec<String> = (5..=10).map(|i| format!("Lagu {i}")).collect();
        expected.sort();
        assert_eq!(sorted, expected, "same upcoming tracks");
        assert_ne!(shuffled, ["Lagu 5", "Lagu 6", "Lagu 7", "Lagu 8", "Lagu 9", "Lagu 10"], "order changed");

        q.set_shuffle(false);
        assert_eq!(titles(q.upcoming()), ["Lagu 5", "Lagu 6", "Lagu 7", "Lagu 8", "Lagu 9", "Lagu 10"]);
    }

    #[test]
    fn shuffle_off_continues_after_the_track_now_playing() {
        let mut q = Queue::new(3);
        q.set_shuffle(true);
        q.play_now(tracks(6), 0, ctx());
        assert_eq!(cur(&q), "Lagu 1");
        let next = play(q.advance(Advance::User));
        q.set_shuffle(false);
        let n: usize = next.trim_start_matches("Lagu ").parse().unwrap();
        let expected: Vec<String> = (n + 1..=6).map(|i| format!("Lagu {i}")).collect();
        assert_eq!(titles(q.upcoming()), expected);
    }

    #[test]
    fn shuffle_is_deterministic_for_a_seed() {
        let run = |seed| {
            let mut q = Queue::new(seed);
            q.set_shuffle(true);
            q.play_now(tracks(8), 0, ctx());
            titles(q.upcoming())
        };
        assert_eq!(run(5), run(5));
    }

    #[test]
    fn remove_and_undo_restore_position_in_both_sections() {
        let mut q = Queue::new(7);
        q.play_now(tracks(4), 0, ctx());
        q.add_to_queue(vec![track(8), track(9)]);
        let r = q.remove(q.added()[0].id).unwrap();
        assert_eq!(titles(q.added()), ["Lagu 9"]);
        q.undo_remove(r);
        assert_eq!(titles(q.added()), ["Lagu 8", "Lagu 9"]);

        let r = q.remove(q.upcoming()[1].id).unwrap();
        assert_eq!(titles(q.upcoming()), ["Lagu 2", "Lagu 4"]);
        q.set_repeat(RepeatMode::All);
        q.undo_remove(r);
        assert_eq!(titles(q.upcoming()), ["Lagu 2", "Lagu 3", "Lagu 4"]);
    }

    #[test]
    fn removed_context_track_stays_gone_after_unshuffle() {
        let mut q = Queue::new(7);
        q.play_now(tracks(4), 0, ctx());
        let id = q.upcoming()[0].id;
        q.remove(id);
        q.set_shuffle(true);
        q.set_shuffle(false);
        assert_eq!(titles(q.upcoming()), ["Lagu 3", "Lagu 4"]);
    }

    #[test]
    fn playing_entry_cannot_be_removed() {
        let mut q = Queue::new(7);
        let now = q.play_now(tracks(2), 0, ctx()).unwrap();
        assert!(q.remove(now.id).is_none());
    }

    #[test]
    fn clear_added_and_restore() {
        let mut q = Queue::new(7);
        q.play_now(tracks(2), 0, ctx());
        q.add_to_queue(vec![track(8), track(9)]);
        let cleared = q.clear_added();
        assert!(q.added().is_empty());
        q.restore_added(cleared);
        assert_eq!(titles(q.added()), ["Lagu 8", "Lagu 9"]);
    }

    #[test]
    fn move_item_reorders_within_and_across_sections() {
        let mut q = Queue::new(7);
        q.play_now(tracks(4), 0, ctx());
        q.add_to_queue(vec![track(8)]);
        let last = q.upcoming()[2].id;
        assert!(q.move_item(last, Section::Context, 0));
        assert_eq!(titles(q.upcoming()), ["Lagu 4", "Lagu 2", "Lagu 3"]);
        q.set_shuffle(true);
        q.set_shuffle(false);
        assert_eq!(titles(q.upcoming()), ["Lagu 4", "Lagu 2", "Lagu 3"], "unshuffled order follows the drag");

        let added = q.added()[0].id;
        assert!(q.move_item(added, Section::Context, 1));
        assert!(q.added().is_empty());
        assert_eq!(titles(q.upcoming()), ["Lagu 4", "Lagu 8", "Lagu 2", "Lagu 3"]);

        let ctx_item = q.upcoming()[0].id;
        assert!(q.move_item(ctx_item, Section::Added, 0));
        assert_eq!(titles(q.added()), ["Lagu 4"]);
        assert!(!q.move_item(ItemId(9999), Section::Added, 0));
    }

    #[test]
    fn jump_to_skips_entries_in_front_of_it() {
        let mut q = Queue::new(7);
        q.play_now(tracks(5), 0, ctx());
        q.add_to_queue(vec![track(8), track(9)]);
        let target = q.upcoming()[2].id;
        assert_eq!(q.jump_to(target).unwrap().track.title, "Lagu 4");
        assert_eq!(titles(q.added()), ["Lagu 8", "Lagu 9"], "user-added survive a context jump");
        assert_eq!(titles(q.upcoming()), ["Lagu 5"]);
        let target = q.added()[1].id;
        assert_eq!(q.jump_to(target).unwrap().track.title, "Lagu 9");
        assert!(q.added().is_empty());
        assert_eq!(play(q.previous(0)), "Lagu 4");
    }

    #[test]
    fn peek_next_matches_what_a_natural_end_plays() {
        let mut q = Queue::new(7);
        q.play_now(tracks(2), 1, ctx());
        assert!(q.peek_next().is_none());
        q.set_repeat(RepeatMode::All);
        assert_eq!(q.peek_next().unwrap().track.title, "Lagu 1");
        q.add_to_queue(vec![track(9)]);
        assert_eq!(q.peek_next().unwrap().track.title, "Lagu 9");
        q.set_repeat(RepeatMode::One);
        assert_eq!(q.peek_next().unwrap().track.title, "Lagu 2");
    }

    #[test]
    fn extend_context_feeds_autoplay_after_the_end() {
        let mut q = Queue::new(7);
        q.play_now(tracks(1), 0, ctx());
        assert_eq!(q.advance(Advance::Ended), Step::End);
        let radio = PlayContext { source: PlaySource::Other, label: "Mirip Lagu 1".into(), href: None };
        q.extend_context(vec![track(20), track(21)], radio);
        assert_eq!(play(q.advance(Advance::Ended)), "Lagu 20");
        assert_eq!(q.context().unwrap().label, "Mirip Lagu 1");
    }

    #[test]
    fn dto_round_trip_keeps_sections_position_and_modes() {
        let mut q = Queue::new(7);
        q.play_now(tracks(4), 1, ctx());
        q.add_to_queue(vec![track(9)]);
        q.set_repeat(RepeatMode::All);
        let dto = q.to_dto(12_345, "dev-1");
        assert_eq!(dto.idx, 1);
        assert_eq!(dto.queue.len(), 5);
        assert!(dto.queue[2].user_added);
        assert_eq!(dto.position_ms, 12_345);

        let mut all = tracks(4);
        all.push(track(9));
        let back = Queue::from_dto(&dto, &all, 1);
        assert_eq!(cur(&back), "Lagu 2");
        assert_eq!(titles(back.added()), ["Lagu 9"]);
        assert_eq!(titles(back.upcoming()), ["Lagu 3", "Lagu 4"]);
        assert_eq!(back.repeat(), RepeatMode::All);
        assert!(back.has_previous());
    }

    #[test]
    fn shuffled_queue_unshuffles_after_a_reload() {
        let mut q = Queue::new(42);
        q.play_now(tracks(8), 0, ctx());
        q.set_shuffle(true);
        let back = Queue::from_dto(&q.to_dto(0, "d"), &tracks(8), 9);
        assert_eq!(titles(back.upcoming()), titles(q.upcoming()), "the shuffled order is what plays next");
        let mut back = back;
        back.set_shuffle(false);
        assert_eq!(titles(back.upcoming()), (2..=8).map(|i| format!("Lagu {i}")).collect::<Vec<_>>());
    }

    #[test]
    fn from_dto_drops_tracks_that_are_gone() {
        let mut q = Queue::new(7);
        q.play_now(tracks(3), 0, ctx());
        let dto = q.to_dto(0, "d");
        let only_two: Vec<TrackSummary> = vec![track(2), track(3)];
        let back = Queue::from_dto(&dto, &only_two, 1);
        assert_eq!(cur(&back), "Lagu 2", "the missing current track falls through to the next");
        assert_eq!(titles(back.upcoming()), ["Lagu 3"]);
    }

    #[test]
    fn queue_survives_json_persistence() {
        let mut q = Queue::new(7);
        q.play_now(tracks(3), 0, ctx());
        q.add_to_queue(vec![track(9)]);
        let json = serde_json::to_string(&q).unwrap();
        let back: Queue = serde_json::from_str(&json).unwrap();
        assert_eq!(back, q);
    }
}
