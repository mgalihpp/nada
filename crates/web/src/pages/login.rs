//! Masuk (D01, M02). Email or username plus password; on success goes back to where the user
//! was headed.

use api_types::LoginRequest;
use dioxus::prelude::*;

use crate::routes::Route;
use crate::session::{use_session, Auth};
use crate::ui::a_auth::{AuthHeading, AuthSplit, AuthTabs, BackButton, TextField};
use crate::ui::button::Button;

#[component]
pub fn LoginPage(next: String) -> Element {
    let session = use_session();
    let nav = use_navigator();
    let login = use_signal(String::new);
    let password = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let target = move |next: &str| next.parse::<Route>().ok().filter(|r| !r.is_public()).unwrap_or(Route::Home {});

    // Already signed in (e.g. the startup refresh succeeded): go straight on.
    let n = next.clone();
    use_effect(move || {
        if matches!(*session.auth.read(), Auth::Authed(_)) {
            nav.replace(target(&n));
        }
    });

    let n = next.clone();
    let submit = move |e: FormEvent| {
        e.prevent_default();
        if login.read().trim().is_empty() || password.read().is_empty() {
            error.set(Some("Isi email atau username dan kata sandi dulu ya.".into()));
            return;
        }
        busy.set(true);
        error.set(None);
        let req = LoginRequest { login: login.read().trim().to_string(), password: password.read().clone() };
        let n = n.clone();
        spawn(async move {
            match crate::api::auth::login(&req).await {
                Ok(res) => {
                    session.signed_in(res);
                    nav.replace(target(&n));
                }
                Err(e) => {
                    busy.set(false);
                    error.set(Some(if e.status() == Some(401) {
                        "Email/username atau kata sandi salah.".to_string()
                    } else {
                        e.message()
                    }));
                }
            }
        });
    };
    rsx! {
        AuthSplit { title: "Masuk",
            BackButton { class: "lg:hidden", onclick: move |_| { nav.push(Route::Welcome {}); } }
            form { class: "flex flex-col gap-[22px] lg:gap-5", onsubmit: submit, novalidate: true,
                AuthTabs { register: false }
                div { class: "lg:hidden",
                    AuthHeading { title: "Masuk ke Nada", subtitle: "Pakai email atau username kamu." }
                }
                div { class: "hidden lg:block",
                    AuthHeading { title: "Selamat datang lagi", subtitle: "Masuk buat lanjutin antrean dan playlist kamu." }
                }
                TextField { id: "login", label: "Email atau username", value: login, autocomplete: "username", autofocus: true }
                TextField { id: "password", label: "Kata sandi", value: password, kind: "password", autocomplete: "current-password", error: error() }
                Link {
                    to: Route::Reset { token: String::new() },
                    class: "-mt-2 self-end text-14 font-bold text-amber hover:underline lg:mt-0 lg:text-13",
                    "Lupa kata sandi?"
                }
                Button { submit: true, full: true, loading: busy(), class: "h-[52px]! text-16! font-extrabold!", "Masuk" }
                p { class: "hidden text-center text-12 leading-[18px] text-ink-3 lg:block",
                    "Tekan Tab buat pindah kolom, Enter buat masuk. Pesan error dibacakan screen reader."
                }
            }
            p { class: "mt-auto mb-[34px] text-center text-14 text-ink-2 lg:hidden",
                "Belum punya akun? "
                Link { to: Route::Register { invite: String::new() }, class: "font-bold text-amber hover:underline", "Daftar" }
            }
        }
    }
}
