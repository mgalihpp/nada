//! Page frames: the heading inside the shell, and the centred card used by the auth screens.

use dioxus::prelude::*;

/// Page title block. Also sets the tab title.
#[component]
pub fn PageHeading(title: String, #[props(default)] subtitle: String, children: Element) -> Element {
    let t = title.clone();
    use_effect(use_reactive!(|t| crate::platform::dom::set_title(&format!("{t} | Nada"))));
    rsx! {
        header { class: "px-4 pt-6 pb-4 lg:px-8 lg:pt-8",
            h1 { class: "text-28 font-extrabold tracking-tight text-ink lg:text-32", "{title}" }
            if !subtitle.is_empty() {
                p { class: "mt-1 text-15 text-ink-2", "{subtitle}" }
            }
            {children}
        }
    }
}

/// Full-screen centred column with the logo, for login, register, reset and onboarding.
#[component]
pub fn AuthFrame(title: String, #[props(default)] subtitle: String, children: Element) -> Element {
    let t = title.clone();
    use_effect(use_reactive!(|t| crate::platform::dom::set_title(&format!("{t} | Nada"))));
    rsx! {
        main { class: "flex min-h-full flex-col items-center bg-bg px-5 py-10",
            div { class: "w-full max-w-[400px]",
                Logo { class: "mb-10" }
                h1 { class: "text-28 font-extrabold tracking-tight text-ink", "{title}" }
                if !subtitle.is_empty() {
                    p { class: "mt-2 text-15 text-ink-2", "{subtitle}" }
                }
                {children}
            }
        }
    }
}

/// Nada wordmark with the wave mark (two arcs, amber and lilac).
#[component]
pub fn Logo(#[props(default)] class: String) -> Element {
    rsx! {
        div { class: "flex items-center gap-2 {class}",
            img { class: "size-8 rounded-[9px] ring-1 ring-white/10", src: "/icons/logo.svg", alt: "", "aria-hidden": "true" }
            span { class: "text-22 font-extrabold tracking-tight text-ink", "Nada" }
        }
    }
}
