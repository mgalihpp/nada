//! Playlist track lists (D07, M10): the desktop table with "Ditambahkan", and the mobile list
//! that shows drag handles while reordering. Rows are dragged by their handle (mouse or touch)
//! or moved with ArrowUp/ArrowDown on the focused handle.

use api_types::{PlayContext, PlaylistId, PlaylistTrack, TrackSummary};
use dioxus::prelude::*;

use super::button::IconButton;
use super::cover::{Art, Cover};
use super::icon::{Icon, IconName};
use super::layer::use_ui;
use super::track::{EqBars, TrackRow};
use crate::gesture::{reorder_target, row_style, Drag};
use crate::platform::gesture::{autoscroll_while_dragging, capture_pointer, scroll_box};
use crate::player::use_player;
use crate::routes::Route;
use crate::store::use_store;

const TABLE_ROW_H: f64 = 56.0;
const LIST_ROW_H: f64 = 64.0;

/// `items` with the element at `from` moved to `to`.
pub fn moved<T: Clone>(items: &[T], from: usize, to: usize) -> Vec<T> {
    let mut out = items.to_vec();
    if from < out.len() && to < out.len() {
        let x = out.remove(from);
        out.insert(to, x);
    }
    out
}

/// What the reorder API needs: the element the moved one now sits right after.
pub fn after_of<T: Clone>(order: &[T], to: usize) -> Option<T> {
    to.checked_sub(1).and_then(|i| order.get(i).cloned())
}

fn tracks_of(rows: &[PlaylistTrack]) -> Vec<TrackSummary> {
    rows.iter().map(|r| r.track.clone()).collect()
}

/// Pointer drag on a handle. `drag` holds (start y, current dy) while the pointer is down.
#[component]
fn DragHandle(label: String, index: usize, len: usize, row_h: f64, drag: Signal<Option<Drag>>, on_move: EventHandler<(usize, usize)>, #[props(default)] class: String) -> Element {
    let mut drag = drag;
    rsx! {
        button {
            r#type: "button",
            class: "flex size-11 flex-none cursor-grab touch-none items-center justify-center rounded-full text-ink-3 hover:text-ink active:cursor-grabbing {class}",
            "aria-label": "{label}",
            title: "Seret buat ubah urutan",
            onclick: move |e| e.stop_propagation(),
            oncontextmenu: move |e| e.stop_propagation(),
            onpointerdown: move |e: PointerEvent| {
                e.stop_propagation();
                drag.set(Some(Drag::start(index, e.client_coordinates().y)));
                capture_pointer(&e);
                if let Some(area) = scroll_box(&e) {
                    autoscroll_while_dragging(area, drag);
                }
            },
            onpointermove: move |e: PointerEvent| {
                if let Some(d) = drag() {
                    e.stop_propagation();
                    drag.set(Some(d.pointer(e.client_coordinates().y)));
                }
            },
            onpointerup: move |e: PointerEvent| {
                e.stop_propagation();
                if let Some(d) = drag() {
                    let to = reorder_target(index, d.dy, row_h, len);
                    if to != index {
                        on_move.call((index, to));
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
                on_move.call((index, to));
            },
            Icon { name: IconName::Drag, size: 20 }
        }
    }
}

/// Mobile list. Outside reorder mode it is the shared `TrackList`; in reorder mode every row
/// gets a handle.
#[component]
pub fn PlaylistRows(
    rows: Vec<PlaylistTrack>,
    context: PlayContext,
    playlist: Option<PlaylistId>,
    #[props(default)] reordering: bool,
    on_move: EventHandler<(usize, usize)>,
) -> Element {
    let tracks = tracks_of(&rows);
    if !reordering {
        return rsx! { super::track::TrackList { tracks, context, playlist } };
    }
    let len = tracks.len();
    let drag = use_signal(|| None::<Drag>);
    rsx! {
        ul { class: "flex select-none flex-col",
            for (i, t) in tracks.iter().enumerate() {
                ReorderRow { key: "{t.id}", track: t.clone(), index: i, len, playlist, drag, on_move }
            }
        }
    }
}

#[component]
fn ReorderRow(track: TrackSummary, index: usize, len: usize, playlist: Option<PlaylistId>, drag: Signal<Option<Drag>>, on_move: EventHandler<(usize, usize)>) -> Element {
    let lifted = if drag().is_some_and(|d| d.from == index) { "rounded-8 bg-surface-3 shadow-menu" } else { "" };
    let label = format!("Geser buat ubah urutan {}", track.title);
    rsx! {
        li { class: "flex min-h-16 items-center {lifted}", style: row_style(index, drag(), LIST_ROW_H, len),
            div { class: "min-w-0 flex-1",
                TrackRow { track, playlist, on_play: move |_| {} }
            }
            DragHandle { label, index, len, row_h: LIST_ROW_H, drag, on_move }
        }
    }
}

/// Desktop table: #, title with artist, album, added, duration. Owners get a drag handle in
/// the number column on hover.
#[component]
pub fn PlaylistTable(rows: Vec<PlaylistTrack>, context: PlayContext, playlist: Option<PlaylistId>, on_move: Option<EventHandler<(usize, usize)>>) -> Element {
    let player = use_player();
    let tracks = tracks_of(&rows);
    let len = rows.len();
    let drag = use_signal(|| None::<Drag>);
    let head = "pb-2.5 px-3 text-left text-12 font-semibold text-ink-2 border-b border-surface-3";
    rsx! {
        table { class: "w-full table-fixed border-separate border-spacing-0 text-14",
            thead {
                tr {
                    th { scope: "col", class: "{head} w-[6%]", "#" }
                    th { scope: "col", class: "{head} w-[44%]", "Judul" }
                    th { scope: "col", class: "{head} w-[24%]", "Album" }
                    th { scope: "col", class: "{head} w-[14%]", "Ditambahkan" }
                    th { scope: "col", class: "{head} w-[12%] text-right!",
                        span { class: "sr-only", "Durasi" }
                        Icon { name: IconName::Clock, size: 16, class: "ml-auto" }
                    }
                }
            }
            tbody {
                for (i, r) in rows.iter().enumerate() {
                    TableRow {
                        key: "{r.track.id}",
                        row: r.clone(),
                        index: i,
                        len,
                        playlist,
                        drag,
                        on_move,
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
fn TableRow(row: PlaylistTrack, index: usize, len: usize, playlist: Option<PlaylistId>, drag: Signal<Option<Drag>>, on_move: Option<EventHandler<(usize, usize)>>, on_play: EventHandler<()>) -> Element {
    let player = use_player();
    let store = use_store();
    let ui = use_ui();
    let track = row.track.clone();
    let current = player.current_id() == Some(track.id);
    let playing = current && player.is_playing();
    let liked = store.liked(&track);
    let title_tone = if current { "text-amber" } else { "text-ink" };
    let lifted = if drag().is_some_and(|d| d.from == index) { "bg-surface-3" } else { "group-hover:bg-surface-2 group-focus-visible:bg-surface-2" };
    let cell = format!("h-14 px-3 {lifted}");
    let added = crate::format::ago(crate::platform::now_unix() - row.added_at.unix_timestamp());
    let duration = crate::format::duration(track.duration_ms as u64);
    let (t_menu, t_more, t_like) = (track.clone(), track.clone(), track.clone());
    rsx! {
        tr {
            class: "group cursor-pointer outline-none",
            style: row_style(index, drag(), TABLE_ROW_H, len),
            tabindex: "0",
            "aria-label": "{track.title}, {track.artist.name}",
            "aria-current": if current { "true" },
            onclick: move |_| on_play.call(()),
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Enter {
                    on_play.call(());
                }
            },
            oncontextmenu: move |e: MouseEvent| {
                e.prevent_default();
                let p = e.client_coordinates();
                ui.song_menu(vec![t_menu.clone()], Some((p.x, p.y)), playlist);
            },
            td { class: "{cell} rounded-l-8 text-ink-2 tabular-nums",
                div { class: "relative flex h-14 items-center",
                    if current {
                        span { class: if on_move.is_some() { "group-hover:invisible" }, EqBars { paused: !playing } }
                    } else {
                        span { class: "group-hover:hidden", "{index + 1}" }
                        span { class: if on_move.is_some() { "hidden" } else { "hidden text-ink group-hover:inline-flex" }, Icon { name: IconName::Play, size: 16 } }
                    }
                    if let Some(on_move) = on_move {
                        DragHandle {
                            label: format!("Geser buat ubah urutan {}", track.title),
                            index,
                            len,
                            row_h: TABLE_ROW_H,
                            drag,
                            on_move,
                            class: "absolute -left-3 opacity-0 group-hover:opacity-100 focus-visible:opacity-100",
                        }
                    }
                }
            }
            td { class: cell.clone(),
                div { class: "flex min-w-0 items-center gap-3",
                    Cover { art: Art::track(&track), size: 48, class: "size-10" }
                    div { class: "flex min-w-0 flex-col gap-0.5",
                        span { class: "truncate font-semibold {title_tone}", "{track.title}" }
                        Link {
                            to: Route::Artist { id: track.artist.id },
                            class: "truncate text-13 text-ink-2 hover:text-ink hover:underline",
                            onclick: move |e: MouseEvent| e.stop_propagation(),
                            "{track.artist.name}"
                        }
                    }
                }
            }
            td { class: "{cell} truncate text-ink-2",
                if let Some(album) = &track.album {
                    Link {
                        to: Route::Album { id: album.id },
                        class: "hover:text-ink hover:underline",
                        onclick: move |e: MouseEvent| e.stop_propagation(),
                        "{album.title}"
                    }
                }
            }
            td { class: "{cell} truncate text-ink-2", "{added}" }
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
                            ui.song_menu(vec![t_more.clone()], Some((p.x, p.y)), playlist);
                        },
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_down_puts_the_row_after_its_new_neighbour() {
        let order = moved(&['a', 'b', 'c', 'd'], 0, 2);
        assert_eq!(order, vec!['b', 'c', 'a', 'd']);
        assert_eq!(after_of(&order, 2), Some('c'));
    }

    #[test]
    fn moving_to_the_top_has_no_predecessor() {
        let order = moved(&['a', 'b', 'c'], 2, 0);
        assert_eq!(order, vec!['c', 'a', 'b']);
        assert_eq!(after_of(&order, 0), None);
    }

    #[test]
    fn out_of_range_moves_change_nothing() {
        assert_eq!(moved(&['a', 'b'], 0, 5), vec!['a', 'b']);
    }
}
