//! A count shown as an icon, a value and what it counts, such as "5 lagu" or "2 pengikut".

use dioxus::prelude::*;

use super::icon::{Icon, IconName};

/// `label` is shown after the value. A value that already says what it is, such as a
/// duration ("32 mnt"), sets `bare` to show the value alone; `label` then names it for the
/// tooltip and screen readers.
#[component]
pub fn Stat(icon: IconName, value: String, label: String, #[props(default)] bare: bool) -> Element {
    rsx! {
        span { class: "flex items-center gap-1.5", title: "{label}",
            Icon { name: icon, size: 16 }
            if bare {
                span { "aria-label": "{label} {value}", "{value}" }
            } else {
                span { "{value} {label}" }
            }
        }
    }
}

/// A row of [`Stat`]s.
#[component]
pub fn Stats(#[props(default)] class: String, children: Element) -> Element {
    rsx! {
        span { class: "flex flex-wrap items-center gap-x-4 gap-y-1 {class}", {children} }
    }
}
