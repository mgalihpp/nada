//! Track rows and lists (DS-Komponen "BARIS LAGU"). A tap plays; right click, the "more"
//! button or a long press opens the song menu; Ctrl/Cmd+click selects several (M17).

use api_types::{PlayContext, PlaylistId, TrackSummary};
use dioxus::prelude::*;

use super::button::IconButton;
use super::cover::{Art, Cover};
use super::icon::{Icon, IconName};
use super::layer::use_ui;
use crate::platform::gesture::use_long_press;
use crate::player::use_player;
use crate::store::use_store;

/// D15/M22: offline, only stored tracks play. Returns (needs internet, stored offline).
pub fn offline_state(store: &crate::store::Store, ui: &super::layer::Ui, id: api_types::TrackId) -> (bool, bool) {
    let stored = store.is_downloaded(id);
    (!*ui.online.read() && !stored, stored)
}

/// Animated bars shown on the playing row.
#[component]
pub fn EqBars(#[props(default)] paused: bool) -> Element {
    let state = if paused { "eq-paused" } else { "" };
    rsx! {
        span { class: "inline-flex h-4 w-4 items-end gap-[2px] text-amber {state}", "aria-hidden": "true",
            span { class: "eq-bar h-full w-[3px] rounded-[1px] bg-current" }
            span { class: "eq-bar h-full w-[3px] rounded-[1px] bg-current [animation-delay:-.3s]" }
            span { class: "eq-bar h-full w-[3px] rounded-[1px] bg-current [animation-delay:-.6s]" }
        }
    }
}

/// Artist name that opens the artist page; `on_open` runs first (e.g. to close the full player).
#[component]
pub fn ArtistLink(artist: api_types::ArtistRef, #[props(default)] class: String, on_open: Option<EventHandler<()>>) -> Element {
    rsx! {
        Link {
            to: crate::routes::Route::Artist { id: artist.id },
            class: "min-w-0 truncate hover:text-ink hover:underline focus-visible:underline {class}",
            onclick: move |e: MouseEvent| {
                e.stop_propagation();
                if let Some(h) = on_open {
                    h.call(());
                }
            },
            "{artist.name}"
        }
    }
}

/// Song title that opens its album page when it has one; plain text otherwise.
#[component]
pub fn TitleLink(title: String, album: Option<api_types::AlbumRef>, #[props(default)] class: String, on_open: Option<EventHandler<()>>) -> Element {
    match album {
        Some(a) => rsx! {
            Link {
                to: crate::routes::Route::Album { id: a.id },
                class: "min-w-0 truncate hover:underline focus-visible:underline {class}",
                title: "{title}",
                onclick: move |e: MouseEvent| {
                    e.stop_propagation();
                    if let Some(h) = on_open {
                        h.call(());
                    }
                },
                "{title}"
            }
        },
        None => rsx! { span { class: "min-w-0 truncate {class}", title: "{title}", "{title}" } },
    }
}

/// Sound-wave bars that follow the player: moving while it plays, still while it is paused.
#[component]
pub fn PlayingBars() -> Element {
    let player = use_player();
    rsx! { EqBars { paused: !player.is_playing() } }
}

/// `Some(is_playing)` when `to` is the page of the collection the player is playing from.
pub fn collection_playing(to: &crate::routes::Route) -> Option<bool> {
    let player = use_player();
    let href = player.context()?.href?;
    (href == to.to_string()).then(|| player.is_playing())
}

/// Wave badge laid over a cover's corner while its collection is the one playing.
#[component]
pub fn PlayingBadge(to: crate::routes::Route) -> Element {
    if collection_playing(&to).is_none() {
        return rsx! {};
    }
    rsx! {
        span { class: "pointer-events-none absolute bottom-2 left-2 flex size-8 items-center justify-center rounded-full bg-black/60 backdrop-blur-sm", "aria-hidden": "true",
            PlayingBars {}
        }
    }
}

#[component]
pub fn TrackRow(
    track: TrackSummary,
    /// 1-based number shown instead of the cover on album pages.
    #[props(default)]
    number: Option<usize>,
    #[props(default)] playlist: Option<PlaylistId>,
    on_play: EventHandler<()>,
) -> Element {
    let player = use_player();
    let store = use_store();
    let ui = use_ui();
    let long = use_long_press();
    let id = track.id;
    let current = player.current_id() == Some(id);
    let playing = current && player.is_playing();
    let liked = store.liked(&track);
    let selecting = !ui.selection.read().is_empty();
    let selected = ui.selection.read().contains(&id);
    let title_tone = if current { "text-amber" } else { "text-ink" };
    let bg = if selected { "bg-surface-3" } else { "hover:bg-surface-2" };
    let (needs_net, stored) = offline_state(&store, &ui, id);
    let toaster = crate::ui::toast::use_toaster();
    let dim = if needs_net { "opacity-40" } else { "" };
    let t_menu = track.clone();
    let t_long = track.clone();
    let t_like = track.clone();
    let t_more = track.clone();
    let duration = crate::format::duration(track.duration_ms as u64);
    let label = format!("{}, {}", track.title, track.artist.name);

    let toggle_select = move || {
        let mut sel = ui.selection;
        let mut s = sel.write();
        if let Some(i) = s.iter().position(|x| *x == id) {
            s.remove(i);
        } else {
            s.push(id);
        }
    };

    rsx! {
        div {
            class: "tap group relative flex min-h-14 cursor-pointer select-none items-center gap-3 rounded-8 px-2 py-1 {bg} {dim}",
            role: "button",
            tabindex: "0",
            "aria-label": "{label}",
            "aria-current": if current { "true" },
            onclick: move |e: MouseEvent| {
                if long.up() {
                    return;
                }
                let m = e.modifiers();
                if m.ctrl() || m.meta() || selecting {
                    toggle_select();
                } else if needs_net {
                    toaster.info("Lagu ini butuh internet");
                } else {
                    on_play.call(());
                }
            },
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Enter && !needs_net {
                    on_play.call(());
                }
            },
            oncontextmenu: move |e: MouseEvent| {
                e.prevent_default();
                let p = e.client_coordinates();
                ui.song_menu(vec![t_menu.clone()], Some((p.x, p.y)), playlist);
            },
            onpointerdown: move |e: PointerEvent| {
                let t = t_long.clone();
                long.down(&e, move |_, _| ui.song_menu(vec![t], None, playlist));
            },
            onpointermove: move |e: PointerEvent| long.moved(&e),
            onpointerup: move |_| long.release(),
            onpointercancel: move |_| long.release(),
            if selecting {
                span {
                    class: "flex size-[26px] flex-none items-center justify-center rounded-full border-2",
                    class: if selected { "border-amber bg-amber text-night" } else { "border-line" },
                    "aria-hidden": "true",
                    if selected {
                        Icon { name: IconName::Check, size: 16 }
                    }
                }
            }
            if let Some(n) = number {
                span { class: "w-8 flex-none text-center text-14 tabular-nums text-ink-2",
                    if current {
                        EqBars { paused: !playing }
                    } else {
                        "{n}"
                    }
                }
            } else {
                div { class: "relative",
                    Cover { art: Art::track(&track), size: 48, class: "size-12" }
                    if current {
                        span { class: "absolute inset-0 flex items-center justify-center rounded-6 bg-black/40",
                            EqBars { paused: !playing }
                        }
                    }
                }
            }
            div { class: "min-w-0 flex-1",
                p { class: "truncate text-15 font-semibold {title_tone}", "{track.title}" }
                p { class: "truncate text-13 text-ink-2",
                    if needs_net {
                        "Butuh internet · "
                    } else if stored {
                        span { class: "text-amber", "Diunduh · " }
                    }
                    ArtistLink { artist: track.artist.clone() }
                }
            }
            IconButton {
                icon: if liked { IconName::HeartFilled } else { IconName::Heart },
                label: if liked { "Hapus dari Lagu disukai" } else { "Simpan ke Lagu disukai" },
                pressed: Some(liked),
                active: liked,
                icon_size: 20,
                class: if liked { "" } else { "hidden lg:inline-flex lg:opacity-0 lg:group-hover:opacity-100 lg:focus-visible:opacity-100" },
                onclick: move |_| store.toggle_like(&t_like),
            }
            span { class: "hidden w-12 flex-none text-right text-13 tabular-nums text-ink-2 sm:block", "{duration}" }
            IconButton {
                icon: IconName::More,
                label: "Opsi lain buat {track.title}",
                icon_size: 20,
                onclick: move |e: MouseEvent| {
                    let p = e.client_coordinates();
                    ui.song_menu(vec![t_more.clone()], Some((p.x, p.y)), playlist);
                },
            }
        }
    }
}

/// A playable list. Tapping row `i` plays the whole list from `i` in `context`.
#[component]
pub fn TrackList(
    tracks: Vec<TrackSummary>,
    context: PlayContext,
    #[props(default)] numbered: bool,
    #[props(default)] playlist: Option<PlaylistId>,
) -> Element {
    let player = use_player();
    let ui = use_ui();
    let selection = ui.selection.read().clone();
    let picked: Vec<TrackSummary> = tracks.iter().filter(|t| selection.contains(&t.id)).cloned().collect();
    rsx! {
        if !picked.is_empty() {
            SelectionBar { tracks: picked, playlist }
        }
        div { class: "stagger flex flex-col", role: "list",
            for (i, t) in tracks.iter().enumerate() {
                div { key: "{t.id}-{i}", role: "listitem",
                    TrackRow {
                        track: t.clone(),
                        number: numbered.then_some(i + 1),
                        playlist,
                        on_play: {
                            let tracks = tracks.clone();
                            let context = context.clone();
                            move |_| player.play_list(tracks.clone(), i, context.clone())
                        },
                    }
                }
            }
        }
    }
}

/// Sticky bar while several songs are selected.
#[component]
fn SelectionBar(tracks: Vec<TrackSummary>, playlist: Option<PlaylistId>) -> Element {
    let ui = use_ui();
    let n = tracks.len();
    rsx! {
        div { class: "anim-rise sticky top-0 z-10 mb-2 flex h-14 items-center gap-2 rounded-12 bg-surface-2 px-2 shadow-card",
            IconButton {
                icon: IconName::Close,
                label: "Batal pilih",
                onclick: move |_| {
                    let mut s = ui.selection;
                    s.set(Vec::new());
                },
            }
            span { class: "flex-1 text-15 font-bold text-ink", "{n} lagu dipilih" }
            button {
                class: "press h-10 rounded-full bg-amber px-4 text-14 font-bold text-night",
                onclick: move |_| ui.song_menu(tracks.clone(), None, playlist),
                "Pilihan"
            }
        }
    }
}
