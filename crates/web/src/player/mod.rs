//! The player: one `Player` in context, created in the root component so it outlives every
//! page, dialog and the shell itself. Queue rules live in `queue`; this module drives the audio
//! engine, Media Session, play events, persistence and cross-device sync.

pub mod events;
pub mod queue;

use api_types::{
    PlayContext, PlayEventInput, PlayEventKind, PlaySource, Playback, RepeatMode, TrackId, TrackSummary,
};
use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use futures_channel::mpsc::{unbounded, UnboundedSender};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};

use self::events::EventBuffer;
use self::queue::{Advance, ItemId, Queue, QueueItem, Removed, Section, Step};
use crate::platform::audio::{self, AudioEvent};
use crate::platform::media_session::{self, MediaAction, Metadata};
use crate::platform::{self, offline, storage};
use crate::prefs::Prefs;
use crate::session::{Auth, Session};
use crate::ui::toast::Toaster;

const PERSIST_KEY: &str = "nada.player.v1";
const DEVICE_KEY: &str = "nada.device";
/// Prefetch the next playback URL this long before the end.
const PREFETCH_MS: u32 = 15_000;
/// A signed URL closer than this to expiry is fetched again.
const URL_MARGIN_SECS: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Idle,
    Loading,
    Playing,
    Paused,
    Buffering,
}

#[derive(Serialize, Deserialize)]
struct Persisted {
    queue: Queue,
    position_ms: u32,
    volume: f32,
    muted: bool,
}

/// Non-reactive bookkeeping. Nothing renders from it, so it is only read with `peek`.
#[derive(Default)]
struct Runtime {
    /// Bumped on every load; async results for an older generation are dropped.
    epoch: u64,
    loaded: Option<(ItemId, Playback)>,
    prefetched: Option<(TrackId, Playback)>,
    prefetching: Option<TrackId>,
    retried: bool,
    started: bool,
    events: EventBuffer,
    dirty: bool,
    last_persist: f64,
    last_sync: f64,
    last_media_pos: f64,
    audio_tx: Option<UnboundedSender<AudioEvent>>,
    device: String,
    resume_checked_for: Option<api_types::UserId>,
    /// `updated_at` of the server's queue as last seen; echoed on PUT as the version token.
    server_version: Option<api_types::Timestamp>,
    /// Version of a remote queue already offered for resume, so the toast shows once.
    offered: Option<api_types::Timestamp>,
}

#[derive(Clone, Copy)]
pub struct Player {
    pub queue: Signal<Queue>,
    pub status: Signal<Status>,
    pub position_ms: Signal<u32>,
    pub duration_ms: Signal<u32>,
    pub volume: Signal<f32>,
    pub muted: Signal<bool>,
    rt: Signal<Runtime>,
    prefs: Prefs,
    session: Session,
    toaster: Toaster,
}

pub fn use_player() -> Player {
    use_context()
}

impl Player {
    /// Creates the player in the root component. Restores the last queue (paused).
    pub fn provide(prefs: Prefs, session: Session, toaster: Toaster) -> Player {
        let saved = use_hook(|| storage::get::<Persisted>(PERSIST_KEY).map(std::rc::Rc::new));
        let queue = crate::use_root_signal(|| saved.as_ref().map(|p| p.queue.clone()).unwrap_or_else(|| Queue::new(platform::random_seed())));
        let position_ms = crate::use_root_signal(|| saved.as_ref().map_or(0, |p| p.position_ms));
        let duration_ms = crate::use_root_signal(|| queue.peek().current().map_or(0, |c| c.track.duration_ms));
        let volume = crate::use_root_signal(|| saved.as_ref().map_or(0.8, |p| p.volume));
        let muted = crate::use_root_signal(|| saved.as_ref().is_some_and(|p| p.muted));
        let status = crate::use_root_signal(|| if queue.peek().current().is_some() { Status::Paused } else { Status::Idle });
        let rt = crate::use_root_signal(|| Runtime {
            device: device_id(),
            ..Runtime::default()
        });
        let player = use_context_provider(|| Player {
            queue,
            status,
            position_ms,
            duration_ms,
            volume,
            muted,
            rt,
            prefs,
            session,
            toaster,
        });
        use_hook(move || player.start_loops());
        // Cross-device resume, once per signed-in user.
        use_effect(move || {
            if let Auth::Authed(me) = &*session.auth.read() {
                let mut rt = player.rt;
                if rt.peek().resume_checked_for != Some(me.id) {
                    rt.write().resume_checked_for = Some(me.id);
                    player.check_server_queue();
                }
            }
        });
        player
    }

    /// Hooks the audio elements to this player. Called once by the shell; idempotent.
    pub fn attach_engine(self) {
        if let Some(tx) = self.rt.peek().audio_tx.clone() {
            audio::attach(tx);
            audio::set_volume(self.effective_volume());
        }
    }

    // ------------------------------------------------------------ reads

    pub fn current(&self) -> Option<TrackSummary> {
        self.queue.read().current().map(|c| c.track.clone())
    }

    pub fn current_id(&self) -> Option<TrackId> {
        self.queue.read().current().map(|c| c.track.id)
    }

    pub fn is_playing(&self) -> bool {
        matches!(*self.status.read(), Status::Playing | Status::Buffering | Status::Loading)
    }

    pub fn context(&self) -> Option<PlayContext> {
        self.queue.read().context().cloned()
    }

    // ------------------------------------------------------------ starting playback

    /// Plays `tracks[index]` and queues the rest as the context ("Berikutnya dari <label>").
    pub fn play_list(self, tracks: Vec<TrackSummary>, index: usize, context: PlayContext) {
        self.leave(PlayEventKind::Skip);
        let mut queue = self.queue;
        let picked = queue.write().play_now(tracks, index, context);
        if let Some(item) = picked {
            self.load(item, 0, true);
        }
    }

    pub fn play_track(self, track: TrackSummary, context: PlayContext) {
        self.play_list(vec![track], 0, context);
    }

    /// "Putar berikutnya".
    pub fn play_next(self, tracks: Vec<TrackSummary>) {
        let n = tracks.len();
        let mut queue = self.queue;
        queue.write().play_next(tracks);
        self.after_enqueue();
        self.toaster.info(if n == 1 { "Diputar berikutnya".to_string() } else { format!("{n} lagu diputar berikutnya") });
    }

    /// "Tambah ke antrean".
    pub fn add_to_queue(self, tracks: Vec<TrackSummary>) {
        let n = tracks.len();
        let mut queue = self.queue;
        let ids = queue.write().add_to_queue(tracks);
        self.after_enqueue();
        let player = self;
        self.toaster.undo(
            if n == 1 { "Ditambahkan ke antrean".to_string() } else { format!("{n} lagu ditambahkan ke antrean") },
            move || {
                let mut queue = player.queue;
                for id in &ids {
                    queue.write().remove(*id);
                }
                player.mark_dirty();
            },
        );
    }

    fn after_enqueue(self) {
        self.mark_dirty();
        if self.queue.peek().current().is_none() {
            let mut queue = self.queue;
            let step = queue.write().advance(Advance::User);
            self.apply(step, true);
        }
    }

    // ------------------------------------------------------------ transport

    pub fn toggle(self) {
        let status = *self.status.peek();
        match status {
            Status::Playing | Status::Buffering | Status::Loading => self.pause(),
            _ => self.play(),
        }
    }

    pub fn play(self) {
        let Some(current) = self.queue.peek().current().cloned() else { return };
        let loaded = self.rt.peek().loaded.as_ref().is_some_and(|(id, _)| *id == current.id);
        if loaded {
            audio::play();
        } else {
            // Copy the position out first: `load` writes `position_ms`, so the
            // peek borrow must end before the call.
            let start_ms = *self.position_ms.peek();
            self.load(current, start_ms, true);
        }
    }

    pub fn pause(self) {
        audio::pause();
        let mut status = self.status;
        if *status.peek() == Status::Loading {
            // Cancel an in-flight load so it does not start playing later.
            self.rt.clone().write().epoch += 1;
        }
        status.set(Status::Paused);
    }

    pub fn next(self) {
        self.leave(PlayEventKind::Skip);
        let mut queue = self.queue;
        let step = queue.write().advance(Advance::User);
        self.apply(step, true);
    }

    /// Restarts when more than 3 s have played, else goes to the previous track.
    pub fn previous(self) {
        let mut queue = self.queue;
        let step = queue.write().previous(*self.position_ms.peek());
        if matches!(step, Step::Play(_)) {
            self.leave(PlayEventKind::Skip);
        }
        self.apply(step, true);
    }

    pub fn seek(self, ms: u32) {
        let dur = *self.duration_ms.peek();
        let ms = if dur > 0 { ms.min(dur.saturating_sub(250)) } else { ms };
        let mut pos = self.position_ms;
        pos.set(ms);
        audio::seek(ms);
        media_session::set_position(ms, dur);
    }

    pub fn seek_by(self, delta_ms: i32) {
        let now = *self.position_ms.peek() as i64;
        self.seek((now + delta_ms as i64).max(0) as u32);
    }

    /// Plays an entry picked from the queue view.
    pub fn jump_to(self, id: ItemId) {
        self.leave(PlayEventKind::Skip);
        let mut queue = self.queue;
        let picked = queue.write().jump_to(id);
        if let Some(item) = picked {
            self.load(item, 0, true);
        }
    }

    // ------------------------------------------------------------ modes and volume

    pub fn toggle_shuffle(self) {
        let mut queue = self.queue;
        queue.write().toggle_shuffle();
        self.mark_dirty();
    }

    pub fn cycle_repeat(self) -> RepeatMode {
        let mut queue = self.queue;
        let mode = queue.write().cycle_repeat();
        self.mark_dirty();
        mode
    }

    pub fn set_volume(self, v: f32) {
        let (mut volume, mut muted) = (self.volume, self.muted);
        volume.set(v.clamp(0.0, 1.0));
        if v > 0.0 {
            muted.set(false);
        }
        audio::set_volume(self.effective_volume());
        self.mark_dirty();
    }

    pub fn change_volume(self, delta_percent: i32) {
        let v = *self.volume.peek() + delta_percent as f32 / 100.0;
        self.set_volume(v);
    }

    pub fn toggle_mute(self) {
        let mut muted = self.muted;
        let m = !*muted.peek();
        muted.set(m);
        audio::set_volume(self.effective_volume());
        self.mark_dirty();
    }

    fn effective_volume(&self) -> f32 {
        if *self.muted.peek() { 0.0 } else { *self.volume.peek() }
    }

    // ------------------------------------------------------------ queue editing

    /// Removes an entry and offers Undo.
    pub fn remove(self, id: ItemId) {
        let mut queue = self.queue;
        let removed = queue.write().remove(id);
        let Some(removed) = removed else { return };
        self.mark_dirty();
        let player = self;
        let cell = std::rc::Rc::new(std::cell::RefCell::new(Some(removed)));
        self.toaster.undo("Dihapus dari antrean", move || {
            if let Some(r) = cell.borrow_mut().take() {
                player.undo_remove(r);
            }
        });
    }

    pub fn undo_remove(self, removed: Removed) {
        let mut queue = self.queue;
        queue.write().undo_remove(removed);
        self.mark_dirty();
    }

    /// "Kosongkan" the user-added section, with Undo.
    pub fn clear_added(self) {
        let mut queue = self.queue;
        let items = queue.write().clear_added();
        if items.is_empty() {
            return;
        }
        self.mark_dirty();
        let player = self;
        let cell = std::rc::Rc::new(std::cell::RefCell::new(Some(items)));
        self.toaster.undo("Antrean dikosongkan", move || {
            if let Some(items) = cell.borrow_mut().take() {
                let mut queue = player.queue;
                queue.write().restore_added(items);
                player.mark_dirty();
            }
        });
    }

    pub fn move_item(self, id: ItemId, to: Section, index: usize) {
        let mut queue = self.queue;
        if queue.write().move_item(id, to, index) {
            self.mark_dirty();
        }
    }

    // ------------------------------------------------------------ loading

    fn apply(self, step: Step, autoplay: bool) {
        self.mark_dirty();
        match step {
            Step::Play(item) => self.load(item, 0, autoplay),
            Step::Restart => {
                self.seek(0);
                let mut rt = self.rt;
                rt.write().started = false;
                if autoplay {
                    self.play();
                }
            }
            Step::End => self.on_queue_end(),
        }
    }

    fn load(self, item: QueueItem, start_ms: u32, autoplay: bool) {
        let mut rt = self.rt;
        let epoch = {
            let mut r = rt.write();
            r.epoch += 1;
            r.retried = false;
            r.started = false;
            r.epoch
        };
        let (mut status, mut position, mut duration) = (self.status, self.position_ms, self.duration_ms);
        status.set(if autoplay { Status::Loading } else { Status::Paused });
        position.set(start_ms);
        duration.set(item.track.duration_ms);
        self.mark_dirty();
        set_media_metadata(&item.track);
        spawn_forever(async move {
            let resolved = self.resolve(item.track.id, false).await;
            if rt.peek().epoch != epoch {
                return;
            }
            match resolved {
                Ok(pb) => {
                    let url = pb.url.clone();
                    rt.write().loaded = Some((item.id, pb));
                    audio::set_volume(self.effective_volume());
                    audio::load(&url, start_ms, autoplay);
                }
                Err(e) => {
                    status.set(Status::Paused);
                    self.record(item.track.id, PlayEventKind::Error, start_ms);
                    self.toaster.error(if e.is_network() {
                        "Lagu ini butuh internet. Coba lagi pas online.".to_string()
                    } else {
                        format!("Lagu nggak bisa diputar: {}", e.message())
                    });
                }
            }
        });
    }

    /// Where to play a track from: the offline copy, a fresh prefetched URL, or the API.
    async fn resolve(self, id: TrackId, force_fresh: bool) -> Result<Playback, crate::api::ApiError> {
        if offline::is_downloaded(id).await {
            return Ok(Playback {
                url: offline::url(id),
                expires_at: time::OffsetDateTime::now_utc() + time::Duration::days(365),
                duration_ms: 0,
                format: String::new(),
                bitrate_kbps: 0,
            });
        }
        if !force_fresh {
            let mut rt = self.rt;
            let hit = rt.write().prefetched.take().filter(|(tid, pb)| *tid == id && fresh(pb));
            if let Some((_, pb)) = hit {
                return Ok(pb);
            }
        }
        crate::api::tracks::playback(id).await
    }

    fn on_queue_end(self) {
        let settings = self.prefs.settings.peek().clone();
        let seed = self.queue.peek().current().map(|c| c.track.clone());
        let stop = move || {
            audio::pause();
            let (mut status, mut pos) = (self.status, self.position_ms);
            status.set(Status::Paused);
            pos.set(0);
            audio::seek(0);
        };
        let Some(seed) = seed.filter(|_| settings.autoplay_similar) else {
            stop();
            return;
        };
        spawn_forever(async move {
            let recs = crate::api::player::recommendations(&api_types::RecommendationQuery { limit: Some(20), seed: Some(seed.id) }).await.unwrap_or_default();
            let queued: Vec<TrackId> = {
                let q = self.queue.peek();
                q.current().into_iter().chain(q.upcoming()).chain(q.added()).map(|i| i.track.id).collect()
            };
            let fresh: Vec<TrackSummary> = recs.into_iter().filter(|t| !queued.contains(&t.id)).collect();
            if fresh.is_empty() {
                stop();
                return;
            }
            let context = PlayContext { source: PlaySource::Other, label: format!("Mirip {}", seed.title), href: None };
            let mut queue = self.queue;
            queue.write().extend_context(fresh, context);
            let step = queue.write().advance(Advance::Ended);
            self.apply(step, true);
        });
    }

    // ------------------------------------------------------------ engine events

    fn on_audio(self, ev: AudioEvent) {
        let (mut status, mut position, mut duration) = (self.status, self.position_ms, self.duration_ms);
        match ev {
            AudioEvent::Time { position_ms, duration_ms } => {
                position.set(position_ms);
                if duration_ms > 0 && duration_ms != *duration.peek() {
                    duration.set(duration_ms);
                }
                // Copy first: `on_tick` may write these signals.
                let known_ms = duration_ms.max(*duration.peek());
                self.on_tick(position_ms, known_ms);
            }
            AudioEvent::Playing => {
                status.set(Status::Playing);
                media_session::set_playing(true);
                let mut rt = self.rt;
                if !rt.peek().started {
                    rt.write().started = true;
                    if let Some(id) = self.queue.peek().current().map(|c| c.track.id) {
                        self.record(id, PlayEventKind::Start, *position.peek());
                    }
                }
            }
            AudioEvent::Paused => {
                if *status.peek() != Status::Loading {
                    status.set(Status::Paused);
                }
                media_session::set_playing(false);
            }
            AudioEvent::Waiting => {
                if *status.peek() == Status::Playing {
                    status.set(Status::Buffering);
                }
            }
            AudioEvent::Ended => {
                if let Some(id) = self.queue.peek().current().map(|c| c.track.id) {
                    self.record(id, PlayEventKind::Complete, *duration.peek());
                }
                let mut queue = self.queue;
                let step = queue.write().advance(Advance::Ended);
                self.apply(step, true);
            }
            AudioEvent::Error { code } => self.on_media_error(code),
        }
    }

    /// An expired signed URL shows up as a media error: fetch a new one once and resume at the
    /// same second. A second failure skips the track.
    fn on_media_error(self, code: u16) {
        let Some(item) = self.queue.peek().current().cloned() else { return };
        let mut rt = self.rt;
        let at = (*self.position_ms.peek()).max(audio::position_ms());
        if !rt.peek().retried && code != 3 {
            rt.write().retried = true;
            let epoch = rt.peek().epoch;
            let was_playing = *self.status.peek() != Status::Paused;
            spawn_forever(async move {
                match self.resolve(item.track.id, true).await {
                    Ok(pb) if rt.peek().epoch == epoch => {
                        let url = pb.url.clone();
                        rt.write().loaded = Some((item.id, pb));
                        audio::load(&url, at, was_playing);
                    }
                    Ok(_) => {}
                    Err(_) => self.fail_and_skip(item.track.id, at),
                }
            });
            return;
        }
        self.fail_and_skip(item.track.id, at);
    }

    fn fail_and_skip(self, id: TrackId, at: u32) {
        self.record(id, PlayEventKind::Error, at);
        self.toaster.error("Lagu ini nggak bisa diputar, jadi lanjut ke lagu berikutnya.");
        let mut queue = self.queue;
        let step = queue.write().advance(Advance::User);
        if step == Step::End {
            let mut status = self.status;
            status.set(Status::Paused);
            return;
        }
        self.apply(step, true);
    }

    /// Per-timeupdate work: prefetch, crossfade, Media Session position.
    fn on_tick(self, pos: u32, dur: u32) {
        if dur == 0 {
            return;
        }
        let remaining = dur.saturating_sub(pos);
        let now = platform::now_ms();
        let mut rt = self.rt;
        if now - rt.peek().last_media_pos > 5_000.0 {
            rt.write().last_media_pos = now;
            media_session::set_position(pos, dur);
        }
        let next = self.queue.peek().peek_next().cloned();
        let current = self.queue.peek().current().map(|c| c.id);
        let Some(next) = next.filter(|n| Some(n.id) != current) else { return };
        if remaining <= PREFETCH_MS {
            let have = rt.peek().prefetched.as_ref().is_some_and(|(id, pb)| *id == next.track.id && fresh(pb));
            let busy = rt.peek().prefetching == Some(next.track.id);
            if !have && !busy {
                rt.write().prefetching = Some(next.track.id);
                spawn_forever(async move {
                    if !offline::is_downloaded(next.track.id).await
                        && let Ok(pb) = crate::api::tracks::playback(next.track.id).await
                    {
                        audio::preload(&pb.url);
                        rt.write().prefetched = Some((next.track.id, pb));
                    }
                    rt.write().prefetching = None;
                });
            }
        }
        let fade_ms = self.prefs.settings.peek().crossfade_sec as u32 * 1000;
        if fade_ms > 0 && remaining <= fade_ms && *self.status.peek() == Status::Playing && self.queue.peek().repeat() != RepeatMode::One {
            let ready = rt.peek().prefetched.as_ref().filter(|(id, pb)| *id == next.track.id && fresh(pb)).cloned();
            if let Some((_, pb)) = ready {
                if let Some(id) = current.and_then(|_| self.queue.peek().current().map(|c| c.track.id)) {
                    self.record(id, PlayEventKind::Complete, pos);
                }
                let mut queue = self.queue;
                let step = queue.write().advance(Advance::Ended);
                if let Step::Play(item) = step {
                    {
                        let mut r = rt.write();
                        r.epoch += 1;
                        r.prefetched = None;
                        r.started = false;
                        r.retried = false;
                        r.loaded = Some((item.id, pb.clone()));
                    }
                    let (mut position, mut duration) = (self.position_ms, self.duration_ms);
                    position.set(0);
                    duration.set(item.track.duration_ms);
                    set_media_metadata(&item.track);
                    audio::crossfade(&pb.url, fade_ms);
                    self.mark_dirty();
                }
            }
        }
    }

    // ------------------------------------------------------------ events, persistence, sync

    fn source(&self) -> PlaySource {
        let q = self.queue.peek();
        match q.current_section() {
            Some(Section::Added) => PlaySource::Queue,
            _ => q.context().map_or(PlaySource::Other, |c| c.source),
        }
    }

    fn record(self, track_id: TrackId, event: PlayEventKind, position_ms: u32) {
        let source = self.source();
        let mut rt = self.rt;
        rt.write().events.push(PlayEventInput { track_id, event, position_ms, source });
    }

    /// Records a skip for the track being left, if it had started.
    fn leave(self, kind: PlayEventKind) {
        if !self.rt.peek().started {
            return;
        }
        if let Some(id) = self.queue.peek().current().map(|c| c.track.id) {
            self.record(id, kind, *self.position_ms.peek());
        }
    }

    fn mark_dirty(self) {
        let mut rt = self.rt;
        rt.write().dirty = true;
    }

    fn persist(self) {
        let p = Persisted {
            queue: self.queue.peek().clone(),
            position_ms: *self.position_ms.peek(),
            volume: *self.volume.peek(),
            muted: *self.muted.peek(),
        };
        storage::set(PERSIST_KEY, &p);
    }

    fn start_loops(self) {
        let (audio_tx, mut audio_rx) = unbounded::<AudioEvent>();
        let mut rt = self.rt;
        rt.write().audio_tx = Some(audio_tx);
        spawn_forever(async move {
            while let Some(ev) = audio_rx.next().await {
                self.on_audio(ev);
            }
        });

        let (media_tx, mut media_rx) = unbounded::<MediaAction>();
        media_session::install(media_tx);
        spawn_forever(async move {
            while let Some(action) = media_rx.next().await {
                match action {
                    MediaAction::Play => self.play(),
                    MediaAction::Pause => self.pause(),
                    MediaAction::Next => self.next(),
                    MediaAction::Previous => self.previous(),
                    MediaAction::SeekTo(ms) => self.seek(ms),
                    MediaAction::SeekBy(d) => self.seek_by(d),
                }
            }
        });
        if let Some(track) = self.queue.peek().current() {
            set_media_metadata(&track.track);
        }

        // Housekeeping every 3 s: local save, queue sync, event flush.
        spawn_forever(async move {
            loop {
                platform::sleep(3_000).await;
                self.housekeeping().await;
            }
        });
    }

    async fn housekeeping(self) {
        let now = platform::now_ms();
        let mut rt = self.rt;
        let playing = *self.status.peek() == Status::Playing;
        let dirty = rt.peek().dirty;
        if dirty || (playing && now - rt.peek().last_persist > 5_000.0) {
            rt.write().last_persist = now;
            self.persist();
        }
        if !self.session.is_authed_peek() {
            return;
        }
        if dirty || (playing && now - rt.peek().last_sync > 30_000.0) {
            {
                let mut r = rt.write();
                r.dirty = false;
                r.last_sync = now;
            }
            let mut dto = self.queue.peek().to_dto(*self.position_ms.peek(), &rt.peek().device);
            dto.updated_at = rt.peek().server_version;
            match crate::api::player::put_queue(&dto).await {
                Ok(res) => self.on_server_queue(res),
                Err(_) => rt.write().dirty = true,
            }
        }
        let private = self.prefs.settings.peek().private_session;
        if private {
            rt.write().events = EventBuffer::default();
        } else if !rt.peek().events.is_empty() {
            let batch = rt.write().events.take_batch();
            let body = api_types::EventBatch { events: batch.clone() };
            if crate::api::player::post_events(&body).await.is_err() {
                rt.write().events.restore(batch);
            }
        }
    }

    /// After sign-in: adopt the server queue, or offer to resume it.
    fn check_server_queue(self) {
        spawn_forever(async move {
            if let Ok(res) = crate::api::player::queue().await {
                self.on_server_queue(res);
            }
        });
    }

    /// Handles the state the server holds (GET, or the answer to a PUT). Our own write only
    /// updates the version token. A newer queue from another device is adopted silently when
    /// this device has nothing queued, else offered once with "Lanjutkan".
    fn on_server_queue(self, res: api_types::PlayerStateResponse) {
        // The local queue was restored from storage; take the server's current copy of each track
        // so covers, tint colours and signed URLs are not stuck at whatever was saved.
        let mut refreshed = self.queue.peek().clone();
        if refreshed.refresh_tracks(&res.tracks) {
            let mut queue = self.queue;
            queue.set(refreshed);
            self.persist();
        }
        let Some(state) = res.state else { return };
        let mut rt = self.rt;
        rt.write().server_version = state.updated_at;
        if state.device_id == rt.peek().device || state.queue.is_empty() {
            return;
        }
        if state.updated_at.is_some() && rt.peek().offered == state.updated_at {
            return;
        }
        rt.write().offered = state.updated_at;
        let tracks = res.tracks;
        let adopt = move || {
            let rebuilt = Queue::from_dto(&state, &tracks, platform::random_seed());
            audio::pause();
            let (mut queue, mut status, mut pos, mut dur) = (self.queue, self.status, self.position_ms, self.duration_ms);
            dur.set(rebuilt.current().map_or(0, |c| c.track.duration_ms));
            let has_current = rebuilt.current().is_some();
            queue.set(rebuilt);
            pos.set(state.position_ms);
            status.set(if has_current { Status::Paused } else { Status::Idle });
            let mut rt = self.rt;
            rt.write().loaded = None;
            if let Some(c) = self.queue.peek().current() {
                set_media_metadata(&c.track);
            }
            self.persist();
        };
        if self.queue.peek().is_empty() {
            adopt();
        } else {
            self.toaster.action("Lanjutkan antrean dari perangkat lain?", "Lanjutkan", adopt);
        }
    }
}

impl Session {
    fn is_authed_peek(&self) -> bool {
        matches!(*self.auth.peek(), Auth::Authed(_))
    }
}

fn fresh(pb: &Playback) -> bool {
    pb.expires_at.unix_timestamp() - platform::now_unix() > URL_MARGIN_SECS
}

fn device_id() -> String {
    if let Some(id) = storage::get_string(DEVICE_KEY) {
        return id;
    }
    let id = format!("web-{:016x}", platform::random_seed());
    storage::set_string(DEVICE_KEY, &id);
    id
}

fn set_media_metadata(track: &TrackSummary) {
    let artwork = track
        .cover
        .as_ref()
        .map(|c| vec![(c.small.clone(), "64x64".into()), (c.medium.clone(), "300x300".into()), (c.large.clone(), "640x640".into())])
        .unwrap_or_default();
    media_session::set_metadata(Some(&Metadata {
        title: track.title.clone(),
        artist: track.artist.name.clone(),
        album: track.album.as_ref().map(|a| a.title.clone()).unwrap_or_default(),
        artwork,
    }));
    crate::platform::dom::set_title(&format!("{} · {} | Nada", track.title, track.artist.name));
}
