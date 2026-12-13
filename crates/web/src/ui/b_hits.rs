//! Search results (D04/M07): filter chips, how each kind of hit is labelled and where it
//! leads, the mixed result row, the top result card and the recent search tile.

use api_types::{RecentSearchInput, SearchHit, SearchType};
use dioxus::prelude::*;

use super::button::IconButton;
use super::cover::{Art, Cover};
use super::icon::{Icon, IconName};
use super::layer::use_ui;
use crate::player::use_player;
use crate::routes::Route;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Tracks,
    Artists,
    Albums,
    Playlists,
    Uploads,
    Users,
}

impl Filter {
    pub const ALL: [Filter; 7] =
        [Filter::All, Filter::Tracks, Filter::Artists, Filter::Albums, Filter::Playlists, Filter::Uploads, Filter::Users];

    pub const fn label(self) -> &'static str {
        match self {
            Filter::All => "Semua",
            Filter::Tracks => "Lagu",
            Filter::Artists => "Artis",
            Filter::Albums => "Album",
            Filter::Playlists => "Playlist",
            Filter::Uploads => "Upload kamu",
            Filter::Users => "Profil",
        }
    }

    pub const fn kind(self) -> SearchType {
        match self {
            Filter::All => SearchType::All,
            Filter::Tracks => SearchType::Tracks,
            Filter::Artists => SearchType::Artists,
            Filter::Albums => SearchType::Albums,
            Filter::Playlists => SearchType::Playlists,
            Filter::Uploads => SearchType::Uploads,
            Filter::Users => SearchType::Users,
        }
    }
}

/// What the recent-search history stores when a hit is opened.
pub fn recent_input(hit: &SearchHit) -> RecentSearchInput {
    match hit {
        SearchHit::Track(t) => RecentSearchInput::Track { id: t.id },
        SearchHit::Artist(a) => RecentSearchInput::Artist { id: a.id },
        SearchHit::Album(a) => RecentSearchInput::Album { id: a.id },
        SearchHit::Playlist(p) => RecentSearchInput::Playlist { id: p.id },
        SearchHit::User(u) => RecentSearchInput::User { id: u.id },
    }
}

/// The page a hit opens. Songs have none: tapping one plays it.
pub fn hit_route(hit: &SearchHit) -> Option<Route> {
    match hit {
        SearchHit::Track(_) => None,
        SearchHit::Artist(a) => Some(Route::Artist { id: a.id }),
        SearchHit::Album(a) => Some(Route::Album { id: a.id }),
        SearchHit::Playlist(p) => Some(Route::Playlist { id: p.id }),
        SearchHit::User(u) => Some(Route::Profile { username: u.username.clone() }),
    }
}

pub fn hit_title(hit: &SearchHit) -> String {
    match hit {
        SearchHit::Track(t) => t.title.clone(),
        SearchHit::Artist(a) => a.name.clone(),
        SearchHit::Album(a) => a.title.clone(),
        SearchHit::Playlist(p) => p.title.clone(),
        SearchHit::User(u) => u.display_name.clone(),
    }
}

pub fn hit_kind_label(hit: &SearchHit) -> &'static str {
    match hit {
        SearchHit::Track(_) => "Lagu",
        SearchHit::Artist(_) => "Artis",
        SearchHit::Album(_) => "Album",
        SearchHit::Playlist(_) => "Playlist",
        SearchHit::User(_) => "Profil",
    }
}

/// Who the hit belongs to, empty for artists.
pub fn hit_owner(hit: &SearchHit) -> String {
    match hit {
        SearchHit::Track(t) => t.artist.name.clone(),
        SearchHit::Artist(_) => String::new(),
        SearchHit::Album(a) => a.artist.name.clone(),
        SearchHit::Playlist(p) => p.owner.display_name.clone(),
        SearchHit::User(u) => format!("@{}", u.username),
    }
}

/// "Lagu · Kala Biru", "Artis", "Playlist · Sekar".
pub fn hit_subtitle(hit: &SearchHit) -> String {
    let owner = hit_owner(hit);
    if owner.is_empty() { hit_kind_label(hit).to_string() } else { format!("{} · {owner}", hit_kind_label(hit)) }
}

pub fn hit_round(hit: &SearchHit) -> bool {
    matches!(hit, SearchHit::Artist(_) | SearchHit::User(_))
}

pub fn hit_art(hit: &SearchHit) -> Art {
    match hit {
        SearchHit::Track(t) => Art::track(t),
        SearchHit::Artist(a) => Art::artist(a),
        SearchHit::Album(a) => Art::album(a),
        SearchHit::Playlist(p) => Art::playlist(p),
        SearchHit::User(u) => match &u.avatar_url {
            Some(url) => Art::Image { small: url.clone(), medium: url.clone(), large: url.clone() },
            None => Art::seeded(&u.id.to_string()),
        },
    }
}

/// One row of the mixed mobile list (M07). Songs play on tap and get the song menu; the rest
/// open their page.
#[component]
pub fn HitRow(
    hit: SearchHit,
    /// Only the owner under the title ("Kala Biru"), for lists of one kind.
    #[props(default)]
    plain: bool,
    on_open: EventHandler<()>,
    on_play: EventHandler<()>,
) -> Element {
    let player = use_player();
    let ui = use_ui();
    let nav = use_navigator();
    let track = match &hit {
        SearchHit::Track(t) => Some(t.clone()),
        _ => None,
    };
    let current = track.as_ref().is_some_and(|t| player.current_id() == Some(t.id));
    let title = hit_title(&hit);
    let subtitle = if plain { hit_owner(&hit) } else { hit_subtitle(&hit) };
    let route = hit_route(&hit);
    let title_tone = if current { "text-amber" } else { "text-ink" };
    let t_menu = track.clone();
    rsx! {
        div { class: "flex min-h-14 items-center gap-3 rounded-8",
            oncontextmenu: move |e: MouseEvent| {
                if let Some(t) = &t_menu {
                    e.prevent_default();
                    let p = e.client_coordinates();
                    ui.song_menu(vec![t.clone()], Some((p.x, p.y)), None);
                }
            },
            button {
                r#type: "button",
                class: "press flex min-w-0 flex-1 items-center gap-3 text-left",
                onclick: move |_| {
                    on_open.call(());
                    match &route {
                        Some(r) => {
                            nav.push(r.clone());
                        }
                        None => on_play.call(()),
                    }
                },
                Cover { art: hit_art(&hit), size: 48, round: hit_round(&hit), class: "size-12" }
                span { class: "flex min-w-0 flex-1 flex-col gap-[3px]",
                    span { class: "truncate text-15 font-semibold {title_tone}", "{title}" }
                    span { class: "flex items-center gap-1 truncate text-13 text-ink-2",
                        if current {
                            super::PlayingBars {}
                        }
                        "{subtitle}"
                    }
                }
            }
            if let Some(t) = track {
                IconButton {
                    icon: IconName::More,
                    label: "Opsi {title}",
                    icon_size: 20,
                    onclick: move |_| ui.song_menu(vec![t.clone()], None, None),
                }
            } else {
                span { class: "flex size-11 flex-none items-center justify-center text-ink-2", "aria-hidden": "true",
                    Icon { name: IconName::Right, size: 18 }
                }
            }
        }
    }
}

/// "Hasil teratas" card (D04).
#[component]
pub fn TopHitCard(hit: SearchHit, on_open: EventHandler<()>, on_play: EventHandler<()>) -> Element {
    let nav = use_navigator();
    let title = hit_title(&hit);
    let owner = hit_owner(&hit);
    let kind = hit_kind_label(&hit);
    let route = hit_route(&hit);
    let playable = route.is_none();
    rsx! {
        div { class: "group relative",
            button {
                r#type: "button",
                class: "press flex w-full flex-col gap-[18px] rounded-12 bg-surface-2 p-5 text-left text-ink hover:bg-surface-3",
                onclick: move |_| {
                    on_open.call(());
                    match &route {
                        Some(r) => {
                            nav.push(r.clone());
                        }
                        None => on_play.call(()),
                    }
                },
                Cover { art: hit_art(&hit), size: 300, round: hit_round(&hit), class: "size-24 shadow-card" }
                span { class: "flex min-w-0 flex-col gap-1.5 pr-16",
                    span { class: "truncate text-[30px] leading-tight font-extrabold", "{title}" }
                    span { class: "flex items-center text-14 text-ink-2",
                        span { class: "mr-2 rounded-6 bg-surface-3 px-2 py-[3px] text-12 font-bold text-ink", "{kind}" }
                        "{owner}"
                    }
                }
            }
            if playable {
                button {
                    r#type: "button",
                    class: "press absolute right-5 bottom-5 flex size-[52px] items-center justify-center rounded-full bg-amber text-night shadow-card",
                    "aria-label": "Putar {title}",
                    onclick: move |_| {
                        on_open.call(());
                        on_play.call(());
                    },
                    Icon { name: IconName::Play, size: 22 }
                }
            }
        }
    }
}

/// A recent search (D03): the hit's cover, or a search glyph for a typed query, with a remove
/// button in the corner.
#[component]
pub fn RecentTile(
    title: String,
    subtitle: String,
    art: Option<Art>,
    #[props(default)] round: bool,
    on_open: EventHandler<()>,
    on_remove: EventHandler<()>,
) -> Element {
    let align = if round { "items-center text-center" } else { "items-start text-left" };
    rsx! {
        div { class: "relative w-[120px] flex-none lg:w-auto",
            button {
                r#type: "button",
                class: "press flex w-full flex-col gap-2.5 text-ink {align}",
                onclick: move |_| on_open.call(()),
                match art {
                    Some(art) => rsx! { Cover { art, size: 300, round, class: "aspect-square w-full" } },
                    None => rsx! {
                        span { class: "flex aspect-square w-full items-center justify-center rounded-8 bg-surface-2 text-ink-2",
                            Icon { name: IconName::Search, size: 32 }
                        }
                    },
                }
                span { class: "flex w-full min-w-0 flex-col gap-[3px] {align}",
                    span { class: "w-full truncate text-14 font-bold", "{title}" }
                    span { class: "w-full truncate text-12 text-ink-2", "{subtitle}" }
                }
            }
            button {
                r#type: "button",
                class: "press absolute top-0 right-0 flex size-7 items-center justify-center rounded-full bg-night/80 text-[#F4F2EE]",
                "aria-label": "Hapus {title} dari riwayat",
                onclick: move |_| on_remove.call(()),
                Icon { name: IconName::Close, size: 14 }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::{ArtistId, ArtistSummary, UserId, UserRef};

    fn artist() -> SearchHit {
        SearchHit::Artist(ArtistSummary { id: ArtistId::default(), name: "Kala Biru".into(), image_url: None, track_count: 3 })
    }

    #[test]
    fn artist_hit_opens_its_page_and_is_remembered_by_id() {
        let hit = artist();
        assert_eq!(hit_subtitle(&hit), "Artis");
        assert!(hit_round(&hit));
        assert!(matches!(hit_route(&hit), Some(Route::Artist { .. })));
        assert!(matches!(recent_input(&hit), RecentSearchInput::Artist { .. }));
    }

    #[test]
    fn user_hit_shows_the_handle_and_opens_the_profile() {
        let u = UserRef { id: UserId::default(), username: "sekar".into(), display_name: "Sekar".into(), avatar_url: None };
        let hit = SearchHit::User(u);
        assert_eq!(hit_subtitle(&hit), "Profil · @sekar");
        assert_eq!(hit_route(&hit), Some(Route::Profile { username: "sekar".into() }));
    }

    #[test]
    fn filters_map_to_search_types() {
        assert_eq!(Filter::ALL.map(|f| f.label()), ["Semua", "Lagu", "Artis", "Album", "Playlist", "Upload kamu", "Profil"]);
        assert_eq!(Filter::Uploads.kind(), SearchType::Uploads);
        assert_eq!(Filter::Users.kind(), SearchType::Users);
    }
}
