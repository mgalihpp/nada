//! Toasts (DS-Komponen "TOAST & BANNER"): light pill at the bottom, 5 s, optional Undo, read
//! out through an `aria-live` region.

use std::rc::Rc;

use dioxus::core::spawn_forever;
use dioxus::prelude::*;

use super::icon::{Icon, IconName};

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
                div {
                    key: "{t.id}",
                    class: "anim-toast pointer-events-auto flex h-12 max-w-[min(520px,100%)] items-center gap-3 rounded-12 bg-inverse pl-4 pr-2 text-14 font-semibold text-on-inverse shadow-toast",
                    Icon { name: if t.error { IconName::Alert } else { IconName::Check }, size: 18, class: if t.error { "text-danger" } else { "" } }
                    span { class: "min-w-0 flex-1 truncate", "{t.message}" }
                    if let Some(action) = t.action.clone() {
                        button {
                            class: "press h-9 rounded-8 px-3 font-bold text-amber-ink light:text-amber hover:bg-black/5",
                            onclick: move |_| {
                                (action.run)();
                                toaster.dismiss(t.id);
                            },
                            "{action.label}"
                        }
                    } else {
                        span { class: "w-2" }
                    }
                }
            }
        }
    }
}
