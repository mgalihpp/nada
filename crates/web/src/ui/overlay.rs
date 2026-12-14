//! Overlay containers: centred dialog, bottom sheet and pointer-anchored context menu. Esc and
//! a tap on the scrim close them; focus moves into the container when it opens. Both lift
//! above the on-screen keyboard by `--kb` (set by `platform::dom::install_keyboard_aware`).

use dioxus::prelude::*;

use super::icon::{Icon, IconName};
use crate::gesture::Swipe;
use crate::platform::gesture::{use_swipe, Allow};

fn focus_on_mount(e: MountedEvent) {
    spawn(async move {
        let _ = e.set_focus(true).await;
    });
}

/// Centred dialog on desktop; below `lg` it opens as a [`Sheet`] (drawer) with the same title
/// row and close button. The choice is made once when it opens, so it never swaps mid-form.
#[component]
pub fn Dialog(title: String, on_close: EventHandler<()>, #[props(default)] wide: bool, children: Element) -> Element {
    let drawer = use_hook(|| crate::platform::dom::viewport().0 < 1024.0);
    if drawer {
        let header = rsx! {
            div { class: "flex items-start justify-between gap-4 px-6 pb-2",
                h2 { class: "text-20 font-extrabold text-ink", "{title}" }
                button {
                    class: "press -mr-2 -mt-2 flex size-11 items-center justify-center rounded-full text-ink-2 hover:text-ink",
                    "aria-label": "Tutup",
                    onclick: move |_| on_close.call(()),
                    Icon { name: IconName::Close, size: 22 }
                }
            }
        };
        return rsx! {
            Sheet { label: title.clone(), on_close, header,
                div { class: "px-6 pb-6", {children} }
            }
        };
    }
    let width = if wide { "max-w-[560px]" } else { "max-w-[420px]" };
    rsx! {
        div {
            class: "anim-fade fixed inset-0 z-[80] flex items-center justify-center bg-black/60 p-4 pb-[calc(1rem_+_var(--kb,0px))]",
            onclick: move |_| on_close.call(()),
            div {
                class: "anim-dialog flex max-h-[min(100%,90dvh)] w-full flex-col overflow-hidden rounded-16 bg-surface-2 shadow-menu outline-none {width}",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "{title}",
                tabindex: "-1",
                onmounted: focus_on_mount,
                onclick: move |e| e.stop_propagation(),
                div { class: "flex flex-none items-start justify-between gap-4 px-6 pt-6 pb-2",
                    h2 { class: "text-20 font-extrabold text-ink", "{title}" }
                    button {
                        class: "press -mr-2 -mt-2 flex size-11 items-center justify-center rounded-full text-ink-2 hover:text-ink",
                        "aria-label": "Tutup",
                        onclick: move |_| on_close.call(()),
                        Icon { name: IconName::Close, size: 22 }
                    }
                }
                // Padding sits on an inner box: on the scroller itself it would hold a sticky
                // `DialogActions` 24px above the bottom edge, leaving a strip content shows through.
                div { class: "scroll-thin min-h-0 flex-1 overflow-y-auto",
                    div { class: "px-6 pb-6", {children} }
                }
            }
        }
    }
}

/// Button row at the bottom of a [`Dialog`]. Stays visible while the form above scrolls.
#[component]
pub fn DialogActions(children: Element) -> Element {
    rsx! {
        div { class: "sticky bottom-0 z-10 -mx-6 -mb-6 mt-4 flex justify-end gap-2 border-t border-line/60 bg-surface-2 px-6 py-4", {children} }
    }
}

/// How far a sheet has to be pulled down, in px, before letting go closes it.
pub const SHEET_CLOSE_PX: f64 = 96.0;
/// Length of the slide-out before the sheet unmounts, in ms.
const SHEET_EXIT_MS: u32 = 220;

/// Bottom sheet with a drag handle. Drag it down with a finger or the mouse: it follows,
/// closes past [`SHEET_CLOSE_PX`] or on a flick, and springs back otherwise. Closing (drag,
/// backdrop or Esc via the parent) slides it out before it unmounts.
#[component]
pub fn Sheet(label: String, on_close: EventHandler<()>, #[props(default)] header: Option<Element>, children: Element) -> Element {
    let swipe = use_swipe(Allow { down: true, ..Allow::default() });
    let mut closing = use_signal(|| false);
    let mut close = move || {
        if *closing.peek() {
            return;
        }
        closing.set(true);
        spawn(async move {
            crate::platform::sleep(SHEET_EXIT_MS).await;
            on_close.call(());
        });
    };
    // Touch drags anywhere on the sheet (see `sheet_pull`); the handle below is for the mouse.
    // The native listeners run outside Dioxus, so they only send; this task applies the events.
    let mut pull = use_signal(|| None::<f64>);
    let pull_hook = use_hook(|| std::rc::Rc::new(std::cell::RefCell::new(None::<crate::platform::gesture::SheetPull>)));
    let pull_tx = use_hook(|| {
        let (tx, mut rx) = futures_channel::mpsc::unbounded::<(f64, Option<bool>)>();
        spawn(async move {
            use futures_util::StreamExt;
            while let Some((dy, released)) = rx.next().await {
                match released {
                    None => pull.set(Some(dy)),
                    Some(flick) => {
                        pull.set(None);
                        if flick || dy >= SHEET_CLOSE_PX {
                            close();
                        }
                    }
                }
            }
        });
        tx
    });
    let dragging = swipe.drag.read().active || pull().is_some();
    let style = if closing() {
        "transform: translate3d(0, 110%, 0);".to_string()
    } else if let Some(dy) = pull() {
        format!("transform: translate3d(0, {dy}px, 0); transition: none;")
    } else {
        swipe.transform()
    };
    rsx! {
        div {
            class: "anim-fade fixed inset-0 z-[80] bg-black/60 transition-opacity duration-200",
            class: if closing() { "opacity-0" } else { "" },
            onclick: move |_| close(),
            div {
                class: "anim-sheet absolute inset-x-0 bottom-[var(--kb,0px)] flex max-h-[calc(85%_-_var(--kb,0px))] flex-col overflow-hidden rounded-t-20 bg-surface-2 pb-[max(16px,env(safe-area-inset-bottom))] shadow-menu outline-none transition-transform duration-[220ms] ease-[cubic-bezier(.2,.9,.3,1)] lg:left-1/2 lg:right-auto lg:w-[480px] lg:-translate-x-1/2",
                style,
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "{label}",
                tabindex: "-1",
                onmounted: move |e: MountedEvent| {
                    let (moved, released) = (pull_tx.clone(), pull_tx.clone());
                    let handle = crate::platform::gesture::sheet_pull(
                        &e,
                        move |dy| {
                            let _ = moved.unbounded_send((dy, None));
                        },
                        move |dy, flick| {
                            let _ = released.unbounded_send((dy, Some(flick)));
                        },
                    );
                    *pull_hook.borrow_mut() = Some(handle);
                    focus_on_mount(e);
                },
                onclick: move |e| e.stop_propagation(),
                div {
                    class: "group flex h-8 flex-none cursor-grab touch-none select-none items-center justify-center active:cursor-grabbing",
                    title: "Tarik ke bawah buat nutup",
                    onpointerdown: move |e| {
                        if e.pointer_type() == "touch" {
                            return;
                        }
                        // Hold the pointer from the start, so a mouse that leaves the small
                        // handle keeps dragging the sheet.
                        crate::platform::gesture::capture_pointer(&e);
                        swipe.down(&e);
                    },
                    onpointermove: move |e| swipe.moved(&e),
                    onpointerup: move |e| {
                        let pulled = swipe.drag.peek().dy;
                        if swipe.up(&e) == Some(Swipe::Down) || pulled >= SHEET_CLOSE_PX {
                            close();
                        }
                    },
                    onpointercancel: move |_| swipe.cancel(),
                    span {
                        class: "h-[5px] w-10 rounded-full bg-line transition-[width,background-color] duration-200 group-hover:w-12 group-hover:bg-ink-3",
                        class: if dragging { "w-14 bg-ink-3" } else { "" },
                    }
                }
                if let Some(header) = header {
                    div { class: "flex-none", {header} }
                }
                div { class: "scroll-thin min-h-0 flex-1 overflow-y-auto overscroll-y-contain", {children} }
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
                class: "anim-menu fixed w-[260px] rounded-12 border border-surface-3 bg-surface-2 p-1.5 shadow-menu outline-none",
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
            class: "tap flex w-full items-center gap-3 rounded-8 text-left text-15 font-semibold hover:bg-surface-3 focus-visible:bg-surface-3 {h} {tone}",
            onclick: move |e| onclick.call(e),
            Icon { name: icon, size: 22 }
            span { class: "min-w-0 flex-1 truncate", "{label}" }
            if !hint.is_empty() {
                span { class: "text-13 text-ink-3", "{hint}" }
            }
        }
    }
}
