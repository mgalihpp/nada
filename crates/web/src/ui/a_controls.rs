//! Settings controls (D14, M21) and the user avatar (D13, M20).

use dioxus::prelude::*;

/// 44x24 switch. A real button with `role="switch"`, so Space and Enter toggle it.
#[component]
pub fn Switch(label: String, on: bool, onchange: EventHandler<bool>) -> Element {
    let track = if on { "bg-amber" } else { "bg-line" };
    let knob = if on { "left-[22px] bg-night" } else { "left-0.5 bg-ink light:bg-white light:shadow-card" };
    rsx! {
        button {
            r#type: "button",
            role: "switch",
            class: "press relative h-6 w-11 flex-none rounded-full transition-colors duration-150 {track}",
            "aria-checked": on,
            "aria-label": "{label}",
            onclick: move |_| onchange.call(!on),
            span { class: "absolute top-0.5 size-5 rounded-full shadow-sm transition-[left] duration-300 ease-[cubic-bezier(.34,1.56,.64,1)] {knob}" }
        }
    }
}

/// Pill radio group (Gelap / Terang / Sistem). Arrow keys move between options.
#[component]
pub fn Segmented(label: String, options: Vec<(String, String)>, value: String, onchange: EventHandler<String>) -> Element {
    let idx = options.iter().position(|(v, _)| *v == value).unwrap_or(0);
    let n = options.len();
    let values: Vec<String> = options.iter().map(|(v, _)| v.clone()).collect();
    rsx! {
        div {
            role: "radiogroup",
            "aria-label": "{label}",
            class: "flex flex-none rounded-full bg-surface-2 p-[3px]",
            onkeydown: move |e: KeyboardEvent| {
                let step = match e.key() {
                    Key::ArrowRight | Key::ArrowDown => 1,
                    Key::ArrowLeft | Key::ArrowUp => n - 1,
                    _ => return,
                };
                e.prevent_default();
                onchange.call(values[(idx + step) % n].clone());
            },
            for (i, (v, text)) in options.into_iter().enumerate() {
                button {
                    key: "{v}",
                    r#type: "button",
                    role: "radio",
                    "aria-checked": i == idx,
                    tabindex: if i == idx { "0" } else { "-1" },
                    class: if i == idx { "press h-[34px] max-[359px]:h-[30px] rounded-full bg-inverse px-3.5 text-13 max-[359px]:px-2.5 max-[359px]:text-12 font-bold text-on-inverse" } else { "press h-[34px] max-[359px]:h-[30px] rounded-full px-3.5 text-13 max-[359px]:px-2.5 max-[359px]:text-12 font-bold text-ink hover:bg-surface-3" },
                    onclick: move |_| onchange.call(v.clone()),
                    "{text}"
                }
            }
        }
    }
}

/// Avatar image, or the first letter of the name on lilac.
#[component]
pub fn Avatar(name: String, url: Option<String>, size: u32, #[props(default)] class: String) -> Element {
    let initial = name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    let font = size * 2 / 5;
    rsx! {
        span {
            class: "flex flex-none items-center justify-center overflow-hidden rounded-full bg-lilac font-extrabold text-lilac-ink {class}",
            style: "width:{size}px;height:{size}px;font-size:{font}px",
            "aria-hidden": "true",
            if let Some(src) = url {
                img { class: "size-full object-cover", src, alt: "", draggable: "false" }
            } else {
                "{initial}"
            }
        }
    }
}
