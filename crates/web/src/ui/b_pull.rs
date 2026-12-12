//! Pull to refresh for touch screens (PRD gestures: "Tarik layar ke bawah"). Only starts when
//! the main scroller is at the top, so normal scrolling is untouched.

use dioxus::prelude::*;

use super::icon::{Icon, IconName};
use crate::platform::dom;
use crate::shell::MAIN_SCROLL_ID;

/// Pull distance (after damping) that triggers a refresh.
const TRIGGER: f64 = 64.0;
const MAX: f64 = 96.0;

/// Damped pull distance for a finger that moved `dy` px down.
pub fn pull_distance(dy: f64) -> f64 {
    if dy <= 0.0 { 0.0 } else { (dy * 0.5).min(MAX) }
}

#[component]
pub fn PullToRefresh(on_refresh: EventHandler<()>, children: Element) -> Element {
    let mut start = use_signal(|| None::<f64>);
    let mut pull = use_signal(|| 0.0_f64);
    let first_y = |e: &TouchEvent| e.touches().first().map(|t| t.client_coordinates().y);
    let d = pull();
    let ready = d >= TRIGGER;
    let label = if ready { "Lepas buat muat ulang" } else { "Tarik buat muat ulang" };
    rsx! {
        div {
            class: "relative",
            ontouchstart: move |e: TouchEvent| {
                if dom::scroll_top(MAIN_SCROLL_ID) <= 0.0 {
                    start.set(first_y(&e));
                }
            },
            ontouchmove: move |e: TouchEvent| {
                if let (Some(s), Some(y)) = (start(), first_y(&e)) {
                    pull.set(pull_distance(y - s));
                }
            },
            ontouchend: move |_| {
                if pull() >= TRIGGER {
                    on_refresh.call(());
                }
                start.set(None);
                pull.set(0.0);
            },
            ontouchcancel: move |_| {
                start.set(None);
                pull.set(0.0);
            },
            if d > 0.0 {
                div {
                    class: "pointer-events-none absolute inset-x-0 top-0 flex justify-center lg:hidden",
                    style: "height:{d}px",
                    role: "status",
                    "aria-label": label,
                    span {
                        class: "mt-2 flex size-9 items-center justify-center rounded-full bg-surface-2 text-ink shadow-card",
                        style: "transform:rotate({d * 3.0}deg);opacity:{(d / TRIGGER).min(1.0)}",
                        Icon { name: IconName::Repeat, size: 18, class: if ready { "text-amber" } else { "" } }
                    }
                }
            }
            div { style: if d > 0.0 { "transform:translateY({d}px)" } else { "" }, {children} }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pull_is_damped_and_capped() {
        assert_eq!(pull_distance(-30.0), 0.0);
        assert_eq!(pull_distance(100.0), 50.0);
        assert!(pull_distance(128.0) >= TRIGGER);
        assert!(pull_distance(100.0) < TRIGGER, "a short drag does not refresh");
        assert_eq!(pull_distance(1000.0), MAX);
    }
}
