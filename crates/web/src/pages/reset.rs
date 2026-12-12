//! Lupa kata sandi. Without `?token=` it asks for the email and says the link was sent; with a
//! token from that link it sets the new password.

use api_types::{validate as v, FieldError, ForgotPasswordRequest, ResetPasswordRequest};
use dioxus::prelude::*;

use crate::routes::Route;
use crate::ui::a_auth::{field_error, AuthHeading, AuthSplit, BackButton, StrengthMeter, TextField};
use crate::ui::button::{Button, Variant};
use crate::ui::icon::{Icon, IconName};

#[component]
pub fn ResetPage(token: String) -> Element {
    let nav = use_navigator();
    rsx! {
        AuthSplit { title: "Lupa kata sandi",
            BackButton { onclick: move |_| { nav.push(Route::Login { next: String::new() }); } }
            if token.is_empty() {
                RequestForm {}
            } else {
                NewPasswordForm { token }
            }
        }
    }
}

#[component]
fn RequestForm() -> Element {
    let email = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut sent = use_signal(|| None::<String>);
    let mut error = use_signal(|| None::<String>);
    let submit = move |e: FormEvent| {
        e.prevent_default();
        let value = email.read().trim().to_string();
        if let Some(err) = v::email(&value) {
            error.set(Some(err.message));
            return;
        }
        error.set(None);
        busy.set(true);
        spawn(async move {
            match crate::api::auth::forgot_password(&ForgotPasswordRequest { email: value.clone() }).await {
                Ok(_) => sent.set(Some(value)),
                Err(e) => error.set(Some(e.message())),
            }
            busy.set(false);
        });
    };
    if let Some(to) = sent() {
        return rsx! {
            div { class: "flex flex-col gap-[22px] lg:gap-5", role: "status",
                span { class: "flex size-16 items-center justify-center rounded-full bg-amber-dark text-amber", Icon { name: IconName::Mail, size: 28 } }
                AuthHeading { title: "Cek email kamu", subtitle: "Kalau {to} terdaftar, link buat ganti kata sandi udah kami kirim. Link-nya berlaku 1 jam." }
                Link {
                    to: Route::Login { next: String::new() },
                    class: "press flex h-[52px] items-center justify-center rounded-full bg-amber text-16 font-extrabold text-night",
                    "Kembali ke Masuk"
                }
                Button { variant: Variant::Ghost, onclick: move |_| sent.set(None), "Kirim ulang" }
            }
        };
    }
    rsx! {
        form { class: "flex flex-1 flex-col gap-[22px] lg:gap-5", onsubmit: submit, novalidate: true,
            AuthHeading { title: "Lupa kata sandi?", subtitle: "Masukin email akun kamu. Kami kirim link buat bikin kata sandi baru." }
            TextField { id: "email", label: "Email", value: email, kind: "email", autocomplete: "email", autofocus: true, error: error() }
            Button { submit: true, full: true, loading: busy(), class: "h-[52px]! text-16! font-extrabold!", "Kirim link" }
        }
    }
}

#[component]
fn NewPasswordForm(token: String) -> Element {
    let password = use_signal(String::new);
    let confirm = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut done = use_signal(|| false);
    let mut errors = use_signal(Vec::<FieldError>::new);
    let mut general = use_signal(|| None::<String>);
    let submit = move |e: FormEvent| {
        e.prevent_default();
        general.set(None);
        let mut errs = v::collect([v::password(&password.read())]);
        if *password.read() != *confirm.read() {
            errs.push(FieldError::new("confirm", "Kata sandinya belum sama"));
        }
        errors.set(errs.clone());
        if !errs.is_empty() {
            return;
        }
        busy.set(true);
        let req = ResetPasswordRequest { token: token.clone(), password: password.read().clone() };
        spawn(async move {
            match crate::api::auth::reset_password(&req).await {
                Ok(_) => done.set(true),
                Err(e) if !e.fields().is_empty() => errors.set(e.fields().to_vec()),
                Err(e) => general.set(Some(e.message())),
            }
            busy.set(false);
        });
    };
    if done() {
        return rsx! {
            div { class: "flex flex-col gap-[22px] lg:gap-5", role: "status",
                span { class: "flex size-16 items-center justify-center rounded-full bg-amber-dark text-amber", Icon { name: IconName::Check, size: 28 } }
                AuthHeading { title: "Kata sandi diganti", subtitle: "Semua sesi lama udah keluar. Masuk lagi pakai kata sandi baru." }
                Link {
                    to: Route::Login { next: String::new() },
                    class: "press flex h-[52px] items-center justify-center rounded-full bg-amber text-16 font-extrabold text-night",
                    "Masuk"
                }
            }
        };
    }
    let errs = errors.read().clone();
    rsx! {
        form { class: "flex flex-1 flex-col gap-[22px] lg:gap-5", onsubmit: submit, novalidate: true,
            AuthHeading { title: "Bikin kata sandi baru", subtitle: "Setelah ini kamu keluar dari semua perangkat." }
            TextField { id: "new-password", label: "Kata sandi baru", value: password, kind: "password", autocomplete: "new-password", autofocus: true, error: field_error(&errs, "password"),
                StrengthMeter { password: password() }
            }
            TextField { id: "confirm-password", label: "Ulangi kata sandi", value: confirm, kind: "password", autocomplete: "new-password", error: field_error(&errs, "confirm") }
            if let Some(m) = general() {
                p { class: "flex flex-col gap-2 text-13 text-danger", role: "alert",
                    "{m}"
                    Link { to: Route::Reset { token: String::new() }, class: "font-bold text-amber hover:underline", "Minta link baru" }
                }
            }
            Button { submit: true, full: true, loading: busy(), class: "h-[52px]! text-16! font-extrabold!", "Simpan kata sandi" }
        }
    }
}
