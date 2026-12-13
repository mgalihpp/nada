//! Beranda (D02, M05, light M23). Greeting, mood chips, quick picks and the shelves from
//! `GET /home`. A mood chip narrows the page to that category. When nothing is uploaded yet the
//! page invites an upload and shows the categories.

use api_types::{CategoryPage, Home, PageQuery, PlayContext, PlaySource, Shelf, ShelfItems, TrackSummary};
use dioxus::prelude::*;

use crate::api::ApiError;
use crate::player::use_player;
use crate::routes::Route;
use crate::session::use_session;
use crate::store::use_store;
use crate::ui::b_browse::{browse_tiles, BrowseGrid};
use crate::ui::b_clock::{greeting, local_hour};
use crate::ui::b_pull::PullToRefresh;
use crate::ui::b_tile::{MediaTile, SectionHead, TileAction, TileShelf, TileShelfSkeleton};
use crate::ui::button::{Button, Chip};
use crate::ui::cover::{Art, Cover};
use crate::ui::icon::IconName;
use crate::ui::state::{EmptyState, ErrorState, Skeleton};

/// The design's chips: label and category slug (`None` is "Semua"). 70-an and 80-an are not
/// moods in the API (`is_mood`), so the list is fixed here instead of read from `home.moods`.
pub const MOOD_CHIPS: [(&str, Option<&str>); 8] = [
    ("Semua", None),
    ("Galau", Some("galau")),
    ("Senang", Some("senang")),
    ("70-an", Some("70-an")),
    ("80-an", Some("80-an")),
    ("Santai", Some("santai")),
    ("Fokus", Some("fokus")),
    ("Olahraga", Some("olahraga")),
];

/// Where a shelf's "Lihat semua" goes. Shelves without a list page get none.
pub fn shelf_more(id: &str) -> Option<Route> {
    match id {
        "top_week" => Some(Route::Genre { slug: "paling-diputar".into() }),
        "new_uploads" => Some(Route::Genre { slug: "baru-diunggah".into() }),
        "continue" => Some(Route::History {}),
        "recent_playlists" | "liked_artists" => Some(Route::Library {}),
        _ => None,
    }
}

/// Track shelves narrowed to one category; other shelves drop out.
fn shelves_in(shelves: &[Shelf], slug: &str) -> Vec<Shelf> {
    shelves
        .iter()
        .filter_map(|s| match &s.items {
            ShelfItems::Tracks(t) => {
                let kept: Vec<TrackSummary> = t.iter().filter(|t| t.category.as_ref().is_some_and(|c| c.slug == slug)).cloned().collect();
                (!kept.is_empty()).then(|| Shelf { items: ShelfItems::Tracks(kept), ..s.clone() })
            }
            _ => None,
        })
        .collect()
}

#[component]
pub fn HomePage() -> Element {
    let store = use_store();
    let session = use_session();
    // Shared with the mobile header, which shows the same chips at the top on phones.
    let mut mood = crate::ui::layer::use_ui().mood;
    use_effect(|| crate::platform::dom::set_title("Beranda | Nada"));

    let mut home = use_resource(move || {
        let _ = store.epoch();
        async move { crate::api::catalog::home().await }
    });
    let mut picked = use_resource(move || {
        let _ = store.epoch();
        let slug = mood();
        async move {
            match slug {
                Some(s) => Some(crate::api::catalog::category(s, &PageQuery { cursor: None, limit: Some(20) }).await),
                None => None,
            }
        }
    });

    let name = session.me().map(|m| m.display_name).unwrap_or_default();
    let hello = greeting(local_hour());
    let state = home.read().clone();
    let picked_state = picked.read().clone();

    rsx! {
        PullToRefresh {
            on_refresh: move |_| {
                home.restart();
                picked.restart();
            },
            div { class: "flex flex-col gap-[22px] px-5 pt-1 pb-6 lg:gap-7 lg:px-7",
                div { class: "flex flex-col gap-3.5 lg:gap-4",
                    h1 { class: "text-24 font-extrabold tracking-tight text-ink lg:text-28 lg:leading-9",
                        "{hello}"
                        if !name.is_empty() {
                            span { class: "hidden lg:inline", ", {name}" }
                        }
                    }
                    div { class: "hidden flex-wrap gap-2 lg:flex", role: "toolbar", "aria-label": "Mood",
                        for (label, slug) in MOOD_CHIPS {
                            Chip { key: "{label}", label, active: mood() == slug, onclick: move |_| mood.set(slug) }
                        }
                    }
                }
                match state {
                    None => rsx! { HomeSkeleton {} },
                    Some(Err(e)) => rsx! {
                        ErrorState { title: "Beranda belum bisa ditampilin", error: Some(e), on_retry: move |_| home.restart() }
                    },
                    Some(Ok(h)) if h.is_empty => rsx! { EmptyHome { home: h } },
                    Some(Ok(h)) => match (mood(), picked_state) {
                        (None, _) => rsx! { HomeBody { home: h } },
                        (Some(_), None | Some(None)) => rsx! { HomeSkeleton {} },
                        (Some(slug), Some(Some(res))) => rsx! {
                            MoodBody {
                                home: h,
                                slug,
                                page: res,
                                on_retry: move |_| picked.restart(),
                            }
                        },
                    },
                }
            }
        }
    }
}

#[component]
fn HomeBody(home: Home) -> Element {
    rsx! {
        QuickPicks { tracks: home.quick_picks.clone(), label: "Quick picks" }
        for shelf in home.shelves {
            HomeShelf { key: "{shelf.id}", more: shelf_more(&shelf.id), shelf }
        }
    }
}

#[component]
fn MoodBody(home: Home, slug: &'static str, page: Result<CategoryPage, ApiError>, on_retry: EventHandler<()>) -> Element {
    let page = match page {
        Ok(p) => p,
        Err(e) => return rsx! { ErrorState { error: Some(e), on_retry: move |_| on_retry.call(()) } },
    };
    let cat = page.category.clone();
    let tracks = page.tracks.items.clone();
    if tracks.is_empty() {
        return rsx! {
            EmptyState { icon: IconName::Note, title: "Belum ada lagu {cat.name}", body: "Upload lagu dan pilih kategori ini biar muncul di sini.",
                Link { to: Route::Upload {}, class: "press inline-flex h-11 items-center rounded-full bg-amber px-5 font-bold text-night", "Upload lagu" }
            }
        };
    }
    let genre = Route::Genre { slug: cat.slug.clone() };
    let filtered = shelves_in(&home.shelves, slug);
    rsx! {
        QuickPicks { tracks: tracks.iter().take(8).cloned().collect::<Vec<_>>(), label: cat.name.clone() }
        HomeShelf {
            more: Some(genre.clone()),
            shelf: Shelf { id: "mood".into(), title: format!("Lagu {}", cat.name), subtitle: None, items: ShelfItems::Tracks(tracks) },
        }
        if !page.playlists.is_empty() {
            HomeShelf {
                more: Some(genre),
                shelf: Shelf { id: "mood_playlists".into(), title: format!("Playlist {}", cat.name), subtitle: None, items: ShelfItems::Playlists(page.playlists.clone()) },
            }
        }
        for shelf in filtered {
            HomeShelf { key: "{shelf.id}", more: shelf_more(&shelf.id), shelf }
        }
    }
}

/// Grid of one-tap songs: 2 columns and 6 items on mobile, 4 columns and 8 on desktop.
#[component]
fn QuickPicks(tracks: Vec<TrackSummary>, label: String) -> Element {
    let player = use_player();
    if tracks.is_empty() {
        return rsx! {};
    }
    rsx! {
        div { class: "stagger grid grid-cols-2 gap-2 lg:grid-cols-4 max-lg:[&>*:nth-child(n+7)]:hidden", role: "list", "aria-label": "Quick picks",
            for (i, t) in tracks.iter().enumerate() {
                QuickPick {
                    key: "{t.id}",
                    track: t.clone(),
                    on_play: {
                        let tracks = tracks.clone();
                        let label = label.clone();
                        move |_| {
                            player.play_list(tracks.clone(), i, PlayContext { source: PlaySource::QuickPick, label: label.clone(), href: Some("/".into()) })
                        }
                    },
                }
            }
        }
    }
}

#[component]
fn QuickPick(track: TrackSummary, on_play: EventHandler<()>) -> Element {
    let player = use_player();
    let current = player.current_id() == Some(track.id);
    rsx! {
        div { role: "listitem",
            button {
                r#type: "button",
                class: "press flex h-[52px] w-full items-center gap-2.5 overflow-hidden rounded-8 bg-surface-2 pr-2 text-left text-ink hover:bg-surface-3 lg:h-14 lg:gap-3 lg:pr-2.5",
                "aria-label": "Putar {track.title}, {track.artist.name}",
                "aria-current": if current { "true" },
                onclick: move |_| on_play.call(()),
                Cover { art: Art::track(&track), size: 64, class: "size-[52px] rounded-none! lg:size-14" }
                span { class: "line-clamp-2 min-w-0 flex-1 text-13 leading-4 font-bold lg:leading-[17px]", "{track.title}" }
                if current {
                    crate::ui::PlayingBars {}
                }
            }
        }
    }
}

#[component]
fn HomeShelf(shelf: Shelf, more: Option<Route>) -> Element {
    let player = use_player();
    let title = shelf.title.clone();
    rsx! {
        TileShelf { title: shelf.title.clone(), more,
            match shelf.items {
                ShelfItems::Tracks(tracks) => rsx! {
                    for (i, t) in tracks.iter().enumerate() {
                        MediaTile {
                            key: "{t.id}",
                            title: t.title.clone(),
                            subtitle: t.artist.name.clone(),
                            subtitle_to: Route::Artist { id: t.artist.id },
                            art: Art::track(t),
                            track: t.clone(),
                            action: TileAction::Play(EventHandler::new({
                                let tracks = tracks.clone();
                                let title = title.clone();
                                move |_| player.play_list(tracks.clone(), i, PlayContext { source: PlaySource::HomeShelf, label: title.clone(), href: Some("/".into()) })
                            })),
                        }
                    }
                },
                ShelfItems::Playlists(list) => rsx! {
                    for p in list {
                        MediaTile { key: "{p.id}", title: p.title.clone(), subtitle: p.owner.display_name.clone(), subtitle_to: Route::Profile { username: p.owner.username.clone() }, art: Art::playlist(&p), action: TileAction::Go(Route::Playlist { id: p.id }) }
                    }
                },
                ShelfItems::Albums(list) => rsx! {
                    for a in list {
                        MediaTile { key: "{a.id}", title: a.title.clone(), subtitle: a.artist.name.clone(), subtitle_to: Route::Artist { id: a.artist.id }, art: Art::album(&a), action: TileAction::Go(Route::Album { id: a.id }) }
                    }
                },
                ShelfItems::Artists(list) => rsx! {
                    for a in list {
                        MediaTile { key: "{a.id}", title: a.name.clone(), subtitle: "Artis", art: Art::artist(&a), round: true, action: TileAction::Go(Route::Artist { id: a.id }) }
                    }
                },
            }
        }
    }
}

/// First run: nothing uploaded yet (PRD flow 1).
#[component]
fn EmptyHome(home: Home) -> Element {
    let nav = use_navigator();
    rsx! {
        div { class: "rounded-16 bg-surface-2",
            EmptyState {
                icon: IconName::Upload,
                title: "Belum ada lagu di sini",
                body: "Jadi yang pertama. Upload lagu kamu, nanti langsung muncul di Beranda.",
                Button { icon: IconName::Upload, onclick: move |_| { nav.push(Route::Upload {}); }, "Upload lagu" }
            }
        }
        section { class: "flex flex-col gap-3 lg:gap-3.5",
            SectionHead { title: "Jelajah kategori" }
            BrowseGrid { tiles: browse_tiles(&home.categories) }
        }
    }
}

/// Skeleton shaped like the quick picks grid and two shelves (D15 "Skeleton Beranda").
#[component]
fn HomeSkeleton() -> Element {
    rsx! {
        div { class: "flex flex-col gap-[22px] lg:gap-7", role: "status", "aria-label": "Memuat Beranda",
            div { class: "stagger grid grid-cols-2 gap-2 lg:grid-cols-4",
                for i in 0..8 {
                    Skeleton { key: "{i}", class: "h-[52px] lg:h-14 max-lg:[&:nth-child(n+7)]:hidden" }
                }
            }
            TileShelfSkeleton {}
            TileShelfSkeleton {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chips_follow_the_design_order() {
        let labels: Vec<&str> = MOOD_CHIPS.iter().map(|(l, _)| *l).collect();
        assert_eq!(labels, ["Semua", "Galau", "Senang", "70-an", "80-an", "Santai", "Fokus", "Olahraga"]);
        assert_eq!(MOOD_CHIPS[0].1, None);
    }

    #[test]
    fn chart_and_new_shelves_open_their_virtual_categories() {
        assert_eq!(shelf_more("top_week"), Some(Route::Genre { slug: "paling-diputar".into() }));
        assert_eq!(shelf_more("new_uploads"), Some(Route::Genre { slug: "baru-diunggah".into() }));
        assert_eq!(shelf_more("for_you"), None);
    }
}
