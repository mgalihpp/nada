//! Koleksi items (D06, M09) as grid tiles or list rows, plus the menu on them: play, shuffle
//! and queue the songs behind an item, open it, and unsave, unfollow or delete an own
//! playlist, each with an Undo. The sidebar opens the same menu.

use std::cell::Cell;
use std::rc::Rc;

use api_types::{LibraryItem, LibraryKind, PageQuery, PlayContext, PlaySource, PlaylistId, TrackStatus, TrackSummary, UserId};
use dioxus::core::spawn_forever;
use dioxus::prelude::*;

use super::cover::{Art, Cover};
use super::icon::{Icon, IconName};
use super::overlay::{ContextMenu, MenuItem, Sheet};
use crate::api::ApiResult;
use crate::platform::gesture::use_long_press;
use crate::player::use_player;
use crate::routes::Route;
use crate::store::{use_store, Store};
use crate::ui::layer::use_ui;
use crate::ui::toast::{use_toaster, Toaster, TOAST_MS};

/// How one Koleksi entry looks and where it leads.
#[derive(Clone, PartialEq)]
pub struct Entry {
    pub key: String,
    pub title: String,
    pub subtitle: String,
    /// Song count shown after the subtitle as an icon and a number.
    pub songs: Option<i64>,
    pub look: Look,
    pub to: Route,
    pub action: Option<ItemAction>,
}

#[derive(Clone, PartialEq)]
pub enum Look {
    /// Pinned entries: an icon on a solid square.
    Pinned { icon: IconName, lilac: bool },
    Art { art: Art, round: bool },
}

impl Entry {
    /// Entries with songs behind them can be played from their menu.
    pub fn playable(&self) -> bool {
        matches!(self.to, Route::Liked {} | Route::MyUploads {} | Route::Playlist { .. } | Route::Album { .. }) && self.songs != Some(0)
    }

    pub fn has_menu(&self) -> bool {
        self.action.is_some() || self.playable()
    }
}

/// What the context menu offers for an entry besides playing it.
#[derive(Clone, PartialEq)]
pub enum ItemAction {
    Unsave { kind: LibraryKind, id: String, title: String },
    Unfollow { id: api_types::ArtistId, name: String },
    DeletePlaylist { id: PlaylistId, title: String, count: i64 },
}

pub fn entry(item: &LibraryItem, me: Option<UserId>) -> Entry {
    match item {
        LibraryItem::LikedSongs { count } => Entry {
            key: "liked".into(),
            title: "Lagu disukai".into(),
            subtitle: "Playlist".into(),
            songs: Some(*count),
            look: Look::Pinned { icon: IconName::HeartFilled, lilac: true },
            to: Route::Liked {},
            action: None,
        },
        LibraryItem::Uploads { count } => Entry {
            key: "uploads".into(),
            title: "Upload kamu".into(),
            subtitle: "Playlist".into(),
            songs: Some(*count),
            look: Look::Pinned { icon: IconName::Upload, lilac: false },
            to: Route::MyUploads {},
            action: None,
        },
        LibraryItem::Playlist { playlist: p, .. } => {
            let own = Some(p.owner.id) == me;
            Entry {
                key: format!("p-{}", p.id),
                title: p.title.clone(),
                subtitle: format!("Playlist · {}", p.owner.display_name),
                songs: None,
                look: Look::Art { art: Art::playlist(p), round: false },
                to: Route::Playlist { id: p.id },
                action: Some(if own {
                    ItemAction::DeletePlaylist { id: p.id, title: p.title.clone(), count: p.track_count }
                } else {
                    ItemAction::Unsave { kind: LibraryKind::Playlist, id: p.id.to_string(), title: p.title.clone() }
                }),
            }
        }
        LibraryItem::Album { album: a } => Entry {
            key: format!("a-{}", a.id),
            title: a.title.clone(),
            subtitle: format!("Album · {}", a.artist.name),
            songs: None,
            look: Look::Art { art: Art::album(a), round: false },
            to: Route::Album { id: a.id },
            action: Some(ItemAction::Unsave { kind: LibraryKind::Album, id: a.id.to_string(), title: a.title.clone() }),
        },
        LibraryItem::Artist { artist: a } => Entry {
            key: format!("r-{}", a.id),
            title: a.name.clone(),
            subtitle: "Artis".into(),
            songs: None,
            look: Look::Art { art: Art::artist(a), round: true },
            to: Route::Artist { id: a.id },
            action: Some(ItemAction::Unfollow { id: a.id, name: a.name.clone() }),
        },
    }
}

/// Deletes an own playlist after the Undo window. Until then nothing is gone, so "Urungkan"
/// restores it exactly; leaving the app inside the window keeps the playlist.
pub fn delete_playlist_later(store: Store, toaster: Toaster, id: PlaylistId, title: &str) {
    let undone = Rc::new(Cell::new(false));
    let flag = undone.clone();
    set_pending(id, true);
    store.invalidate();
    toaster.undo(format!("Playlist {title} dihapus"), move || {
        flag.set(true);
        set_pending(id, false);
        store.invalidate();
    });
    spawn_forever(async move {
        crate::platform::sleep(TOAST_MS + 300).await;
        if undone.get() {
            return;
        }
        let res = crate::api::playlists::delete_playlist(id).await;
        set_pending(id, false);
        if let Err(e) = res {
            toaster.error(e.message());
        }
        store.invalidate();
    });
}

thread_local! {
    static PENDING: std::cell::RefCell<std::collections::HashSet<PlaylistId>> = Default::default();
}

fn set_pending(id: PlaylistId, on: bool) {
    PENDING.with(|p| {
        let mut p = p.borrow_mut();
        if on { p.insert(id) } else { p.remove(&id) }
    });
}

/// True while a deleted playlist waits out its Undo window; Koleksi hides it meanwhile.
pub fn is_pending_delete(id: PlaylistId) -> bool {
    PENDING.with(|p| p.borrow().contains(&id))
}

pub fn unsave(store: Store, toaster: Toaster, kind: LibraryKind, id: String, title: String) {
    spawn_forever(async move {
        match crate::api::library::unsave(kind, &id).await {
            Ok(_) => {
                store.invalidate();
                toaster.undo(format!("{title} dihapus dari Koleksi"), move || {
                    let id = id.clone();
                    spawn_forever(async move {
                        if crate::api::library::save(kind, &id).await.is_ok() {
                            store.invalidate();
                        }
                    });
                });
            }
            Err(e) => toaster.error(e.message()),
        }
    });
}

pub fn unfollow(store: Store, toaster: Toaster, id: api_types::ArtistId, name: String) {
    spawn_forever(async move {
        match crate::api::catalog::unfollow_artist(id).await {
            Ok(_) => {
                store.invalidate();
                toaster.undo(format!("Berhenti ngikutin {name}"), move || {
                    spawn_forever(async move {
                        if crate::api::catalog::follow_artist(id).await.is_ok() {
                            store.invalidate();
                        }
                    });
                });
            }
            Err(e) => toaster.error(e.message()),
        }
    });
}

#[component]
fn Thumb(look: Look, size: u32, class: String) -> Element {
    match look {
        Look::Pinned { icon, lilac } => {
            let bg = if lilac { "bg-lilac" } else { "bg-amber" };
            let icon_size = if size > 64 { 48 } else { 24 };
            rsx! {
                span { class: "flex flex-none items-center justify-center rounded-8 text-night {bg} {class}", "aria-hidden": "true",
                    Icon { name: icon, size: icon_size }
                }
            }
        }
        Look::Art { art, round } => rsx! { Cover { art, size, round, class } },
    }
}

/// Grid tile. Right click or long press asks for the item's menu at the pointer.
#[component]
pub fn LibTile(entry: Entry, on_menu: EventHandler<(Entry, Option<(f64, f64)>)>) -> Element {
    let long = use_long_press();
    let round = matches!(entry.look, Look::Art { round: true, .. });
    let align = if round { "items-center text-center" } else { "items-start text-left" };
    let (e_menu, e_long) = (entry.clone(), entry.clone());
    rsx! {
        div {
            class: "min-w-0",
            oncontextmenu: move |e: MouseEvent| {
                if e_menu.has_menu() {
                    e.prevent_default();
                    let p = e.client_coordinates();
                    on_menu.call((e_menu.clone(), Some((p.x, p.y))));
                }
            },
            onpointerdown: move |e: PointerEvent| {
                if e_long.has_menu() {
                    let en = e_long.clone();
                    long.down(&e, move |_, _| on_menu.call((en, None)));
                }
            },
            onpointermove: move |e: PointerEvent| long.moved(&e),
            onpointerup: move |_| {
                long.up();
            },
            onpointercancel: move |_| long.release(),
            Link {
                to: entry.to.clone(),
                class: "press flex min-w-0 flex-col gap-2.5 rounded-12 text-ink focus-visible:outline-2 focus-visible:outline-amber {align}",
                div { class: "relative w-full",
                    Thumb { look: entry.look.clone(), size: 300, class: "aspect-square w-full shadow-card" }
                    super::track::PlayingBadge { to: entry.to.clone() }
                }
                span { class: "flex w-full min-w-0 flex-col gap-[3px] {align}",
                    span { class: "w-full truncate text-13 font-bold lg:text-14", "{entry.title}" }
                    span { class: if round { "flex w-full min-w-0 items-center justify-center gap-1.5 text-12 text-ink-2" } else { "flex w-full min-w-0 items-center gap-1.5 text-12 text-ink-2" },
                        span { class: "truncate", "{entry.subtitle}" }
                        if let Some(n) = entry.songs {
                            "·"
                            super::Stat { icon: IconName::Note, value: crate::format::count(n), label: "lagu" }
                        }
                    }
                }
            }
        }
    }
}

/// List row (56 px cover). The "more" button opens the same menu as a long press.
#[component]
pub fn LibRow(entry: Entry, on_menu: EventHandler<(Entry, Option<(f64, f64)>)>) -> Element {
    let long = use_long_press();
    let playing = super::track::collection_playing(&entry.to);
    let (e_menu, e_long, e_more) = (entry.clone(), entry.clone(), entry.clone());
    rsx! {
        div { class: "group flex min-h-16 items-center gap-1 rounded-8 hover:bg-surface-2",
            div {
                class: "min-w-0 flex-1",
                oncontextmenu: move |e: MouseEvent| {
                    if e_menu.has_menu() {
                        e.prevent_default();
                        let p = e.client_coordinates();
                        on_menu.call((e_menu.clone(), Some((p.x, p.y))));
                    }
                },
                onpointerdown: move |e: PointerEvent| {
                    if e_long.has_menu() {
                        let en = e_long.clone();
                        long.down(&e, move |_, _| on_menu.call((en, None)));
                    }
                },
                onpointermove: move |e: PointerEvent| long.moved(&e),
                onpointerup: move |_| {
                    long.up();
                },
                onpointercancel: move |_| long.release(),
                Link {
                    to: entry.to.clone(),
                    class: "tap flex min-w-0 items-center gap-3 rounded-8 px-2 py-1 focus-visible:outline-2 focus-visible:outline-amber",
                    Thumb { look: entry.look.clone(), size: 64, class: "size-14" }
                    span { class: "flex min-w-0 flex-1 flex-col gap-[3px]",
                        span { class: if playing.is_some() { "truncate text-15 font-semibold text-amber" } else { "truncate text-15 font-semibold text-ink" }, "{entry.title}" }
                        span { class: "flex min-w-0 items-center gap-1.5 text-13 text-ink-2",
                            span { class: "truncate", "{entry.subtitle}" }
                            if let Some(n) = entry.songs {
                                "·"
                                super::Stat { icon: IconName::Note, value: crate::format::count(n), label: "lagu" }
                            }
                        }
                    }
                    if playing.is_some() {
                        super::track::PlayingBars {}
                    }
                }
            }
            if entry.has_menu() {
                super::button::IconButton {
                    icon: IconName::More,
                    label: "Opsi buat {entry.title}",
                    icon_size: 20,
                    onclick: move |e: MouseEvent| {
                        let p = e.client_coordinates();
                        let wide = crate::platform::dom::viewport().0 >= 1024.0;
                        on_menu.call((e_more.clone(), wide.then_some((p.x, p.y))));
                    },
                }
            }
        }
    }
}

/// Songs behind a playable entry (the first page for long lists, as the pages themselves play)
/// and where the play starts from.
async fn songs_of(to: &Route) -> ApiResult<(Vec<TrackSummary>, PlaySource)> {
    let page = PageQuery { cursor: None, limit: Some(api_types::validate::PAGE_LIMIT_MAX) };
    match to {
        Route::Liked {} => crate::api::library::likes(&page).await.map(|p| (p.items, PlaySource::Liked)),
        Route::MyUploads {} => crate::api::uploads::mine(&page).await.map(|p| {
            let ready = p.items.into_iter().filter(|u| u.status == TrackStatus::Ready).filter_map(|u| u.track);
            (ready.collect(), PlaySource::Library)
        }),
        Route::Playlist { id } => crate::api::playlists::get_playlist(*id).await.map(|p| (p.tracks.into_iter().map(|r| r.track).collect(), PlaySource::Playlist)),
        Route::Album { id } => crate::api::catalog::album(*id).await.map(|a| (a.tracks, PlaySource::Album)),
        _ => Ok((Vec::new(), PlaySource::Other)),
    }
}

#[derive(Clone, Copy)]
enum PlayKind {
    Play,
    Shuffle,
    Queue,
}

/// Menu for one Koleksi entry: a dropdown at `at`, or a bottom sheet when `at` is `None`.
#[component]
pub fn ItemMenu(entry: Entry, at: Option<(f64, f64)>, on_close: EventHandler<()>) -> Element {
    let store = use_store();
    let toaster = use_toaster();
    let ui = use_ui();
    let player = use_player();
    let nav = use_navigator();
    let to = entry.to.clone();
    let action = entry.action.clone();
    let tall = at.is_none();
    let (play_to, label) = (entry.to.clone(), entry.title.clone());
    let play = move |kind: PlayKind| {
        on_close.call(());
        let (to, label) = (play_to.clone(), label.clone());
        spawn_forever(async move {
            let (tracks, source) = match songs_of(&to).await {
                Ok(found) => found,
                Err(e) => return toaster.error(e.message()),
            };
            if tracks.is_empty() {
                return toaster.info(format!("{label} belum ada lagunya"));
            }
            let context = PlayContext { source, label, href: Some(to.to_string()) };
            match kind {
                PlayKind::Play => player.play_list(tracks, 0, context),
                PlayKind::Shuffle => super::c_header::play_shuffled(player, tracks, context),
                PlayKind::Queue => player.add_to_queue(tracks),
            }
        });
    };
    let run = move |_| {
        on_close.call(());
        match action.clone() {
            Some(ItemAction::Unsave { kind, id, title }) => unsave(store, toaster, kind, id, title),
            Some(ItemAction::Unfollow { id, name }) => unfollow(store, toaster, id, name),
            Some(ItemAction::DeletePlaylist { id, title, count }) => {
                let body = format!("{title} dan {count} lagunya hilang dari koleksi kamu. Lagu yang kamu upload tetap aman.");
                ui.confirm("Hapus playlist?", &body, "Hapus", move || delete_playlist_later(store, toaster, id, &title));
            }
            None => {}
        }
    };
    let extra = match &entry.action {
        Some(ItemAction::Unsave { .. }) => Some((IconName::HeartFilled, "Hapus dari koleksi", false)),
        Some(ItemAction::Unfollow { .. }) => Some((IconName::User, "Berhenti ikuti", false)),
        Some(ItemAction::DeletePlaylist { .. }) => Some((IconName::Trash, "Hapus playlist", true)),
        None => None,
    };
    let (play_all, shuffle) = (play.clone(), play.clone());
    let items = rsx! {
        if entry.playable() {
            MenuItem { icon: IconName::Play, label: "Putar", tall, onclick: move |_| play_all(PlayKind::Play) }
            MenuItem { icon: IconName::Shuffle, label: "Putar acak", tall, onclick: move |_| shuffle(PlayKind::Shuffle) }
            MenuItem { icon: IconName::Queue, label: "Tambah ke antrean", tall, onclick: move |_| play(PlayKind::Queue) }
        }
        MenuItem { icon: IconName::Right, label: "Buka", tall, onclick: move |_| { on_close.call(()); nav.push(to.clone()); } }
        if let Some((icon, label, danger)) = extra {
            MenuItem { icon, label, danger, tall, onclick: run }
        }
    };
    let title = entry.title.clone();
    match at {
        Some((x, y)) => rsx! { ContextMenu { x, y, label: "Opsi {title}", on_close, {items} } },
        None => rsx! {
            Sheet {
                label: "Opsi {title}",
                on_close,
                header: rsx! {
                    p { class: "truncate px-4 pb-2 text-18 font-extrabold text-ink", "{title}" }
                },
                div { class: "px-2", {items} }
            }
        },
    }
}
