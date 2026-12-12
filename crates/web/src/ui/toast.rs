//! Toasts (DS-Komponen "TOAST & BANNER"): light pill at the bottom, 5 s, optional Undo, read
//! out through an `aria-live` region. Swiping one left, right or down dismisses it early.

use std::rc::Rc;

use dioxus::core::spawn_forever;
use dioxus::prelude::*;

use super::icon::{Icon, IconName};
use crate::gesture::Swipe;
use crate::platform::gesture::{use_swipe, Allow};

pub const TOAST_MS: u32 = 5_000;

#[derive(Clone)]
pub struct ToastAction {
    pub label: String,
    pub run: Rc<dyn Fn()>,
}

#[derive(Clone)]
pub struct Toast {
    pub id: u64,
    pub message: String,
    pub error: bool,
    pub action: Option<ToastAction>,
}

/// A toast never changes after it is shown, so its id identifies it.
impl PartialEq for Toast {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

/// How far a toast is dragged, in px, before letting go dismisses it.
const DISMISS_X: f64 = 80.0;
const DISMISS_Y: f64 = 40.0;
/// Length of the fly-out after a dismissing swipe, in ms.
const FLY_MS: u32 = 180;

#[derive(Clone, Copy)]
pub struct Toaster {
    list: Signal<Vec<Toast>>,
    next: Signal<u64>,
}

pub fn use_toaster() -> Toaster {
    use_context()
}

impl Toaster {
    pub fn provide() -> Toaster {
        let list = crate::use_root_signal(Vec::new);
        let next = crate::use_root_signal(|| 1);
        use_context_provider(|| Toaster { list, next })
    }

    fn push(self, message: String, error: bool, action: Option<ToastAction>) {
        let (mut list, mut next) = (self.list, self.next);
        let id = *next.peek();
        next.set(id + 1);
        {
            let mut l = list.write();
            l.push(Toast { id, message, error, action });
            let over = l.len().saturating_sub(3);
            l.drain(..over);
        }
        spawn_forever(async move {
            crate::platform::sleep(TOAST_MS).await;
            list.write().retain(|t| t.id != id);
        });
    }

    pub fn info(self, message: impl Into<String>) {
        self.push(message.into(), false, None);
    }

    pub fn error(self, message: impl Into<String>) {
        self.push(message.into(), true, None);
    }

    /// Toast with "Urungkan". The closure must only touch app-level state (player, store, API):
    /// the component that showed the toast may be gone when the user taps Undo.
    pub fn undo(self, message: impl Into<String>, run: impl Fn() + 'static) {
        self.action(message, "Urungkan", run);
    }

    pub fn action(self, message: impl Into<String>, label: impl Into<String>, run: impl Fn() + 'static) {
        self.push(message.into(), false, Some(ToastAction { label: label.into(), run: Rc::new(run) }));
    }

    pub fn dismiss(self, id: u64) {
        let mut list = self.list;
        list.write().retain(|t| t.id != id);
    }
}

/// Renders the toast stack above the player bar / mini player.
#[component]
pub fn ToastHost() -> Element {
    let toaster = use_toaster();
    let toasts = toaster.list.read().clone();
    rsx! {
        div {
            class: "pointer-events-none fixed inset-x-0 bottom-[164px] lg:bottom-[112px] z-[70] flex flex-col items-center gap-2 px-3",
            "aria-live": "polite",
            role: "status",
            for t in toasts {
                ToastItem { key: "{t.id}", toast: t }
            }
        }
    }
}

/// One toast. It follows a finger or the mouse sideways or down, fading as it goes, and
/// flies off when let go far enough or flicked; otherwise it springs back.
#[component]
fn ToastItem(toast: Toast) -> Element {
    let toaster = use_toaster();
    let swipe = use_swipe(Allow { left: true, right: true, down: true, up: false });
    let mut gone = use_signal(|| None::<Swipe>);
    let id = toast.id;
    let style = match gone() {
        Some(dir) => {
            let to = match dir {
                Swipe::Left => "-120%, 0",
                Swipe::Right => "120%, 0",
                _ => "0, 150%",
            };
            format!("transform: translate3d({to}, 0); opacity: 0; transition: transform {FLY_MS}ms ease-in, opacity {FLY_MS}ms ease-in;")
        }
        None => {
            let d = *swipe.drag.read();
            let fade = (d.dx.abs() / (DISMISS_X * 2.5)).max(d.dy / (DISMISS_Y * 2.5)).clamp(0.0, 0.7);
            format!("{} opacity: {:.2};", swipe.transform(), 1.0 - fade)
        }
    };
    rsx! {
        div {
            class: "anim-toast pointer-events-auto flex h-12 max-w-[min(520px,100%)] cursor-grab touch-none select-none items-center gap-3 rounded-12 bg-inverse pl-4 pr-2 text-14 font-semibold text-on-inverse shadow-toast transition-[transform,opacity] duration-200 ease-out active:cursor-grabbing",
            style,
            onpointerdown: move |e| {
                if gone.peek().is_none() {
                    swipe.down(&e);
                }
            },
            onpointermove: move |e| swipe.moved(&e),
            onpointerup: move |e| {
                let d = *swipe.drag.peek();
                let dir = swipe.up(&e).or(if d.dx.abs() >= DISMISS_X {
                    Some(if d.dx < 0.0 { Swipe::Left } else { Swipe::Right })
                } else if d.dy >= DISMISS_Y {
                    Some(Swipe::Down)
                } else {
                    None
                });
                if let Some(dir) = dir {
                    gone.set(Some(dir));
                    spawn(async move {
                        crate::platform::sleep(FLY_MS).await;
                        toaster.dismiss(id);
                    });
                }
            },
            onpointercancel: move |_| swipe.cancel(),
            Icon { name: if toast.error { IconName::Alert } else { IconName::Check }, size: 18, class: if toast.error { "text-danger" } else { "" } }
            span { class: "min-w-0 flex-1 truncate", "{toast.message}" }
            if let Some(action) = toast.action.clone() {
                button {
                    class: "press h-9 rounded-8 px-3 font-bold text-amber-ink light:text-amber hover:bg-black/5",
                    onclick: move |_| {
                        if !swipe.is_tap() {
                            return;
                        }
                        (action.run)();
                        toaster.dismiss(id);
                    },
                    "{action.label}"
                }
            } else {
                span { class: "w-2" }
            }
        }
    }
}
