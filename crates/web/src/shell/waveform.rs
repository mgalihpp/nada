//! Waveform seek bar (PlayerBar, full player). Peaks come from `GET /tracks/{id}/waveform`;
//! until they arrive, a flat seeded shape stands in so the bar never jumps in height.

use api_types::TrackId;
use dioxus::prelude::*;

use crate::player::use_player;

/// Max of each bucket, scaled to 0..=1, with a floor so silent parts stay visible.
pub fn bars(peaks: &[u8], n: usize) -> Vec<f32> {
    if n == 0 {
        return Vec::new();
    }
    if peaks.is_empty() {
        return vec![0.35; n];
    }
    (0..n)
        .map(|i| {
            let start = i * peaks.len() / n;
            let end = ((i + 1) * peaks.len() / n).max(start + 1).min(peaks.len());
            let max = peaks[start.min(peaks.len() - 1)..end].iter().copied().max().unwrap_or(0);
            (max as f32 / 255.0).max(0.12)
        })
        .collect()
}

/// Fraction of the bar under `client_x`.
pub fn fraction(client_x: f64, left: f64, width: f64) -> f64 {
    if width <= 0.0 { 0.0 } else { ((client_x - left) / width).clamp(0.0, 1.0) }
}

#[component]
pub fn Waveform(
    /// Element id, unique per instance (used to measure the bar).
    id: String,
    #[props(default = 72)] count: usize,
    #[props(default = 22)] height: u32,
    #[props(default = 2)] gap: u32,
    /// Show the time under the pointer.
    #[props(default = true)]
    hover_time: bool,
) -> Element {
    let player = use_player();
    let track = player.current_id();
    let peaks = use_resource(use_reactive!(|track| async move {
        let Some(id) = track else { return Vec::new() };
        load_peaks(id).await
    }));
    let mut hover = use_signal(|| None::<f64>);
    let mut dragging = use_signal(|| None::<f64>);
    let duration = *player.duration_ms.read();
    let position = *player.position_ms.read();
    let shown = dragging().map(|f| (f * duration as f64) as u32).unwrap_or(position);
    let played = if duration > 0 { shown as f64 / duration as f64 } else { 0.0 };
    let heights = bars(peaks.read().as_deref().unwrap_or(&[]), count);
    let id2 = id.clone();
    let id3 = id.clone();
    let at = move |x: f64, id: &str| crate::platform::dom::rect_x(id).map(|(l, w)| fraction(x, l, w));
    let label = format!("{} dari {}", crate::format::spoken(shown as u64), crate::format::spoken(duration as u64));
    rsx! {
        div {
            id: "{id}",
            class: "group relative flex w-full cursor-pointer touch-none select-none items-center",
            style: "height:{height}px;gap:{gap}px",
            role: "slider",
            tabindex: "0",
            "aria-label": "Posisi lagu",
            "aria-valuemin": "0",
            "aria-valuemax": "{duration / 1000}",
            "aria-valuenow": "{shown / 1000}",
            "aria-valuetext": "{label}",
            onpointerdown: move |e: PointerEvent| {
                if let Some(f) = at(e.client_coordinates().x, &id2) {
                    dragging.set(Some(f));
                }
            },
            onpointermove: move |e: PointerEvent| {
                let f = at(e.client_coordinates().x, &id3);
                if dragging().is_some() {
                    dragging.set(f);
                }
                hover.set(f);
            },
            onpointerup: move |_| {
                if let Some(f) = dragging() {
                    player.seek((f * duration as f64) as u32);
                }
                dragging.set(None);
            },
            onpointerleave: move |_| {
                hover.set(None);
                if let Some(f) = dragging() {
                    player.seek((f * duration as f64) as u32);
                }
                dragging.set(None);
            },
            for (i, h) in heights.iter().enumerate() {
                span {
                    key: "{i}",
                    class: "pointer-events-none flex-1 rounded-full",
                    class: if (i as f64 + 0.5) / count as f64 <= played { "bg-amber" } else { "bg-line" },
                    style: "height:{(h * 100.0).round()}%",
                }
            }
            if hover_time && duration > 0 {
                if let Some(f) = hover() {
                    span {
                        class: "pointer-events-none absolute -top-8 -translate-x-1/2 rounded-6 bg-inverse px-2 py-0.5 text-12 font-bold tabular-nums text-on-inverse",
                        style: "left:{f * 100.0}%",
                        "{crate::format::duration((f * duration as f64) as u64)}"
                    }
                }
            }
        }
    }
}

async fn load_peaks(id: TrackId) -> Vec<u8> {
    crate::api::tracks::waveform(id).await.map(|w| w.peaks).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_take_bucket_maxima_and_keep_a_floor() {
        let peaks: Vec<u8> = (0..200).map(|i| if i == 150 { 255 } else { 0 }).collect();
        let b = bars(&peaks, 4);
        assert_eq!(b.len(), 4);
        assert_eq!(b[3], 1.0, "the loud peak lands in the last quarter");
        assert_eq!(b[0], 0.12, "silence keeps a visible floor");
        assert_eq!(bars(&[], 3), vec![0.35; 3]);
        assert_eq!(bars(&[255], 5).len(), 5, "fewer peaks than bars still fills every bar");
    }

    #[test]
    fn fraction_clamps_to_the_bar() {
        assert_eq!(fraction(150.0, 100.0, 200.0), 0.25);
        assert_eq!(fraction(50.0, 100.0, 200.0), 0.0);
        assert_eq!(fraction(400.0, 100.0, 200.0), 1.0);
    }
}
