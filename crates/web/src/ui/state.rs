//! Loading, empty, error and offline states (D15/M22).

use dioxus::prelude::*;

use super::button::{Button, Variant};
use super::icon::{Icon, IconName};
use super::layer::use_ui;
use crate::api::ApiError;

/// Short informational note: icon plus text in a soft pill.
#[component]
pub fn InfoBadge(children: Element) -> Element {
    rsx! {
        div { class: "inline-flex items-start gap-2 self-start rounded-10 bg-surface-2 px-3 py-2 text-13 text-ink-2", role: "status",
            span { class: "mt-px flex-none text-amber", Icon { name: IconName::Info, size: 16 } }
            span { {children} }
        }
    }
}

#[component]
pub fn Skeleton(#[props(default)] class: String) -> Element {
    rsx! { div { class: "skeleton rounded-8 {class}", "aria-hidden": "true" } }
}

/// Placeholder rows shaped like `TrackRow`.
#[component]
pub fn SkeletonRows(#[props(default = 6)] count: usize) -> Element {
    rsx! {
        div { class: "flex flex-col gap-2 px-2", role: "status", "aria-label": "Memuat",
            for i in 0..count {
                div { key: "{i}", class: "flex h-14 items-center gap-3",
                    Skeleton { class: "size-12 flex-none" }
                    div { class: "flex-1",
                        Skeleton { class: "h-4 w-2/5" }
                        Skeleton { class: "mt-2 h-3 w-1/4" }
                    }
                }
            }
        }
    }
}

#[component]
pub fn EmptyState(icon: IconName, title: String, #[props(default)] body: String, children: Element) -> Element {
    rsx! {
        div { class: "flex flex-col items-center px-6 py-12 text-center",
            div { class: "flex size-16 items-center justify-center rounded-full bg-surface-2 text-ink-2",
                Icon { name: icon, size: 28 }
            }
            h3 { class: "mt-4 text-20 font-extrabold text-ink", "{title}" }
            if !body.is_empty() {
                p { class: "mt-1 max-w-[360px] text-15 text-ink-2", "{body}" }
            }
            div { class: "mt-5 flex flex-wrap justify-center gap-2", {children} }
        }
    }
}

/// "Coba lagi" state. Says playback keeps going, since the player never depends on a page.
#[component]
pub fn ErrorState(
    #[props(default = "Halaman ini belum bisa dibuka".to_string())] title: String,
    #[props(default)] error: Option<ApiError>,
    on_retry: EventHandler<()>,
) -> Element {
    let body = match &error {
        Some(e) if !e.is_network() => e.message(),
        _ => "Nggak bisa tersambung ke Nada. Cek koneksi kamu, lalu coba lagi.".to_string(),
    };
    rsx! {
        div { role: "alert",
            EmptyState { icon: IconName::Alert, title, body,
                Button { variant: Variant::Outline, icon: IconName::Repeat, onclick: move |_| on_retry.call(()), "Coba lagi" }
            }
        }
    }
}

#[component]
pub fn OfflineBanner() -> Element {
    let ui = use_ui();
    if *ui.online.read() {
        return rsx! {};
    }
    rsx! {
        div { class: "flex items-center gap-3 bg-amber-dark px-4 py-3 text-14 font-semibold text-amber-soft", role: "status",
            Icon { name: IconName::WifiOff, size: 20 }
            span { "Kamu lagi offline. Cuma lagu yang udah diunduh yang bisa diputar." }
        }
    }
}
