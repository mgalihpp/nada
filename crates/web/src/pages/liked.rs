//! Lagu disukai (`/liked`): every liked song, newest first, paged with "Muat lagi". Play all,
//! shuffle, and unliking a row removes it with an Undo toast.

use std::collections::HashSet;

use api_types::{PageQuery, PlayContext, PlaySource, TrackId, TrackSummary};
use dioxus::prelude::*;

use crate::routes::Route;
use crate::session::use_session;
use crate::store::use_store;
use crate::ui::b_track_table::TrackTable;
use crate::ui::button::{Button, IconButton, Variant};
use crate::ui::c_header::{PlayButton, ShuffleButton};
use crate::ui::icon::{Icon, IconName};
use crate::ui::state::{EmptyState, ErrorState, Skeleton, SkeletonRows};
use crate::ui::toast::use_toaster;
use crate::ui::track::TrackList;

const PAGE: u32 = 50;

/// Header tint for a user without an avatar colour.
const DEFAULT_TINT: &str = "#6A55D8";

#[derive(Clone, Default, PartialEq)]
struct More {
    tracks: Vec<TrackSummary>,
    cursor: Option<String>,
    loading: bool,
}

#[component]
pub fn LikedPage() -> Element {
    let store = use_store();
    let toaster = use_toaster();
    let mut more = use_signal(More::default);
    let mut first = use_resource(move || {
        let _ = store.epoch();
        async move { crate::api::library::likes(&PageQuery { cursor: None, limit: Some(PAGE) }).await }
    });
    use_effect(move || crate::platform::dom::set_title("Lagu disukai | Nada"));
    use_effect(move || {
        if let Some(Ok(p)) = &*first.read() {
            more.set(More { tracks: Vec::new(), cursor: p.next_cursor.clone(), loading: false });
        }
    });

    // The row heart unlikes through the store; this adds the Undo the page promises, once per
    // unlike, and forgets the id when it is liked again.
    let mut offered = use_signal(HashSet::<TrackId>::new);
    let loaded: Vec<TrackSummary> = match &*first.read() {
        Some(Ok(p)) => p.items.iter().chain(more.read().tracks.iter()).cloned().collect(),
        _ => Vec::new(),
    };
    let watched = loaded.clone();
    use_effect(use_reactive!(|watched| {
        for t in &watched {
            let liked = store.liked(t);
            let known = offered.peek().contains(&t.id);
            if !liked && !known {
                offered.write().insert(t.id);
                let id = t.id;
                toaster.undo(format!("{} dihapus dari Lagu disukai", t.title), move || store.set_liked(id, true));
            } else if liked && known {
                offered.write().remove(&t.id);
            }
        }
    }));

    let state = first.read().clone();
    let body = match state {
        None => rsx! {
            div { role: "status", "aria-label": "Memuat lagu disukai",
                div { class: "flex flex-col items-center gap-4 bg-surface-2 px-5 pt-14 pb-5 lg:flex-row lg:items-end lg:gap-6 lg:px-7 lg:pt-6",
                    Skeleton { class: "size-[160px] lg:size-[200px]" }
                    Skeleton { class: "h-7 w-48 lg:h-14 lg:w-96" }
                }
                div { class: "px-3 pt-6 lg:px-5", SkeletonRows { count: 8 } }
            }
        },
        Some(Err(e)) => rsx! {
            div { class: "px-5 pt-6 lg:px-7",
                ErrorState { title: "Lagu disukai belum bisa ditampilin", error: Some(e), on_retry: move |_| first.restart() }
            }
        },
        Some(Ok(_)) => {
            let tracks: Vec<TrackSummary> = loaded.iter().filter(|t| store.liked(t)).cloned().collect();
            let m = more.read().clone();
            let load_more = move |_| {
                let Some(c) = more.read().cursor.clone() else { return };
                more.write().loading = true;
                spawn(async move {
                    let res = crate::api::library::likes(&PageQuery { cursor: Some(c), limit: Some(PAGE) }).await;
                    let mut m = more.write();
                    m.loading = false;
                    match res {
                        Ok(p) => {
                            m.tracks.extend(p.items);
                            m.cursor = p.next_cursor;
                        }
                        Err(e) => toaster.error(e.message()),
                    }
                });
            };
            rsx! { LikedBody { tracks, has_more: m.cursor.is_some(), loading: m.loading, on_more: load_more } }
        }
    };
    rsx! { {body} }
}

#[component]
fn LikedBody(tracks: Vec<TrackSummary>, has_more: bool, loading: bool, on_more: EventHandler<()>) -> Element {
    let nav = use_navigator();
    let context = PlayContext { source: PlaySource::Liked, label: "Lagu disukai".into(), href: Some("/liked".into()) };
    let count = if has_more { format!("{}+", tracks.len()) } else { crate::format::count(tracks.len() as i64) };
    let total = crate::format::total(tracks.iter().map(|t| t.duration_ms as u64).sum());
    rsx! {
        div { class: "pb-6",
            LikedHeader { count: count.clone(), total: total.clone(), on_back: move |_| nav.go_back() }
            div { class: "flex flex-col gap-6 px-5 lg:gap-7 lg:px-7",
                div { class: "flex items-center gap-2 lg:gap-4",
                    PlayButton { tracks: tracks.clone(), context: context.clone(), label: "Putar Lagu disukai" }
                    ShuffleButton { tracks: tracks.clone(), context: context.clone(), accent: true }
                }
                if tracks.is_empty() {
                    EmptyState { icon: IconName::Heart, title: "Belum ada lagu yang kamu suka", body: "Ketuk ikon hati di lagu mana aja, nanti muncul di sini.",
                        Link { to: Route::Home {}, class: "press inline-flex h-11 items-center rounded-full bg-amber px-5 font-bold text-night", "Cari lagu" }
                    }
                } else {
                    div { class: "-mx-2 -mt-3 lg:hidden",
                        TrackList { tracks: tracks.clone(), context: context.clone() }
                    }
                    div { class: "-mt-3 hidden lg:block",
                        TrackTable { tracks: tracks.clone(), context: context.clone() }
                    }
                    if has_more {
                        div { class: "flex justify-center",
                            Button { variant: Variant::Outline, small: true, loading, onclick: move |_| on_more.call(()), "Muat lagi" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn LikedHeader(count: String, total: String, on_back: EventHandler<()>) -> Element {
    // Your own list, so it takes your avatar's colour; without an avatar, the lilac of the heart tile.
    let tint = use_session().me().and_then(|m| m.avatar_color).unwrap_or_else(|| DEFAULT_TINT.to_string());
    rsx! {
        header { class: "dark banner anim-fade flex flex-col gap-3.5 px-5 pt-2 pb-4 lg:flex-row lg:items-end lg:gap-6 lg:px-7 lg:pt-6 lg:pb-6", style: "--tint:{tint}",
            div { class: "lg:hidden",
                IconButton { icon: IconName::Back, label: "Kembali", class: "bg-black/30 text-white", onclick: move |_| on_back.call(()) }
            }
            span { class: "flex size-[160px] flex-none items-center justify-center self-center rounded-8 bg-lilac text-night shadow-[0_16px_40px_rgba(0,0,0,.5)] lg:size-[200px] lg:self-auto",
                Icon { name: IconName::HeartFilled, size: 64 }
            }
            div { class: "flex min-w-0 flex-col gap-1.5 text-white lg:gap-2.5",
                span { class: "hidden text-12 font-bold tracking-[.08em] lg:block", "PLAYLIST" }
                h1 { class: "text-24 font-extrabold lg:text-[60px] lg:leading-[64px] lg:tracking-[-0.03em]", "Lagu disukai" }
                crate::ui::Stats { class: "banner-text text-13 font-semibold text-white/80 lg:text-14",
                    crate::ui::Stat { icon: IconName::Note, value: count, label: "lagu" }
                    crate::ui::Stat { icon: IconName::Clock, value: total, label: "durasi", bare: true }
                }
            }
        }
        div { class: "banner-fade lg:[--fade-to:var(--surface-1)]", style: "--tint:{tint}", "aria-hidden": "true" }
    }
}
