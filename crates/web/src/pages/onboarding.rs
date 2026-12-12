//! Selera (M04). Pick at least three artists so Beranda starts personal; "Lewati" marks
//! onboarding done without picking. Either way the session's `Me` comes back `onboarded`.

use std::collections::BTreeSet;

use api_types::{ArtistId, ArtistSummary, Me, TasteRequest};
use dioxus::prelude::*;

use crate::api::ApiResult;
use crate::routes::Route;
use crate::session::{use_session, Auth};
use crate::ui::a_auth::StepBar;
use crate::ui::button::{Button, Variant};
use crate::ui::cover::{Art, Cover};
use crate::ui::icon::{Icon, IconName};
use crate::ui::page::AuthFrame;
use crate::ui::state::{EmptyState, ErrorState, Skeleton};
use crate::ui::toast::use_toaster;

const MIN_PICKS: usize = 3;

#[component]
pub fn OnboardingPage(next: String) -> Element {
    let session = use_session();
    let nav = use_navigator();
    let n = next.clone();
    use_effect(move || {
        if matches!(*session.auth.read(), Auth::Anonymous) {
            nav.replace(Route::login_then(&Route::Onboarding { next: n.clone() }));
        }
    });
    match &*session.auth.read() {
        Auth::Authed(_) => rsx! { Picker { next } },
        Auth::Unreachable => rsx! {
            AuthFrame { title: "Selera",
                ErrorState { title: "Nada lagi nggak bisa dihubungi", on_retry: move |_| session.check() }
            }
        },
        _ => rsx! {
            div { class: "flex h-full items-center justify-center bg-bg", role: "status", "aria-label": "Memuat",
                img { class: "size-14 animate-pulse", src: "/icons/logo.svg", alt: "" }
            }
        },
    }
}

#[component]
fn Picker(next: String) -> Element {
    let next = use_signal(move || next);
    let session = use_session();
    let nav = use_navigator();
    let toaster = use_toaster();
    let mut picked = use_signal(BTreeSet::<ArtistId>::new);
    let mut filter = use_signal(String::new);
    let mut busy = use_signal(|| None::<&'static str>);
    let mut artists = use_resource(|| async { crate::api::me::onboarding_artists().await });
    use_effect(|| crate::platform::dom::set_title("Selera | Nada"));

    let mut finish = move |which: &'static str, call: std::pin::Pin<Box<dyn std::future::Future<Output = ApiResult<Me>>>>| {
        busy.set(Some(which));
        spawn(async move {
            match call.await {
                Ok(me) => {
                    session.update_me(me);
                    nav.replace(Route::after(&next.peek()));
                }
                Err(e) => {
                    busy.set(None);
                    toaster.error(e.message());
                }
            }
        });
    };
    let skip = move |_| finish("skip", Box::pin(crate::api::me::skip_onboarding()));
    let save = move |_| {
        let artist_ids = picked.read().iter().copied().collect();
        finish("save", Box::pin(async move { crate::api::me::set_taste(&TasteRequest { artist_ids }).await }));
    };

    let n = picked.read().len();
    let label = if n >= MIN_PICKS { format!("Lanjut · {n} dipilih") } else { format!("Pilih {} lagi", MIN_PICKS - n) };
    let q = filter.read().trim().to_lowercase();
    let body = match &*artists.read() {
        None => rsx! { SkeletonGrid {} },
        Some(Err(e)) => rsx! { ErrorState { error: e.clone(), on_retry: move |_| artists.restart() } },
        Some(Ok(list)) if list.is_empty() => rsx! {
            EmptyState { icon: IconName::Mic, title: "Belum ada artis", body: "Nada masih kosong. Lewati dulu, nanti Beranda nyesuain begitu ada lagu.",
                Button { loading: busy() == Some("skip"), onclick: skip, "Lewati" }
            }
        },
        Some(Ok(list)) => {
            let shown: Vec<ArtistSummary> = list.iter().filter(|a| q.is_empty() || a.name.to_lowercase().contains(&q)).cloned().collect();
            rsx! {
                if shown.is_empty() {
                    p { class: "py-8 text-center text-15 text-ink-2", "Nggak ada artis bernama \"{filter}\"." }
                }
                ul { class: "grid grid-cols-3 gap-x-2.5 gap-y-[18px] sm:grid-cols-4 lg:grid-cols-5", "aria-label": "Artis",
                    for a in shown {
                        ArtistPick {
                            key: "{a.id}",
                            on: picked.read().contains(&a.id),
                            artist: a.clone(),
                            ontoggle: move |id| {
                                let mut set = picked.write();
                                if !set.remove(&id) {
                                    set.insert(id);
                                }
                            },
                        }
                    }
                }
            }
        }
    };
    let has_artists = matches!(&*artists.read(), Some(Ok(l)) if !l.is_empty());
    rsx! {
        main { class: "min-h-full bg-bg text-ink",
            div { class: "mx-auto flex w-full max-w-[760px] flex-col gap-[22px] px-5 pt-14 pb-40",
                div { class: "flex items-center gap-3",
                    div { class: "flex-1",
                        StepBar { step: 3, of: 3, on_back: move |_| nav.go_back() }
                    }
                    Button { variant: Variant::Ghost, small: true, loading: busy() == Some("skip"), disabled: busy().is_some(), onclick: skip, "Lewati" }
                }
                div { class: "flex flex-col gap-1.5",
                    h1 { class: "text-[calc(1.625rem*var(--text-scale))] leading-8 font-extrabold", "Kamu suka dengerin siapa?" }
                    p { class: "text-14 text-ink-2", "Pilih 3 atau lebih. Beranda kamu langsung nyesuain." }
                }
                if has_artists {
                    label { class: "flex h-11 items-center gap-2.5 rounded-10 bg-surface-2 px-3.5 text-ink-2 focus-within:ring-2 focus-within:ring-amber",
                        Icon { name: IconName::Search, size: 20 }
                        input {
                            r#type: "search",
                            class: "h-full min-w-0 flex-1 bg-transparent text-15 text-ink outline-none placeholder:text-ink-2",
                            placeholder: "Cari artis",
                            "aria-label": "Cari artis",
                            value: "{filter}",
                            oninput: move |e| filter.set(e.value()),
                        }
                    }
                }
                {body}
            }
            if has_artists {
                div { class: "fixed inset-x-0 bottom-0 bg-[linear-gradient(180deg,transparent,var(--bg)_40%)] px-5 pt-5 pb-[34px]",
                    div { class: "mx-auto max-w-[760px]",
                        Button {
                            full: true,
                            class: "h-[52px]! text-16! font-extrabold!",
                            disabled: n < MIN_PICKS || busy().is_some(),
                            loading: busy() == Some("save"),
                            onclick: save,
                            "{label}"
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ArtistPick(artist: ArtistSummary, on: bool, ontoggle: EventHandler<ArtistId>) -> Element {
    let ring = if on { "outline-3 outline-offset-2 outline-amber" } else { "" };
    let id = artist.id;
    rsx! {
        li { class: "flex justify-center",
            button {
                r#type: "button",
                class: "press flex w-full max-w-[120px] flex-col items-center gap-2 text-ink",
                "aria-pressed": on,
                onclick: move |_| ontoggle.call(id),
                span { class: "relative flex rounded-full {ring}",
                    Cover { art: Art::artist(&artist), size: 96, round: true, class: "size-24" }
                    if on {
                        span { class: "absolute top-0.5 right-0.5 flex size-7 items-center justify-center rounded-full border-2 border-bg bg-amber text-night",
                            Icon { name: IconName::Check, size: 16 }
                        }
                    }
                }
                span { class: "line-clamp-2 text-center text-13 font-semibold", "{artist.name}" }
            }
        }
    }
}

#[component]
fn SkeletonGrid() -> Element {
    rsx! {
        div { class: "grid grid-cols-3 gap-x-2.5 gap-y-[18px] sm:grid-cols-4 lg:grid-cols-5", role: "status", "aria-label": "Memuat",
            for i in 0..9 {
                div { key: "{i}", class: "flex flex-col items-center gap-2",
                    Skeleton { class: "size-24 rounded-full!" }
                    Skeleton { class: "h-3 w-16" }
                }
            }
        }
    }
}
