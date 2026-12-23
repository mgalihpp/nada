//! Full player: D10 on desktop (F or a click on the cover; Esc exits), M13 on mobile. One
//! component with the same parts everywhere (spinning record, actions, pull to close), laid out
//! by breakpoint. On the cover: double tap likes, swipe left/right skips,
//! swipe down closes, swipe up opens the lyrics.

use dioxus::prelude::*;

use super::lyrics::{Lyrics, LyricsSize};
use super::player_bar::{Transport, VolumeButton};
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
use crate::ui::track::{ArtistLink, TitleLink};

#[component]
pub fn FullPlayer() -> Element {
    let ui = use_ui();
    let player = use_player();
    let store = use_store();
    // Pull the header down (finger or mouse) to close; letting go early springs back.
    let pull = use_swipe(Allow { down: true, ..Allow::default() });
    let mut closing = use_signal(|| false);
    let close = use_callback(move |_: ()| {
        if *closing.peek() {
            return;
        }
        closing.set(true);
        spawn(async move {
            crate::platform::sleep(240).await;
            closing.set(false);
            ui.close_full();
        });
    });
    let Some(view) = *ui.full.read() else { return rsx! {} };
    let Some(t) = player.current() else { return rsx! {} };
    let context = player.context();
    let source = context.as_ref().map(|c| c.label.clone()).unwrap_or_else(|| "Antrean".into());
    let liked = store.liked(&t);
    let pos = *player.position_ms.read() as u64;
    let dur = *player.duration_ms.read() as u64;
    let set_view = move |v: FullView| ui.open_full(v);
    let tabs = [(FullView::Cover, "Sampul"), (FullView::Lyrics, "Lirik"), (FullView::Queue, "Antrean")];
    // The backdrop takes the cover's dominant colour, darkened toward the page so text stays legible.
    let tint = t.cover.as_ref().and_then(|c| c.color.clone()).unwrap_or_else(|| "#3A3A42".into());
    let t_like = t.clone();
    let t_menu = t.clone();
    let t_share = t.clone();
    let root_move = if closing() {
        "transform: translate3d(0, 100%, 0);".to_string()
    } else {
        pull.transform()
    };
    rsx! {
        div {
            class: "dark anim-sheet fixed inset-0 z-[60] flex flex-col overflow-hidden text-ink transition-[transform,opacity] duration-[240ms] ease-[cubic-bezier(.2,.9,.3,1)]",
            class: if closing() { "opacity-0" } else { "" },
            style: "background: radial-gradient(120% 80% at 30% 0%, color-mix(in srgb, {tint} 75%, #0B0C10) 0%, color-mix(in srgb, {tint} 30%, #0B0C10) 45%, #0B0C10 100%);{root_move}",
            role: "dialog",
            "aria-modal": "true",
            "aria-label": "Pemutar layar penuh",
            // Pull-down area: the drag handle and the header (finger or mouse).
            div {
                class: "relative z-10 flex-none",
                onpointerdown: move |e| pull.down(&e),
                onpointermove: move |e| pull.moved(&e),
                onpointerup: move |e| {
                    let pulled = pull.drag.peek().dy;
                    if pull.up(&e) == Some(Swipe::Down) || pulled >= crate::ui::overlay::SHEET_CLOSE_PX {
                        close.call(());
                    }
                },
                onpointercancel: move |_| pull.cancel(),
                div { class: "flex h-5 cursor-grab touch-none items-end justify-center active:cursor-grabbing lg:h-6", "aria-hidden": "true",
                    span { class: "h-1 w-9 rounded-full bg-white/30" }
                }
                header {
                    class: "relative flex h-16 touch-pan-x items-center gap-2 px-2 lg:h-20 lg:px-8",
                    IconButton { icon: IconName::Down, label: "Tutup pemutar", class: "text-ink lg:hidden", onclick: move |_| close.call(()) }
                    // On desktop the tabs sit at the exact center of the header, so the source text
                    // stops short of them instead of pushing them aside.
                    div { class: "min-w-0 flex-1 text-center lg:max-w-[calc(50%-11rem)] lg:text-left",
                        p { class: "text-11 font-bold tracking-[.12em] text-ink-2", "DIPUTAR DARI" }
                        p { class: "truncate text-14 font-bold text-ink", "{source}" }
                    }
                    div { class: "absolute left-1/2 hidden -translate-x-1/2 gap-1 rounded-full bg-white/10 p-1 lg:flex", role: "tablist",
                        for (v, label) in tabs {
                            button {
                                key: "{label}",
                                role: "tab",
                                "aria-selected": view == v,
                                class: "press h-9 rounded-full px-4 text-14 font-bold",
                                class: if view == v { "bg-ink text-night" } else { "text-ink-2 hover:text-ink" },
                                onclick: move |_| set_view(v),
                                "{label}"
                            }
                        }
                    }
                    div { class: "hidden flex-1 lg:block" }
                    button {
                        class: "press hidden h-10 items-center gap-2 rounded-full bg-white/10 px-4 text-14 font-bold lg:flex",
                        onclick: move |_| close.call(()),
                        kbd { class: "rounded-6 bg-white/15 px-1.5 text-12", "Esc" }
                        "Keluar"
                    }
                    IconButton {
                        icon: IconName::More,
                        label: "Opsi lagu",
                        class: "text-ink",
                        onclick: move |_| ui.song_menu(vec![t_menu.clone()], None, None),
                    }
                }
            }
            div {
                class: "grid min-h-0 flex-1 grid-cols-1 lg:px-16 lg:pb-8",
                class: if view == FullView::Cover { "lg:mx-auto lg:w-full lg:max-w-[1280px]" } else { "lg:grid-cols-[minmax(0,480px)_minmax(0,1fr)] lg:gap-16 xl:grid-cols-[minmax(0,520px)_minmax(0,1fr)]" },
                // Left column on desktop; the whole screen on mobile when showing the cover.
                div {
                    class: "scroll-thin min-h-0 flex-col justify-center-safe overflow-x-hidden overflow-y-auto px-6 pt-6 pb-6 lg:flex lg:px-0 lg:py-4",
                    class: if view == FullView::Cover { "flex lg:flex-row lg:items-center lg:justify-center lg:gap-12 lg:overflow-visible xl:gap-20" } else { "hidden" },
                    CoverStage { track: t.clone(), on_close: close, hero: view == FullView::Cover }
                    div { class: "min-w-0 lg:w-[min(460px,40vw)] lg:flex-none",
                    div { class: "mt-6 flex items-center gap-3 lg:mt-0",
                        div { class: "min-w-0 flex-1",
                            h2 { class: "flex text-22 font-extrabold lg:text-28 lg:leading-tight",
                                TitleLink { title: t.title.clone(), album: t.album.clone(), on_open: move |_| close.call(()) }
                            }
                            p { class: "flex text-16 text-ink-2 lg:text-18",
                                ArtistLink { artist: t.artist.clone(), on_open: move |_| close.call(()) }
                            }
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
                        Transport { sizes: (44, 52, 68), large: true }
                    }
                    div { class: "mt-6 flex items-center justify-between",
                        IconButton { icon: IconName::Share, label: "Bagikan", class: "text-ink-2", onclick: move |_| ui.song_menu(vec![t_share.clone()], None, None) }
                        IconButton { icon: IconName::Lyrics, label: "Lirik", class: "text-ink-2", onclick: move |_| set_view(FullView::Lyrics) }
                        IconButton { icon: IconName::Queue, label: "Antrean", class: "text-ink-2", onclick: move |_| set_view(FullView::Queue) }
                        VolumeButton {}
                    }
                    }
                }
                // Right column on desktop; replaces the cover on mobile. The mobile close bar sits
                // outside the scroll area so it stays put while the lyrics or queue scroll.
                div {
                    class: "min-h-0 flex-col",
                    class: if view == FullView::Cover { "hidden" } else { "flex lg:rounded-20 lg:bg-white/[.04] lg:p-6" },
                    div { class: "flex flex-none items-center justify-between px-4 lg:hidden",
                        if view == FullView::Queue {
                            h2 { class: "text-22 font-extrabold", "Antrean" }
                        } else {
                            span {}
                        }
                        IconButton {
                            icon: IconName::Close,
                            label: if view == FullView::Queue { "Tutup antrean" } else { "Tutup lirik" },
                            class: "text-ink",
                            onclick: move |_| set_view(FullView::Cover),
                        }
                    }
                    div { class: "scroll-thin min-h-0 flex-1 overflow-x-hidden overflow-y-auto",
                        if view == FullView::Queue {
                            QueueView {}
                        } else {
                            Lyrics { size: LyricsSize::Full }
                        }
                    }
                }
            }
            if view != FullView::Cover {
                MiniControls {}
            }
        }
    }
}

/// Length of the throw-out after a side swipe, in ms.
const SLIDE_OUT_MS: u32 = 180;
/// Length of the new record sliding in, in ms.
const SLIDE_IN_MS: u32 = 320;

#[derive(Clone, Copy, PartialEq)]
enum Slide {
    /// The old record leaves toward the swipe.
    Out(Swipe),
    /// The new record arrives from the opposite side.
    In(Swipe),
}

/// The cover with its gestures.
#[component]
fn CoverStage(track: api_types::TrackSummary, on_close: Callback<()>, hero: bool) -> Element {
    let ui = use_ui();
    let player = use_player();
    let store = use_store();
    let swipe = use_swipe(Allow { left: true, right: true, up: true, down: true });
    let double = use_double_tap();
    let mut burst = use_signal(|| 0u32);
    let id = track.id;
    let liked_now = store.liked(&track);
    let playing = player.is_playing();
    // A committed side swipe throws the record out that way, changes the song, then slides the
    // new record in from the other side.
    let mut slide = use_signal(|| None::<Slide>);
    let mut skip = move |dir: Swipe| {
        if slide.peek().is_some() {
            return;
        }
        slide.set(Some(Slide::Out(dir)));
        spawn(async move {
            crate::platform::sleep(SLIDE_OUT_MS).await;
            if dir == Swipe::Left {
                player.next();
            } else {
                player.previous();
            }
            slide.set(Some(Slide::In(dir)));
            crate::platform::sleep(SLIDE_IN_MS).await;
            slide.set(None);
        });
    };
    let style = match slide() {
        Some(Slide::Out(dir)) => {
            let x = if dir == Swipe::Left { "-120%" } else { "120%" };
            format!("transform: translate3d({x}, 0, 0); opacity: 0; transition: transform {SLIDE_OUT_MS}ms ease-in, opacity {SLIDE_OUT_MS}ms ease-in;")
        }
        Some(Slide::In(dir)) => {
            let from = if dir == Swipe::Left { "70%" } else { "-70%" };
            format!("transform: none; transition: none; --cover-from: {from}; animation: nada-cover-in {SLIDE_IN_MS}ms cubic-bezier(.2,.9,.3,1) both;")
        }
        // Clear what the slide set: Dioxus keeps old inline properties the new style omits.
        None => format!("{} opacity: 1; animation: none;", swipe.transform()),
    };
    rsx! {
        div {
            class: "relative mx-auto aspect-square w-full max-w-[min(260px,34svh)] flex-none touch-none select-none transition-transform duration-200 ease-[cubic-bezier(.2,.9,.3,1)]",
            class: if hero { "lg:w-[min(560px,62vh,42vw)] lg:max-w-none" } else { "lg:max-w-[min(420px,44vh)]" },
            style,
            onpointerdown: move |e| {
                if slide.peek().is_none() {
                    swipe.down(&e);
                }
            },
            onpointermove: move |e| swipe.moved(&e),
            onpointerup: move |e| {
                match swipe.up(&e) {
                    Some(dir @ (Swipe::Left | Swipe::Right)) => skip(dir),
                    Some(Swipe::Down) => on_close.call(()),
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
            // A record that turns while music plays and rests on pause, on phones and desktop.
            div {
                class: "vinyl relative size-full overflow-hidden",
                class: if playing { "spinning" } else { "" },
                Cover { art: Art::track(&track), size: 640, class: "size-full rounded-full shadow-cover" }
                div { class: "vinyl-grooves pointer-events-none absolute inset-0", "aria-hidden": "true" }
                // Spindle hole in the middle of the label.
                div {
                    class: "pointer-events-none absolute left-1/2 top-1/2 size-[7%] -translate-x-1/2 -translate-y-1/2 rounded-full bg-[#0B0C10] ring-4 ring-white/15",
                    "aria-hidden": "true",
                }
            }
            div { class: "vinyl-sheen pointer-events-none absolute inset-0", "aria-hidden": "true" }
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
