//! Koleksi kamu (D06, M09): pinned "Lagu disukai" and "Upload kamu", then saved playlists,
//! albums and followed artists. Filter chips, sort, search inside Koleksi, and a grid/list
//! toggle remembered on this device. Right click, long press or "more" opens the item menu.

use api_types::{LibraryFilter, LibraryItem, LibraryQuery, LibrarySort};
use dioxus::prelude::*;

use crate::routes::Route;
use crate::session::use_session;
use crate::store::use_store;
use crate::ui::button::{Chip, IconButton};
use crate::ui::c_library::{delete_playlist_later, entry, is_pending_delete, unfollow, unsave, Entry, ItemAction, LibRow, LibTile};
use crate::ui::icon::{Icon, IconName};
use crate::ui::layer::{use_ui, Overlay};
use crate::ui::overlay::{ContextMenu, MenuItem, Sheet};
use crate::ui::state::{EmptyState, ErrorState, Skeleton};
use crate::ui::toast::use_toaster;

const VIEW_KEY: &str = "nada.library.view";
const SEARCH_ID: &str = "library-search";

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    Grid,
    List,
}

const FILTERS: [(LibraryFilter, &str, &str); 5] = [
    (LibraryFilter::All, "Semua", "Semua"),
    (LibraryFilter::Playlists, "Playlist", "Playlist"),
    (LibraryFilter::Albums, "Album", "Album"),
    (LibraryFilter::Artists, "Artis", "Artis"),
    (LibraryFilter::Uploads, "Upload", "Upload kamu"),
];

pub fn sort_label(sort: LibrarySort) -> &'static str {
    match sort {
        LibrarySort::Recent => "Terbaru diputar",
        LibrarySort::Added => "Baru ditambahkan",
        LibrarySort::Alphabetical => "Abjad",
        LibrarySort::Creator => "Pembuat",
    }
}

#[component]
pub fn LibraryPage() -> Element {
    let store = use_store();
    let session = use_session();
    let ui = use_ui();
    let mut filter = use_signal(LibraryFilter::default);
    let mut sort = use_signal(LibrarySort::default);
    let mut typed = use_signal(String::new);
    let mut query = use_signal(String::new);
    let mut searching = use_signal(|| false);
    // `None` until the user picks: desktop then shows the grid and mobile the list, as designed.
    let mut view = use_signal(|| crate::platform::storage::get::<View>(VIEW_KEY));
    let mut sort_menu = use_signal(|| None::<Option<(f64, f64)>>);
    let mut item_menu = use_signal(|| None::<(Entry, Option<(f64, f64)>)>);
    use_effect(move || crate::platform::dom::set_title("Koleksi kamu | Nada"));

    let mut items = use_resource(move || {
        let _ = store.epoch();
        let q = LibraryQuery { filter: filter(), sort: sort(), q: Some(query()).filter(|q| !q.trim().is_empty()) };
        async move { crate::api::library::library(&q).await }
    });

    // Debounce typing so each keystroke does not refetch.
    let mut on_type = move |v: String| {
        typed.set(v.clone());
        spawn(async move {
            crate::platform::sleep(250).await;
            if *typed.peek() == v {
                query.set(v);
            }
        });
    };
    let mut set_view = move |v: View| {
        crate::platform::storage::set(VIEW_KEY, &v);
        view.set(Some(v));
    };
    let toggle_search = move |_| {
        let on = !searching();
        searching.set(on);
        if on {
            spawn(async move {
                crate::platform::sleep(0).await;
                crate::platform::dom::focus(SEARCH_ID);
            });
        } else {
            typed.set(String::new());
            query.set(String::new());
        }
    };
    let new_playlist = move |_| ui.open(Overlay::CreatePlaylist { tracks: Vec::new() });
    let open_menu = move |m: (Entry, Option<(f64, f64)>)| item_menu.set(Some(m));

    let me = session.me().map(|m| m.id);
    let state = items.read().clone();
    let shown_view = view();
    let grid_cls = match shown_view {
        Some(View::Grid) => "grid",
        Some(View::List) => "hidden",
        None => "hidden lg:grid",
    };
    let list_cls = match shown_view {
        Some(View::Grid) => "hidden",
        Some(View::List) => "flex",
        None => "flex lg:hidden",
    };
    let is_grid_now = shown_view == Some(View::Grid);
    let is_list_now = shown_view == Some(View::List);

    let body = match state {
        None => rsx! { LibrarySkeleton {} },
        Some(Err(e)) => rsx! { ErrorState { title: "Koleksi kamu belum bisa ditampilin", error: Some(e), on_retry: move |_| items.restart() } },
        Some(Ok(lib)) => {
            let entries: Vec<Entry> = lib
                .items
                .iter()
                .filter(|i| !matches!(i, LibraryItem::Playlist { playlist, .. } if is_pending_delete(playlist.id)))
                .map(|i| entry(i, me))
                .collect();
            let only_pinned = entries.iter().all(|e| e.action.is_none());
            let q = query();
            rsx! {
                if entries.is_empty() && !q.trim().is_empty() {
                    EmptyState { icon: IconName::Search, title: "Nggak ketemu", body: "Nggak ada yang cocok sama \"{q}\" di koleksi kamu." }
                } else if entries.is_empty() {
                    EmptyState { icon: IconName::Library, title: "Masih kosong di sini", body: "Simpan playlist atau album, atau ikuti artis, biar muncul di sini." }
                } else {
                    div { class: "{grid_cls} grid-cols-2 gap-x-4 gap-y-6 sm:grid-cols-3 lg:grid-cols-[repeat(auto-fill,minmax(152px,1fr))]",
                        for e in entries.iter() {
                            LibTile { key: "{e.key}", entry: e.clone(), on_menu: open_menu }
                        }
                    }
                    div { class: "{list_cls} flex-col gap-1 -mx-2",
                        for e in entries.iter() {
                            LibRow { key: "{e.key}", entry: e.clone(), on_menu: open_menu }
                        }
                    }
                    if only_pinned && filter() == LibraryFilter::All && q.trim().is_empty() {
                        EmptyState { icon: IconName::Library, title: "Koleksi kamu masih kosong", body: "Simpan lagu pakai tombol hati, atau upload lagu kamu sendiri.",
                            div { class: "flex gap-2",
                                Link { to: Route::Search { q: String::new() }, class: "press inline-flex h-11 items-center rounded-full bg-amber px-5 font-bold text-night", "Jelajah lagu" }
                                Link { to: Route::Upload {}, class: "press inline-flex h-11 items-center rounded-full border border-line px-5 font-bold text-ink", "Upload" }
                            }
                        }
                    }
                }
            }
        }
    };

    let sort_btn = "flex h-10 items-center gap-1.5 rounded-full px-1 text-13 font-semibold hover:text-ink";
    rsx! {
        div { class: "flex flex-col gap-[22px] px-5 pt-1 pb-6 lg:gap-7 lg:px-7",
            div { class: "flex min-h-11 items-center justify-between gap-3",
                h1 { class: "flex-1 text-24 font-extrabold text-ink lg:text-28", "Koleksi kamu" }
                div { class: "flex items-center lg:hidden",
                    IconButton { icon: IconName::Search, label: "Cari di koleksi", class: "text-ink", pressed: Some(searching()), onclick: toggle_search }
                    IconButton { icon: IconName::Plus, label: "Buat playlist", class: "text-ink", onclick: new_playlist }
                }
                div { class: "hidden items-center gap-2 lg:flex",
                    button {
                        r#type: "button",
                        class: "press inline-flex h-10 items-center gap-2 rounded-full bg-amber px-5 text-14 font-bold text-night hover:brightness-105",
                        onclick: new_playlist,
                        Icon { name: IconName::Plus, size: 18 }
                        "Buat playlist"
                    }
                    Link {
                        to: Route::Upload {},
                        class: "press inline-flex h-10 items-center gap-2 rounded-full border border-line px-5 text-14 font-bold text-ink hover:bg-surface-2",
                        Icon { name: IconName::Upload, size: 18 }
                        "Upload lagu"
                    }
                }
            }
            if searching() {
                div { class: "relative -mt-2 lg:-mt-3",
                    Icon { name: IconName::Search, size: 20, class: "pointer-events-none absolute left-4 top-1/2 -translate-y-1/2 text-ink-2" }
                    input {
                        id: SEARCH_ID,
                        r#type: "search",
                        class: "h-11 w-full rounded-full border border-transparent bg-surface-2 pl-12 pr-4 text-15 text-ink placeholder:text-ink-3 focus:border-ink-3 lg:max-w-[420px]",
                        placeholder: "Cari di koleksi",
                        "aria-label": "Cari di koleksi",
                        value: "{typed}",
                        oninput: move |e| on_type(e.value()),
                        onkeydown: move |e: KeyboardEvent| {
                            if e.key() == Key::Escape {
                                e.stop_propagation();
                                searching.set(false);
                                typed.set(String::new());
                                query.set(String::new());
                            }
                        },
                    }
                }
            }
            div { class: "-mt-2 flex flex-col gap-2 lg:mt-0 lg:flex-row lg:items-center lg:justify-between",
                div { role: "toolbar", "aria-label": "Saring koleksi", class: "no-scrollbar -mr-5 flex gap-2 overflow-x-auto pr-5 lg:mr-0 lg:pr-0",
                    for (f, short, long) in FILTERS {
                        span { key: "{f}", class: "contents",
                            span { class: "contents lg:hidden", Chip { label: short, active: filter() == f, onclick: move |_| filter.set(f) } }
                            span { class: "hidden lg:contents", Chip { label: long, active: filter() == f, onclick: move |_| filter.set(f) } }
                        }
                    }
                }
                div { class: "-my-2 flex items-center justify-between gap-1 text-ink lg:my-0 lg:text-ink-2",
                    button {
                        r#type: "button",
                        class: "{sort_btn}",
                        "aria-haspopup": "menu",
                        "aria-label": "Urutkan: {sort_label(sort())}",
                        onclick: move |e: MouseEvent| {
                            let p = e.client_coordinates();
                            let wide = crate::platform::dom::viewport().0 >= 1024.0;
                            sort_menu.set(Some(wide.then_some((p.x - 200.0, p.y + 16.0))));
                        },
                        span { class: "lg:hidden", Icon { name: IconName::Sort, size: 16 } }
                        "{sort_label(sort())}"
                        span { class: "hidden lg:inline-flex", Icon { name: IconName::Sort, size: 16 } }
                    }
                    div { class: "flex items-center gap-1",
                        IconButton { icon: IconName::Search, label: "Cari di koleksi", size: 36, icon_size: 18, class: "hidden lg:inline-flex", pressed: Some(searching()), onclick: toggle_search }
                        IconButton {
                            icon: IconName::Grid,
                            label: "Tampilan grid",
                            size: 36,
                            icon_size: 18,
                            pressed: Some(is_grid_now || shown_view.is_none()),
                            class: if is_grid_now || shown_view.is_none() { "hidden bg-surface-3 text-ink lg:inline-flex" } else { "hidden lg:inline-flex" },
                            onclick: move |_| set_view(View::Grid),
                        }
                        IconButton {
                            icon: IconName::List,
                            label: "Tampilan daftar",
                            size: 36,
                            icon_size: 18,
                            pressed: Some(is_list_now),
                            class: if is_list_now { "hidden bg-surface-3 text-ink lg:inline-flex" } else { "hidden lg:inline-flex" },
                            onclick: move |_| set_view(View::List),
                        }
                        IconButton {
                            icon: if is_grid_now { IconName::List } else { IconName::Grid },
                            label: if is_grid_now { "Ganti ke daftar" } else { "Ganti ke grid" },
                            size: 40,
                            icon_size: 20,
                            class: "text-ink lg:hidden",
                            onclick: move |_| set_view(if is_grid_now { View::List } else { View::Grid }),
                        }
                    }
                }
            }
            {body}
        }
        if let Some(at) = sort_menu() {
            SortMenu { at, current: sort(), on_pick: move |s| { sort.set(s); sort_menu.set(None); }, on_close: move |_| sort_menu.set(None) }
        }
        if let Some((e, at)) = item_menu() {
            ItemMenu { entry: e, at, on_close: move |_| item_menu.set(None) }
        }
    }
}

#[component]
fn SortMenu(at: Option<(f64, f64)>, current: LibrarySort, on_pick: EventHandler<LibrarySort>, on_close: EventHandler<()>) -> Element {
    let items = rsx! {
        for s in LibrarySort::ALL.iter().copied() {
            MenuItem {
                key: "{s}",
                icon: if s == current { IconName::Check } else { IconName::Sort },
                label: sort_label(s),
                active: s == current,
                tall: at.is_none(),
                onclick: move |_| on_pick.call(s),
            }
        }
    };
    match at {
        Some((x, y)) => rsx! { ContextMenu { x, y, label: "Urutkan koleksi", on_close, {items} } },
        None => rsx! {
            Sheet {
                label: "Urutkan koleksi",
                on_close,
                header: rsx! {
                    h2 { class: "px-4 pb-2 text-18 font-extrabold text-ink", "Urutkan" }
                },
                div { class: "px-2", {items} }
            }
        },
    }
}

#[component]
fn ItemMenu(entry: Entry, at: Option<(f64, f64)>, on_close: EventHandler<()>) -> Element {
    let store = use_store();
    let toaster = use_toaster();
    let ui = use_ui();
    let nav = use_navigator();
    let to = entry.to.clone();
    let action = entry.action.clone();
    let tall = at.is_none();
    let run = move |_| {
        on_close.call(());
        match action.clone() {
            Some(ItemAction::Unsave { kind, id, title }) => unsave(store, toaster, kind, id, title),
            Some(ItemAction::Unfollow { id, name }) => unfollow(store, toaster, id, name),
            Some(ItemAction::DeletePlaylist { id, title, count }) => {
                let body = format!("{title} dan {count} lagunya hilang dari koleksi kamu. Lagu yang kamu upload tetap aman.");
                ui.confirm("Hapus playlist?", &body, "Hapus", move || delete_playlist_later(store, toaster, id, &title));
            }
            None => {}
        }
    };
    let (icon, label, danger) = match &entry.action {
        Some(ItemAction::Unsave { .. }) => (IconName::HeartFilled, "Hapus dari koleksi", false),
        Some(ItemAction::Unfollow { .. }) => (IconName::User, "Berhenti ikuti", false),
        Some(ItemAction::DeletePlaylist { .. }) => (IconName::Trash, "Hapus playlist", true),
        None => (IconName::Close, "", false),
    };
    let items = rsx! {
        MenuItem { icon: IconName::Right, label: "Buka", tall, onclick: move |_| { on_close.call(()); nav.push(to.clone()); } }
        MenuItem { icon, label, danger, tall, onclick: run }
    };
    let title = entry.title.clone();
    match at {
        Some((x, y)) => rsx! { ContextMenu { x, y, label: "Opsi {title}", on_close, {items} } },
        None => rsx! {
            Sheet {
                label: "Opsi {title}",
                on_close,
                header: rsx! {
                    p { class: "truncate px-4 pb-2 text-18 font-extrabold text-ink", "{title}" }
                },
                div { class: "px-2", {items} }
            }
        },
    }
}

#[component]
fn LibrarySkeleton() -> Element {
    rsx! {
        div { role: "status", "aria-label": "Memuat koleksi",
            div { class: "hidden grid-cols-[repeat(auto-fill,minmax(152px,1fr))] gap-x-4 gap-y-6 lg:grid",
                for i in 0..12 {
                    div { key: "{i}",
                        Skeleton { class: "aspect-square w-full" }
                        Skeleton { class: "mt-2.5 h-4 w-3/4" }
                        Skeleton { class: "mt-1.5 h-3 w-1/2" }
                    }
                }
            }
            div { class: "flex flex-col gap-2 lg:hidden",
                for i in 0..8 {
                    div { key: "{i}", class: "flex h-16 items-center gap-3",
                        Skeleton { class: "size-14 flex-none" }
                        div { class: "flex-1",
                            Skeleton { class: "h-4 w-2/5" }
                            Skeleton { class: "mt-2 h-3 w-1/4" }
                        }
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
    fn view_choice_round_trips_through_storage() {
        crate::platform::storage::set(VIEW_KEY, &View::List);
        assert_eq!(crate::platform::storage::get::<View>(VIEW_KEY), Some(View::List));
        assert_eq!(serde_json::to_string(&View::Grid).unwrap(), "\"grid\"");
    }

    #[test]
    fn every_sort_has_a_label() {
        let labels: Vec<_> = LibrarySort::ALL.iter().map(|s| sort_label(*s)).collect();
        assert_eq!(labels, ["Terbaru diputar", "Baru ditambahkan", "Abjad", "Pembuat"]);
    }
}
