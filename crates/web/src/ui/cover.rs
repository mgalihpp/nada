//! Cover art: an image, a 2x2 mosaic of track covers, or a generated placeholder seeded by
//! the item's id so the same song always gets the same art.

use api_types::{AlbumSummary, ArtistSummary, PlaylistSummary, TrackSummary};
use dioxus::prelude::*;

#[derive(Debug, Clone, PartialEq)]
pub enum Art {
    Image { small: String, medium: String, large: String },
    Mosaic(Vec<String>),
    Placeholder(u64),
}

impl Art {
    fn from_cover(cover: Option<&api_types::Cover>, seed: &str) -> Art {
        match cover {
            Some(c) => Art::Image { small: c.small.clone(), medium: c.medium.clone(), large: c.large.clone() },
            None => Art::Placeholder(hash(seed)),
        }
    }

    pub fn track(t: &TrackSummary) -> Art {
        Art::from_cover(t.cover.as_ref(), &t.id.to_string())
    }

    pub fn album(a: &AlbumSummary) -> Art {
        Art::from_cover(a.cover.as_ref(), &a.id.to_string())
    }

    pub fn playlist(p: &PlaylistSummary) -> Art {
        if p.cover.is_none() && p.mosaic.len() >= 4 {
            return Art::Mosaic(p.mosaic.iter().take(4).cloned().collect());
        }
        if p.cover.is_none()
            && let Some(first) = p.mosaic.first()
        {
            return Art::Image { small: first.clone(), medium: first.clone(), large: first.clone() };
        }
        Art::from_cover(p.cover.as_ref(), &p.id.to_string())
    }

    pub fn artist(a: &ArtistSummary) -> Art {
        match &a.image_url {
            Some(u) => Art::Image { small: u.clone(), medium: u.clone(), large: u.clone() },
            None => Art::Placeholder(hash(&a.id.to_string())),
        }
    }

    pub fn seeded(key: &str) -> Art {
        Art::Placeholder(hash(key))
    }
}

/// FNV-1a; stable across builds, unlike `DefaultHasher`.
pub fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// The twelve placeholder palettes from the design: background, shape, accent.
const PALETTES: [(&str, &str, &str); 12] = [
    ("#2B1B4F", "#A99BFF", "#FFB13D"),
    ("#2A2113", "#FFB13D", "#FFD08A"),
    ("#10302A", "#4ADE80", "#F4F2EE"),
    ("#3B1520", "#FF6B6B", "#FFD08A"),
    ("#14233D", "#6CA8FF", "#A99BFF"),
    ("#1C1F27", "#F4F2EE", "#FFB13D"),
    ("#3A2A12", "#FFD08A", "#FF6B6B"),
    ("#1B1640", "#FFB13D", "#A99BFF"),
    ("#0F2A33", "#5FD4E8", "#FFD08A"),
    ("#33183A", "#E58BFF", "#4ADE80"),
    ("#262A34", "#A8ADB8", "#FFB13D"),
    ("#402A12", "#FF9A3D", "#F4F2EE"),
];

#[component]
fn Placeholder(seed: u64) -> Element {
    let (bg, shape, accent) = PALETTES[(seed % 12) as usize];
    let kind = (seed / 12) % 4;
    let cx = 30 + (seed >> 8) % 40;
    let cy = 30 + (seed >> 16) % 40;
    rsx! {
        svg {
            class: "absolute inset-0 size-full",
            view_box: "0 0 100 100",
            preserve_aspect_ratio: "xMidYMid slice",
            "aria-hidden": "true",
            rect { width: "100", height: "100", fill: bg }
            match kind {
                0 => rsx! { circle { cx: "{cx}", cy: "{cy}", r: "26", fill: shape } },
                1 => rsx! { circle { cx: "{cx}", cy: "{cy}", r: "24", fill: "none", stroke: shape, stroke_width: "10" } },
                2 => rsx! { rect { x: "0", y: "{cy}", width: "100", height: "18", fill: shape } },
                _ => rsx! { path { d: "M0 100 L{cx} {cy} L100 100Z", fill: shape } },
            }
            circle { cx: "{100 - cx}", cy: "{100 - cy / 2}", r: "6", fill: accent }
        }
    }
}

/// Square cover. `size` picks the image rendition; layout size comes from `class`.
#[component]
pub fn Cover(
    art: Art,
    #[props(default = 48)] size: u32,
    #[props(default)] round: bool,
    #[props(default)] class: String,
) -> Element {
    let shape = if round { "rounded-full" } else if size <= 56 { "rounded-6" } else { "rounded-8" };
    rsx! {
        div { class: "relative flex-none overflow-hidden bg-surface-3 {shape} {class}", "aria-hidden": "true",
            match art {
                Art::Image { small, medium, large } => {
                    let src = if size <= 64 { small } else if size <= 300 { medium } else { large };
                    rsx! { img { class: "absolute inset-0 size-full object-cover", src, alt: "", loading: "lazy", decoding: "async", draggable: "false" } }
                }
                Art::Mosaic(urls) => rsx! {
                    div { class: "absolute inset-0 grid grid-cols-2 grid-rows-2",
                        for (i, u) in urls.into_iter().enumerate() {
                            img { key: "{i}", class: "size-full object-cover", src: u, alt: "", loading: "lazy", draggable: "false" }
                        }
                    }
                },
                Art::Placeholder(seed) => rsx! { Placeholder { seed } },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_seed_is_stable_and_spreads() {
        assert_eq!(hash("abc"), hash("abc"));
        let variants: std::collections::HashSet<u64> = (0..200).map(|i| hash(&format!("track-{i}")) % 12).collect();
        assert_eq!(variants.len(), 12, "every palette gets used");
    }
}
