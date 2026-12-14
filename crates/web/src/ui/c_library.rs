//! Koleksi items (D06, M09) as grid tiles or list rows, plus the actions on them: unsave,
//! unfollow and deleting an own playlist, each with an Undo.

use std::cell::Cell;
use std::rc::Rc;

use api_types::{LibraryItem, LibraryKind, PlaylistId, UserId};
use dioxus::core::spawn_forever;
use dioxus::prelude::*;

use super::cover::{Art, Cover};
use super::icon::{Icon, IconName};
use crate::platform::gesture::use_long_press;
use crate::routes::Route;
use crate::store::Store;
use crate::ui::toast::{Toaster, TOAST_MS};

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

/// What the context menu offers for an entry.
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
                if e_menu.action.is_some() {
                    e.prevent_default();
                    let p = e.client_coordinates();
                    on_menu.call((e_menu.clone(), Some((p.x, p.y))));
                }
            },
            onpointerdown: move |e: PointerEvent| {
                if e_long.action.is_some() {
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
                    if e_menu.action.is_some() {
                        e.prevent_default();
                        let p = e.client_coordinates();
                        on_menu.call((e_menu.clone(), Some((p.x, p.y))));
                    }
                },
                onpointerdown: move |e: PointerEvent| {
                    if e_long.action.is_some() {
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
            if entry.action.is_some() {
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
