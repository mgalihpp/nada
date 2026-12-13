//! Auth screens (D01, M01 to M04): the split frame with the landscape picture (desktop) and the
//! cover collage (mobile welcome), text fields with
//! errors under them, the step bar and the password strength meter.

use api_types::FieldError;
use dioxus::prelude::*;

use super::cover::{Art, Cover};
use super::icon::{Icon, IconName};
use super::page::Logo;

/// One cover of the collage: seed, size and position in px, rotation in degrees.
struct Tile(u64, u32, i32, i32, i32);

const MOBILE_TILES: [Tile; 9] = [
    Tile(0, 150, -30, 20, -6),
    Tile(6, 120, 140, 0, 4),
    Tile(3, 140, 270, 30, -3),
    Tile(9, 120, 10, 190, 5),
    Tile(1, 150, 150, 150, -2),
    Tile(4, 120, 300, 200, 6),
    Tile(7, 140, -20, 330, 3),
    Tile(11, 130, 130, 330, -5),
    Tile(2, 150, 270, 350, 2),
];

#[component]
fn Collage() -> Element {
    let tiles = &MOBILE_TILES;
    let radius = "rounded-12!";
    rsx! {
        for (i, Tile(seed, size, x, y, rot)) in tiles.iter().enumerate() {
            div {
                key: "{i}",
                class: "absolute flex",
                style: "left:{x}px;top:{y}px;width:{size}px;height:{size}px;transform:rotate({rot}deg)",
                Cover { art: Art::Placeholder(seed + 12 * (i as u64 % 4)), size: *size, class: "size-full shadow-card {radius}" }
            }
        }
    }
}

/// Picture on the left of the desktop sign-in screens: a dusk photo of a mountain lake from
/// Unsplash (see CREDITS.md), served from `public/images`.
pub const HERO_IMAGE: &str = "/images/login-hero.webp";

/// Desktop: art panel on the left, the form column on the right (D01). Mobile: the form
/// column alone, or under the collage when `hero` is set (M01).
#[component]
pub fn AuthSplit(title: String, #[props(default)] hero: bool, children: Element) -> Element {
    let t = title.clone();
    use_effect(use_reactive!(|t| crate::platform::dom::set_title(&format!("{t} | Nada"))));
    rsx! {
        div { class: "flex min-h-full bg-bg text-ink lg:h-full",
            // Desktop art panel: a dusk landscape edge to edge, with the logo on top.
            section { class: "dark relative hidden min-w-0 flex-1 overflow-hidden bg-[#1F1640] lg:block",
                img {
                    class: "anim-img absolute inset-0 size-full object-cover object-[35%_center]",
                    src: HERO_IMAGE,
                    alt: "",
                    "aria-hidden": "true",
                    decoding: "async",
                }
                div { class: "absolute inset-x-0 top-0 h-40 bg-[linear-gradient(180deg,rgba(11,12,16,.55),transparent)]", "aria-hidden": "true" }
                div { class: "relative px-16 py-14", Logo {} }
            }
            section { class: "flex w-full flex-col lg:w-[560px] lg:flex-none lg:items-center lg:justify-center lg:p-12",
                if hero {
                    div { class: "relative h-[470px] overflow-hidden bg-[linear-gradient(180deg,var(--mini),var(--bg))] lg:hidden", "aria-hidden": "true",
                        div { class: "absolute inset-x-0 top-10 bottom-0", Collage {} }
                        div { class: "absolute inset-x-0 bottom-0 h-40 bg-[linear-gradient(180deg,transparent,var(--bg))]" }
                    }
                }
                div { class: if hero { "flex flex-1 flex-col gap-[22px] px-5 lg:w-[400px] lg:flex-none lg:px-0" } else { "flex flex-1 flex-col gap-[22px] px-5 pt-14 lg:w-[400px] lg:flex-none lg:gap-5 lg:px-0 lg:pt-0" },
                    {children}
                }
            }
        }
    }
}

/// Masuk / Daftar switch at the top of the desktop form (D01). Links, so each is its own URL.
#[component]
pub fn AuthTabs(register: bool) -> Element {
    use crate::routes::Route;
    let on = "flex h-10 items-center justify-center rounded-full bg-inverse text-14 font-bold text-on-inverse";
    let off = "flex h-10 items-center justify-center rounded-full text-14 font-bold text-ink-2 hover:text-ink";
    rsx! {
        nav { class: "hidden grid-cols-2 rounded-full bg-surface-2 p-1 lg:grid", "aria-label": "Masuk atau daftar",
            Link { to: Route::Login { next: String::new() }, class: if register { off } else { on }, "aria-current": (!register).then_some("page"), "Masuk" }
            Link { to: Route::Register { invite: String::new() }, class: if register { on } else { off }, "aria-current": register.then_some("page"), "Daftar" }
        }
    }
}

/// "Dengan masuk, kamu setuju ..." line under the main button of the sign-in and sign-up forms.
#[component]
pub fn Consent(action: String, #[props(default)] class: String) -> Element {
    use crate::routes::Route;
    let link = "font-semibold text-ink-2 underline decoration-ink-3/60 underline-offset-2 hover:text-ink";
    rsx! {
        p { class: "text-center text-12 leading-[18px] text-ink-3 {class}",
            "Dengan {action}, kamu setuju dengan "
            Link { to: Route::Terms {}, class: link, "Ketentuan Layanan" }
            " dan "
            Link { to: Route::Privacy {}, class: link, "Kebijakan Privasi" }
            " Nada."
        }
    }
}

/// Round 44 px back button used at the top of the mobile auth screens.
#[component]
pub fn BackButton(#[props(default)] class: String, onclick: EventHandler<()>) -> Element {
    rsx! {
        button {
            r#type: "button",
            class: "press flex size-11 flex-none items-center justify-center rounded-full bg-surface-2 text-ink {class}",
            "aria-label": "Kembali",
            onclick: move |_| onclick.call(()),
            Icon { name: IconName::Back, size: 22 }
        }
    }
}

/// Back button, progress bar and "1 dari 3".
#[component]
pub fn StepBar(step: u8, of: u8, on_back: Option<EventHandler<()>>) -> Element {
    let pct = (step as u32 * 100) / of.max(1) as u32;
    rsx! {
        div { class: "flex items-center gap-3",
            if let Some(back) = on_back {
                BackButton { onclick: move |_| back.call(()) }
            }
            div {
                class: "h-1 flex-1 rounded-full bg-surface-3",
                role: "progressbar",
                "aria-label": "Langkah pendaftaran",
                "aria-valuemin": "1",
                "aria-valuemax": "{of}",
                "aria-valuenow": "{step}",
                div { class: "h-1 rounded-full bg-amber", style: "width:{pct}%" }
            }
            span { class: "text-12 text-ink-2", "{step} dari {of}" }
        }
    }
}

#[component]
pub fn AuthHeading(title: String, subtitle: String) -> Element {
    rsx! {
        div { class: "flex flex-col gap-1.5",
            h1 { class: "text-28 font-extrabold", "{title}" }
            p { class: "text-14 text-ink-2", "{subtitle}" }
        }
    }
}

/// Message of the first error for `field`.
pub fn field_error(errors: &[FieldError], field: &str) -> Option<String> {
    errors.iter().find(|e| e.field == field).map(|e| e.message.clone())
}

/// Labelled 48 px input with its error under it. Password fields get a show/hide button.
#[component]
pub fn TextField(
    id: String,
    label: String,
    value: Signal<String>,
    #[props(default = "text".to_string())] kind: String,
    #[props(default)] autocomplete: String,
    #[props(default)] placeholder: String,
    #[props(default)] autofocus: bool,
    #[props(default)] error: Option<String>,
    /// Extra content under the input (strength meter, hint).
    #[props(default)]
    children: Element,
) -> Element {
    let mut value = value;
    let mut shown = use_signal(|| false);
    let password = kind == "password";
    let input_type = if password && shown() { "text".to_string() } else { kind.clone() };
    let border = if error.is_some() { "border-danger" } else { "border-line focus:border-ink-3" };
    let pad = if password { "pr-11" } else { "pr-3.5" };
    let error_id = format!("{id}-error");
    rsx! {
        div { class: "flex flex-col gap-2",
            label { class: "text-13 font-semibold text-ink", r#for: "{id}", "{label}" }
            div { class: "relative",
                input {
                    id: "{id}",
                    r#type: "{input_type}",
                    class: "h-12 w-full rounded-10 border bg-surface-2 pl-3.5 text-15 text-ink placeholder:text-ink-3 {pad} {border}",
                    autocomplete: "{autocomplete}",
                    placeholder: "{placeholder}",
                    autofocus,
                    // The attribute only acts on page load; a field mounted later (step 2,
                    // a dialog) needs an explicit focus.
                    onmounted: move |e: MountedEvent| {
                        if autofocus {
                            spawn(async move {
                                let _ = e.set_focus(true).await;
                            });
                        }
                    },
                    spellcheck: "false",
                    "aria-invalid": error.is_some(),
                    "aria-describedby": error.is_some().then(|| error_id.clone()),
                    value: "{value}",
                    oninput: move |e| value.set(e.value()),
                }
                if password {
                    button {
                        r#type: "button",
                        class: "press absolute right-1 top-1 flex size-10 items-center justify-center rounded-full text-ink-2 hover:text-ink",
                        "aria-label": if shown() { "Sembunyikan kata sandi" } else { "Tampilkan kata sandi" },
                        "aria-pressed": shown(),
                        onclick: move |_| shown.toggle(),
                        Icon { name: IconName::Eye, size: 20 }
                    }
                }
            }
            if let Some(err) = &error {
                span { id: "{error_id}", class: "flex items-center gap-1.5 text-12 text-danger", role: "alert",
                    Icon { name: IconName::Alert, size: 14 }
                    "{err}"
                }
            }
            {children}
        }
    }
}

/// 0 to 4. Length, digits and mixed case or symbols each add a point.
pub fn password_strength(pw: &str) -> u8 {
    let len = pw.chars().count();
    if len == 0 {
        return 0;
    }
    if api_types::validate::password(pw).is_some() {
        return 1;
    }
    let digit = pw.chars().any(|c| c.is_ascii_digit());
    let mixed = pw.chars().any(char::is_lowercase) && pw.chars().any(char::is_uppercase);
    let symbol = pw.chars().any(|c| !c.is_alphanumeric());
    let mut score = 1 + u8::from(digit) + u8::from(mixed || symbol);
    if len >= 12 && digit {
        score += 1;
    }
    score.min(4)
}

pub fn strength_text(score: u8) -> &'static str {
    match score {
        0 => "Minimal 8 karakter, ada angka.",
        1 => "Lemah. Minimal 8 karakter dan jangan yang umum.",
        2 => "Lumayan. Tambah angka atau simbol.",
        3 => "Kuat. Minimal 8 karakter, ada angka.",
        _ => "Kuat banget.",
    }
}

/// Four bars and a line of advice under the password field (M03).
#[component]
pub fn StrengthMeter(password: String) -> Element {
    let score = password_strength(&password);
    let fill = if score <= 1 { "bg-danger" } else { "bg-amber" };
    rsx! {
        div { class: "flex gap-1.5", "aria-hidden": "true",
            for i in 0..4u8 {
                span { key: "{i}", class: if i < score { "h-1 flex-1 rounded-full {fill}" } else { "h-1 flex-1 rounded-full bg-surface-3" } }
            }
        }
        span { class: "text-12 text-ink-2", "aria-live": "polite", "{strength_text(score)}" }
    }
}

/// "atau" divider between the main and the alternative action.
#[component]
pub fn OrDivider() -> Element {
    rsx! {
        div { class: "flex items-center gap-3 text-12 text-ink-3", "aria-hidden": "true",
            span { class: "h-px flex-1 bg-surface-3" }
            "atau"
            span { class: "h-px flex-1 bg-surface-3" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strength_rejects_short_and_common_passwords() {
        assert_eq!(password_strength(""), 0);
        assert_eq!(password_strength("abc1"), 1);
        assert_eq!(password_strength("rahasia123"), 1);
    }

    #[test]
    fn strength_grows_with_digits_case_and_length() {
        assert_eq!(password_strength("kopisusu"), 1);
        assert_eq!(password_strength("kopisusu7"), 2);
        assert_eq!(password_strength("Kopisusu7"), 3);
        assert_eq!(password_strength("Kopisusu-pagi-7"), 4);
    }

    #[test]
    fn field_error_picks_the_named_field() {
        let errs = vec![FieldError::new("username", "Username sudah dipakai")];
        assert_eq!(field_error(&errs, "username").as_deref(), Some("Username sudah dipakai"));
        assert_eq!(field_error(&errs, "email"), None);
    }
}
