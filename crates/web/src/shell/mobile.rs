//! Mobile dock: the mini player (tinted with the cover colour, 2 px progress line) above the
//! four tabs. Tap or swipe up opens the full player; swipe left/right skips.

use dioxus::prelude::*;

use crate::gesture::Swipe;
use crate::platform::gesture::{use_swipe, Allow};
use crate::player::use_player;
use crate::routes::Route;
use crate::store::use_store;
use crate::ui::button::IconButton;
use crate::ui::cover::{Art, Cover};
use crate::ui::icon::{Icon, IconName};
use crate::ui::layer::{use_ui, FullView};

#[component]
pub fn MobileDock() -> Element {
    let route = use_route::<Route>();
    let tabs = [
        (Route::Home {}, IconName::Home, "Beranda", matches!(route, Route::Home {})),
        (Route::search(""), IconName::Search, "Cari", matches!(route, Route::Search { .. } | Route::Genre { .. })),
        (Route::Library {}, IconName::Library, "Koleksi", matches!(route, Route::Library {} | Route::Liked {} | Route::Playlist { .. } | Route::MyUploads {})),
        (Route::Upload {}, IconName::Upload, "Unggah", matches!(route, Route::Upload {})),
    ];
    let busy = use_context::<crate::uploads::Uploads>().active();
    use_hook(|| crate::platform::dom::track_dock_height("mobile-dock"));
    rsx! {
        div { id: "mobile-dock", class: "fixed inset-x-0 bottom-0 z-30 bg-gradient-to-t from-bg via-bg to-bg/0 pt-6 lg:hidden",
            MiniPlayer {}
            nav { class: "flex border-t border-surface-3 bg-bg px-2 pb-[max(18px,env(safe-area-inset-bottom))] pt-1.5", "aria-label": "Navigasi utama",
                for (to, icon, label, active) in tabs {
                    Link {
                        key: "{label}",
                        to,
                        class: if active { "press flex h-[50px] flex-1 flex-col items-center justify-center gap-1 rounded-12 text-11 font-bold text-ink" } else { "press flex h-[50px] flex-1 flex-col items-center justify-center gap-1 rounded-12 text-11 font-bold text-ink-3 transition-colors duration-200" },
                        "aria-current": if active { "page" },
                        span { class: "relative flex h-7 w-14 items-center justify-center",
                            if active {
                                span { class: "anim-pill absolute inset-0 rounded-full bg-amber/20", "aria-hidden": "true" }
                            }
                            span { class: if active { "relative anim-pop" } else { "relative" },
                                Icon { name: icon, size: 22 }
                            }
                            if label == "Unggah" && busy > 0 {
                                span {
                                    class: "absolute -top-0.5 right-1.5 flex min-w-4 items-center justify-center rounded-full bg-amber px-1 text-[10px] font-extrabold leading-4 text-night anim-pop",
                                    "aria-label": "{busy} lagu lagi diunggah",
                                    "{busy}"
                                }
                            }
                        }
                        "{label}"
                    }
                }
            }
        }
    }
}

#[component]
fn MiniPlayer() -> Element {
    let player = use_player();
    let store = use_store();
    let ui = use_ui();
    let swipe = use_swipe(Allow { left: true, right: true, up: true, down: false });
    let Some(t) = player.current() else { return rsx! {} };
    let pos = *player.position_ms.read() as f64;
    let dur = *player.duration_ms.read() as f64;
    let progress = if dur > 0.0 { (pos / dur * 100.0).min(100.0) } else { 0.0 };
    let playing = player.is_playing();
    let liked = store.liked(&t);
    let tint = t
        .cover
        .as_ref()
        .and_then(|c| c.color.clone())
        .map(|c| {
            format!(
                "background: linear-gradient(90deg, color-mix(in srgb, {c} var(--mini-tint), var(--mini-base)), color-mix(in srgb, {c} var(--mini-tint-end), var(--mini-base)));"
            )
        })
        .unwrap_or_default();
    let t2 = t.clone();
    rsx! {
        div { class: "anim-mini px-2 pb-2",
            div {
                class: "relative flex h-[60px] touch-pan-y select-none items-center gap-3 overflow-hidden rounded-12 bg-surface-2 pl-2 pr-1 shadow-card",
                style: "{tint}{swipe.transform()}",
                role: "button",
                tabindex: "0",
                "aria-label": "Buka pemutar: {t.title}, {t.artist.name}",
                onpointerdown: move |e| swipe.down(&e),
                onpointermove: move |e| swipe.moved(&e),
                onpointerup: move |e| match swipe.up(&e) {
                    Some(Swipe::Up) => ui.open_full(FullView::Cover),
                    Some(Swipe::Left) => player.next(),
                    Some(Swipe::Right) => player.previous(),
                    _ => {}
                },
                onclick: move |_| {
                    if swipe.is_tap() {
                        ui.open_full(FullView::Cover);
                    }
                },
                onpointercancel: move |_| swipe.cancel(),
                onkeydown: move |e: KeyboardEvent| {
                    if e.key() == Key::Enter {
                        ui.open_full(FullView::Cover);
                    }
                },
                Cover { art: Art::track(&t), size: 48, class: "size-11" }
                div { class: "min-w-0 flex-1",
                    p { class: "truncate text-14 font-bold text-ink", "{t.title}" }
                    p { class: "truncate text-12 text-ink-2", "{t.artist.name}" }
                }
                IconButton {
                    icon: if liked { IconName::HeartFilled } else { IconName::Heart },
                    label: if liked { "Hapus dari Lagu disukai" } else { "Simpan ke Lagu disukai" },
                    active: liked,
                    pressed: Some(liked),
                    class: if liked { "" } else { "text-ink" },
                    onclick: move |_| store.toggle_like(&t2),
                }
                IconButton {
                    icon: if playing { IconName::Pause } else { IconName::Play },
                    label: if playing { "Jeda" } else { "Putar" },
                    class: "text-ink",
                    icon_size: 24,
                    onclick: move |_| player.toggle(),
                }
                div { class: "absolute inset-x-2 bottom-0 h-[2px] rounded-full bg-mini-track", "aria-hidden": "true",
                    div { class: "h-full rounded-full bg-amber", style: "width:{progress}%" }
                }
            }
        }
    }
}
