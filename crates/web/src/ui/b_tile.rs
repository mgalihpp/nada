//! Cover tiles and the shelves that hold them (D02/M05, D04, D05/M08). Mobile shelves scroll
//! sideways with 140 px tiles; desktop shows one row of five in a grid.

use api_types::TrackSummary;
use dioxus::prelude::*;

use super::cover::{Art, Cover};
use super::icon::{Icon, IconName};
use super::layer::use_ui;
use crate::routes::Route;

/// What tapping a tile does: open a page, or play straight away (songs).
#[derive(Clone, PartialEq)]
pub enum TileAction {
    Go(Route),
    Play(EventHandler<()>),
}

#[component]
pub fn MediaTile(
    title: String,
    #[props(default)] subtitle: String,
    /// Page the subtitle links to: the artist, or the profile of the playlist's creator.
    #[props(default)]
    subtitle_to: Option<Route>,
    art: Art,
    action: TileAction,
    #[props(default)] round: bool,
    /// Runs before the action, e.g. to record a recent search.
    #[props(default)]
    on_open: Option<EventHandler<()>>,
    /// Desktop hover play button for tiles that open a page.
    #[props(default)]
    on_play: Option<EventHandler<()>>,
    /// Song behind a song tile: right click opens its song menu.
    #[props(default)]
    track: Option<TrackSummary>,
) -> Element {
    let ui = use_ui();
    let align = if round { "items-center text-center" } else { "items-start text-left" };
    let badge_to = match &action {
        TileAction::Go(to) => Some(to.clone()),
        TileAction::Play(_) => None,
    };
    let body = rsx! {
        div { class: "relative w-full",
            Cover { art, size: 300, round, class: "aspect-square w-full shadow-card transition-[translate,box-shadow] duration-300 ease-[cubic-bezier(.2,.9,.3,1)] lg:group-hover:-translate-y-1 lg:group-hover:shadow-menu" }
            if let Some(to) = badge_to {
                super::track::PlayingBadge { to }
            }
        }
        span { class: "flex w-full min-w-0 flex-col {align}",
            span { class: "w-full truncate text-13 font-bold text-ink lg:text-14", "{title}" }
        }
    };
    // Outside the tile's own link: a link cannot sit inside another link.
    let sub_align = if round { "mx-auto text-center" } else { "text-left" };
    let subtitle_el = if subtitle.is_empty() {
        rsx! {}
    } else if let Some(to) = subtitle_to {
        rsx! {
            Link { to, class: "mt-[3px] block w-fit max-w-full truncate text-12 text-ink-2 hover:text-ink hover:underline {sub_align}", "{subtitle}" }
        }
    } else {
        rsx! {
            span { class: "mt-[3px] block w-full truncate text-12 text-ink-2 {sub_align}", "{subtitle}" }
        }
    };
    let tile = "press flex w-full flex-col gap-2 rounded-12 text-ink focus-visible:outline-2 focus-visible:outline-amber lg:gap-2.5";
    rsx! {
        div { class: "group relative flex w-[140px] flex-none flex-col lg:w-auto",
            oncontextmenu: move |e: MouseEvent| {
                if let Some(t) = &track {
                    e.prevent_default();
                    let p = e.client_coordinates();
                    ui.song_menu(vec![t.clone()], Some((p.x, p.y)), None);
                }
            },
            match action {
                TileAction::Go(to) => rsx! {
                    Link {
                        to,
                        class: tile,
                        onclick: move |_| {
                            if let Some(h) = on_open {
                                h.call(());
                            }
                        },
                        {body}
                    }
                },
                TileAction::Play(play) => rsx! {
                    button {
                        r#type: "button",
                        class: tile,
                        "aria-label": "Putar {title}",
                        onclick: move |_| {
                            if let Some(h) = on_open {
                                h.call(());
                            }
                            play.call(());
                        },
                        {body}
                    }
                },
            }
            {subtitle_el}
            if let Some(play) = on_play {
                button {
                    r#type: "button",
                    class: "press absolute right-2 top-[calc(100%-110px)] hidden size-10 items-center justify-center rounded-full bg-amber text-night translate-y-2 opacity-0 shadow-card transition-all duration-200 group-hover:translate-y-0 group-hover:opacity-100 focus-visible:translate-y-0 focus-visible:opacity-100 lg:flex",
                    "aria-label": "Putar {title}",
                    onclick: move |_| play.call(()),
                    Icon { name: IconName::Play, size: 18 }
                }
            }
        }
    }
}

/// Section title with an optional "Lihat semua".
#[component]
pub fn SectionHead(title: String, #[props(default)] more: Option<Route>, #[props(default)] on_more: Option<EventHandler<()>>) -> Element {
    let link = "flex-none whitespace-nowrap text-13 font-bold text-ink-2 hover:text-ink";
    rsx! {
        div { class: "flex items-baseline justify-between gap-4",
            h2 { class: "min-w-0 truncate text-20 font-extrabold tracking-tight text-ink lg:text-22", "{title}" }
            if let Some(to) = more {
                Link { to, class: link, "Lihat semua" }
            } else if let Some(h) = on_more {
                button { r#type: "button", class: link, onclick: move |_| h.call(()), "Lihat semua" }
            }
        }
    }
}

/// Titled row of tiles: sideways scroll on mobile, five columns on desktop.
#[component]
pub fn TileShelf(
    title: String,
    #[props(default)] more: Option<Route>,
    #[props(default)] on_more: Option<EventHandler<()>>,
    /// Show every tile on desktop (wrapping) instead of one row of five.
    #[props(default)]
    wrap: bool,
    children: Element,
) -> Element {
    let rows = if wrap { "" } else { "lg:[&>*:nth-child(n+6)]:hidden" };
    rsx! {
        section { class: "flex flex-col gap-3 lg:gap-3.5",
            SectionHead { title, more, on_more }
            div { class: "stagger no-scrollbar -mr-5 flex gap-3.5 overflow-x-auto pr-5 lg:mr-0 lg:grid lg:grid-cols-5 lg:gap-4 lg:overflow-visible lg:pr-0 {rows}",
                {children}
            }
        }
    }
}

/// Skeleton shaped like a `TileShelf`.
#[component]
pub fn TileShelfSkeleton() -> Element {
    rsx! {
        div { class: "flex flex-col gap-3", "aria-hidden": "true",
            super::state::Skeleton { class: "h-6 w-56" }
            div { class: "-mr-5 flex gap-3.5 overflow-hidden lg:mr-0 lg:grid lg:grid-cols-5 lg:gap-4",
                for i in 0..5 {
                    div { key: "{i}", class: "w-[140px] flex-none lg:w-auto",
                        super::state::Skeleton { class: "aspect-square w-full" }
                        super::state::Skeleton { class: "mt-2 h-4 w-3/4" }
                        super::state::Skeleton { class: "mt-1.5 h-3 w-1/2" }
                    }
                }
            }
        }
    }
}
