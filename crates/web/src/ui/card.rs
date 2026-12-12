//! Cards and horizontal shelves (Beranda, artist, search). Hover shows the amber play button.

use dioxus::prelude::*;

use super::cover::{Art, Cover};
use super::icon::{Icon, IconName};
use crate::routes::Route;

#[component]
pub fn Card(
    title: String,
    #[props(default)] subtitle: String,
    art: Art,
    to: Route,
    /// Artists get round art.
    #[props(default)]
    round: bool,
    on_play: Option<EventHandler<()>>,
) -> Element {
    let align = if round { "text-center" } else { "" };
    rsx! {
        div { class: "tap group relative w-[136px] flex-none rounded-12 p-2 transition-colors duration-150 hover:bg-surface-2 lg:w-[168px]",
            Link { to: to.clone(), class: "block focus-visible:outline-none",
                div { class: "relative",
                    Cover { art, size: 300, round, class: "aspect-square w-full shadow-card transition-[translate,box-shadow] duration-300 ease-[cubic-bezier(.2,.9,.3,1)] lg:group-hover:-translate-y-1 lg:group-hover:shadow-menu" }
                    super::track::PlayingBadge { to: to.clone() }
                }
                p { class: "mt-2 truncate text-15 font-bold text-ink {align}", "{title}" }
                if !subtitle.is_empty() {
                    p { class: "truncate text-13 text-ink-2 {align}", "{subtitle}" }
                }
                span { class: "absolute inset-0 rounded-12 ring-amber group-has-[:focus-visible]:ring-2", "aria-hidden": "true" }
            }
            if let Some(play) = on_play {
                button {
                    r#type: "button",
                    class: "press absolute right-4 top-[calc(100%-96px)] flex size-10 items-center justify-center rounded-full bg-amber text-night translate-y-2 opacity-0 shadow-card transition-all duration-200 group-hover:translate-y-0 group-hover:opacity-100 focus-visible:translate-y-0 focus-visible:opacity-100 max-lg:hidden",
                    "aria-label": "Putar {title}",
                    onclick: move |_| play.call(()),
                    Icon { name: IconName::Play, size: 20 }
                }
            }
        }
    }
}

/// Titled horizontal row. "Lihat semua" when `more` is given.
#[component]
pub fn Shelf(title: String, more: Option<Route>, children: Element) -> Element {
    rsx! {
        section { class: "py-3",
            div { class: "flex items-baseline justify-between gap-4 px-4 lg:px-8",
                h2 { class: "min-w-0 truncate text-22 font-extrabold tracking-tight text-ink", "{title}" }
                if let Some(to) = more {
                    Link { to, class: "flex-none whitespace-nowrap text-14 font-bold text-ink-2 hover:text-ink", "Lihat semua" }
                }
            }
            div { class: "no-scrollbar mt-2 flex gap-1 overflow-x-auto px-2 lg:px-6", {children} }
        }
    }
}
