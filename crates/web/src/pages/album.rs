//! Album (D08, M11): tinted header, play and shuffle, save to Koleksi, the tracks in album
//! order with the total length, and "Lainnya dari artis".

use api_types::{Album, AlbumId, AlbumKind, LibraryKind, PlayContext, PlaySource};
use dioxus::prelude::*;

use crate::routes::Route;
use crate::store::use_store;
use crate::ui::b_tile::{MediaTile, TileAction, TileShelf};
use crate::ui::b_track_table::TrackTable;
use crate::ui::button::IconButton;
use crate::ui::c_header::{set_saved, CollectionHeader, CollectionSkeleton, PlayButton, ShuffleButton, DEFAULT_TINT};
use crate::ui::cover::Art;
use crate::ui::icon::IconName;
use crate::ui::state::{EmptyState, ErrorState};
use crate::ui::toast::use_toaster;
use crate::ui::track::TrackList;

pub fn kind_label(kind: AlbumKind) -> &'static str {
    match kind {
        AlbumKind::Album => "Album",
        AlbumKind::Single => "Single",
        AlbumKind::Ep => "EP",
    }
}

#[component]
pub fn AlbumPage(id: AlbumId) -> Element {
    let store = use_store();
    let mut album = use_resource(use_reactive!(|id| {
        let _ = store.epoch();
        async move { crate::api::catalog::album(id).await }
    }));
    let state = album.read().clone();
    match state {
        None => rsx! { CollectionSkeleton {} },
        Some(Err(e)) => rsx! {
            div { class: "px-5 pt-6 lg:px-7",
                ErrorState { title: "Album ini belum bisa dibuka", error: Some(e), on_retry: move |_| album.restart() }
            }
        },
        Some(Ok(a)) => rsx! { AlbumBody { key: "{a.album.id}", album: a } },
    }
}

#[component]
fn AlbumBody(album: Album) -> Element {
    let toaster = use_toaster();
    let a = album.album.clone();
    let saved = use_signal(|| album.saved);
    let mut featured = use_signal(|| album.featured);
    let mut featuring = use_signal(|| false);
    let title = a.title.clone();
    use_effect(use_reactive!(|title| crate::platform::dom::set_title(&format!("{title} | Nada"))));
    let href = format!("/album/{}", a.id);
    let context = PlayContext { source: PlaySource::Album, label: a.title.clone(), href: Some(href.clone()) };
    let tint = a.cover.as_ref().and_then(|c| c.color.clone()).unwrap_or_else(|| DEFAULT_TINT.to_string());
    let kind = kind_label(a.kind);
    let year = a.year.map(|y| format!(" · {y}")).unwrap_or_default();
    let count = crate::format::count(album.tracks.len() as i64);
    let total = crate::format::total(album.duration_ms);
    let tracks = album.tracks.clone();
    let album_id = a.id.to_string();
    let save_label = if saved() { "Hapus dari koleksi" } else { "Simpan ke koleksi" };
    let store = use_store();
    let toggle_save = move |_| set_saved(store, toaster, LibraryKind::Album, album_id.clone(), !saved(), saved);
    let (artist_id, this_album) = (a.artist.id, a.id);
    let feature_label = if featured() { "Batal jadikan Pilihan artis" } else { "Jadikan Pilihan artis" };
    let toggle_featured = move |_| {
        let on = !featured();
        featuring.set(true);
        spawn(async move {
            match crate::api::catalog::set_featured_album(artist_id, on.then_some(this_album)).await {
                Ok(_) => {
                    featured.set(on);
                    toaster.info(if on { "Jadi Pilihan artis" } else { "Pilihan artis balik ke rilis terbaru" });
                    store.invalidate();
                }
                Err(e) => toaster.error(e.message()),
            }
            featuring.set(false);
        });
    };
    let share = move |_| {
        let url = format!("{}{}", crate::platform::dom::origin(), href);
        spawn(async move {
            if crate::platform::dom::copy_text(&url).await {
                toaster.info("Link disalin");
            } else {
                toaster.error("Link-nya belum kesalin. Coba sekali lagi");
            }
        });
    };
    let artist = a.artist.clone();
    rsx! {
        div { class: "pb-6",
            CollectionHeader {
                art: Art::album(&a),
                overline: kind.to_uppercase(),
                title: a.title.clone(),
                tint,
                meta: rsx! {
                    Link { to: Route::Artist { id: artist.id }, class: "font-bold text-ink hover:underline", "{artist.name}" }
                    crate::ui::Stats { class: "text-ink-2",
                        if let Some(y) = a.year {
                            span { "{y}" }
                        }
                        crate::ui::Stat { icon: IconName::Note, value: count.clone(), label: "lagu" }
                        crate::ui::Stat { icon: IconName::Clock, value: total.clone(), label: "durasi", bare: true }
                    }
                },
                mobile_meta: rsx! {
                    Link { to: Route::Artist { id: artist.id }, class: "text-14 font-bold text-ink", "{artist.name}" }
                    crate::ui::Stats { class: "text-13 text-ink-2",
                        span { "{kind}{year}" }
                        crate::ui::Stat { icon: IconName::Note, value: count.clone(), label: "lagu" }
                        crate::ui::Stat { icon: IconName::Clock, value: total.clone(), label: "durasi", bare: true }
                    }
                },
            }
            div { class: "flex flex-col gap-6 px-5 lg:gap-7 lg:px-7",
                div { class: "-ml-2.5 flex items-center gap-1 lg:ml-0 lg:gap-4",
                    div { class: "hidden lg:block",
                        PlayButton { tracks: tracks.clone(), context: context.clone(), label: "Putar {a.title}" }
                    }
                    div { class: "hidden lg:block",
                        ShuffleButton { tracks: tracks.clone(), context: context.clone(), accent: true }
                    }
                    IconButton {
                        icon: if saved() { IconName::HeartFilled } else { IconName::Heart },
                        label: save_label,
                        pressed: Some(saved()),
                        active: saved(),
                        onclick: toggle_save,
                    }
                    IconButton { icon: IconName::Share, label: "Salin link album", onclick: share }
                    IconButton {
                        icon: if featured() { IconName::StarFilled } else { IconName::Star },
                        label: feature_label,
                        pressed: Some(featured()),
                        active: featured(),
                        disabled: featuring(),
                        onclick: toggle_featured,
                    }
                    span { class: "flex-1" }
                    div { class: "flex items-center gap-1 lg:hidden",
                        ShuffleButton { tracks: tracks.clone(), context: context.clone(), accent: true }
                        PlayButton { tracks: tracks.clone(), context: context.clone(), label: "Putar {a.title}" }
                    }
                }
                if tracks.is_empty() {
                    EmptyState { icon: IconName::Note, title: "Album ini belum ada lagunya", body: "Lagu yang masih diproses atau disembunyikan nggak ditampilkan." }
                } else {
                    div { class: "-mx-2 -mt-3 lg:hidden",
                        TrackList { tracks: tracks.clone(), context: context.clone(), numbered: true }
                    }
                    div { class: "-mt-3 hidden lg:block",
                        TrackTable { tracks: tracks.clone(), context: context.clone() }
                    }
                }
                if let Some(y) = a.year {
                    p { class: "-mt-3 text-12 text-ink-3", "{kind} · {y} · {count} lagu · {total}" }
                }
                if !album.more_by_artist.is_empty() {
                    TileShelf { title: "Lainnya dari {artist.name}", more: Some(Route::Artist { id: artist.id }),
                        for m in album.more_by_artist.iter() {
                            MediaTile {
                                key: "{m.id}",
                                title: m.title.clone(),
                                subtitle: format!("{}{}", kind_label(m.kind), m.year.map(|y| format!(" · {y}")).unwrap_or_default()),
                                art: Art::album(m),
                                action: TileAction::Go(Route::Album { id: m.id }),
                            }
                        }
                    }
                }
            }
        }
    }
}
