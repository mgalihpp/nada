//! Top bar (64 px): back/forward, the global search box (Ctrl/Cmd+K), upload and the account
//! menu. On mobile: the Nada mark on the left, the mood chips in the middle on Beranda, and
//! search and the account on the right.

use dioxus::prelude::*;

use crate::routes::Route;
use crate::session::use_session;
use crate::ui::button::IconButton;
use crate::ui::icon::{Icon, IconName};
use crate::ui::layer::{use_ui, Overlay};

pub const SEARCH_ID: &str = "global-search";

#[component]
pub fn TopBar() -> Element {
    let nav = use_navigator();
    let route = use_route::<Route>();
    let query = match &route {
        Route::Search { q } => q.clone(),
        _ => String::new(),
    };
    let on_home = matches!(route, Route::Home {});
    let on_search = matches!(route, Route::Search { .. });
    rsx! {
        header { class: "relative z-20 flex h-16 flex-none items-center gap-2 bg-bg/90 px-3 backdrop-blur-md lg:bg-transparent lg:px-6 lg:backdrop-blur-none",
            // Phones: the mark, back to Beranda.
            Link {
                to: Route::Home {},
                class: "press flex size-10 flex-none items-center justify-center rounded-12 lg:hidden",
                "aria-label": "Nada, ke Beranda",
                img { class: "size-8 rounded-[9px] ring-1 ring-white/10", src: "/icons/logo.svg", alt: "" }
            }
            if on_home {
                MoodChips {}
            }
            div { class: "hidden gap-2 lg:flex",
                IconButton { icon: IconName::Left, label: "Kembali", size: 36, icon_size: 20, class: "bg-bg", onclick: move |_| nav.go_back() }
                IconButton { icon: IconName::Right, label: "Maju", size: 36, icon_size: 20, class: "bg-bg", onclick: move |_| nav.go_forward() }
            }
            form {
                class: "relative hidden max-w-[460px] flex-1 lg:block",
                role: "search",
                onsubmit: move |e| e.prevent_default(),
                Icon { name: IconName::Search, size: 20, class: "pointer-events-none absolute left-4 top-1/2 -translate-y-1/2 text-ink-2" }
                input {
                    id: SEARCH_ID,
                    r#type: "search",
                    class: "h-11 w-full rounded-full border border-transparent bg-surface-2 pl-12 pr-16 text-15 text-ink placeholder:text-ink-3 hover:border-line focus:border-ink-3",
                    placeholder: "Mau dengerin apa?",
                    "aria-label": "Cari lagu, artis, album",
                    value: "{query}",
                    oninput: move |e| {
                        let q = e.value();
                        if matches!(route, Route::Search { .. }) {
                            nav.replace(Route::search(q));
                        } else {
                            nav.push(Route::search(q));
                        }
                    },
                }
                kbd { class: "pointer-events-none absolute right-4 top-1/2 -translate-y-1/2 rounded-6 bg-surface-3 px-1.5 text-11 font-bold text-ink-2", "Ctrl K" }
            }
            div { class: if on_home { "hidden flex-1 lg:block" } else { "flex-1" } }
            if !on_search {
                Link {
                    to: Route::search(""),
                    class: "press flex size-10 flex-none items-center justify-center rounded-full text-ink hover:bg-surface-2 lg:hidden",
                    "aria-label": "Cari",
                    Icon { name: IconName::Search, size: 22 }
                }
            }
            Link {
                to: Route::Upload {},
                class: "press hidden h-9 items-center gap-2 rounded-full border border-line px-4 text-14 font-bold text-ink hover:bg-surface-2 lg:inline-flex",
                Icon { name: IconName::Upload, size: 18 }
                "Unggah"
            }
            AccountMenu {}
        }
    }
}

/// Beranda's mood chips in the phone header, scrolling sideways between the mark and the
/// buttons; the fades at the edges show there is more.
#[component]
fn MoodChips() -> Element {
    let mut mood = use_ui().mood;
    rsx! {
        div { class: "relative min-w-0 flex-1 lg:hidden",
            div { class: "no-scrollbar stagger flex gap-2 overflow-x-auto px-1 py-1", role: "toolbar", "aria-label": "Mood",
                for (label, slug) in crate::pages::home::MOOD_CHIPS {
                    crate::ui::button::Chip { key: "{label}", label, active: mood() == slug, onclick: move |_| mood.set(slug) }
                }
            }
            div { class: "pointer-events-none absolute inset-y-0 right-0 w-6 bg-gradient-to-l from-bg to-transparent", "aria-hidden": "true" }
        }
    }
}

#[component]
fn AccountMenu() -> Element {
    let session = use_session();
    let ui = use_ui();
    let nav = use_navigator();
    let mut open = use_signal(|| false);
    let me = session.me();
    let initial = me.as_ref().and_then(|m| m.display_name.chars().next()).unwrap_or('N').to_uppercase().to_string();
    let username = me.as_ref().map(|m| m.username.clone()).unwrap_or_default();
    let admin = session.is_admin();
    let mut go = move |r: Route| {
        open.set(false);
        nav.push(r);
    };
    rsx! {
        div { class: "relative",
            button {
                class: "press flex size-11 items-center justify-center rounded-full",
                "aria-label": "Akun",
                "aria-haspopup": "menu",
                "aria-expanded": open(),
                onclick: move |_| open.toggle(),
                span { class: "flex size-9 items-center justify-center overflow-hidden rounded-full bg-lilac text-15 font-extrabold text-lilac-ink",
                    if let Some(url) = me.as_ref().and_then(|m| m.avatar_url.clone()) {
                        img { class: "size-full object-cover", src: url, alt: "" }
                    } else {
                        "{initial}"
                    }
                }
            }
            if open() {
                div { class: "fixed inset-0 z-40", onclick: move |_| open.set(false) }
                div { class: "anim-menu absolute right-0 top-12 z-50 w-56 rounded-12 border border-surface-3 bg-surface-2 p-1.5 shadow-menu", role: "menu",
                    MenuLink { icon: IconName::User, label: "Profil", onclick: move |_| go(Route::Profile { username: username.clone() }) }
                    MenuLink { icon: IconName::Clock, label: "Baru diputar", onclick: move |_| go(Route::History {}) }
                    MenuLink { icon: IconName::Sliders, label: "Pengaturan", onclick: move |_| go(Route::Settings {}) }
                    if admin {
                        MenuLink { icon: IconName::Lock, label: "Admin", onclick: move |_| go(Route::Admin {}) }
                    }
                    MenuLink {
                        icon: IconName::Keyboard,
                        label: "Pintasan keyboard",
                        onclick: move |_| {
                            open.set(false);
                            ui.open(Overlay::Shortcuts);
                        },
                    }
                    div { class: "my-1 h-px bg-surface-3" }
                    MenuLink {
                        icon: IconName::Logout,
                        label: "Keluar",
                        onclick: move |_| {
                            open.set(false);
                            session.sign_out();
                        },
                    }
                }
            }
        }
    }
}

#[component]
fn MenuLink(icon: IconName, label: String, onclick: EventHandler<MouseEvent>) -> Element {
    rsx! {
        button {
            role: "menuitem",
            class: "tap flex h-11 w-full items-center gap-3 rounded-8 px-3 text-left text-15 font-semibold text-ink hover:bg-surface-3",
            onclick: move |e| onclick.call(e),
            Icon { name: icon, size: 20 }
            "{label}"
        }
    }
}
