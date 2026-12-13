//! Artis (D09, M12): image header with the artist's tint, follow with the follower count and
//! weekly plays, the five most played songs (more on request), latest release, bio and albums.

use api_types::validate as v;
use api_types::{Artist, ArtistId, PageQuery, PlayContext, PlaySource, TrackSummary};
use dioxus::prelude::*;

use crate::pages::album::kind_label;
use crate::routes::Route;
use crate::store::use_store;
use crate::ui::b_tile::{MediaTile, TileAction, TileShelf};
use crate::ui::button::{Button, IconButton, Variant};
use crate::ui::c_header::{PlayButton, ShuffleButton};
use crate::ui::cover::{Art, Cover};
use crate::ui::icon::{Icon, IconName};
use crate::ui::state::{EmptyState, ErrorState, Skeleton, SkeletonRows};
use crate::ui::toast::use_toaster;
use crate::ui::track::TrackList;

const IMAGE_INPUT: &str = "artist-image-input";
const TOP: usize = 5;
const PAGE: u32 = 20;

#[component]
pub fn ArtistPage(id: ArtistId) -> Element {
    let store = use_store();
    let mut artist = use_resource(use_reactive!(|id| {
        let _ = store.epoch();
        async move { crate::api::catalog::artist(id).await }
    }));
    let state = artist.read().clone();
    match state {
        None => rsx! { ArtistSkeleton {} },
        Some(Err(e)) => rsx! {
            div { class: "px-5 pt-6 lg:px-7",
                ErrorState { title: "Halaman artis belum bisa dibuka", error: Some(e), on_retry: move |_| artist.restart() }
            }
        },
        Some(Ok(a)) => rsx! { ArtistBody { key: "{a.id}", artist: a } },
    }
}

/// Every song of the artist, loaded page by page once "Tampilkan lainnya" is pressed.
#[derive(Clone, Default, PartialEq)]
struct AllTracks {
    tracks: Vec<TrackSummary>,
    cursor: Option<String>,
    loaded: bool,
    loading: bool,
}

#[component]
fn ArtistBody(artist: Artist) -> Element {
    let store = use_store();
    let toaster = use_toaster();
    let nav = use_navigator();
    let mut following = use_signal(|| artist.following);
    let mut followers = use_signal(|| artist.followers);
    let mut all = use_signal(AllTracks::default);
    let name = artist.name.clone();
    use_effect(use_reactive!(|name| crate::platform::dom::set_title(&format!("{name} | Nada"))));

    // A refetch (epoch) brings the server's numbers back in.
    let (srv_following, srv_followers) = (artist.following, artist.followers);
    use_effect(use_reactive!(|srv_following, srv_followers| {
        following.set(srv_following);
        followers.set(srv_followers);
    }));

    let id = artist.id;
    let context = PlayContext { source: PlaySource::Artist, label: artist.name.clone(), href: Some(format!("/artist/{id}")) };
    let a = all.read().clone();
    let expanded = a.loaded;
    let shown: Vec<TrackSummary> = if expanded { a.tracks.clone() } else { artist.top_tracks.iter().take(TOP).cloned().collect() };
    let can_expand = !expanded && (artist.top_tracks.len() > TOP || artist.track_count > TOP as i64);
    let play_all = if artist.top_tracks.is_empty() { shown.clone() } else { artist.top_tracks.clone() };

    let mut load_page = move |cursor: Option<String>| {
        all.write().loading = true;
        spawn(async move {
            let res = crate::api::catalog::artist_tracks(id, &PageQuery { cursor, limit: Some(PAGE) }).await;
            let mut s = all.write();
            s.loading = false;
            match res {
                Ok(p) => {
                    s.tracks.extend(p.items);
                    s.cursor = p.next_cursor;
                    s.loaded = true;
                }
                Err(e) => toaster.error(e.message()),
            }
        });
    };
    let toggle_follow = move |_| {
        let now = !following();
        following.set(now);
        followers.set((followers() + if now { 1 } else { -1 }).max(0));
        spawn(async move {
            let res = if now { crate::api::catalog::follow_artist(id).await } else { crate::api::catalog::unfollow_artist(id).await };
            match res {
                Ok(_) => {
                    toaster.info(if now { "Kamu ngikutin artis ini" } else { "Berhenti ngikutin" });
                    store.invalidate();
                }
                Err(e) => {
                    following.set(!now);
                    followers.set((followers() + if now { -1 } else { 1 }).max(0));
                    toaster.error(e.message());
                }
            }
        });
    };

    let mut photo_busy = use_signal(|| false);
    let has_image = artist.image_url.is_some();
    let pick = move |_| {
        let Some(file) = crate::platform::upload::files_of_input(IMAGE_INPUT).into_iter().next() else { return };
        if file.size > v::IMAGE_MAX_BYTES {
            toaster.error("Gambarnya kebesaran. Maksimal 10 MB.");
            return;
        }
        photo_busy.set(true);
        spawn(async move {
            match crate::platform::upload::read_bytes(&file).await {
                Some(bytes) => match crate::api::catalog::put_artist_image(id, bytes, &file.mime).await {
                    Ok(_) => {
                        toaster.info("Foto artis diganti");
                        store.invalidate();
                    }
                    Err(e) => toaster.error(e.message()),
                },
                None => toaster.error("Gambar nggak bisa dibaca."),
            }
            photo_busy.set(false);
        });
    };
    let remove_image = move |_| {
        photo_busy.set(true);
        spawn(async move {
            match crate::api::catalog::delete_artist_image(id).await {
                Ok(_) => {
                    toaster.info("Foto artis dihapus");
                    store.invalidate();
                }
                Err(e) => toaster.error(e.message()),
            }
            photo_busy.set(false);
        });
    };

    let tint = artist.cover_color.clone().unwrap_or_else(|| "#6A4DFF".to_string());
    let followers_count = crate::format::count(followers());
    let plays_count = crate::format::count(artist.plays_7d);
    let art = artist.image_url.clone().map(|u| Art::Image { small: u.clone(), medium: u.clone(), large: u }).unwrap_or_else(|| Art::seeded(&id.to_string()));
    // Long names drop a size so two lines still fit the header beside the photo. Line height stays
    // above the font size: line-clamp hides overflow, which would clip descenders like "y".
    let heading_size = if artist.name.chars().count() > 18 {
        "text-[38px] leading-[44px] lg:text-[60px] lg:leading-[68px]"
    } else {
        "text-[48px] leading-[56px] lg:text-[88px] lg:leading-[96px]"
    };
    // "Pilihan artis": the album picked by hand, else the newest release.
    let picked = artist.featured_album.and_then(|id| artist.albums.iter().find(|al| al.id == id)).cloned();
    let pick_note = if picked.is_some() { "Dipilih" } else { "Rilis terbaru" };
    let latest = picked.or_else(|| artist.albums.iter().max_by_key(|al| al.year.unwrap_or(0)).cloned());
    let follow_btn = rsx! {
        Button {
            variant: Variant::Outline,
            small: true,
            class: if following() { "border-amber! text-amber! max-[359px]:px-3!" } else { "max-[359px]:px-3!" },
            onclick: toggle_follow,
            if following() { "Mengikuti" } else { "Ikuti" }
        }
    };

    rsx! {
        div { class: "pb-6",
            header {
                class: "dark anim-fade relative h-[340px] overflow-hidden bg-[radial-gradient(120%_120%_at_70%_20%,var(--tint)_0%,color-mix(in_srgb,var(--tint)_35%,#0B0C10)_50%,#0B0C10_100%)] lg:h-[300px] lg:bg-[radial-gradient(120%_140%_at_80%_10%,var(--tint)_0%,color-mix(in_srgb,var(--tint)_35%,#0B0C10)_45%,#0B0C10_100%)]",
                style: "--tint:{tint}",
                div { class: "absolute -right-[30px] top-[60px] opacity-85 lg:right-20 lg:top-10 lg:opacity-90",
                    Cover { art, size: 300, round: true, class: "size-[230px] lg:size-[220px]" }
                }
                IconButton { icon: IconName::Back, label: "Kembali", class: "absolute left-5 top-2 bg-black/30 text-white lg:hidden", onclick: move |_| nav.go_back() }
                div { class: "pointer-events-none absolute inset-x-0 bottom-0 h-2/3 bg-gradient-to-t from-black/55 to-transparent", "aria-hidden": "true" }
                div { class: "absolute right-5 bottom-4 left-5 flex flex-col gap-1 text-white lg:right-[320px] [text-shadow:0_2px_16px_rgba(0,0,0,.4)] lg:bottom-7 lg:left-7 lg:gap-2",
                    span { class: "hidden items-center gap-1.5 text-13 font-semibold lg:flex",
                        Icon { name: IconName::Check, size: 18, class: "text-lilac" }
                        "Artis di Nada"
                    }
                    h1 { class: "line-clamp-2 {heading_size} font-extrabold [overflow-wrap:anywhere] tracking-[-0.03em] lg:tracking-[-0.04em]", "{artist.name}" }
                    crate::ui::Stats { class: "text-13 font-semibold lg:text-14",
                        crate::ui::Stat { icon: IconName::User, value: followers_count, label: "pengikut" }
                        crate::ui::Stat { icon: IconName::Note, value: plays_count, label: "diputar minggu ini" }
                    }
                }
            }
            div { class: "h-5 bg-[linear-gradient(180deg,#0B0C10,var(--bg))] lg:bg-[linear-gradient(180deg,#0B0C10,var(--surface-1))]", "aria-hidden": "true" }
            div { class: "flex flex-col gap-[22px] px-5 pt-3.5 lg:gap-7 lg:px-7 lg:pt-6",
                // Below 360px (e.g. 320px phones) gaps, padding and the round buttons tighten so
                // "Mengikuti" plus the photo actions and play still fit one line.
                div { class: "flex items-center gap-2 min-[360px]:gap-2.5 lg:gap-4",
                    div { class: "hidden lg:block", PlayButton { tracks: play_all.clone(), context: context.clone(), label: "Putar {artist.name}" } }
                    div { class: "hidden lg:block", ShuffleButton { tracks: play_all.clone(), context: context.clone() } }
                    // On phones the photo actions shrink to icons so the whole row stays on one line.
                    {follow_btn}
                    label {
                        class: "press inline-flex size-9 flex-none cursor-pointer items-center justify-center gap-2 rounded-full border border-line text-14 font-bold text-ink hover:bg-surface-3 focus-within:ring-2 focus-within:ring-amber lg:w-auto lg:px-4",
                        title: "Unggah foto",
                        input { id: IMAGE_INPUT, r#type: "file", class: "sr-only", accept: "image/jpeg,image/png,image/webp", disabled: photo_busy(), onchange: pick }
                        if photo_busy() {
                            span { class: "size-4 animate-spin rounded-full border-2 border-current border-t-transparent lg:hidden", "aria-hidden": "true" }
                        } else {
                            Icon { name: IconName::Image, size: 18, class: "lg:hidden" }
                        }
                        span { class: "sr-only lg:not-sr-only", if photo_busy() { "Menyimpan..." } else { "Unggah foto" } }
                    }
                    if has_image {
                        Button { variant: Variant::Ghost, small: true, disabled: photo_busy(), onclick: remove_image, class: "w-9 flex-none px-0! lg:w-auto lg:px-4!",
                            Icon { name: IconName::Trash, size: 18, class: "lg:hidden" }
                            span { class: "sr-only lg:not-sr-only", "Hapus foto" }
                        }
                    }
                    div { class: "ml-auto flex flex-none items-center gap-1 lg:hidden max-[359px]:gap-0 max-[359px]:[&_button]:size-11",
                        ShuffleButton { tracks: play_all.clone(), context: context.clone() }
                        PlayButton { tracks: play_all.clone(), context: context.clone(), label: "Putar {artist.name}" }
                    }
                }
                div { class: "flex flex-col gap-[22px] lg:grid lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)] lg:gap-8",
                    section { class: "flex min-w-0 flex-col gap-1 lg:gap-2.5",
                        h2 { class: "text-20 font-extrabold text-ink lg:text-22", "Populer" }
                        if shown.is_empty() {
                            EmptyState { icon: IconName::Note, title: "Belum ada lagu", body: "Lagu artis ini belum ada yang bisa diputar." }
                        } else {
                            div { class: "-mx-2",
                                TrackList { tracks: shown.clone(), context: context.clone() }
                            }
                        }
                        if can_expand {
                            div { class: "pt-2",
                                Button { variant: Variant::Outline, small: true, loading: a.loading, onclick: move |_| load_page(None), "Tampilkan lainnya" }
                            }
                        } else if expanded && a.cursor.is_some() {
                            div { class: "pt-2",
                                Button { variant: Variant::Outline, small: true, loading: a.loading, onclick: move |_| load_page(all.read().cursor.clone()), "Muat lagi" }
                            }
                        } else if expanded {
                            div { class: "pt-2",
                                Button { variant: Variant::Ghost, small: true, onclick: move |_| all.set(AllTracks::default()), "Tampilkan lebih sedikit" }
                            }
                        }
                    }
                    if latest.is_some() || artist.bio.as_ref().is_some_and(|b| !b.trim().is_empty()) {
                        section { class: "flex flex-col gap-3.5 max-lg:order-last",
                            if let Some(l) = latest.clone() {
                                h2 { class: "hidden text-22 font-extrabold text-ink lg:block", "Pilihan artis" }
                                Link {
                                    to: Route::Album { id: l.id },
                                    class: "press hidden min-w-0 items-center gap-3.5 rounded-12 bg-surface-2 p-3.5 text-ink hover:bg-surface-3 lg:flex",
                                    Cover { art: Art::album(&l), size: 300, class: "size-[88px]" }
                                    span { class: "flex min-w-0 flex-col gap-1",
                                        span { class: "text-12 text-ink-2", "{pick_note} · {kind_label(l.kind)}" }
                                        span { class: "truncate font-extrabold", "{l.title}" }
                                        if let Some(y) = l.year {
                                            span { class: "text-12 text-ink-2", "{y}" }
                                        }
                                    }
                                }
                            }
                            if let Some(bio) = artist.bio.clone().filter(|b| !b.trim().is_empty()) {
                                div { class: "flex flex-col gap-1.5 text-13 leading-5 text-ink-2",
                                    h2 { class: "text-15 font-bold text-ink", "Tentang" }
                                    p { class: "whitespace-pre-line", "{bio}" }
                                }
                            }
                        }
                    }
                }
                if !artist.albums.is_empty() {
                    TileShelf { title: "Diskografi", wrap: true,
                        for al in artist.albums.iter() {
                            MediaTile {
                                key: "{al.id}",
                                title: al.title.clone(),
                                subtitle: format!("{}{}", kind_label(al.kind), al.year.map(|y| format!(" · {y}")).unwrap_or_default()),
                                art: Art::album(al),
                                action: TileAction::Go(Route::Album { id: al.id }),
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ArtistSkeleton() -> Element {
    rsx! {
        div { role: "status", "aria-label": "Memuat artis",
            div { class: "flex h-[340px] flex-col justify-end gap-3 bg-surface-2 px-5 pb-5 lg:h-[300px] lg:px-7 lg:pb-7",
                Skeleton { class: "h-12 w-56 lg:h-20 lg:w-96" }
                Skeleton { class: "h-4 w-44" }
            }
            div { class: "px-3 pt-6 lg:px-5", SkeletonRows { count: 5 } }
        }
    }
}
