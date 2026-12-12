//! App-wide UI state: which side panel is open, the full player, and the one overlay (menu,
//! sheet or dialog) on screen. Pages open overlays through this instead of owning them, so an
//! overlay survives the page re-rendering beneath it.

use std::rc::Rc;

use api_types::{PlaylistId, TrackSummary};
use dioxus::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Now,
    Queue,
    Lyrics,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FullView {
    Cover,
    Lyrics,
    Queue,
}

/// Opens a destructive confirmation ("Hapus playlist?").
#[derive(Clone)]
pub struct Confirm {
    pub title: String,
    pub body: String,
    pub confirm: String,
    pub danger: bool,
    pub run: Rc<dyn Fn()>,
}

impl PartialEq for Confirm {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.run, &other.run)
    }
}

#[derive(Clone)]
pub enum Overlay {
    /// Song actions. `at` is the pointer position for the desktop context menu; `None` opens
    /// the bottom sheet. `playlist` adds "Hapus dari playlist ini" when the user owns it.
    SongMenu { tracks: Vec<TrackSummary>, at: Option<(f64, f64)>, playlist: Option<PlaylistId> },
    AddToPlaylist { tracks: Vec<TrackSummary> },
    CreatePlaylist { tracks: Vec<TrackSummary> },
    Shortcuts,
    Confirm(Confirm),
}

#[derive(Clone, Copy)]
pub struct Ui {
    pub panel: Signal<Option<Panel>>,
    pub full: Signal<Option<FullView>>,
    pub overlay: Signal<Option<Overlay>>,
    pub online: Signal<bool>,
    /// Bumped by Ctrl/Cmd+K; the search box focuses itself when it changes.
    pub search_focus: Signal<u64>,
    /// Track ids selected in the list on screen (multi-select, M17).
    pub selection: Signal<Vec<api_types::TrackId>>,
    /// Mood chip picked on Beranda (category slug), shared by the page and the mobile header.
    pub mood: Signal<Option<&'static str>>,
}

pub fn use_ui() -> Ui {
    use_context()
}

impl Ui {
    pub fn provide() -> Ui {
        let ui = Ui {
            panel: crate::use_root_signal(|| None),
            full: crate::use_root_signal(|| None),
            overlay: crate::use_root_signal(|| None),
            online: crate::use_root_signal(crate::platform::dom::is_online),
            search_focus: crate::use_root_signal(|| 0),
            selection: crate::use_root_signal(Vec::new),
            mood: crate::use_root_signal(|| None),
        };
        use_context_provider(|| ui)
    }

    pub fn open(self, overlay: Overlay) {
        let mut o = self.overlay;
        o.set(Some(overlay));
    }

    pub fn close(self) {
        let mut o = self.overlay;
        o.set(None);
    }

    /// Opens the song actions: a dropdown at `at` on desktop, a bottom sheet below the `lg`
    /// breakpoint whatever the caller passed, so phones never get a dropdown.
    pub fn song_menu(self, tracks: Vec<TrackSummary>, at: Option<(f64, f64)>, playlist: Option<PlaylistId>) {
        let at = at.filter(|_| crate::platform::dom::viewport().0 >= 1024.0);
        self.open(Overlay::SongMenu { tracks, at, playlist });
    }

    pub fn confirm(self, title: &str, body: &str, confirm: &str, run: impl Fn() + 'static) {
        self.open(Overlay::Confirm(Confirm {
            title: title.into(),
            body: body.into(),
            confirm: confirm.into(),
            danger: true,
            run: Rc::new(run),
        }));
    }

    /// Opens the side panel on `p`, or closes it when `p` is already showing.
    pub fn toggle_panel(self, p: Panel) {
        let mut panel = self.panel;
        let now = *panel.peek();
        panel.set(if now == Some(p) { None } else { Some(p) });
    }

    pub fn open_full(self, view: FullView) {
        let mut full = self.full;
        full.set(Some(view));
    }

    pub fn close_full(self) {
        let mut full = self.full;
        full.set(None);
    }

    /// Esc: closes the topmost layer. Returns false when nothing was open.
    pub fn escape(self) -> bool {
        if self.overlay.peek().is_some() {
            self.close();
            return true;
        }
        if !self.selection.peek().is_empty() {
            let mut s = self.selection;
            s.set(Vec::new());
            return true;
        }
        if self.full.peek().is_some() {
            self.close_full();
            return true;
        }
        false
    }
}
