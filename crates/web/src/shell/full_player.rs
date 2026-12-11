//! Full player: D10 on desktop (F or a click on the cover; Esc exits), M13 on mobile. One
//! component, laid out by breakpoint. On the cover: double tap likes, swipe left/right skips,
//! swipe down closes, swipe up opens the lyrics.

use dioxus::prelude::*;

use super::lyrics::{Lyrics, LyricsSize};
use super::player_bar::Transport;
use super::queue_view::QueueView;
use super::waveform::Waveform;
use crate::gesture::Swipe;
use crate::platform::gesture::{use_double_tap, use_swipe, Allow};
use crate::player::use_player;
use crate::store::use_store;
use crate::ui::button::IconButton;
use crate::ui::cover::{Art, Cover};
use crate::ui::icon::{Icon, IconName};
use crate::ui::layer::{use_ui, FullView};

#[component]
pub fn FullPlayer() -> Element {
    let ui = use_ui();
    let player = use_player();
    let store = use_store();
    let Some(view) = *ui.full.read() else { return rsx! {} };
    let Some(t) = player.current() else { return rsx! {} };
    let context = player.context();
    let source = context.as_ref().map(|c| c.label.clone()).unwrap_or_else(|| "Antrean".into());
    let liked = store.liked(&t);
    let pos = *player.position_ms.read() as u64;
    let dur = *player.duration_ms.read() as u64;
    let set_view = move |v: FullView| ui.open_full(v);
    let tabs = [(FullView::Cover, "Sampul"), (FullView::Lyrics, "Lirik"), (FullView::Queue, "Antrean")];
    let t_like = t.clone();
    let t_menu = t.clone();
    rsx! {
        div {
            class: "anim-sheet fixed inset-0 z-[60] flex flex-col overflow-hidden text-ink",
            style: "background: radial-gradient(120% 80% at 30% 0%, #3B2A6E 0%, #1A1430 45%, #0B0C10 100%)",
            role: "dialog",
            "aria-modal": "true",
            "aria-label": "Pemutar layar penuh",
            header { class: "flex h-16 flex-none items-center gap-2 px-2 lg:h-20 lg:px-8",
                IconButton { icon: IconName::Down, label: "Tutup pemutar", class: "text-ink lg:hidden", onclick: move |_| ui.close_full() }
                div { class: "min-w-0 flex-1 text-center lg:text-left",
                    p { class: "text-11 font-bold tracking-[.12em] text-ink-2", "DIPUTAR DARI" }
                    p { class: "truncate text-14 font-bold text-ink", "{source}" }
                }
                div { class: "hidden gap-1 rounded-full bg-white/10 p-1 lg:flex", role: "tablist",
                    for (v, label) in tabs {
                        button {
                            key: "{label}",
                            role: "tab",
                            "aria-selected": view == v,
                            class: "h-9 rounded-full px-4 text-14 font-bold",
                            class: if view == v { "bg-ink text-night" } else { "text-ink-2 hover:text-ink" },
                            onclick: move |_| set_view(v),
                            "{label}"
                        }
                    }
                }
                div { class: "hidden flex-1 lg:block" }
                button {
                    class: "press hidden h-10 items-center gap-2 rounded-full bg-white/10 px-4 text-14 font-bold lg:flex",
                    onclick: move |_| ui.close_full(),
                    kbd { class: "rounded-6 bg-white/15 px-1.5 text-12", "Esc" }
                    "Keluar"
                }
                IconButton {
                    icon: IconName::More,
                    label: "Opsi lagu",
                    class: "text-ink lg:hidden",
                    onclick: move |_| ui.song_menu(vec![t_menu.clone()], None, None),
                }
            }
            div { class: "grid min-h-0 flex-1 grid-cols-1 lg:grid-cols-[520px_1fr] lg:gap-12 lg:px-16 lg:pb-10",
                // Left column on desktop; the whole screen on mobile when showing the cover.
                div {
                    class: "min-h-0 flex-col justify-center px-6 pb-6 lg:flex lg:px-0",
                    class: if view == FullView::Cover { "flex" } else { "hidden" },
                    CoverStage { track: t.clone() }
                    div { class: "mt-6 flex items-center gap-3",
                        div { class: "min-w-0 flex-1",
                            h2 { class: "truncate text-22 font-extrabold lg:text-32", "{t.title}" }
                            p { class: "truncate text-16 text-ink-2 lg:text-18", "{t.artist.name}" }
                        }
                        IconButton {
                            icon: if liked { IconName::HeartFilled } else { IconName::Heart },
                            label: if liked { "Hapus dari Lagu disukai" } else { "Simpan ke Lagu disukai" },
                            active: liked,
                            pressed: Some(liked),
                            size: 48,
                            icon_size: 26,
                            class: if liked { "" } else { "text-ink" },
                            onclick: move |_| store.toggle_like(&t_like),
                        }
                    }
                    div { class: "mt-4",
                        Waveform { id: "full-wave", count: 64, height: 36, gap: 3 }
                        div { class: "mt-1 flex justify-between text-12 tabular-nums text-ink-2",
                            span { "{crate::format::duration(pos)}" }
                            span { "{crate::format::remaining(pos, dur)}" }
                        }
                    }
                    div { class: "mt-4",
                        Transport { sizes: (48, 56, 72), large: true }
                    }
                    div { class: "mt-6 flex items-center justify-between lg:hidden",
                        IconButton { icon: IconName::Share, label: "Bagikan", class: "text-ink-2", onclick: move |_| ui.song_menu(vec![t.clone()], None, None) }
                        IconButton { icon: IconName::Lyrics, label: "Lirik", class: "text-ink-2", onclick: move |_| set_view(FullView::Lyrics) }
                        IconButton { icon: IconName::Queue, label: "Antrean", class: "text-ink-2", onclick: move |_| set_view(FullView::Queue) }
                    }
                    p { class: "mt-4 text-center text-12 text-ink-3 lg:hidden", "Geser ke atas buat lirik" }
                }
                // Right column on desktop; replaces the cover on mobile.
                div {
                    class: "scroll-thin min-h-0 overflow-y-auto lg:block",
                    class: if view == FullView::Cover { "hidden" } else { "block" },
                    if view == FullView::Queue {
                        div { class: "flex items-center justify-between px-4 lg:hidden",
                            h2 { class: "text-22 font-extrabold", "Antrean" }
                            IconButton { icon: IconName::Close, label: "Tutup antrean", class: "text-ink", onclick: move |_| set_view(FullView::Cover) }
                        }
                        QueueView {}
                    } else {
                        if view == FullView::Lyrics {
                            div { class: "flex justify-end px-4 lg:hidden",
                                IconButton { icon: IconName::Close, label: "Tutup lirik", class: "text-ink", onclick: move |_| set_view(FullView::Cover) }
                            }
                        }
                        Lyrics { size: LyricsSize::Full }
                    }
                }
            }
            if view != FullView::Cover {
                MiniControls {}
            }
        }
    }
}

/// The cover with its gestures.
#[component]
fn CoverStage(track: api_types::TrackSummary) -> Element {
    let ui = use_ui();
    let player = use_player();
    let store = use_store();
    let swipe = use_swipe(Allow { left: true, right: true, up: true, down: true });
    let double = use_double_tap();
    let mut burst = use_signal(|| 0u32);
    let id = track.id;
    let liked_now = store.liked(&track);
    rsx! {
        div {
            class: "relative mx-auto aspect-square w-full max-w-[350px] touch-none select-none lg:max-w-[460px]",
            style: "{swipe.transform()}",
            onpointerdown: move |e| swipe.down(&e),
            onpointermove: move |e| swipe.moved(&e),
            onpointerup: move |e| {
                match swipe.up(&e) {
                    Some(Swipe::Left) => player.next(),
                    Some(Swipe::Right) => player.previous(),
                    Some(Swipe::Down) => ui.close_full(),
                    Some(Swipe::Up) => ui.open_full(FullView::Lyrics),
                    None => {
                        if double.tap(&e) {
                            if !liked_now {
                                store.set_liked(id, true);
                            }
                            *burst.write() += 1;
                        }
                    }
                }
            },
            onpointercancel: move |_| swipe.cancel(),
            Cover { art: Art::track(&track), size: 640, class: "size-full rounded-12 shadow-cover lg:rounded-16" }
            if burst() > 0 {
                span {
                    key: "{burst}",
                    class: "anim-heart pointer-events-none absolute inset-0 flex items-center justify-center text-ink",
                    "aria-hidden": "true",
                    Icon { name: IconName::HeartFilled, size: 96 }
                }
            }
        }
    }
}

/// Compact transport under the lyrics/queue views on mobile.
#[component]
fn MiniControls() -> Element {
    rsx! {
        div { class: "flex-none border-t border-white/10 px-4 py-3 pb-[max(12px,env(safe-area-inset-bottom))] lg:hidden",
            Waveform { id: "full-mini-wave", count: 48, height: 24, hover_time: false }
            div { class: "mt-2", Transport { sizes: (40, 44, 56) } }
        }
    }
}
