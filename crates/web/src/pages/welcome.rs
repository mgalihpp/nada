//! Sambutan (M01). Lake photo, pitch, then Daftar gratis or Masuk. Desktop shows the same pitch
//! beside the D01 art panel.

use dioxus::prelude::*;

use crate::routes::Route;
use crate::session::{use_session, Auth};
use crate::ui::a_auth::AuthSplit;
use crate::ui::page::Logo;

#[component]
pub fn WelcomePage() -> Element {
    let session = use_session();
    let nav = use_navigator();
    use_effect(move || {
        if matches!(*session.auth.read(), Auth::Authed(_)) {
            nav.replace(Route::Home {});
        }
    });
    rsx! {
        AuthSplit { title: "Selamat datang", hero: true,
            div { class: "relative -mt-10 flex flex-col gap-3.5 lg:mt-0",
                Logo {}
                h1 { class: "text-[calc(2.125rem*var(--text-scale))] leading-[1.18] font-extrabold tracking-[-0.02em] lg:hidden", "Semua lagu kamu, satu tempat." }
                p { class: "text-15 leading-[22px] text-ink-2 lg:hidden", "Upload lagu sendiri, bikin playlist, lanjut dengar di mana aja." }
                h1 { class: "hidden text-28 font-extrabold lg:block", "Selamat datang di Nada" }
                p { class: "hidden text-14 text-ink-2 lg:block", "Daftar gratis, atau masuk kalau udah punya akun." }
            }
            div { class: "mt-auto flex flex-col gap-2.5 pb-[34px] lg:mt-6 lg:pb-0",
                Link {
                    to: Route::Register { invite: String::new() },
                    class: "press flex h-[52px] items-center justify-center rounded-full bg-amber text-16 font-extrabold text-night hover:brightness-105",
                    "Daftar gratis"
                }
                Link {
                    to: Route::Login { next: String::new() },
                    class: "press flex h-[52px] items-center justify-center rounded-full border border-line text-16 font-bold text-ink hover:bg-surface-2",
                    "Masuk"
                }
            }
        }
    }
}
