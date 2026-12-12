//! Synced lyrics. The active line comes from `api_types::lrc::active_line` and scrolls into
//! view; tapping a timed line seeks there.

use std::collections::HashMap;
use std::rc::Rc;

use dioxus::prelude::*;

use crate::player::use_player;
use crate::ui::icon::{Icon, IconName};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LyricsSize {
    /// Right panel.
    Panel,
    /// Full player (D10/M13).
    Full,
}

#[component]
pub fn Lyrics(size: LyricsSize) -> Element {
    let player = use_player();
    let track = player.current();
    let id = track.as_ref().filter(|t| t.has_lyrics).map(|t| t.id);
    let lyrics = use_resource(use_reactive!(|id| async move {
        match id {
            Some(id) => crate::api::tracks::lyrics(id).await.ok(),
            None => None,
        }
    }));
    let pos = *player.position_ms.read();
    let active = lyrics.read().as_ref().and_then(|l| l.as_ref()).and_then(|l| api_types::lrc::active_line(&l.lines, pos));
    let mut refs = use_signal(HashMap::<usize, Rc<MountedData>>::new);
    use_effect(use_reactive!(|active| {
        if let Some(el) = active.and_then(|i| refs.peek().get(&i).cloned()) {
            spawn(async move {
                let opts = ScrollToOptions { vertical: ScrollLogicalPosition::Center, ..ScrollToOptions::default() };
                let _ = el.scroll_to_with_options(opts).await;
            });
        }
    }));
    let (line_cls, active_cls, dim_cls) = match size {
        LyricsSize::Panel => ("text-20 leading-snug", "text-ink", "text-ink/45"),
        LyricsSize::Full => ("text-24 leading-tight lg:text-[30px]", "text-ink lg:text-[34px]", "text-ink/40"),
    };
    let Some(track) = track else {
        return rsx! { LyricsEmpty { size, text: "Putar lagu dulu buat lihat liriknya." } };
    };
    if !track.has_lyrics {
        return rsx! { LyricsEmpty { size, text: "Lagu ini belum ada liriknya." } };
    }
    let data = lyrics.read().clone();
    let Some(Some(l)) = data else {
        return rsx! {
            div { class: "flex flex-col gap-3 p-4", "aria-label": "Memuat lirik", role: "status",
                for i in 0..6 {
                    div { key: "{i}", class: "skeleton h-6 rounded-6", style: "width:{50 + (i * 37) % 45}%" }
                }
            }
        };
    };
    let timed = l.lines.iter().any(|x| x.time_ms > 0);
    if !timed {
        let text = l.lrc.clone().unwrap_or_else(|| l.lines.iter().map(|x| x.text.as_str()).collect::<Vec<_>>().join("\n"));
        return rsx! { p { class: "whitespace-pre-line p-4 font-extrabold {line_cls} text-ink", "{text}" } };
    }
    rsx! {
        div { class: "flex flex-col gap-4 p-4 font-extrabold", "aria-live": "off",
            for (i, line) in l.lines.iter().enumerate() {
                button {
                    key: "{i}",
                    class: format!(
                        "origin-left text-left transition-[color,font-size] duration-200 hover:text-ink {line_cls} {}",
                        if Some(i) == active { active_cls } else { dim_cls },
                    ),
                    "aria-current": if Some(i) == active { "true" },
                    onmounted: move |e: MountedEvent| {
                        refs.write().insert(i, e.data());
                    },
                    onclick: {
                        let t = line.time_ms;
                        move |_| player.seek(t)
                    },
                    if line.text.is_empty() {
                        "♪"
                    } else {
                        "{line.text}"
                    }
                }
            }
        }
    }
}

/// No lyrics to show. In the full player it fills the space with a calm, centred note, so the
/// wide desktop column doesn't look forgotten.
#[component]
fn LyricsEmpty(size: LyricsSize, text: &'static str) -> Element {
    match size {
        LyricsSize::Panel => rsx! { p { class: "p-4 text-15 text-ink-2", "{text}" } },
        LyricsSize::Full => rsx! {
            div { class: "anim-fade flex h-full min-h-48 flex-col items-center justify-center gap-3 p-6 text-center",
                span { class: "grid size-16 place-items-center rounded-full bg-white/[.06] text-ink-3",
                    Icon { name: IconName::Lyrics, size: 28 }
                }
                p { class: "text-18 font-bold text-ink", "{text}" }
                p { class: "text-14 text-ink-2", "Santai aja, musiknya tetap jalan." }
            }
        },
    }
}
