//! Desktop song table of the category page (D05): number, title with artist, album, plays and
//! duration. A click plays the list from that row; right click or "more" opens the song menu.

use api_types::{PlayContext, TrackSummary};
use dioxus::prelude::*;

use super::button::IconButton;
use super::cover::{Art, Cover};
use super::icon::{Icon, IconName};
use super::layer::use_ui;
use super::track::EqBars;
use crate::player::use_player;
use crate::routes::Route;
use crate::store::use_store;

#[component]
pub fn TrackTable(tracks: Vec<TrackSummary>, context: PlayContext) -> Element {
    let player = use_player();
    let head = "pb-2 text-left text-12 font-bold tracking-[.08em] text-ink-2 uppercase";
    rsx! {
        table { class: "w-full table-fixed border-separate border-spacing-0 text-14",
            thead {
                tr { class: "border-b border-surface-3",
                    th { scope: "col", class: "{head} w-[6%] pl-3", "#" }
                    th { scope: "col", class: "{head} w-[44%]", "Judul" }
                    th { scope: "col", class: "{head} w-[24%]", "Album" }
                    th { scope: "col", class: "{head} w-[14%]", "Diputar" }
                    th { scope: "col", class: "{head} w-[12%] pr-3 text-right!",
                        span { class: "sr-only", "Durasi" }
                        Icon { name: IconName::Clock, size: 16, class: "ml-auto" }
                    }
                }
            }
            tbody { class: "stagger",
                for (i, t) in tracks.iter().enumerate() {
                    TableRow {
                        key: "{t.id}-{i}",
                        track: t.clone(),
                        number: i + 1,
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

#[component]
fn TableRow(track: TrackSummary, number: usize, on_play: EventHandler<()>) -> Element {
    let player = use_player();
    let store = use_store();
    let ui = use_ui();
    let current = player.current_id() == Some(track.id);
    let playing = current && player.is_playing();
    let liked = store.liked(&track);
    let title_tone = if current { "text-amber" } else { "text-ink" };
    let cell = "py-2 group-hover:bg-surface-2 group-focus-visible:bg-surface-2";
    let t_menu = track.clone();
    let t_more = track.clone();
    let t_like = track.clone();
    let duration = crate::format::duration(track.duration_ms as u64);
    let plays = crate::format::count(track.play_count);
    let (needs_net, _) = crate::ui::track::offline_state(&store, &ui, track.id);
    let toaster = crate::ui::toast::use_toaster();
    rsx! {
        tr {
            class: "group cursor-pointer outline-none",
            class: if needs_net { "opacity-40" } else { "" },
            tabindex: "0",
            "aria-label": "{track.title}, {track.artist.name}",
            "aria-current": if current { "true" },
            onclick: move |_| {
                if needs_net {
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
                ui.song_menu(vec![t_menu.clone()], Some((p.x, p.y)), None);
            },
            td { class: "{cell} rounded-l-8 pl-3 text-ink-2 tabular-nums",
                if current {
                    EqBars { paused: !playing }
                } else {
                    span { class: "group-hover:hidden", "{number}" }
                    span { class: "hidden text-ink group-hover:inline-flex", Icon { name: IconName::Play, size: 16 } }
                }
            }
            td { class: cell,
                div { class: "flex min-w-0 items-center gap-3",
                    Cover { art: Art::track(&track), size: 48, class: "size-10" }
                    div { class: "flex min-w-0 flex-col gap-0.5",
                        span { class: "truncate font-semibold {title_tone}", "{track.title}" }
                        Link {
                            to: Route::Artist { id: track.artist.id },
                            class: "truncate text-13 text-ink-2 hover:text-ink hover:underline",
                            onclick: move |e: MouseEvent| e.stop_propagation(),
                            if needs_net {
                                "Butuh internet · "
                            }
                            "{track.artist.name}"
                        }
                    }
                }
            }
            td { class: "{cell} truncate pr-4 text-ink-2",
                if let Some(album) = &track.album {
                    Link {
                        to: Route::Album { id: album.id },
                        class: "hover:text-ink hover:underline",
                        onclick: move |e: MouseEvent| e.stop_propagation(),
                        "{album.title}"
                    }
                }
            }
            td { class: "{cell} text-ink-2 tabular-nums", "{plays}" }
            td { class: "{cell} rounded-r-8 pr-1",
                div { class: "flex items-center justify-end gap-1 text-ink-2",
                    IconButton {
                        icon: if liked { IconName::HeartFilled } else { IconName::Heart },
                        label: if liked { "Hapus dari Lagu disukai" } else { "Simpan ke Lagu disukai" },
                        pressed: Some(liked),
                        active: liked,
                        size: 32,
                        icon_size: 18,
                        class: if liked { "" } else { "opacity-0 group-hover:opacity-100 focus-visible:opacity-100" },
                        onclick: move |_| store.toggle_like(&t_like),
                    }
                    span { class: "w-10 text-right text-13 tabular-nums", "{duration}" }
                    IconButton {
                        icon: IconName::More,
                        label: "Opsi lain buat {track.title}",
                        size: 32,
                        icon_size: 18,
                        class: "opacity-0 group-hover:opacity-100 focus-visible:opacity-100",
                        onclick: move |e: MouseEvent| {
                            let p = e.client_coordinates();
                            ui.song_menu(vec![t_more.clone()], Some((p.x, p.y)), None);
                        },
                    }
                }
            }
        }
    }
}
