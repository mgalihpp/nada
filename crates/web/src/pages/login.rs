//! Masuk. Email or username plus password; on success goes back to where the user was headed.

use api_types::LoginRequest;
use dioxus::prelude::*;

use crate::routes::Route;
use crate::session::{use_session, Auth};
use crate::ui::button::Button;
use crate::ui::page::AuthFrame;

#[component]
pub fn LoginPage(next: String) -> Element {
    let session = use_session();
    let nav = use_navigator();
    let mut login = use_signal(String::new);
    let mut password = use_signal(String::new);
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
    let invalid = error.read().is_some();
    let field = "mt-1 h-11 w-full rounded-10 border bg-surface-2 px-3 text-15 text-ink placeholder:text-ink-3";
    let border = if invalid { "border-danger" } else { "border-line" };
    rsx! {
        AuthFrame { title: "Masuk", subtitle: "Lanjut dengerin lagu-lagu kamu.",
            form { class: "mt-8 flex flex-col gap-4", onsubmit: submit, novalidate: true,
                div {
                    label { class: "text-14 font-semibold text-ink-2", r#for: "login", "Email atau username" }
                    input {
                        id: "login",
                        class: "{field} {border}",
                        autocomplete: "username",
                        autofocus: true,
                        "aria-invalid": invalid,
                        "aria-describedby": "login-error",
                        value: "{login}",
                        oninput: move |e| login.set(e.value()),
                    }
                }
                div {
                    label { class: "text-14 font-semibold text-ink-2", r#for: "password", "Kata sandi" }
                    input {
                        id: "password",
                        r#type: "password",
                        class: "{field} {border}",
                        autocomplete: "current-password",
                        "aria-invalid": invalid,
                        "aria-describedby": "login-error",
                        value: "{password}",
                        oninput: move |e| password.set(e.value()),
                    }
                }
                p { id: "login-error", class: "min-h-5 text-13 text-danger", role: "alert",
                    if let Some(err) = error.read().clone() {
                        "{err}"
                    }
                }
                Button { submit: true, full: true, loading: busy(), "Masuk" }
            }
            div { class: "mt-6 flex flex-col gap-2 text-14 text-ink-2",
                Link { to: Route::Reset { token: String::new() }, class: "font-bold text-ink hover:underline", "Lupa kata sandi?" }
                p {
                    "Belum punya akun? "
                    Link { to: Route::Register { invite: String::new() }, class: "font-bold text-amber hover:underline", "Daftar pakai undangan" }
                }
            }
        }
    }
}
