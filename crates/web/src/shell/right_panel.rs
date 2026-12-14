//! Desktop right panel (320 px): Diputar, Antrean, Lirik.

use api_types::TrackSummary;
use dioxus::prelude::*;

use super::lyrics::{Lyrics, LyricsSize};
use super::queue_view::QueueView;
use crate::player::use_player;
use crate::routes::Route;
use crate::store::use_store;
use crate::ui::a_controls::Avatar;
use crate::ui::button::IconButton;
use crate::ui::cover::{Art, Cover};
use crate::ui::icon::{Icon, IconName};
use crate::ui::layer::{use_ui, Panel};
use crate::ui::track::{ArtistLink, TitleLink};

#[component]
pub fn RightPanel() -> Element {
    let ui = use_ui();
    let Some(panel) = *ui.panel.read() else { return rsx! {} };
    let tabs = [(Panel::Now, "Diputar"), (Panel::Queue, "Antrean"), (Panel::Lyrics, "Lirik")];
    rsx! {
        aside { class: "anim-panel hidden min-h-0 flex-col rounded-16 bg-surface-1 lg:flex", "aria-label": "Panel pemutar",
            div { class: "flex items-center gap-2 p-4 pb-2",
                div { class: "flex flex-1 gap-1 rounded-full bg-surface-2 p-1", role: "tablist",
                    for (p, label) in tabs {
                        button {
                            key: "{label}",
                            role: "tab",
                            "aria-selected": panel == p,
                            class: "press h-8 flex-1 rounded-full text-13 font-bold",
                            class: if panel == p { "bg-surface-3 text-ink" } else { "text-ink-2 hover:text-ink" },
                            onclick: move |_| {
                                let mut s = ui.panel;
                                s.set(Some(p));
                            },
                            "{label}"
                        }
                    }
                }
                IconButton {
                    icon: IconName::Close,
                    label: "Tutup panel",
                    size: 36,
                    icon_size: 20,
                    onclick: move |_| {
                        let mut s = ui.panel;
                        s.set(None);
                    },
                }
            }
            div { class: "scroll-thin min-h-0 flex-1 overflow-x-hidden overflow-y-auto", role: "tabpanel",
                match panel {
                    Panel::Now => rsx! { NowPlaying {} },
                    Panel::Queue => rsx! { QueueView {} },
                    Panel::Lyrics => rsx! { Lyrics { size: LyricsSize::Panel } },
                }
            }
        }
    }
}

#[component]
fn NowPlaying() -> Element {
    let player = use_player();
    let store = use_store();
    let ui = use_ui();
    let Some(t) = player.current() else {
        return rsx! { p { class: "p-4 text-15 text-ink-2", "Belum ada lagu diputar." } };
    };
    let next = player.queue.read().peek_next().cloned();
    let liked = store.liked(&t);
    let t2 = t.clone();
    rsx! {
        div { class: "flex flex-col gap-4 p-4 pt-2",
            Cover { art: Art::track(&t), size: 300, class: "aspect-square w-full shadow-cover" }
            div { class: "flex items-start gap-2",
                div { class: "min-w-0 flex-1",
                    h2 { class: "flex text-22 font-extrabold text-ink",
                        TitleLink { title: t.title.clone(), album: t.album.clone() }
                    }
                    p { class: "flex text-15 text-ink-2",
                        ArtistLink { artist: t.artist.clone() }
                    }
                }
                IconButton {
                    icon: if liked { IconName::HeartFilled } else { IconName::Heart },
                    label: if liked { "Hapus dari Lagu disukai" } else { "Simpan ke Lagu disukai" },
                    active: liked,
                    pressed: Some(liked),
                    onclick: move |_| store.toggle_like(&t2),
                }
            }
            if let Some(n) = next {
                div { class: "rounded-12 bg-surface-2 p-3",
                    div { class: "flex items-center justify-between",
                        p { class: "text-14 font-bold text-ink", "Berikutnya di antrean" }
                        button {
                            class: "press rounded-6 text-13 font-bold text-ink-2 hover:text-ink",
                            onclick: move |_| {
                                let mut s = ui.panel;
                                s.set(Some(Panel::Queue));
                            },
                            "Buka antrean"
                        }
                    }
                    button {
                        class: "tap mt-2 flex w-full items-center gap-3 rounded-8 p-1 text-left hover:bg-surface-3",
                        onclick: move |_| player.jump_to(n.id),
                        oncontextmenu: {
                            let t = n.track.clone();
                            move |e: MouseEvent| {
                                e.prevent_default();
                                let p = e.client_coordinates();
                                ui.song_menu(vec![t.clone()], Some((p.x, p.y)), None);
                            }
                        },
                        Cover { art: Art::track(&n.track), size: 48, class: "size-12" }
                        span { class: "min-w-0",
                            span { class: "block truncate text-15 font-semibold text-ink", "{n.track.title}" }
                            span { class: "block truncate text-13 text-ink-2", "{n.track.artist.name}" }
                        }
                    }
                }
            }
            SongInfo { track: t }
        }
    }
}

/// "Info lagu" as a ticket stub: who uploaded it, a perforated tear line, then the numbers.
#[component]
fn SongInfo(track: TrackSummary) -> Element {
    let t = track;
    let uploaded = crate::format::ago(crate::platform::now_unix() - t.created_at.unix_timestamp());
    let length = crate::format::duration(u64::from(t.duration_ms));
    let plays = crate::format::count(t.play_count);
    rsx! {
        section { class: "relative overflow-hidden rounded-12 bg-surface-2", "aria-label": "Info lagu",
            div { class: "flex items-center justify-between px-3 pt-3",
                p { class: "text-11 font-bold uppercase tracking-[0.14em] text-ink-3", "Info lagu" }
                span { class: "flex items-center gap-1 rounded-full bg-surface-3 px-2 py-0.5 text-12 font-semibold tabular-nums text-ink-2",
                    Icon { name: IconName::Clock, size: 12 }
                    "{length}"
                }
            }
            Link {
                to: Route::Profile { username: t.uploader.username.clone() },
                class: "tap mx-1.5 mt-1.5 mb-2 flex items-center gap-3 rounded-8 p-1.5 hover:bg-surface-3",
                Avatar { name: t.uploader.display_name.clone(), url: t.uploader.avatar_url.clone(), size: 40 }
                span { class: "min-w-0 flex-1",
                    span { class: "block text-12 text-ink-3", "Diunggah oleh" }
                    span { class: "block truncate text-15 font-bold text-ink", "{t.uploader.display_name}" }
                    span { class: "block truncate text-12 text-ink-2", "@{t.uploader.username} · {uploaded}" }
                }
                Icon { name: IconName::Right, size: 16, class: "flex-none text-ink-3" }
            }
            div { class: "relative h-0 border-t-2 border-dashed border-surface-3 mx-4", "aria-hidden": "true",
                span { class: "absolute -top-2 -left-6 size-4 rounded-full bg-surface-1" }
                span { class: "absolute -top-2 -right-6 size-4 rounded-full bg-surface-1" }
            }
            div { class: "grid grid-cols-2 gap-2 p-3",
                div { class: "rounded-8 bg-surface-3/60 px-3 py-2",
                    span { class: "block text-11 font-bold uppercase tracking-[0.12em] text-ink-3", "Diputar" }
                    span { class: "block truncate text-22 leading-tight font-extrabold tabular-nums text-amber", "{plays}" }
                    span { class: "block text-12 text-ink-2", "kali" }
                }
                div { class: "flex flex-col rounded-8 bg-surface-3/60 px-3 py-2",
                    span { class: "block text-11 font-bold uppercase tracking-[0.12em] text-ink-3", "Genre" }
                    if let Some(c) = &t.category {
                        Link {
                            to: Route::Genre { slug: c.slug.clone() },
                            class: "mt-1.5 flex max-w-full items-center gap-1 self-start rounded-full bg-lilac px-2.5 py-1 text-13 font-bold text-lilac-ink hover:brightness-110",
                            Icon { name: IconName::Note, size: 14, class: "flex-none" }
                            span { class: "truncate", "{c.name}" }
                        }
                    } else {
                        span { class: "mt-1.5 text-13 text-ink-2", "Belum ada genre" }
                    }
                }
            }
        }
    }
}
