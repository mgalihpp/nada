//! Desktop player bar (88 px): now playing, transport with the waveform seek bar, and the
//! lyrics / queue / volume / full-player controls.

use api_types::RepeatMode;
use dioxus::prelude::*;

use super::waveform::Waveform;
use crate::player::{use_player, Status};
use crate::store::use_store;
use crate::ui::button::IconButton;
use crate::ui::cover::{Art, Cover};
use crate::ui::icon::{Icon, IconName};
use crate::ui::layer::{use_ui, FullView, Panel};
use crate::ui::track::{ArtistLink, TitleLink};

/// Shuffle, previous, play/pause, next, repeat. Sizes in px: side buttons, skip, play.
#[component]
pub fn Transport(#[props(default = (36, 36, 40))] sizes: (u32, u32, u32), #[props(default)] large: bool) -> Element {
    let player = use_player();
    let (side, skip, play) = sizes;
    let queue = player.queue.read();
    let shuffle = queue.shuffle();
    let repeat = queue.repeat();
    let has_track = queue.current().is_some();
    drop(queue);
    let status = *player.status.read();
    let playing = matches!(status, Status::Playing | Status::Buffering | Status::Loading);
    let busy = matches!(status, Status::Loading | Status::Buffering);
    let icon = |s: u32| s * 11 / 20;
    let repeat_label = match repeat {
        RepeatMode::Off => "Ulangi: mati",
        RepeatMode::All => "Ulangi: semua",
        RepeatMode::One => "Ulangi: satu lagu",
    };
    rsx! {
        div { class: "flex items-center justify-center", class: if large { "w-full justify-between lg:justify-center lg:gap-6" } else { "gap-[18px]" },
            IconButton { icon: IconName::Shuffle, label: "Acak", size: side, icon_size: icon(side), active: shuffle, pressed: Some(shuffle), onclick: move |_| player.toggle_shuffle() }
            IconButton { icon: IconName::Prev, label: "Sebelumnya", size: skip, icon_size: icon(skip), class: "text-ink", disabled: !has_track, onclick: move |_| player.previous() }
            button {
                r#type: "button",
                class: "press relative flex flex-none items-center justify-center rounded-full bg-inverse text-on-inverse disabled:opacity-40",
                style: "width:{play}px;height:{play}px",
                "aria-label": if playing { "Jeda" } else { "Putar" },
                disabled: !has_track,
                onclick: move |_| player.toggle(),
                span { key: "{playing}", class: "anim-swap inline-flex", Icon { name: if playing { IconName::Pause } else { IconName::Play }, size: play * 9 / 20 } }
                if busy {
                    span { class: "absolute inset-0 animate-spin rounded-full border-2 border-amber border-t-transparent", "aria-hidden": "true" }
                }
            }
            IconButton { icon: IconName::Next, label: "Berikutnya", size: skip, icon_size: icon(skip), class: "text-ink", disabled: !has_track, onclick: move |_| player.next() }
            div { class: "relative",
                IconButton { icon: IconName::Repeat, label: repeat_label, size: side, icon_size: icon(side), active: repeat != RepeatMode::Off, onclick: move |_| { player.cycle_repeat(); } }
                if repeat == RepeatMode::One {
                    span { class: "pointer-events-none absolute right-1 top-1 text-[9px] font-extrabold text-amber", "1" }
                }
            }
        }
    }
}

/// Mute button and volume slider. `large` is the full-player row: a full-width slider with a
/// thumb-sized hit area between a mute toggle and the level in percent. Hidden where the
/// browser ignores `volume` (iOS keeps it on the hardware buttons), so it never shows a dead slider.
#[component]
pub fn VolumeControl(#[props(default)] large: bool) -> Element {
    let player = use_player();
    if !crate::platform::audio::volume_settable() {
        return rsx! {};
    }
    let volume = *player.volume.read();
    let muted = *player.muted.read();
    let vol_pct = if muted { 0 } else { (volume * 100.0).round() as i32 };
    let silent = muted || vol_pct == 0;
    let (size, icon_size) = if large { (40, 22) } else { (36, 20) };
    rsx! {
        div { class: if large { "flex w-full items-center gap-1" } else { "flex items-center gap-1" },
            IconButton {
                icon: if silent { IconName::VolumeOff } else { IconName::Volume },
                label: if muted { "Bunyikan" } else { "Bisukan" },
                size,
                icon_size,
                class: if large { "text-ink-2" } else { "" },
                pressed: Some(muted),
                onclick: move |_| player.toggle_mute(),
            }
            input {
                r#type: "range",
                class: if large { "slider slider-lg min-w-0 flex-1" } else { "slider w-24" },
                style: "--val:{vol_pct}%",
                min: "0",
                max: "100",
                step: "1",
                value: "{vol_pct}",
                "aria-label": "Volume",
                "aria-valuetext": "{vol_pct}%",
                oninput: move |e| {
                    if let Ok(v) = e.value().parse::<f32>() {
                        player.set_volume(v / 100.0);
                    }
                },
            }
            if large {
                span { class: "w-10 text-right text-12 font-semibold tabular-nums text-ink-2", "aria-hidden": "true", "{vol_pct}%" }
            }
        }
    }
}

/// Full player: one icon in the existing action row. Tapping it floats the large slider above
/// the icon, so the layout never grows; tapping anywhere else closes it.
#[component]
pub fn VolumeButton() -> Element {
    let player = use_player();
    let mut open = use_signal(|| false);
    if !crate::platform::audio::volume_settable() {
        return rsx! {};
    }
    let silent = *player.muted.read() || *player.volume.read() == 0.0;
    rsx! {
        div { class: "relative",
            IconButton {
                icon: if silent { IconName::VolumeOff } else { IconName::Volume },
                label: "Volume",
                class: "text-ink-2",
                active: open(),
                pressed: Some(open()),
                onclick: move |_| open.toggle(),
            }
            if open() {
                div { class: "fixed inset-0 z-10", "aria-hidden": "true", onclick: move |_| open.set(false) }
                div { class: "anim-fade absolute right-0 bottom-full z-20 mb-2 w-[min(18rem,calc(100vw-3rem))] rounded-full bg-black/60 py-1 pr-4 pl-1 shadow-card backdrop-blur-md",
                    VolumeControl { large: true }
                }
            }
        }
    }
}

#[component]
pub fn PlayerBar() -> Element {
    let player = use_player();
    let store = use_store();
    let ui = use_ui();
    let track = player.current();
    let pos = *player.position_ms.read() as u64;
    let dur = *player.duration_ms.read() as u64;
    let panel = *ui.panel.read();
    rsx! {
        footer { class: "hidden h-[88px] flex-none items-center gap-4 bg-bg px-4 lg:flex", "aria-label": "Pemutar",
            div { class: "flex w-[300px] min-w-0 items-center gap-3",
                if let Some(t) = track.clone() {
                    button {
                        class: "press flex-none",
                        "aria-label": "Buka layar penuh",
                        onclick: move |_| ui.open_full(FullView::Cover),
                        Cover { art: Art::track(&t), size: 56, class: "size-14 shadow-card" }
                    }
                    div { class: "min-w-0",
                        p { class: "flex text-14 font-bold text-ink",
                            TitleLink { title: t.title.clone(), album: t.album.clone() }
                        }
                        p { class: "flex text-12 text-ink-2",
                            ArtistLink { artist: t.artist.clone() }
                        }
                    }
                    {
                        let liked = store.liked(&t);
                        rsx! {
                            IconButton {
                                icon: if liked { IconName::HeartFilled } else { IconName::Heart },
                                label: if liked { "Hapus dari Lagu disukai" } else { "Simpan ke Lagu disukai" },
                                active: liked,
                                pressed: Some(liked),
                                size: 36,
                                icon_size: 20,
                                onclick: move |_| store.toggle_like(&t),
                            }
                        }
                    }
                } else {
                    p { class: "text-13 text-ink-3", "Belum ada lagu diputar" }
                }
            }
            div { class: "flex min-w-0 flex-1 flex-col items-center gap-1",
                Transport {}
                div { class: "flex w-full max-w-[620px] items-center gap-3",
                    span { class: "w-10 text-right text-11 tabular-nums text-ink-2", "{crate::format::duration(pos)}" }
                    div { class: "flex-1", Waveform { id: "bar-wave" } }
                    span { class: "w-10 text-11 tabular-nums text-ink-2", "{crate::format::duration(dur)}" }
                }
            }
            div { class: "flex w-[300px] items-center justify-end gap-1",
                IconButton { icon: IconName::Lyrics, label: "Lirik", size: 36, icon_size: 20, active: panel == Some(Panel::Lyrics), pressed: Some(panel == Some(Panel::Lyrics)), onclick: move |_| ui.toggle_panel(Panel::Lyrics) }
                IconButton { icon: IconName::Queue, label: "Antrean", size: 36, icon_size: 20, active: panel == Some(Panel::Queue), pressed: Some(panel == Some(Panel::Queue)), onclick: move |_| ui.toggle_panel(Panel::Queue) }
                VolumeControl {}
                IconButton { icon: IconName::Full, label: "Layar penuh", size: 36, icon_size: 20, disabled: track.is_none(), onclick: move |_| ui.open_full(FullView::Cover) }
            }
        }
    }
}
