//! Queue (M15, right panel tab): now playing, "Kamu tambahkan", "Berikutnya dari <label>".
//! Drag the handle to reorder within a section; swipe a row left to remove it (with Undo).

use dioxus::prelude::*;

use crate::gesture::{self, row_style, Drag, Swipe};
use crate::player::queue::{QueueItem, Section};
use crate::player::use_player;
use crate::platform::gesture::{autoscroll_while_dragging, capture_pointer, scroll_box, use_swipe, Allow};
use crate::ui::cover::{Art, Cover};
use crate::ui::icon::{Icon, IconName};
use crate::ui::layer::use_ui;
use crate::ui::track::{ArtistLink, EqBars};

const ROW_H: f64 = 60.0;

#[component]
pub fn QueueView() -> Element {
    let player = use_player();
    let ui = use_ui();
    let q = player.queue.read();
    let current = q.current().cloned();
    let added: Vec<QueueItem> = q.added().to_vec();
    let upcoming: Vec<QueueItem> = q.upcoming().to_vec();
    let label = q.context().map(|c| c.label.clone()).unwrap_or_default();
    drop(q);
    let playing = player.is_playing();
    if current.is_none() && added.is_empty() && upcoming.is_empty() {
        return rsx! {
            div { class: "flex flex-col items-center px-6 py-12 text-center",
                Icon { name: IconName::Queue, size: 32, class: "text-ink-3" }
                p { class: "mt-3 text-15 text-ink-2", "Antrean kosong. Putar lagu atau tambahin dari menu lagu." }
            }
        };
    }
    rsx! {
        div { class: "flex flex-col gap-4 p-2",
            if let Some(c) = current {
                section {
                    h3 { class: "px-2 pb-1 text-15 font-bold text-ink", "Sedang diputar" }
                    div {
                        class: "flex h-[60px] cursor-pointer items-center gap-3 rounded-8 px-2 transition-colors lg:hover:bg-surface-2",
                        onclick: move |_| player.toggle(),
                        oncontextmenu: {
                            let t = c.track.clone();
                            move |e: MouseEvent| {
                                e.prevent_default();
                                let p = e.client_coordinates();
                                ui.song_menu(vec![t.clone()], Some((p.x, p.y)), None);
                            }
                        },
                        Cover { art: Art::track(&c.track), size: 48, class: "size-12" }
                        div { class: "min-w-0 flex-1",
                            p { class: "truncate text-15 font-semibold text-amber", "{c.track.title}" }
                            p { class: "flex text-13 text-ink-2", ArtistLink { artist: c.track.artist.clone() } }
                        }
                        EqBars { paused: !playing }
                    }
                }
            }
            if !added.is_empty() {
                section {
                    div { class: "flex items-center justify-between px-2 pb-1",
                        h3 { class: "text-15 font-bold text-ink", "Kamu tambahkan" }
                        button { class: "h-9 rounded-full px-3 text-13 font-bold text-ink-2 hover:text-ink", onclick: move |_| player.clear_added(), "Kosongkan" }
                    }
                    SectionRows { items: added, section: Section::Added }
                }
            }
            if !upcoming.is_empty() {
                section {
                    h3 { class: "truncate px-2 pb-1 text-15 font-bold text-ink",
                        if label.is_empty() { "Berikutnya" } else { "Berikutnya dari {label}" }
                    }
                    SectionRows { items: upcoming, section: Section::Context }
                }
            }
        }
    }
}

#[component]
fn SectionRows(items: Vec<QueueItem>, section: Section) -> Element {
    let len = items.len();
    let drag = use_signal(|| None::<Drag>);
    rsx! {
        ul { role: "list", class: "select-none",
            for (i, item) in items.into_iter().enumerate() {
                QueueRow { key: "{item.id.0}", item, index: i, len, section, drag }
            }
        }
    }
}

#[component]
fn QueueRow(item: QueueItem, index: usize, len: usize, section: Section, drag: Signal<Option<Drag>>) -> Element {
    let player = use_player();
    let ui = use_ui();
    let swipe = use_swipe(Allow { left: true, ..Allow::default() });
    let mut drag = drag;
    let id = item.id;
    let dx = swipe.drag.read().dx;
    let dragging = drag().is_some_and(|d| d.from == index);
    let row_style = if drag().is_some() { row_style(index, drag(), ROW_H, len) } else { swipe.transform() };
    let lifted = if dragging {
        "bg-surface-3 shadow-menu"
    } else if dx < 0.0 {
        "bg-surface-1"
    } else {
        "hover:bg-surface-2"
    };
    rsx! {
        li { class: if dragging { "relative z-10 rounded-8" } else { "relative overflow-hidden rounded-8" },
            if dx < 0.0 {
                div { class: "absolute inset-0 flex items-center justify-end gap-2 bg-danger px-5 text-15 font-bold text-night", "aria-hidden": "true",
                    Icon { name: IconName::Trash, size: 20 }
                    "Hapus"
                }
            }
            div {
                class: "tap group relative flex h-[60px] cursor-pointer touch-pan-y select-none items-center gap-3 rounded-8 px-2 {lifted}",
                style: "{row_style}",
                onpointerdown: move |e| swipe.down(&e),
                onpointermove: move |e| swipe.moved(&e),
                onpointerup: move |e| {
                    if swipe.up(&e) == Some(Swipe::Left) {
                        player.remove(id);
                    }
                },
                onclick: move |_| {
                    if swipe.is_tap() {
                        player.jump_to(id);
                    }
                },
                onpointercancel: move |_| swipe.cancel(),
                oncontextmenu: {
                    let t = item.track.clone();
                    move |e: MouseEvent| {
                        e.prevent_default();
                        let p = e.client_coordinates();
                        ui.song_menu(vec![t.clone()], Some((p.x, p.y)), None);
                    }
                },
                Cover { art: Art::track(&item.track), size: 44, class: "size-11" }
                div { class: "min-w-0 flex-1",
                    p { class: "truncate text-15 font-semibold text-ink", "{item.track.title}" }
                    p { class: "flex text-13 text-ink-2", ArtistLink { artist: item.track.artist.clone() } }
                }
                button {
                    class: "hidden size-9 flex-none items-center justify-center rounded-full text-ink-3 opacity-0 transition-opacity hover:bg-surface-3 hover:text-ink focus-visible:opacity-100 group-hover:opacity-100 lg:flex",
                    "aria-label": "Hapus {item.track.title} dari antrean",
                    onpointerdown: move |e: PointerEvent| e.stop_propagation(),
                    onclick: move |e| {
                        e.stop_propagation();
                        player.remove(id);
                    },
                    Icon { name: IconName::Close, size: 16 }
                }
                button {
                    class: "flex h-[60px] w-12 flex-none cursor-grab touch-none items-center justify-center text-ink-3 hover:text-ink active:cursor-grabbing",
                    "aria-label": "Geser buat ubah urutan {item.track.title}",
                    onclick: move |e| e.stop_propagation(),
                    onpointerdown: move |e: PointerEvent| {
                        e.stop_propagation();
                        drag.set(Some(Drag::start(index, e.client_coordinates().y)));
                        capture_pointer(&e);
                        if let Some(area) = scroll_box(&e) {
                            autoscroll_while_dragging(area, drag);
                        }
                    },
                    onpointermove: move |e: PointerEvent| {
                        e.stop_propagation();
                        if let Some(d) = drag() {
                            drag.set(Some(d.pointer(e.client_coordinates().y)));
                        }
                    },
                    onpointerup: move |e: PointerEvent| {
                        e.stop_propagation();
                        if let Some(d) = drag() {
                            let to = gesture::reorder_target(index, d.dy, ROW_H, len);
                            if to != index {
                                player.move_item(id, section, to);
                            }
                        }
                        drag.set(None);
                    },
                    onpointercancel: move |_| drag.set(None),
                    onkeydown: move |e: KeyboardEvent| {
                        let to = match e.key() {
                            Key::ArrowUp if index > 0 => index - 1,
                            Key::ArrowDown if index + 1 < len => index + 1,
                            _ => return,
                        };
                        e.stop_propagation();
                        e.prevent_default();
                        player.move_item(id, section, to);
                    },
                    Icon { name: IconName::Drag, size: 20 }
                }
            }
        }
    }
}
