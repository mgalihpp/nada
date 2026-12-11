//! Small shared client state that outlives pages: like overrides and a data epoch pages read
//! so a change made elsewhere (menu, player) refetches what is on screen.

use std::collections::HashMap;

use api_types::{TrackId, TrackSummary};
use dioxus::core::spawn_forever;
use dioxus::prelude::*;

use crate::ui::toast::Toaster;

#[derive(Clone, Copy)]
pub struct Store {
    likes: Signal<HashMap<TrackId, bool>>,
    epoch: Signal<u64>,
    toaster: Toaster,
}

pub fn use_store() -> Store {
    use_context()
}

impl Store {
    pub fn provide(toaster: Toaster) -> Store {
        let likes = crate::use_root_signal(HashMap::new);
        let epoch = crate::use_root_signal(|| 0);
        use_context_provider(|| Store { likes, epoch, toaster })
    }

    /// Current like state of a track: the local override if the user toggled it, else the API's.
    pub fn liked(&self, track: &TrackSummary) -> bool {
        self.likes.read().get(&track.id).copied().unwrap_or(track.liked)
    }

    pub fn liked_id(&self, id: TrackId, fallback: bool) -> bool {
        self.likes.read().get(&id).copied().unwrap_or(fallback)
    }

    /// Optimistic like/unlike with a toast; reverts if the server refuses.
    pub fn set_liked(self, id: TrackId, liked: bool) {
        let mut likes = self.likes;
        likes.write().insert(id, liked);
        let toaster = self.toaster;
        toaster.info(if liked { "Disimpan ke Lagu disukai" } else { "Dihapus dari Lagu disukai" });
        spawn_forever(async move {
            if let Err(e) = crate::api::library::set_liked(id, liked).await {
                likes.write().insert(id, !liked);
                toaster.error(e.message());
            } else {
                self.invalidate();
            }
        });
    }

    pub fn toggle_like(self, track: &TrackSummary) {
        let now = self.likes.peek().get(&track.id).copied().unwrap_or(track.liked);
        self.set_liked(track.id, !now);
    }

    /// Read this inside `use_resource` so the resource refetches after `invalidate`.
    pub fn epoch(&self) -> u64 {
        *self.epoch.read()
    }

    pub fn invalidate(self) {
        let mut epoch = self.epoch;
        *epoch.write() += 1;
    }
}
