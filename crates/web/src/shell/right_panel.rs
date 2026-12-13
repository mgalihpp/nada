//! Desktop right panel (320 px): Diputar, Antrean, Lirik.

use dioxus::prelude::*;

use super::lyrics::{Lyrics, LyricsSize};
use super::queue_view::QueueView;
use crate::player::use_player;
use crate::store::use_store;
use crate::ui::button::IconButton;
use crate::ui::cover::{Art, Cover};
use crate::ui::icon::IconName;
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
    let info = {
        let mut parts = vec![format!("Diunggah oleh {}", t.uploader.display_name)];
        if let Some(c) = &t.category {
            parts.push(format!("Kategori {}", c.name));
        }
        parts.push(format!("{} kali diputar", crate::format::count(t.play_count)));
        parts.join(" · ")
    };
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
            div { class: "rounded-12 bg-surface-2 p-3",
                p { class: "text-14 font-bold text-ink", "Info lagu" }
                p { class: "mt-1 text-13 text-ink-2", "{info}" }
            }
        }
    }
}
