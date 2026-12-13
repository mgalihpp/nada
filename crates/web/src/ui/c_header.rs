//! Collection pages (D07/M10 playlist, D08/M11 album): the tinted header with the cover, and
//! the round play and shuffle buttons every list page shares.

use api_types::{LibraryKind, PlayContext, TrackSummary};
use dioxus::prelude::*;

use super::button::IconButton;
use super::cover::{Art, Cover};
use super::icon::{Icon, IconName};
use super::state::Skeleton;
use super::toast::Toaster;
use crate::player::{use_player, Player};
use crate::store::Store;

/// Header tint when the item has no dominant colour.
pub const DEFAULT_TINT: &str = "#3A2A12";

/// Plays `tracks` from a random start with shuffle on.
pub fn play_shuffled(player: Player, tracks: Vec<TrackSummary>, context: PlayContext) {
    if tracks.is_empty() {
        return;
    }
    let start = (crate::platform::random_seed() % tracks.len() as u64) as usize;
    player.play_list(tracks, start, context);
    if !player.queue.peek().shuffle() {
        player.toggle_shuffle();
    }
}

/// Amber play button (56 px desktop, 52 px mobile). Pauses when this context is playing.
#[component]
pub fn PlayButton(tracks: Vec<TrackSummary>, context: PlayContext, label: String) -> Element {
    let player = use_player();
    let here = player.context().is_some_and(|c| c.href == context.href && c.href.is_some());
    let playing = here && player.is_playing();
    let disabled = tracks.is_empty();
    rsx! {
        button {
            r#type: "button",
            class: "press flex size-[52px] flex-none items-center justify-center rounded-full bg-amber text-night shadow-card hover:brightness-105 disabled:opacity-40 lg:size-14",
            "aria-label": if playing { "Jeda" } else { "{label}" },
            disabled,
            onclick: move |_| {
                if here {
                    player.toggle();
                } else {
                    player.play_list(tracks.clone(), 0, context.clone());
                }
            },
            Icon { name: if playing { IconName::Pause } else { IconName::Play }, size: 26 }
        }
    }
}

#[component]
pub fn ShuffleButton(tracks: Vec<TrackSummary>, context: PlayContext, #[props(default)] accent: bool) -> Element {
    let player = use_player();
    rsx! {
        IconButton {
            icon: IconName::Shuffle,
            label: "Putar acak",
            icon_size: 24,
            disabled: tracks.is_empty(),
            class: if accent { "text-amber" } else { "" },
            onclick: move |_| play_shuffled(player, tracks.clone(), context.clone()),
        }
    }
}

/// Cover, overline, title, optional description and a meta line, on a gradient from `tint`.
/// The back button only shows on mobile; desktop has the top bar's.
#[component]
pub fn CollectionHeader(
    art: Art,
    overline: String,
    title: String,
    #[props(default)] description: Option<String>,
    tint: String,
    /// Desktop line under the title, e.g. owner and counts.
    meta: Element,
    /// Mobile lines under the title.
    mobile_meta: Element,
    /// Mobile buttons in the header's top-right corner.
    #[props(default = VNode::empty())]
    corner: Element,
    /// Overlaid on the cover (owner's "Ganti sampul").
    #[props(default = VNode::empty())]
    cover_action: Element,
) -> Element {
    let nav = use_navigator();
    rsx! {
        header {
            class: "dark banner anim-fade flex flex-col gap-3.5 px-5 pt-2 pb-4 lg:flex-row lg:items-end lg:gap-6 lg:px-7 lg:pt-6 lg:pb-6",
            style: "--tint:{tint}",
            div { class: "flex justify-between lg:hidden",
                IconButton { icon: IconName::Back, label: "Kembali", class: "bg-black/30 text-white", onclick: move |_| nav.go_back() }
                {corner}
            }
            div { class: "anim-dialog relative self-center rounded-8 shadow-[0_16px_40px_rgba(0,0,0,.5)] lg:self-auto",
                Cover { art, size: 640, class: "size-[220px] lg:size-[200px]" }
                {cover_action}
            }
            div { class: "flex min-w-0 flex-col gap-1.5 lg:gap-2.5",
                span { class: "hidden text-12 font-bold tracking-[.08em] text-white uppercase lg:block", "{overline}" }
                h1 { class: "line-clamp-2 -mb-[0.15em] pb-[0.15em] text-24 font-extrabold text-white lg:text-[60px] lg:leading-[64px] lg:tracking-[-0.03em]", "{title}" }
                if let Some(d) = description.filter(|d| !d.trim().is_empty()) {
                    p { class: "line-clamp-2 text-13 text-white/85 lg:text-14", "{d}" }
                }
                div { class: "banner-text hidden text-14 text-white/85 lg:block", {meta} }
                div { class: "flex flex-col gap-1.5 lg:hidden", {mobile_meta} }
            }
        }
        div { class: "banner-fade lg:[--fade-to:var(--surface-1)]", style: "--tint:{tint}", "aria-hidden": "true" }
    }
}

/// Saves or unsaves a playlist or album with a toast; unsaving offers Undo.
pub fn set_saved(store: Store, toaster: Toaster, kind: LibraryKind, id: String, saved: bool, mut local: Signal<bool>) {
    local.set(saved);
    spawn(async move {
        let res = if saved { crate::api::library::save(kind, &id).await } else { crate::api::library::unsave(kind, &id).await };
        match res {
            Ok(_) => {
                store.invalidate();
                if saved {
                    toaster.info("Disimpan ke Koleksi");
                } else {
                    toaster.undo("Dihapus dari Koleksi", move || {
                        let id = id.clone();
                        dioxus::core::spawn_forever(async move {
                            if crate::api::library::save(kind, &id).await.is_ok() {
                                store.invalidate();
                            }
                        });
                    });
                }
            }
            Err(e) => {
                local.set(!saved);
                toaster.error(e.message());
            }
        }
    });
}

#[component]
pub fn CollectionSkeleton() -> Element {
    rsx! {
        div { role: "status", "aria-label": "Memuat",
            div { class: "flex flex-col items-center gap-4 bg-surface-2 px-5 pt-14 pb-5 lg:flex-row lg:items-end lg:gap-6 lg:px-7 lg:pt-6",
                Skeleton { class: "size-[220px] lg:size-[200px]" }
                div { class: "flex w-full flex-col gap-3",
                    Skeleton { class: "hidden h-3 w-24 lg:block" }
                    Skeleton { class: "h-7 w-2/3 lg:h-14 lg:w-96" }
                    Skeleton { class: "h-4 w-48" }
                }
            }
            div { class: "px-3 pt-6 lg:px-5", super::state::SkeletonRows { count: 8 } }
        }
    }
}
