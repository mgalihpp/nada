//! Daftar (M03). Step 1: email, username, password (and the invite code when the server is
//! invite-only). Step 2: display name. Step 3 is Selera (onboarding).

use api_types::{validate as v, FieldError, RegisterRequest};
use dioxus::prelude::*;

use crate::routes::Route;
use crate::session::{use_session, Auth};
use crate::ui::a_auth::{field_error, AuthHeading, AuthSplit, AuthTabs, Consent, StepBar, StrengthMeter, TextField};
use crate::ui::button::Button;

const STEP1_FIELDS: [&str; 4] = ["email", "username", "password", "invite_code"];

#[component]
pub fn RegisterPage(invite: String) -> Element {
    let session = use_session();
    let nav = use_navigator();
    let email = use_signal(String::new);
    let username = use_signal(String::new);
    let password = use_signal(String::new);
    let mut display_name = use_signal(String::new);
    // The name step 2 prefilled from the username, so a changed username refreshes it.
    let mut prefilled = use_signal(String::new);
    let mut code = use_signal(|| invite.clone());
    let mut step = use_signal(|| 1u8);
    let mut busy = use_signal(|| false);
    let mut errors = use_signal(Vec::<FieldError>::new);
    let mut general = use_signal(|| None::<String>);
    let config = use_resource(|| async { crate::api::auth::config().await });
    let invite_only = matches!(&*config.read(), Some(Ok(c)) if c.invite_only);

    use_effect(use_reactive!(|invite| {
        if !invite.is_empty() {
            code.set(invite);
        }
    }));
    use_effect(move || {
        if matches!(*session.auth.read(), Auth::Authed(_)) && !busy() {
            nav.replace(Route::Home {});
        }
    });

    let next = move |e: FormEvent| {
        e.prevent_default();
        general.set(None);
        let name = username.read().trim().to_lowercase();
        let mut errs = v::collect([v::email(email.read().trim()), v::username(&name), v::password(&password.read())]);
        let invite_code = code.read().trim().to_string();
        if invite_only && invite_code.is_empty() {
            errs.push(FieldError::new("invite_code", "Kode undangan wajib diisi"));
        }
        errors.set(errs.clone());
        if !errs.is_empty() {
            return;
        }
        let current = display_name.read().trim().to_string();
        if current.is_empty() || current == *prefilled.read() {
            display_name.set(name.clone());
            prefilled.set(name);
        }
        if !invite_only {
            step.set(2);
            return;
        }
        busy.set(true);
        spawn(async move {
            match crate::api::auth::check_invite(&invite_code).await {
                Ok(r) if r.ok => step.set(2),
                Ok(_) => errors.set(vec![FieldError::new("invite_code", "Kode undangan nggak berlaku atau udah dipakai")]),
                Err(e) => general.set(Some(e.message())),
            }
            busy.set(false);
        });
    };

    let submit = move |e: FormEvent| {
        e.prevent_default();
        general.set(None);
        let errs = v::collect([v::optional_text("display_name", display_name.read().trim(), v::DISPLAY_NAME_MAX)]);
        errors.set(errs.clone());
        if !errs.is_empty() {
            return;
        }
        let invite_code = code.read().trim().to_string();
        let req = RegisterRequest {
            email: email.read().trim().to_string(),
            username: username.read().trim().to_lowercase(),
            password: password.read().clone(),
            display_name: Some(display_name.read().trim().to_string()).filter(|s| !s.is_empty()),
            invite_code: (invite_only && !invite_code.is_empty()).then_some(invite_code),
        };
        busy.set(true);
        spawn(async move {
            match crate::api::auth::register(&req).await {
                Ok(res) => {
                    let mut offered = session.onboarding_offered;
                    offered.set(true);
                    session.signed_in(res);
                    nav.replace(Route::Onboarding { next: String::new() });
                }
                Err(e) => {
                    busy.set(false);
                    let fields = e.fields().to_vec();
                    if fields.iter().any(|f| STEP1_FIELDS.contains(&f.field.as_str())) {
                        step.set(1);
                    }
                    if fields.is_empty() {
                        general.set(Some(e.message()));
                    }
                    errors.set(fields);
                }
            }
        });
    };

    let errs = errors.read().clone();
    let err = move |f: &str| field_error(&errs, f);
    rsx! {
        AuthSplit { title: "Daftar",
            AuthTabs { register: true }
            if step() == 1 {
                StepBar { step: 1, of: 3, on_back: move |_| { nav.push(Route::Welcome {}); } }
                form { class: "flex flex-1 flex-col gap-[22px] lg:gap-5", onsubmit: next, novalidate: true,
                    AuthHeading { title: "Bikin akun", subtitle: "Cuma butuh semenit." }
                    TextField { id: "email", label: "Email", value: email, kind: "email", autocomplete: "email", autofocus: true, error: err("email") }
                    TextField { id: "username", label: "Username", value: username, autocomplete: "username", error: err("username") }
                    TextField { id: "new-password", label: "Kata sandi", value: password, kind: "password", autocomplete: "new-password", error: err("password"),
                        StrengthMeter { password: password() }
                    }
                    if invite_only {
                        TextField { id: "invite", label: "Kode undangan", value: code, autocomplete: "off", placeholder: "Dari admin atau teman", error: err("invite_code") }
                    }
                    GeneralError { message: general() }
                    Button { submit: true, full: true, loading: busy(), class: "mt-auto h-[52px]! text-16! font-extrabold! lg:mt-0", "Lanjut" }
                    Consent { action: "bikin akun", class: "-mt-2 mb-[34px] lg:mt-0 lg:mb-0" }
                }
            } else {
                StepBar { step: 2, of: 3, on_back: move |_| step.set(1) }
                form { class: "flex flex-1 flex-col gap-[22px] lg:gap-5", onsubmit: submit, novalidate: true,
                    AuthHeading { title: "Mau dipanggil apa?", subtitle: "Nama ini yang dilihat teman kamu. Bisa diganti kapan aja." }
                    TextField { id: "display-name", label: "Nama tampilan", value: display_name, autocomplete: "nickname", autofocus: true, error: err("display_name") }
                    GeneralError { message: general() }
                    Button { submit: true, full: true, loading: busy(), class: "mt-auto mb-[34px] h-[52px]! text-16! font-extrabold! lg:mt-0 lg:mb-0", "Bikin akun" }
                }
            }
            p { class: "pb-6 text-center text-14 text-ink-2 lg:hidden",
                "Udah punya akun? "
                Link { to: Route::Login { next: String::new() }, class: "font-bold text-amber hover:underline", "Masuk" }
            }
        }
    }
}

#[component]
fn GeneralError(message: Option<String>) -> Element {
    rsx! {
        p { class: "text-13 text-danger empty:hidden", role: "alert",
            if let Some(m) = message {
                "{m}"
            }
        }
    }
}
