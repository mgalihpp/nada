//! Riwayat putar. GET /me/history, newest first, grouped by the user's local day, with
//! "Muat lagi" for older pages. Playing a row queues everything loaded from that row on.

use api_types::{HistoryEntry, Page, PageQuery, PlayContext, PlaySource};
use dioxus::prelude::*;

use crate::player::use_player;
use crate::prefs::use_prefs;
use crate::routes::Route;
use crate::store::use_store;
use crate::ui::button::{Button, IconButton, Variant};
use crate::ui::icon::{Icon, IconName};
use crate::ui::state::{EmptyState, ErrorState, Skeleton, SkeletonRows};
use crate::ui::toast::use_toaster;
use crate::ui::track::TrackRow;

const PAGE: u32 = 50;
/// Banner tint, like the category pages ("Paling diputar", "Baru diunggah").
const TINT: &str = "#2F5D8A";
const DAY: i64 = 86_400;
const WEEKDAYS: [&str; 7] = ["Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu"];
const MONTHS: [&str; 12] =
    ["Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November", "Desember"];

/// Local calendar day number of a unix time.
fn local_day(unix: i64, offset: i64) -> i64 {
    (unix + offset).div_euclid(DAY)
}

/// "Hari ini", "Kemarin", "Senin, 7 Desember", or with the year when it is not this year.
pub fn day_label(unix: i64, now: i64, offset: i64) -> String {
    let (day, today) = (local_day(unix, offset), local_day(now, offset));
    match today - day {
        0 => return "Hari ini".into(),
        1 => return "Kemarin".into(),
        _ => {}
    }
    let at = |t: i64| time::OffsetDateTime::from_unix_timestamp(t + offset).unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
    let (d, n) = (at(unix), at(now));
    let base = format!("{}, {} {}", WEEKDAYS[d.weekday().number_days_from_monday() as usize], d.day(), MONTHS[d.month() as usize - 1]);
    if d.year() == n.year() { base } else { format!("{base} {}", d.year()) }
}

/// Consecutive entries sharing a local day: (label, index of the first entry, count).
pub fn group_by_day(times: &[i64], now: i64, offset: i64) -> Vec<(String, usize, usize)> {
    let mut groups: Vec<(i64, String, usize, usize)> = Vec::new();
    for (i, &t) in times.iter().enumerate() {
        let day = local_day(t, offset);
        match groups.last_mut() {
            Some((d, _, _, n)) if *d == day => *n += 1,
            _ => groups.push((day, day_label(t, now, offset), i, 1)),
        }
    }
    groups.into_iter().map(|(_, label, start, n)| (label, start, n)).collect()
}

/// "14.32", local time.
fn clock(unix: i64, offset: i64) -> String {
    let s = (unix + offset).rem_euclid(DAY);
    format!("{:02}.{:02}", s / 3600, (s / 60) % 60)
}

/// Older pages loaded with "Muat lagi", tagged with the epoch they belong to so a refetch of
/// page one never shows stale rows after it.
#[derive(Clone, Default)]
struct More {
    epoch: u64,
    items: Vec<HistoryEntry>,
    cursor: Option<String>,
}

#[component]
pub fn HistoryPage() -> Element {
    let store = use_store();
    let player = use_player();
    let prefs = use_prefs();
    let toaster = use_toaster();
    let mut more = use_signal(More::default);
    let mut loading_more = use_signal(|| false);
    let mut first = use_resource(move || {
        let _ = store.epoch();
        async move { crate::api::player::history(&PageQuery { cursor: None, limit: Some(PAGE) }).await }
    });
    let private = prefs.settings.read().private_session;
    let nav = use_navigator();
    use_effect(|| crate::platform::dom::set_title("Riwayat putar | Nada"));

    let body = match &*first.read() {
        None => rsx! {
            div { class: "px-4 lg:px-8", Skeleton { class: "mb-3 h-5 w-24" } }
            SkeletonRows { count: 8 }
        },
        Some(Err(e)) => rsx! { ErrorState { error: e.clone(), on_retry: move |_| first.restart() } },
        Some(Ok(page)) if page.items.is_empty() => rsx! {
            EmptyState {
                icon: IconName::Clock,
                title: "Belum ada riwayat",
                body: if private { "Sesi pribadi lagi nyala, jadi lagu yang kamu putar nggak dicatat." } else { "Lagu yang kamu putar bakal muncul di sini." },
                Link { to: Route::Home {}, class: "press inline-flex h-11 items-center rounded-full bg-amber px-5 text-15 font-bold text-night", "Cari lagu" }
            }
        },
        Some(Ok(page)) => {
            let epoch = store.epoch();
            let extra = more.read().clone();
            let fresh = extra.epoch == epoch && !extra.items.is_empty();
            let mut entries = page.items.clone();
            let cursor = if fresh {
                entries.extend(extra.items);
                extra.cursor
            } else {
                page.next_cursor.clone()
            };
            let offset = crate::platform::a_clock::utc_offset_seconds();
            let now = crate::platform::now_unix();
            let times: Vec<i64> = entries.iter().map(|e| e.played_at.unix_timestamp()).collect();
            let groups = group_by_day(&times, now, offset);
            let tracks: Vec<_> = entries.iter().map(|e| e.track.clone()).collect();
            let load_more = move |_| {
                let Some(c) = cursor.clone() else { return };
                loading_more.set(true);
                spawn(async move {
                    match crate::api::player::history(&PageQuery { cursor: Some(c), limit: Some(PAGE) }).await {
                        Ok(Page { items, next_cursor }) => {
                            let mut m = more.write();
                            if m.epoch != epoch {
                                *m = More { epoch, ..More::default() };
                            }
                            m.items.extend(items);
                            m.cursor = next_cursor;
                        }
                        Err(e) => toaster.error(e.message()),
                    }
                    loading_more.set(false);
                });
            };
            let has_more = if fresh { more.read().cursor.is_some() } else { page.next_cursor.is_some() };
            let context = PlayContext { source: PlaySource::Other, label: "Riwayat putar".into(), href: Some("/history".into()) };
            let (play_tracks, play_ctx) = (tracks.clone(), context.clone());
            let (shuffle_tracks, shuffle_ctx) = (tracks.clone(), context);
            rsx! {
                div { class: "flex items-center gap-3 px-5 pt-1 pb-5 lg:px-7",
                    button {
                        r#type: "button",
                        class: "press flex size-14 items-center justify-center rounded-full bg-amber text-night shadow-card hover:brightness-105",
                        "aria-label": "Putar semua riwayat",
                        onclick: move |_| player.play_list(play_tracks.clone(), 0, play_ctx.clone()),
                        Icon { name: IconName::Play, size: 26 }
                    }
                    IconButton {
                        icon: IconName::Shuffle,
                        label: "Putar acak",
                        icon_size: 26,
                        onclick: move |_| {
                            let n = shuffle_tracks.len();
                            let start = (crate::platform::random_seed() % n as u64) as usize;
                            player.play_list(shuffle_tracks.clone(), start, shuffle_ctx.clone());
                            if !player.queue.peek().shuffle() {
                                player.toggle_shuffle();
                            }
                        },
                    }
                }
                for (label, start, n) in groups {
                    section { key: "{start}", class: "pb-4", "aria-label": "{label}",
                        h2 { class: "px-4 pb-2 text-15 font-extrabold text-ink lg:px-8", "{label}" }
                        div { class: "flex flex-col px-2 lg:px-6", role: "list",
                            for i in start..start + n {
                                div { key: "{i}", class: "flex items-center",
                                    div { class: "min-w-0 flex-1",
                                        TrackRow {
                                            track: entries[i].track.clone(),
                                            on_play: {
                                                let tracks = tracks.clone();
                                                move |_| player.play_list(tracks.clone(), i, PlayContext { source: PlaySource::Other, label: "Riwayat putar".into(), href: Some("/history".into()) })
                                            },
                                        }
                                    }
                                    span { class: "hidden w-14 flex-none text-right text-13 text-ink-3 tabular-nums lg:block", "{clock(times[i], offset)}" }
                                }
                            }
                        }
                    }
                }
                if has_more {
                    div { class: "flex justify-center py-4",
                        Button { variant: Variant::Outline, loading: loading_more(), onclick: load_more, "Muat lagi" }
                    }
                }
            }
        }
    };
    rsx! {
        div { class: "pb-6",
            header {
                class: "dark banner anim-fade flex flex-col gap-2.5 px-5 pt-4 pb-5 lg:px-7 lg:pt-10 lg:pb-7",
                style: "--tint:{TINT}",
                IconButton {
                    icon: IconName::Back,
                    label: "Kembali",
                    class: "bg-black/30 text-white lg:hidden",
                    onclick: move |_| nav.go_back(),
                }
                span { class: "hidden text-12 font-bold tracking-[.08em] lg:block", "RIWAYAT" }
                h1 { class: "text-[44px] leading-none font-extrabold tracking-[-0.03em] lg:text-[72px] lg:leading-[76px]", "Riwayat putar" }
                p { class: "banner-text max-w-[640px] text-14 leading-relaxed text-white/85 lg:text-15", "Lagu yang kamu putar, terbaru di atas." }
            }
            div { class: "banner-fade lg:[--fade-to:var(--surface-1)]", style: "--tint:{TINT}", "aria-hidden": "true" }
            {body}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIB: i64 = 7 * 3600;
    // 2026-12-12 10:00 WIB.
    const NOW: i64 = 1_797_044_400;

    #[test]
    fn a_play_after_local_midnight_counts_as_today() {
        // 2026-12-12 01:00 WIB is still 2026-12-11 in UTC.
        let early = NOW - 9 * 3600;
        assert_eq!(day_label(early, NOW, WIB), "Hari ini");
        assert_eq!(day_label(early, NOW, 0), "Kemarin");
    }

    #[test]
    fn older_days_get_weekday_and_date_and_other_years_the_year() {
        assert_eq!(day_label(NOW - DAY, NOW, WIB), "Kemarin");
        assert_eq!(day_label(NOW - 2 * DAY, NOW, WIB), "Kamis, 10 Desember");
        assert_eq!(day_label(NOW - 365 * DAY, NOW, WIB), "Jumat, 12 Desember 2025");
    }

    #[test]
    fn groups_split_on_local_day_boundaries() {
        let times = [NOW, NOW - 3600, NOW - 11 * 3600, NOW - 2 * DAY];
        let groups = group_by_day(&times, NOW, WIB);
        assert_eq!(groups, vec![("Hari ini".to_string(), 0, 2), ("Kemarin".to_string(), 2, 1), ("Kamis, 10 Desember".to_string(), 3, 1)]);
        assert_eq!(clock(NOW, WIB), "10.00");
    }
}
