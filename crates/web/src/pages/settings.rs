//! Pengaturan (D14, M21). Every change applies at once through `Prefs` and is saved with
//! PATCH /me/settings. Desktop: two columns of rows with descriptions; mobile: grouped cards.

use api_types::{AudioQuality, ChangePasswordRequest, FieldError, TextSize, Theme, UpdateSettingsRequest};
use dioxus::prelude::*;

use crate::prefs::use_prefs;
use crate::routes::Route;
use crate::session::use_session;
use crate::ui::a_auth::{field_error, BackButton, StrengthMeter, TextField};
use crate::ui::a_controls::{Segmented, Switch};
use crate::ui::button::{Button, Variant};
use crate::ui::icon::{Icon, IconName};
use crate::ui::layer::{use_ui, Overlay};
use crate::ui::overlay::{Dialog, DialogActions};
use crate::ui::toast::use_toaster;

#[component]
pub fn SettingsPage() -> Element {
    let prefs = use_prefs();
    let session = use_session();
    let ui = use_ui();
    let nav = use_navigator();
    let s = prefs.settings.read().clone();
    let mut fade = use_signal(|| s.crossfade_sec);
    let mut changing_password = use_signal(|| false);
    use_effect(|| crate::platform::dom::set_title("Pengaturan | Nada"));
    // Keep the slider label in step when the server copy arrives.
    use_effect(move || fade.set(prefs.settings.read().crossfade_sec));

    let save = move |req: UpdateSettingsRequest| prefs.update(req, session.is_authed());
    let email = session.me().map(|m| m.email).unwrap_or_default();
    let opts = |list: &[(&str, &str)]| list.iter().map(|(v, t)| (v.to_string(), t.to_string())).collect::<Vec<_>>();

    rsx! {
        div { class: "px-5 pb-8 lg:px-7",
            div { class: "flex min-h-11 items-center gap-3 pt-2 pb-[22px] lg:pt-1 lg:pb-7",
                BackButton { class: "lg:hidden", onclick: move |_| nav.go_back() }
                h1 { class: "flex-1 text-24 font-extrabold lg:text-28", "Pengaturan" }
            }
            div { class: "flex flex-col gap-[22px] lg:grid lg:grid-cols-2 lg:gap-x-12 lg:gap-y-5",
                div { class: "flex flex-col gap-[22px] lg:gap-7",
                    Section { title: "TAMPILAN",
                        Row { icon: IconName::Moon, label: "Tema", desc: "Sistem: ikut pengaturan perangkat",
                            Segmented {
                                label: "Tema",
                                options: opts(&[("dark", "Gelap"), ("light", "Terang"), ("system", "Sistem")]),
                                value: s.theme.as_str(),
                                onchange: move |v: String| save(UpdateSettingsRequest { theme: Theme::parse(&v), ..Default::default() }),
                            }
                        }
                        Row { icon: IconName::Sliders, label: "Ukuran teks", desc: "Ubah ukuran tulisan di seluruh aplikasi",
                            Segmented {
                                label: "Ukuran teks",
                                options: opts(&[("small", "S"), ("default", "M"), ("large", "L")]),
                                value: s.text_size.as_str(),
                                onchange: move |v: String| save(UpdateSettingsRequest { text_size: TextSize::parse(&v), ..Default::default() }),
                            }
                        }
                        Row { icon: IconName::Eye, label: "Kurangi animasi", desc: "Kurangi gerakan di layar",
                            Switch { label: "Kurangi animasi", on: s.reduce_motion, onchange: move |v| save(UpdateSettingsRequest { reduce_motion: Some(v), ..Default::default() }) }
                        }
                    }
                    Section { title: "PEMUTARAN",
                        Row { icon: IconName::Repeat, label: "Crossfade", desc: "Lagu berganti pelan-pelan, tanpa jeda",
                            div { class: "flex flex-none items-center gap-2 text-13 text-ink-2 min-[360px]:gap-3",
                                span { class: "max-lg:hidden", "0 dtk" }
                                input {
                                    r#type: "range",
                                    class: "slider w-[88px] min-[360px]:w-[120px] lg:w-[180px]",
                                    style: "--val:{fade() as f64 * 100.0 / 12.0:.1}%",
                                    min: "0",
                                    max: "12",
                                    step: "1",
                                    "aria-label": "Crossfade",
                                    "aria-valuetext": "{fade} detik",
                                    value: "{fade}",
                                    oninput: move |e| fade.set(e.value().parse().unwrap_or(0)),
                                    onchange: move |e| save(UpdateSettingsRequest { crossfade_sec: e.value().parse().ok(), ..Default::default() }),
                                }
                                span { class: "w-11 text-right max-lg:text-14", if fade() == 0 { "Mati" } else { "{fade} dtk" } }
                            }
                        }
                        Row { icon: IconName::Next, label: "Autoplay lagu mirip", desc: "Putar lagu mirip kalau antrean habis",
                            Switch { label: "Autoplay lagu mirip", on: s.autoplay_similar, onchange: move |v| save(UpdateSettingsRequest { autoplay_similar: Some(v), ..Default::default() }) }
                        }
                        Row { icon: IconName::Volume, label: "Normalisasi volume", desc: "Volume semua lagu dibuat sama",
                            Switch { label: "Normalisasi volume", on: s.normalize_volume, onchange: move |v| save(UpdateSettingsRequest { normalize_volume: Some(v), ..Default::default() }) }
                        }
                        Row { icon: IconName::Download, label: "Kualitas streaming", desc: "Normal 128 kbps, Tinggi 256 kbps",
                            Segmented {
                                label: "Kualitas streaming",
                                options: opts(&[("normal", "Normal"), ("high", "Tinggi")]),
                                value: s.audio_quality.as_str(),
                                onchange: move |v: String| save(UpdateSettingsRequest { audio_quality: AudioQuality::parse(&v), ..Default::default() }),
                            }
                        }
                    }
                }
                div { class: "flex flex-col gap-[22px] lg:gap-7",
                    Section { title: "AKUN",
                        Row { icon: IconName::Mail, label: "Email", desc: "{email}",
                            span { class: "min-w-0 truncate text-14 text-ink-2 lg:hidden", "{email}" }
                        }
                        Row { icon: IconName::Lock, label: "Kata sandi", desc: "Ganti kata sandi akun kamu",
                            Button { variant: Variant::Outline, small: true, onclick: move |_| changing_password.set(true), "Ganti" }
                        }
                        Row { icon: IconName::User, label: "Sesi pribadi", desc: "Lagu yang diputar nggak dicatat di riwayat",
                            Switch { label: "Sesi pribadi", on: s.private_session, onchange: move |v| save(UpdateSettingsRequest { private_session: Some(v), ..Default::default() }) }
                        }
                    }
                    div { class: "max-lg:hidden",
                        Section { title: "LAINNYA",
                            Row { icon: IconName::Keyboard, label: "Pintasan keyboard", desc: "Lihat daftar pintasan",
                                Button { variant: Variant::Outline, small: true, icon: IconName::Keyboard, onclick: move |_| ui.open(Overlay::Shortcuts), "Buka" }
                            }
                        }
                    }
                    button {
                        r#type: "button",
                        class: "press flex h-12 items-center justify-center gap-2 rounded-[14px] bg-surface-1 text-15 font-bold text-danger lg:h-11 lg:self-start lg:rounded-full lg:border lg:border-line lg:bg-transparent lg:px-[18px] lg:text-14 lg:hover:bg-surface-2",
                        onclick: move |_| {
                            nav.replace(Route::Login { next: String::new() });
                            session.sign_out();
                        },
                        Icon { name: IconName::Logout, size: 18 }
                        "Keluar"
                    }
                    nav { class: "flex flex-wrap justify-center gap-x-5 gap-y-2 text-13 text-ink-3 lg:justify-start", "aria-label": "Info legal",
                        Link { to: Route::Terms {}, class: "hover:text-ink", "Ketentuan Layanan" }
                        Link { to: Route::Privacy {}, class: "hover:text-ink", "Kebijakan Privasi" }
                        Link { to: Route::Credits {}, class: "hover:text-ink", "Kredit" }
                    }
                }
            }
        }
        if changing_password() {
            ChangePasswordDialog { on_close: move |_| changing_password.set(false) }
        }
    }
}

#[component]
fn Section(title: String, children: Element) -> Element {
    rsx! {
        section { class: "flex flex-col gap-2 lg:gap-1",
            h2 { class: "text-12 font-bold tracking-[.08em] text-amber lg:text-13", "{title}" }
            div { class: "overflow-hidden rounded-[14px] bg-surface-1 lg:overflow-visible lg:rounded-none lg:bg-transparent", {children} }
        }
    }
}

/// Mobile: icon, label, control in a 52 px card row. Desktop: label over description, control
/// on the right, 56 px with a bottom rule.
#[component]
fn Row(icon: IconName, label: String, desc: String, children: Element) -> Element {
    rsx! {
        // Label and control always share one line: a long label wraps inside its own column,
        // and on the narrowest phones the leading icon gives its room to the control.
        div { class: "flex min-h-[52px] items-center gap-3 border-t border-surface-3 px-3.5 py-2 first:border-t-0 min-[360px]:gap-3.5 lg:min-h-14 lg:justify-between lg:gap-6 lg:border-t-0 lg:border-b lg:px-0 lg:py-0 lg:first:border-t-0",
            span { class: "flex flex-none text-ink-2 max-[359px]:hidden lg:hidden", Icon { name: icon, size: 20 } }
            span { class: "flex flex-1 flex-col gap-[3px] lg:min-w-0",
                span { class: "text-15 leading-tight font-medium lg:leading-normal lg:font-semibold", "{label}" }
                span { class: "hidden truncate text-13 text-ink-2 lg:block", "{desc}" }
            }
            div { class: "ml-auto flex min-w-0 justify-end", {children} }
        }
    }
}

#[component]
fn ChangePasswordDialog(on_close: EventHandler<()>) -> Element {
    let toaster = use_toaster();
    let current = use_signal(String::new);
    let new = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut errors = use_signal(Vec::<FieldError>::new);
    let mut general = use_signal(|| None::<String>);
    let submit = move |e: FormEvent| {
        e.prevent_default();
        general.set(None);
        let mut errs = Vec::new();
        if current.read().is_empty() {
            errs.push(FieldError::new("current_password", "Isi kata sandi sekarang"));
        }
        if let Some(mut err) = api_types::validate::password(&new.read()) {
            err.field = "new_password".into();
            errs.push(err);
        }
        errors.set(errs.clone());
        if !errs.is_empty() {
            return;
        }
        busy.set(true);
        let req = ChangePasswordRequest { current_password: current.read().clone(), new_password: new.read().clone() };
        spawn(async move {
            match crate::api::auth::change_password(&req).await {
                Ok(_) => {
                    toaster.info("Kata sandi diganti");
                    on_close.call(());
                }
                Err(e) => {
                    busy.set(false);
                    if e.fields().is_empty() {
                        general.set(Some(e.message()));
                    }
                    errors.set(e.fields().to_vec());
                }
            }
        });
    };
    let errs = errors.read().clone();
    rsx! {
        Dialog { title: "Ganti kata sandi", on_close,
            form { class: "mt-5 flex flex-col gap-4", onsubmit: submit, novalidate: true,
                TextField { id: "current-password", label: "Kata sandi sekarang", value: current, kind: "password", autocomplete: "current-password", autofocus: true, error: field_error(&errs, "current_password") }
                TextField { id: "new-password", label: "Kata sandi baru", value: new, kind: "password", autocomplete: "new-password", error: field_error(&errs, "new_password"),
                    StrengthMeter { password: new() }
                }
                if let Some(m) = general() {
                    p { class: "text-13 text-danger", role: "alert", "{m}" }
                }
                DialogActions {
                    Button { variant: Variant::Ghost, onclick: move |_| on_close.call(()), "Batal" }
                    Button { submit: true, loading: busy(), "Simpan" }
                }
            }
        }
    }
}
