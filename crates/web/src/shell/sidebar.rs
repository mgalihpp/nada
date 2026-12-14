//! Desktop sidebar (264 px): navigation, then "Koleksi kamu" with liked songs, uploads and the
//! saved library. The playlist that is playing shows amber with a speaker. Right click on a row
//! opens the same menu as in Koleksi.

use api_types::{LibraryFilter, LibraryItem, LibraryQuery, PlaySource};
use dioxus::prelude::*;

use crate::player::use_player;
use crate::routes::Route;
use crate::session::use_session;
use crate::store::use_store;
use crate::ui::button::{Chip, IconButton};
use crate::ui::c_library::{entry, Entry, ItemMenu};
use crate::ui::cover::{Art, Cover};
use crate::ui::icon::{Icon, IconName};
use crate::ui::layer::{use_ui, Overlay};
use crate::ui::page::Logo;

#[component]
pub fn Sidebar() -> Element {
    let route = use_route::<Route>();
    let ui = use_ui();
    let store = use_store();
    let player = use_player();
    let session = use_session();
    let mut filter = use_signal(|| LibraryFilter::All);
    let mut menu = use_signal(|| None::<(Entry, (f64, f64))>);
    let library = use_resource(move || async move {
        let _ = store.epoch();
        crate::api::library::library(&LibraryQuery { filter: filter(), ..Default::default() }).await
    });
    let playing_href = player.context().filter(|c| c.source != PlaySource::Queue).and_then(|c| c.href);
    let nav_item = |to: Route, icon: IconName, label: &'static str, active: bool| {
        let tone = if active { "bg-surface-2 text-ink" } else { "text-ink-2 hover:text-ink" };
        rsx! {
            Link { to, class: "flex h-11 items-center gap-4 rounded-8 px-3 text-15 font-bold {tone}", "aria-current": if active { "page" },
                Icon { name: icon, size: 22 }
                "{label}"
            }
        }
    };
    let chips = [(LibraryFilter::Playlists, "Playlist"), (LibraryFilter::Albums, "Album"), (LibraryFilter::Artists, "Artis")];
    rsx! {
        aside { class: "hidden min-h-0 flex-col gap-2 lg:flex", "aria-label": "Navigasi utama",
            nav { class: "rounded-16 bg-surface-1 px-3 py-4",
                Logo { class: "mb-3 px-3" }
                {nav_item(Route::Home {}, IconName::Home, "Beranda", route == Route::Home {})}
                {nav_item(Route::search(""), IconName::Search, "Cari", matches!(route, Route::Search { .. }))}
            }
            section { class: "flex min-h-0 flex-1 flex-col rounded-16 bg-surface-1 py-3", "aria-label": "Koleksi kamu",
                div { class: "flex items-center justify-between px-4",
                    Link { to: Route::Library {}, class: "flex h-10 items-center gap-3 text-15 font-bold text-ink-2 hover:text-ink",
                        Icon { name: IconName::Library, size: 22 }
                        "Koleksi kamu"
                    }
                    IconButton {
                        icon: IconName::Plus,
                        label: "Bikin playlist",
                        size: 32,
                        icon_size: 18,
                        class: "bg-surface-2",
                        onclick: move |_| ui.open(Overlay::CreatePlaylist { tracks: Vec::new() }),
                    }
                }
                div { class: "no-scrollbar mt-2 flex gap-2 overflow-x-auto px-4",
                    for (f, label) in chips {
                        Chip {
                            key: "{label}",
                            label,
                            active: filter() == f,
                            onclick: move |_| filter.set(if filter() == f { LibraryFilter::All } else { f }),
                        }
                    }
                }
                div { class: "scroll-thin mt-2 min-h-0 flex-1 overflow-y-auto px-2",
                    match &*library.read() {
                        None => rsx! {
                            for i in 0..5 {
                                div { key: "{i}", class: "flex h-14 items-center gap-3 px-2",
                                    div { class: "skeleton size-11 rounded-6" }
                                    div { class: "skeleton h-3 w-28 rounded-6" }
                                }
                            }
                        },
                        Some(Err(_)) => rsx! {
                            p { class: "px-3 py-2 text-13 text-ink-2", "Koleksi kamu belum bisa ditampilin." }
                        },
                        Some(Ok(lib)) => rsx! {
                            for item in lib.items.iter().cloned() {
                                LibraryRow {
                                    entry: entry(&item, session.me().map(|m| m.id)),
                                    item,
                                    playing_href: playing_href.clone(),
                                    on_menu: move |open| menu.set(Some(open)),
                                }
                            }
                        },
                    }
                }
            }
            if let Some((e, (x, y))) = menu() {
                ItemMenu { entry: e, at: Some((x, y)), on_close: move |_| menu.set(None) }
            }
        }
    }
}

type RowParts = (Route, Option<Art>, String, String, Option<(IconName, &'static str)>);

#[component]
fn LibraryRow(item: LibraryItem, entry: Entry, playing_href: Option<String>, on_menu: EventHandler<(Entry, (f64, f64))>) -> Element {
    let (to, art, title, sub, special): RowParts = match &item {
        LibraryItem::LikedSongs { count } => (
            Route::Liked {},
            None,
            "Lagu disukai".into(),
            format!("Playlist · {}", crate::format::songs(*count)),
            Some((IconName::HeartFilled, "bg-lilac text-lilac-ink")),
        ),
        LibraryItem::Uploads { count } => (
            Route::MyUploads {},
            None,
            "Upload kamu".into(),
            crate::format::songs(*count),
            Some((IconName::Upload, "bg-amber-dark text-amber")),
        ),
        LibraryItem::Playlist { playlist, .. } => (
            Route::Playlist { id: playlist.id },
            Some(Art::playlist(playlist)),
            playlist.title.clone(),
            format!("Playlist · {}", playlist.owner.display_name),
            None,
        ),
        LibraryItem::Album { album } => (
            Route::Album { id: album.id },
            Some(Art::album(album)),
            album.title.clone(),
            format!("Album · {}", album.artist.name),
            None,
        ),
        LibraryItem::Artist { artist } => (Route::Artist { id: artist.id }, Some(Art::artist(artist)), artist.name.clone(), "Artis".into(), None),
    };
    let playing = playing_href.as_deref() == Some(to.to_string().as_str());
    let round = matches!(item, LibraryItem::Artist { .. });
    rsx! {
        // A Link takes no event handlers beyond onclick, so the menu listens on a wrapper.
        div {
            oncontextmenu: move |e: MouseEvent| {
                if entry.has_menu() {
                    e.prevent_default();
                    let p = e.client_coordinates();
                    on_menu.call((entry.clone(), (p.x, p.y)));
                }
            },
            Link { to, class: "flex h-14 items-center gap-3 rounded-8 px-2 hover:bg-surface-2",
                if let Some((icon, tone)) = special {
                    span { class: "flex size-11 flex-none items-center justify-center rounded-6 {tone}",
                        Icon { name: icon, size: 20 }
                    }
                } else if let Some(art) = art {
                    Cover { art, size: 44, round, class: "size-11" }
                }
                span { class: "min-w-0 flex-1",
                    span { class: "block truncate text-15 font-semibold", class: if playing { "text-amber" } else { "text-ink" }, "{title}" }
                    span { class: "block truncate text-13 text-ink-2", "{sub}" }
                }
                if playing {
                    crate::ui::PlayingBars {}
                }
            }
        }
    }
}
