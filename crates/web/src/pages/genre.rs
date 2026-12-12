//! Kategori (D05, M08) for `/genre/:slug`, including the computed `baru-diunggah` and
//! `paling-diputar`. Header tinted with the category colour, play all and shuffle, public
//! playlists, then the tracks with "Muat lagi" paging.

use api_types::{CategoryPage, PageQuery, PlayContext, PlaySource, TrackSummary};
use dioxus::prelude::*;

use crate::player::use_player;
use crate::routes::Route;
use crate::store::use_store;
use crate::ui::b_tile::{MediaTile, TileAction, TileShelf};
use crate::ui::b_track_table::TrackTable;
use crate::ui::button::{Button, IconButton, Variant};
use crate::ui::cover::Art;
use crate::ui::icon::{Icon, IconName};
use crate::ui::state::{EmptyState, ErrorState, Skeleton, SkeletonRows};
use crate::ui::track::TrackList;

const PAGE: u32 = 20;

/// Heading of the track list for a category page.
pub fn tracks_title(slug: &str, name: &str, wide: bool) -> String {
    match slug {
        "baru-diunggah" => "Lagu terbaru".into(),
        "paling-diputar" => "Paling sering diputar minggu ini".into(),
        _ if wide => format!("Lagu {} paling sering diputar", name.to_lowercase()),
        _ => "Paling sering diputar".into(),
    }
}

/// Tracks loaded past the first page, tagged with the slug they belong to.
#[derive(Clone, Default, PartialEq)]
struct More {
    slug: String,
    tracks: Vec<TrackSummary>,
    cursor: Option<String>,
    loading: bool,
}

#[component]
pub fn GenrePage(slug: String) -> Element {
    let store = use_store();
    let toaster = crate::ui::toast::use_toaster();
    let mut more = use_signal(More::default);
    let mut first = use_resource(use_reactive!(|slug| {
        let _ = store.epoch();
        async move { crate::api::catalog::category(&slug, &PageQuery { cursor: None, limit: Some(PAGE) }).await }
    }));

    // A new first page (another slug, or a refetch) restarts paging from its cursor.
    use_effect(move || {
        if let Some(Ok(p)) = &*first.read() {
            more.set(More { slug: p.category.slug.clone(), tracks: Vec::new(), cursor: p.tracks.next_cursor.clone(), loading: false });
        }
    });

    let state = first.read().clone();
    match state {
        None => rsx! { GenreSkeleton {} },
        Some(Err(e)) => rsx! {
            div { class: "px-5 pt-6 lg:px-7",
                ErrorState { title: "Kategori ini belum bisa dibuka", error: Some(e), on_retry: move |_| first.restart() }
            }
        },
        Some(Ok(page)) => {
            let m = more.read().clone();
            let mut tracks = page.tracks.items.clone();
            let cursor = if m.slug == page.category.slug {
                tracks.extend(m.tracks.iter().cloned());
                m.cursor.clone()
            } else {
                page.tracks.next_cursor.clone()
            };
            let load_more = move |_| {
                let Some(c) = more.read().cursor.clone() else { return };
                let slug = more.read().slug.clone();
                more.write().loading = true;
                spawn(async move {
                    let res = crate::api::catalog::category(&slug, &PageQuery { cursor: Some(c), limit: Some(PAGE) }).await;
                    let mut m = more.write();
                    if m.slug != slug {
                        return;
                    }
                    m.loading = false;
                    match res {
                        Ok(p) => {
                            m.tracks.extend(p.tracks.items);
                            m.cursor = p.tracks.next_cursor;
                        }
                        Err(e) => toaster.error(e.message()),
                    }
                });
            };
            rsx! {
                GenreBody { page, tracks, has_more: cursor.is_some(), loading: m.loading, on_more: load_more }
            }
        }
    }
}

#[component]
fn GenreBody(page: CategoryPage, tracks: Vec<TrackSummary>, has_more: bool, loading: bool, on_more: EventHandler<()>) -> Element {
    let player = use_player();
    let nav = use_navigator();
    let cat = page.category.clone();
    let name = cat.name.clone();
    use_effect(use_reactive!(|name| crate::platform::dom::set_title(&format!("{name} | Nada"))));
    let context = PlayContext { source: PlaySource::Category, label: cat.name.clone(), href: Some(format!("/genre/{}", cat.slug)) };
    let count = crate::format::count(cat.track_count);
    let blurb = cat.description.clone().map(|d| d.trim().to_string()).filter(|d| !d.is_empty());
    let playlists = page.playlists.len();
    let empty = tracks.is_empty() && page.playlists.is_empty();
    let play_tracks = tracks.clone();
    let shuffle_tracks = tracks.clone();
    let play_ctx = context.clone();
    let shuffle_ctx = context.clone();
    rsx! {
        div { class: "pb-6",
            header {
                class: "dark banner anim-fade flex flex-col gap-2.5 px-5 pt-4 pb-5 lg:px-7 lg:pt-10 lg:pb-7",
                style: "--tint:{cat.color}",
                IconButton {
                    icon: IconName::Back,
                    label: "Kembali",
                    class: "bg-black/30 text-white lg:hidden",
                    onclick: move |_| nav.go_back(),
                }
                span { class: "hidden text-12 font-bold tracking-[.08em] lg:block", "KATEGORI" }
                h1 { class: "text-[44px] leading-none font-extrabold tracking-[-0.03em] lg:text-[72px] lg:leading-[76px]", "{cat.name}" }
                if let Some(blurb) = blurb {
                    p { class: "banner-text max-w-[640px] text-14 leading-relaxed text-white/85 lg:text-15", "{blurb}" }
                }
                crate::ui::Stats { class: "mt-1 text-13 font-semibold text-white/80 lg:text-14",
                    crate::ui::Stat { icon: IconName::Note, value: count, label: "lagu" }
                    if playlists > 0 {
                        crate::ui::Stat { icon: IconName::Library, value: playlists.to_string(), label: "playlist" }
                    }
                }
            }
            div { class: "banner-fade lg:[--fade-to:var(--surface-1)]", style: "--tint:{cat.color}", "aria-hidden": "true" }
            div { class: "flex flex-col gap-[22px] px-5 lg:gap-7 lg:px-7",
                if !tracks.is_empty() {
                    div { class: "flex items-center gap-3 pt-1",
                        button {
                            r#type: "button",
                            class: "press flex size-14 items-center justify-center rounded-full bg-amber text-night shadow-card hover:brightness-105",
                            "aria-label": "Putar semua lagu {cat.name}",
                            onclick: move |_| player.play_list(play_tracks.clone(), 0, play_ctx.clone()),
                            Icon { name: IconName::Play, size: 26 }
                        }
                        IconButton {
                            icon: IconName::Shuffle,
                            label: "Putar acak",
                            icon_size: 26,
                            onclick: move |_| {
                                let n = shuffle_tracks.len();
                                let start = (crate::platform::random_seed() % n as u64) as usize;
                                player.play_list(shuffle_tracks.clone(), start, shuffle_ctx.clone());
                                if !player.queue.peek().shuffle() {
                                    player.toggle_shuffle();
                                }
                            },
                        }
                    }
                }
                if empty {
                    EmptyState { icon: IconName::Note, title: "Belum ada lagu di sini", body: "Upload lagu dan pilih kategori ini biar muncul di sini.",
                        Link { to: Route::Upload {}, class: "press inline-flex h-11 items-center rounded-full bg-amber px-5 font-bold text-night", "Upload lagu" }
                    }
                }
                if !page.playlists.is_empty() {
                    TileShelf { title: "Playlist pilihan",
                        for p in page.playlists.iter() {
                            MediaTile {
                                key: "{p.id}",
                                title: p.title.clone(),
                                subtitle: p.owner.display_name.clone(),
                                art: Art::playlist(p),
                                action: TileAction::Go(Route::Playlist { id: p.id }),
                            }
                        }
                    }
                }
                if !tracks.is_empty() {
                    section { class: "flex flex-col gap-1 lg:gap-3.5",
                        h2 { class: "text-20 font-extrabold tracking-tight text-ink lg:hidden", {tracks_title(&cat.slug, &cat.name, false)} }
                        h2 { class: "hidden text-22 font-extrabold tracking-tight text-ink lg:block", {tracks_title(&cat.slug, &cat.name, true)} }
                        div { class: "-mx-2 lg:hidden",
                            TrackList { tracks: tracks.clone(), context: context.clone() }
                        }
                        div { class: "hidden lg:block",
                            TrackTable { tracks: tracks.clone(), context: context.clone() }
                        }
                        if has_more {
                            div { class: "flex justify-center pt-3",
                                Button { variant: Variant::Outline, small: true, loading, onclick: move |_| on_more.call(()), "Muat lagi" }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn GenreSkeleton() -> Element {
    rsx! {
        div { role: "status", "aria-label": "Memuat kategori",
            div { class: "flex flex-col gap-3 bg-surface-2 px-5 pt-16 pb-5 lg:px-7 lg:pt-10 lg:pb-7",
                Skeleton { class: "hidden h-3 w-20 lg:block" }
                Skeleton { class: "h-11 w-48 lg:h-[72px] lg:w-80" }
                Skeleton { class: "h-4 w-24" }
            }
            div { class: "px-3 pt-6 lg:px-5", SkeletonRows { count: 8 } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_heading_names_the_category() {
        assert_eq!(tracks_title("galau", "Galau", true), "Lagu galau paling sering diputar");
        assert_eq!(tracks_title("galau", "Galau", false), "Paling sering diputar");
        assert_eq!(tracks_title("baru-diunggah", "Baru diunggah", true), "Lagu terbaru");
        assert_eq!(tracks_title("paling-diputar", "Paling diputar", false), "Paling sering diputar minggu ini");
    }
}
