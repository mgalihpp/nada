//! The signed-in frame: sidebar, top bar, page outlet, right panel and player bar on desktop;
//! page, mini player and tab dock on mobile. Layout switches with CSS (`lg:`), never by
//! mounting different trees, so nothing that plays or holds state is remounted on resize.

mod full_player;
mod lyrics;
mod mobile;
mod player_bar;
mod queue_view;
mod right_panel;
mod sidebar;
mod topbar;
pub mod waveform;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use dioxus::prelude::*;
use futures_util::StreamExt;

use crate::hotkeys::Hotkey;
use crate::platform::dom;
use crate::player::{use_player, Player};
use crate::routes::Route;
use crate::session::{use_session, Auth};
use crate::store::use_store;
use crate::ui::layer::{use_ui, FullView, Overlay, Panel, Ui};
use crate::ui::menu::OverlayHost;
use crate::ui::state::OfflineBanner;
use crate::ui::toast::use_toaster;

pub const MAIN_SCROLL_ID: &str = "main-scroll";

#[component]
pub fn AppShell() -> Element {
    let session = use_session();
    let route = use_route::<Route>();
    let nav = use_navigator();
    let auth = session.auth.read().clone();

    // Guard: anonymous users go to /login (keeping where they were headed); a user who has
    // not onboarded is sent to /onboarding once per run.
    let r = route.clone();
    use_effect(move || {
        let mut offered = session.onboarding_offered;
        match &*session.auth.read() {
            Auth::Anonymous => {
                nav.replace(Route::login_then(&r));
            }
            Auth::Authed(me) if !me.onboarded && !*offered.peek() => {
                offered.set(true);
                nav.replace(Route::onboarding_then(&r));
            }
            _ => {}
        }
    });

    match auth {
        Auth::Authed(_) => rsx! { Frame {} },
        Auth::Unreachable => rsx! {
            div { class: "flex h-full items-center justify-center bg-bg",
                crate::ui::state::ErrorState { title: "Nada lagi nggak bisa dihubungi", on_retry: move |_| session.check() }
            }
        },
        _ => rsx! { Splash {} },
    }
}

#[component]
fn Splash() -> Element {
    rsx! {
        div { class: "flex h-full items-center justify-center bg-bg", role: "status", "aria-label": "Memuat Nada",
            img { class: "size-14 animate-pulse", src: "/icons/logo.svg", alt: "" }
        }
    }
}

#[component]
fn Frame() -> Element {
    let player = use_player();
    let ui = use_ui();
    use_hook(move || player.attach_engine());
    use_global_listeners(player, ui);
    use_scroll_restore();
    let panel_open = ui.panel.read().is_some();
    // Each page fades/slides in when the path changes; a query change (search typing) keeps
    // the page mounted so the input never loses focus.
    let route = use_route::<Route>();
    let page_key = page_key(&route.to_string()).to_string();
    let cols = if panel_open { "lg:grid-cols-[264px_1fr_320px]" } else { "lg:grid-cols-[264px_1fr]" };
    rsx! {
        div { class: "flex h-full flex-col bg-bg text-ink lg:p-2 lg:pb-0",
            div { class: "grid min-h-0 flex-1 grid-cols-1 lg:gap-2 {cols}",
                sidebar::Sidebar {}
                div { class: "flex min-h-0 min-w-0 flex-col overflow-hidden lg:rounded-16 lg:bg-surface-1",
                    topbar::TopBar {}
                    OfflineBanner {}
                    main {
                        id: MAIN_SCROLL_ID,
                        class: "scroll-thin min-h-0 flex-1 overflow-y-auto pb-[180px] lg:pb-8",
                        tabindex: "-1",
                        div { key: "{page_key}", class: "anim-page",
                            Outlet::<Route> {}
                        }
                    }
                }
                if panel_open {
                    right_panel::RightPanel {}
                }
            }
            player_bar::PlayerBar {}
            mobile::MobileDock {}
            full_player::FullPlayer {}
            OverlayHost {}
        }
    }
}

/// The part of a URL that decides whether a navigation is a new page: the path without query
/// or fragment.
fn page_key(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
}

/// Keyboard shortcuts and online/offline, bound to the window for the shell's lifetime.
fn use_global_listeners(player: Player, ui: Ui) {
    let store = use_store();
    let toaster = use_toaster();
    let nav = use_navigator();
    use_hook(move || {
        let (key_tx, mut key_rx) = futures_channel::mpsc::unbounded::<Hotkey>();
        let (net_tx, mut net_rx) = futures_channel::mpsc::unbounded::<bool>();
        let keys = dom::on_hotkey(key_tx);
        let net = dom::on_connectivity(net_tx);
        spawn(async move {
            let _keep = keys;
            while let Some(k) = key_rx.next().await {
                let wide = dom::viewport().0 >= 1024.0;
                match k {
                    Hotkey::TogglePlay => player.toggle(),
                    Hotkey::Search => {
                        let mut f = ui.search_focus;
                        *f.write() += 1;
                        if !wide {
                            nav.push(Route::search(""));
                        }
                        dom::focus(topbar::SEARCH_ID);
                    }
                    Hotkey::SeekBy(d) => player.seek_by(d),
                    Hotkey::Next => player.next(),
                    Hotkey::Previous => player.previous(),
                    Hotkey::VolumeBy(d) => player.change_volume(d),
                    Hotkey::Mute => player.toggle_mute(),
                    Hotkey::Shuffle => {
                        player.toggle_shuffle();
                        toaster.info(if player.queue.peek().shuffle() { "Acak nyala" } else { "Acak mati" });
                    }
                    Hotkey::Repeat => {
                        let m = player.cycle_repeat();
                        toaster.info(match m {
                            api_types::RepeatMode::Off => "Ulangi mati",
                            api_types::RepeatMode::All => "Ulangi semua",
                            api_types::RepeatMode::One => "Ulangi satu lagu",
                        });
                    }
                    Hotkey::Like => {
                        if let Some(t) = player.queue.peek().current().map(|c| c.track.clone()) {
                            store.toggle_like(&t);
                        }
                    }
                    Hotkey::Queue if wide => ui.toggle_panel(Panel::Queue),
                    Hotkey::Lyrics if wide => ui.toggle_panel(Panel::Lyrics),
                    Hotkey::Queue => ui.open_full(FullView::Queue),
                    Hotkey::Lyrics => ui.open_full(FullView::Lyrics),
                    Hotkey::FullPlayer => {
                        if ui.full.peek().is_some() {
                            ui.close_full();
                        } else if player.queue.peek().current().is_some() {
                            ui.open_full(FullView::Cover);
                        }
                    }
                    Hotkey::Escape => {
                        ui.escape();
                    }
                    Hotkey::Shortcuts => ui.open(Overlay::Shortcuts),
                }
            }
        });
        spawn(async move {
            let _keep = net;
            while let Some(online) = net_rx.next().await {
                let mut o = ui.online;
                o.set(online);
                if online {
                    store.invalidate();
                }
            }
        });
    });
}

/// Remembers the scroll offset of each visited URL and restores it on back/forward.
fn use_scroll_restore() {
    let route = use_route::<Route>();
    let saved = use_hook(|| Rc::new(RefCell::new(HashMap::<String, f64>::new())));
    let last = use_hook(|| Rc::new(RefCell::new(String::new())));
    let key = route.to_string();
    if *last.borrow() != key {
        // Runs during render, before the new page commits, so the old page's offset is read.
        let prev = last.replace(key.clone());
        if !prev.is_empty() {
            saved.borrow_mut().insert(prev, dom::scroll_top(MAIN_SCROLL_ID));
        }
        let y = saved.borrow().get(&key).copied().unwrap_or(0.0);
        spawn(async move {
            crate::platform::sleep(0).await;
            dom::set_scroll_top(MAIN_SCROLL_ID, y);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::page_key;

    #[test]
    fn page_key_ignores_query_and_fragment() {
        assert_eq!(page_key("/search?q=lo"), "/search");
        assert_eq!(page_key("/album/3#top"), "/album/3");
        assert_eq!(page_key("/"), "/");
    }
}
