//! Overlay containers: centred dialog, bottom sheet and pointer-anchored context menu. Esc and
//! a tap on the scrim close them; focus moves into the container when it opens.

use dioxus::prelude::*;

use super::icon::{Icon, IconName};
use crate::gesture::Swipe;
use crate::platform::gesture::{use_swipe, Allow};

fn focus_on_mount(e: MountedEvent) {
    spawn(async move {
        let _ = e.set_focus(true).await;
    });
}

#[component]
pub fn Dialog(title: String, on_close: EventHandler<()>, #[props(default)] wide: bool, children: Element) -> Element {
    let width = if wide { "max-w-[560px]" } else { "max-w-[420px]" };
    rsx! {
        div {
            class: "anim-fade fixed inset-0 z-[80] flex items-center justify-center bg-black/60 p-4",
            onclick: move |_| on_close.call(()),
            div {
                class: "anim-rise w-full {width} max-h-[90vh] overflow-y-auto rounded-16 bg-surface-2 p-6 shadow-menu outline-none",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "{title}",
                tabindex: "-1",
                onmounted: focus_on_mount,
                onclick: move |e| e.stop_propagation(),
                div { class: "flex items-start justify-between gap-4",
                    h2 { class: "text-20 font-extrabold text-ink", "{title}" }
                    button {
                        class: "press -mr-2 -mt-2 flex size-11 items-center justify-center rounded-full text-ink-2 hover:text-ink",
                        "aria-label": "Tutup",
                        onclick: move |_| on_close.call(()),
                        Icon { name: IconName::Close, size: 22 }
                    }
                }
                {children}
            }
        }
    }
}

/// Bottom sheet with a drag handle; swipe down closes it.
#[component]
pub fn Sheet(label: String, on_close: EventHandler<()>, children: Element) -> Element {
    let swipe = use_swipe(Allow { down: true, ..Allow::default() });
    rsx! {
        div {
            class: "anim-fade fixed inset-0 z-[80] bg-black/60",
            onclick: move |_| on_close.call(()),
            div {
                class: "anim-sheet absolute inset-x-0 bottom-0 max-h-[85vh] overflow-y-auto rounded-t-20 bg-surface-2 pb-[max(16px,env(safe-area-inset-bottom))] outline-none lg:left-1/2 lg:right-auto lg:w-[480px] lg:-translate-x-1/2",
                style: swipe.transform(),
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "{label}",
                tabindex: "-1",
                onmounted: focus_on_mount,
                onclick: move |e| e.stop_propagation(),
                div {
                    class: "flex h-6 touch-none items-center justify-center",
                    onpointerdown: move |e| swipe.down(&e),
                    onpointermove: move |e| swipe.moved(&e),
                    onpointerup: move |e| {
                        if swipe.up(&e) == Some(Swipe::Down) {
                            on_close.call(());
                        }
                    },
                    onpointercancel: move |_| swipe.cancel(),
                    span { class: "h-[5px] w-10 rounded-full bg-line" }
                }
                {children}
            }
        }
    }
}

pub const MENU_W: f64 = 260.0;

/// Desktop context menu at `(x, y)`, flipped to stay on screen.
#[component]
pub fn ContextMenu(x: f64, y: f64, label: String, on_close: EventHandler<()>, children: Element) -> Element {
    let (vw, vh) = crate::platform::dom::viewport();
    let left = x.min(vw - MENU_W - 8.0).max(8.0);
    let (top_css, bottom_css) = if y > vh * 0.55 { ("auto".to_string(), format!("{}px", (vh - y).max(8.0))) } else { (format!("{}px", y), "auto".to_string()) };
    rsx! {
        div {
            class: "fixed inset-0 z-[80]",
            onclick: move |_| on_close.call(()),
            oncontextmenu: move |e| {
                e.prevent_default();
                on_close.call(());
            },
            div {
                class: "anim-rise fixed w-[260px] rounded-12 border border-surface-3 bg-surface-2 p-1.5 shadow-menu outline-none",
                style: "left:{left}px;top:{top_css};bottom:{bottom_css}",
                role: "menu",
                "aria-label": "{label}",
                tabindex: "-1",
                onmounted: focus_on_mount,
                onclick: move |e| e.stop_propagation(),
                {children}
            }
        }
    }
}

/// One row in a menu or sheet. `hint` is the shortcut key shown on desktop.
#[component]
pub fn MenuItem(
    icon: IconName,
    label: String,
    #[props(default)] hint: String,
    #[props(default)] danger: bool,
    #[props(default)] tall: bool,
    #[props(default)] active: bool,
    onclick: EventHandler<MouseEvent>,
) -> Element {
    let tone = if danger { "text-danger" } else if active { "text-amber" } else { "text-ink" };
    let h = if tall { "h-12 px-4" } else { "h-10 px-3" };
    rsx! {
        button {
            r#type: "button",
            role: "menuitem",
            class: "flex w-full items-center gap-3 rounded-8 text-left text-15 font-semibold hover:bg-surface-3 focus-visible:bg-surface-3 {h} {tone}",
            onclick: move |e| onclick.call(e),
            Icon { name: icon, size: 22 }
            span { class: "min-w-0 flex-1 truncate", "{label}" }
            if !hint.is_empty() {
                span { class: "text-13 text-ink-3", "{hint}" }
            }
        }
    }
}
