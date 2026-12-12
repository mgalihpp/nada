//! Buttons and chips (DS-Komponen "TOMBOL", "CHIP & TAG"). Class strings are whole literals
//! so Tailwind's scanner sees them.

use dioxus::prelude::*;

use super::icon::{Icon, IconName};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Variant {
    #[default]
    Primary,
    Outline,
    Neutral,
    Danger,
    Ghost,
}

impl Variant {
    const fn class(self) -> &'static str {
        match self {
            Variant::Primary => "bg-amber text-night hover:brightness-105",
            Variant::Outline => "border border-line text-ink hover:bg-surface-2",
            Variant::Neutral => "bg-surface-3 text-ink hover:brightness-110",
            Variant::Danger => "bg-danger text-night hover:brightness-105",
            Variant::Ghost => "text-ink hover:bg-surface-2",
        }
    }
}

/// 44 px pill. `loading` shows a spinner and blocks clicks.
#[component]
pub fn Button(
    #[props(default)] variant: Variant,
    #[props(default)] icon: Option<IconName>,
    #[props(default)] loading: bool,
    #[props(default)] disabled: bool,
    #[props(default)] full: bool,
    #[props(default)] small: bool,
    #[props(default)] submit: bool,
    #[props(default)] class: String,
    onclick: Option<EventHandler<MouseEvent>>,
    children: Element,
) -> Element {
    let off = disabled || loading;
    let tone = if off { "bg-surface-3 text-ink-3 cursor-not-allowed" } else { variant.class() };
    let size = if small { "h-9 px-4 text-14" } else { "h-11 px-5 text-15" };
    let width = if full { "w-full" } else { "" };
    rsx! {
        button {
            r#type: if submit { "submit" } else { "button" },
            class: "press inline-flex items-center justify-center gap-2 rounded-full font-bold whitespace-nowrap {size} {tone} {width} {class}",
            disabled: off,
            "aria-busy": loading,
            onclick: move |e| {
                if let Some(h) = &onclick {
                    h.call(e);
                }
            },
            if loading {
                span { class: "size-4 animate-spin rounded-full border-2 border-current border-t-transparent", "aria-hidden": "true" }
            } else if let Some(name) = icon {
                Icon { name, size: 20 }
            }
            {children}
        }
    }
}

/// Round icon-only button with a required label. 44 px touch target by default.
#[component]
pub fn IconButton(
    icon: IconName,
    label: String,
    #[props(default = 44)] size: u32,
    #[props(default = 22)] icon_size: u32,
    #[props(default)] active: bool,
    #[props(default)] pressed: Option<bool>,
    #[props(default)] disabled: bool,
    #[props(default)] class: String,
    onclick: Option<EventHandler<MouseEvent>>,
) -> Element {
    // A caller colour (`class: "text-ink"`) replaces the default tone; two text colours on one
    // element resolve by stylesheet order, not by the order written here.
    let tone = if active {
        "text-amber"
    } else if class.split_whitespace().any(|c| c.starts_with("text-")) {
        ""
    } else {
        "text-ink-2 hover:text-ink"
    };
    let class = if active { class.split_whitespace().filter(|c| !c.starts_with("text-")).collect::<Vec<_>>().join(" ") } else { class };
    rsx! {
        button {
            r#type: "button",
            class: "press inline-flex flex-none items-center justify-center rounded-full disabled:opacity-40 {tone} {class}",
            style: "width:{size}px;height:{size}px",
            "aria-label": "{label}",
            title: "{label}",
            "aria-pressed": pressed.map(|p| p.to_string()),
            disabled,
            onclick: move |e| {
                e.stop_propagation();
                if let Some(h) = &onclick {
                    h.call(e);
                }
            },
            // Icons that flip with state (play/pause, like) animate the change; keyed so the
            // animation replays on every flip.
            match swap_anim(icon) {
                Some(anim) => rsx! {
                    span { key: "{icon:?}", class: "inline-flex {anim}", Icon { name: icon, size: icon_size } }
                },
                None => rsx! { Icon { name: icon, size: icon_size } },
            }
        }
    }
}

/// The animation an icon gets when it replaces its pair, if it is one of a pair.
fn swap_anim(icon: IconName) -> Option<&'static str> {
    match icon {
        IconName::Play | IconName::Pause => Some("anim-swap"),
        IconName::HeartFilled => Some("anim-pop"),
        IconName::Heart => Some(""),
        _ => None,
    }
}

/// 34 px filter chip.
#[component]
pub fn Chip(label: String, #[props(default)] active: bool, onclick: Option<EventHandler<MouseEvent>>) -> Element {
    let tone = if active { "bg-inverse text-on-inverse" } else { "bg-surface-2 text-ink hover:bg-surface-3" };
    rsx! {
        button {
            r#type: "button",
            class: "press h-[34px] flex-none rounded-full px-4 text-14 font-semibold transition-colors duration-200 {tone}",
            "aria-pressed": active,
            onclick: move |e| {
                if let Some(h) = &onclick {
                    h.call(e);
                }
            },
            "{label}"
        }
    }
}

/// 24 px tag, e.g. "Diunduh", "Privat".
#[component]
pub fn Tag(label: String, #[props(default)] accent: bool) -> Element {
    let tone = if accent { "bg-amber-dark text-amber-soft" } else { "bg-surface-3 text-ink-2" };
    rsx! {
        span { class: "inline-flex h-6 items-center rounded-6 px-2 text-12 font-bold {tone}", "{label}" }
    }
}
