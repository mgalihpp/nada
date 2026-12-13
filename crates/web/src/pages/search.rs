//! Cari (D03, D04, M06, M07). With no query: recent searches and the "Jelajah semua" tiles.
//! With a query (the `q` param the top bar sets, or the mobile box here): live results 200 ms
//! after the last keystroke, filter chips, a top result and sections of five that open the
//! typed view with paging. Opening a result records it in the recent searches.

use api_types::{PlayContext, PlaySource, RecentSearch, SearchHit, SearchQuery, SearchResults, TrackSummary};
use dioxus::prelude::*;

use crate::player::use_player;
use crate::routes::Route;
use crate::store::use_store;
use crate::ui::b_browse::{browse_tiles, BrowseGrid};
use crate::ui::b_hits::{hit_art, hit_round, hit_route, hit_subtitle, hit_title, recent_input, Filter, HitRow, RecentTile, TopHitCard};
use crate::ui::b_tile::{MediaTile, SectionHead, TileAction, TileShelf, TileShelfSkeleton};
use crate::ui::button::{Button, Chip, IconButton, Variant};
use crate::ui::icon::{Icon, IconName};
use crate::ui::layer::use_ui;
use crate::ui::state::{EmptyState, ErrorState, Skeleton, SkeletonRows};

const MOBILE_INPUT_ID: &str = "search-mobile";
/// Items per section in the "Semua" view (the API sends at most five).
const SECTION: usize = 5;

/// Mobile "Semua" list (M07): the top result, then up to five of each kind, without repeating
/// the top result.
pub fn mixed(r: &SearchResults) -> Vec<SearchHit> {
    let mut out: Vec<SearchHit> = r.top.iter().cloned().collect();
    let rest = r
        .tracks
        .items
        .iter()
        .take(SECTION)
        .cloned()
        .map(SearchHit::Track)
        .chain(r.artists.items.iter().take(SECTION).cloned().map(SearchHit::Artist))
        .chain(r.playlists.items.iter().take(SECTION).cloned().map(SearchHit::Playlist))
        .chain(r.albums.items.iter().take(SECTION).cloned().map(SearchHit::Album))
        .chain(r.uploads.items.iter().take(SECTION).cloned().map(SearchHit::Track))
        .chain(r.users.items.iter().take(SECTION).cloned().map(SearchHit::User));
    for hit in rest {
        if !out.contains(&hit) {
            out.push(hit);
        }
    }
    out
}

/// The page a typed filter reads, as hits, with its cursor.
pub fn typed(r: &SearchResults, f: Filter) -> (Vec<SearchHit>, Option<String>) {
    fn page<T: Clone>(p: &api_types::Page<T>, wrap: fn(T) -> SearchHit) -> (Vec<SearchHit>, Option<String>) {
        (p.items.iter().cloned().map(wrap).collect(), p.next_cursor.clone())
    }
    match f {
        Filter::All | Filter::Tracks => page(&r.tracks, SearchHit::Track),
        Filter::Artists => page(&r.artists, SearchHit::Artist),
        Filter::Albums => page(&r.albums, SearchHit::Album),
        Filter::Playlists => page(&r.playlists, SearchHit::Playlist),
        Filter::Uploads => page(&r.uploads, SearchHit::Track),
        Filter::Users => page(&r.users, SearchHit::User),
    }
}

pub fn no_results(r: &SearchResults) -> bool {
    r.top.is_none()
        && r.tracks.items.is_empty()
        && r.artists.items.is_empty()
        && r.albums.items.is_empty()
        && r.playlists.items.is_empty()
        && r.uploads.items.is_empty()
        && r.users.items.is_empty()
}

fn tracks_of(hits: &[SearchHit]) -> Vec<TrackSummary> {
    hits.iter()
        .filter_map(|h| match h {
            SearchHit::Track(t) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

/// Typed-view pages past the first, tagged with the query and filter they belong to.
#[derive(Clone, Default, PartialEq)]
struct More {
    key: Option<(String, Filter)>,
    hits: Vec<SearchHit>,
    cursor: Option<String>,
    loading: bool,
}

/// What every result does when opened: remember it, then play it or open its page.
#[derive(Clone, Copy, PartialEq)]
struct Opener {
    recent_bump: Signal<u64>,
}

impl Opener {
    fn remember(self, hit: &SearchHit) {
        let input = recent_input(hit);
        let mut bump = self.recent_bump;
        // Opening a result usually navigates away and unmounts this page, so the request must
        // outlive it; the refresh only matters while the page is still there.
        dioxus::core::spawn_forever(async move {
            if crate::api::search::add_recent(&input).await.is_ok()
                && let Ok(mut b) = bump.try_write()
            {
                *b += 1;
            }
        });
    }
}

#[component]
pub fn SearchPage(q: String) -> Element {
    let ui = use_ui();
    let recent_bump = use_signal(|| 0_u64);
    let opener = Opener { recent_bump };
    use_effect(|| crate::platform::dom::set_title("Cari | Nada"));

    // Ctrl/Cmd+K on a narrow screen lands here; the top bar's box is hidden, so focus ours.
    let seen = use_hook(|| *ui.search_focus.peek());
    use_effect(move || {
        let n = *ui.search_focus.read();
        if n != seen && crate::platform::dom::viewport().0 < 1024.0 {
            crate::platform::dom::focus(MOBILE_INPUT_ID);
        }
    });

    let query = q.trim().to_string();
    rsx! {
        div { class: "flex flex-col gap-[22px] px-5 pt-1 pb-6 lg:gap-7 lg:px-7",
            // The box sits outside the branch so it keeps focus while the view flips between
            // browse and results.
            if query.is_empty() {
                h1 { class: "flex min-h-11 items-center text-24 font-extrabold tracking-tight text-ink lg:hidden", "Cari" }
            }
            MobileSearchBox { q: q.clone() }
            if query.is_empty() {
                Browse { opener }
            } else {
                Results { q: query, opener }
            }
        }
    }
}

/// M06/M07 search box; the desktop one lives in the top bar.
#[component]
fn MobileSearchBox(q: String) -> Element {
    let nav = use_navigator();
    let active = !q.is_empty();
    let field = if active {
        "h-11 bg-surface-3 pr-10 pl-11 text-ink placeholder:text-ink-2"
    } else {
        "h-12 bg-inverse pl-12 font-semibold text-on-inverse placeholder:text-[#5C616C] light:bg-surface-2 light:text-ink light:placeholder:text-ink-3"
    };
    let glyph = if active { "left-3 text-ink-2" } else { "left-3.5 text-on-inverse light:text-ink" };
    // Pulled up under the "Cari" heading only. With a query the heading is gone and the box is
    // the first thing in the scroll area, where a negative margin would clip its top edge.
    let pull = if active { "" } else { "-mt-2" };
    rsx! {
        div { class: "{pull} flex items-center gap-2.5 lg:hidden",
            form { class: "relative flex-1", role: "search", onsubmit: move |e| e.prevent_default(),
                Icon { name: IconName::Search, size: if active { 20 } else { 22 }, class: "pointer-events-none absolute top-1/2 -translate-y-1/2 {glyph}" }
                input {
                    id: MOBILE_INPUT_ID,
                    r#type: "search",
                    class: "w-full rounded-10 text-15 caret-amber [&::-webkit-search-cancel-button]:hidden {field}",
                    placeholder: "Lagu, artis, album, atau playlist",
                    "aria-label": "Cari lagu, artis, album, atau playlist",
                    autocomplete: "off",
                    value: "{q}",
                    oninput: move |e| {
                        nav.replace(Route::search(e.value()));
                    },
                }
                if active {
                    IconButton {
                        icon: IconName::Close,
                        label: "Hapus teks",
                        size: 36,
                        icon_size: 16,
                        class: "absolute top-1/2 right-1 -translate-y-1/2",
                        onclick: move |_| {
                            nav.replace(Route::search(""));
                            crate::platform::dom::focus(MOBILE_INPUT_ID);
                        },
                    }
                }
            }
            if active {
                button {
                    r#type: "button",
                    class: "press h-11 text-15 font-bold text-ink",
                    onclick: move |_| {
                        nav.replace(Route::search(""));
                    },
                    "Batal"
                }
            }
        }
    }
}

// ------------------------------------------------------------------ browse

#[component]
fn Browse(opener: Opener) -> Element {
    let store = use_store();
    let mut bump = opener.recent_bump;
    let mut recent = use_resource(move || {
        let _ = (store.epoch(), bump());
        async move { crate::api::search::recent().await }
    });
    let mut cats = use_resource(move || {
        let _ = store.epoch();
        async move { crate::api::catalog::categories().await }
    });
    let toaster = crate::ui::toast::use_toaster();
    let recent_state = recent.read().clone();
    let cats_state = cats.read().clone();
    rsx! {
        match recent_state {
            Some(Ok(list)) if !list.is_empty() => rsx! {
                section { class: "flex flex-col gap-3 lg:gap-3.5",
                    div { class: "flex items-baseline justify-between",
                        h2 { class: "text-20 font-extrabold tracking-tight text-ink lg:text-22", "Pencarian terakhir" }
                        button {
                            r#type: "button",
                            class: "press rounded-6 text-13 font-bold text-ink-2 hover:text-ink",
                            onclick: move |_| {
                                spawn(async move {
                                    match crate::api::search::clear_recent().await {
                                        Ok(_) => *bump.write() += 1,
                                        Err(e) => toaster.error(e.message()),
                                    }
                                });
                            },
                            "Hapus semua"
                        }
                    }
                    div { class: "no-scrollbar -mr-5 flex gap-4 overflow-x-auto pr-5 lg:mr-0 lg:grid lg:grid-cols-6 lg:pr-0",
                        for r in list {
                            Recent { key: "{r.id}", recent: r, opener }
                        }
                    }
                }
            },
            Some(Err(e)) => rsx! { ErrorState { title: "Riwayat pencarian belum bisa ditampilin", error: Some(e), on_retry: move |_| recent.restart() } },
            None => rsx! { TileShelfSkeleton {} },
            _ => rsx! {},
        }
        section { class: "flex flex-col gap-3 lg:gap-3.5",
            SectionHead { title: "Jelajah semua" }
            match cats_state {
                Some(Ok(list)) => rsx! { BrowseGrid { tiles: browse_tiles(&list) } },
                Some(Err(e)) => rsx! { ErrorState { error: Some(e), on_retry: move |_| cats.restart() } },
                None => rsx! {
                    div { class: "grid grid-cols-2 gap-2.5 lg:grid-cols-4 lg:gap-4", role: "status", "aria-label": "Memuat kategori",
                        for i in 0..8 {
                            Skeleton { key: "{i}", class: "h-24 rounded-10 lg:h-28 lg:rounded-12" }
                        }
                    }
                },
            }
        }
    }
}

#[component]
fn Recent(recent: RecentSearch, opener: Opener) -> Element {
    let nav = use_navigator();
    let player = use_player();
    let toaster = crate::ui::toast::use_toaster();
    let mut bump = opener.recent_bump;
    let id = recent.id;
    let remove = move |_| {
        spawn(async move {
            match crate::api::search::delete_recent(id).await {
                Ok(_) => *bump.write() += 1,
                Err(e) => toaster.error(e.message()),
            }
        });
    };
    match (recent.item, recent.query) {
        (Some(hit), _) => {
            let title = hit_title(&hit);
            let subtitle = hit_subtitle(&hit);
            let art = hit_art(&hit);
            let round = hit_round(&hit);
            rsx! {
                RecentTile {
                    title,
                    subtitle,
                    art: Some(art),
                    round,
                    on_open: move |_| {
                        opener.remember(&hit);
                        match (&hit, hit_route(&hit)) {
                            (_, Some(r)) => {
                                nav.push(r);
                            }
                            (SearchHit::Track(t), None) => {
                                player.play_track(t.clone(), PlayContext { source: PlaySource::Search, label: "Pencarian terakhir".into(), href: Some("/search".into()) })
                            }
                            _ => {}
                        }
                    },
                    on_remove: remove,
                }
            }
        }
        (None, Some(text)) => rsx! {
            RecentTile {
                title: text.clone(),
                subtitle: "Pencarian",
                art: None,
                on_open: move |_| {
                    nav.replace(Route::search(text.clone()));
                },
                on_remove: remove,
            }
        },
        (None, None) => rsx! {},
    }
}

// ------------------------------------------------------------------ results

#[component]
fn Results(q: String, opener: Opener) -> Element {
    let store = use_store();
    let toaster = crate::ui::toast::use_toaster();
    let mut filter = use_signal(|| Filter::All);
    let mut more = use_signal(More::default);
    let mut results = use_resource(use_reactive!(|q| {
        let _ = store.epoch();
        let f = filter();
        async move {
            // Debounce: a newer keystroke drops this future before the request goes out.
            crate::platform::sleep(200).await;
            let res = crate::api::search::search(&SearchQuery { q: q.clone(), kind: f.kind(), cursor: None }).await;
            (q, f, res)
        }
    }));

    use_effect(move || {
        if let Some((q, f, Ok(r))) = &*results.read() {
            more.set(More { key: Some((q.clone(), *f)), hits: Vec::new(), cursor: typed(r, *f).1, loading: false });
        }
    });

    let f = filter();
    let state = results.read().clone();
    let context = PlayContext { source: PlaySource::Search, label: format!("Hasil cari \u{201c}{q}\u{201d}"), href: Some(Route::search(q.clone()).to_string()) };
    rsx! {
        div { class: "no-scrollbar -mt-1.5 -mr-5 flex gap-2 overflow-x-auto pr-5 lg:mt-0 lg:mr-0 lg:flex-wrap lg:pr-0", role: "toolbar", "aria-label": "Saring hasil",
            for item in Filter::ALL {
                Chip { key: "{item.label()}", label: item.label(), active: f == item, onclick: move |_| filter.set(item) }
            }
        }
        match state {
            // Still the previous query or filter: keep showing a skeleton until this one lands.
            Some((rq, rf, _)) if rq != q || rf != f => rs_loading(),
            None => rs_loading(),
            Some((_, _, Err(e))) => rsx! { ErrorState { title: "Pencarianmu belum bisa jalan", error: Some(e), on_retry: move |_| results.restart() } },
            Some((_, _, Ok(r))) if no_results(&r) => rsx! {
                EmptyState { icon: IconName::Search, title: "Nggak ketemu \u{201c}{q}\u{201d}", body: "Coba kata lain, cek ejaannya, atau cari nama artisnya." }
            },
            Some((_, Filter::All, Ok(r))) => rsx! { AllResults { results: r, context, opener, on_filter: move |x| filter.set(x) } },
            Some((rq, rf, Ok(r))) => {
                let m = more.read().clone();
                let (mut hits, first_cursor) = typed(&r, rf);
                let cursor = if m.key.as_ref() == Some(&(rq.clone(), rf)) {
                    hits.extend(m.hits.iter().cloned());
                    m.cursor.clone()
                } else {
                    first_cursor
                };
                let load_more = move |_| {
                    let Some(c) = more.read().cursor.clone() else { return };
                    let Some(key) = more.read().key.clone() else { return };
                    more.write().loading = true;
                    spawn(async move {
                        let res = crate::api::search::search(&SearchQuery { q: key.0.clone(), kind: key.1.kind(), cursor: Some(c) }).await;
                        let mut m = more.write();
                        if m.key.as_ref() != Some(&key) {
                            return;
                        }
                        m.loading = false;
                        match res {
                            Ok(page) => {
                                let (h, next) = typed(&page, key.1);
                                m.hits.extend(h);
                                m.cursor = next;
                            }
                            Err(e) => toaster.error(e.message()),
                        }
                    });
                };
                rsx! {
                    TypedResults { hits, filter: rf, context, opener, has_more: cursor.is_some(), loading: m.loading, on_more: load_more }
                }
            }
        }
    }
}

fn rs_loading() -> Element {
    rsx! {
        div { class: "-mx-2", SkeletonRows { count: 8 } }
    }
}

#[component]
fn AllResults(results: SearchResults, context: PlayContext, opener: Opener, on_filter: EventHandler<Filter>) -> Element {
    let player = use_player();
    let tracks: Vec<TrackSummary> = results.tracks.items.iter().take(SECTION).cloned().collect();
    let flat = mixed(&results);
    let flat_tracks = tracks_of(&flat);
    let top_tracks = tracks.clone();
    let top_ctx = context.clone();
    rsx! {
        // Mobile: one mixed list (M07).
        div { class: "-mt-1.5 flex flex-col gap-1 lg:hidden",
            for hit in flat.iter() {
                HitRow {
                    key: "{hit_key(hit)}",
                    hit: hit.clone(),
                    on_open: {
                        let hit = hit.clone();
                        move |_| opener.remember(&hit)
                    },
                    on_play: {
                        let hit = hit.clone();
                        let flat_tracks = flat_tracks.clone();
                        let context = context.clone();
                        move |_| play_hit(player, &hit, &flat_tracks, &context)
                    },
                }
            }
        }
        // Desktop: top result beside the songs, then a section per kind (D04).
        div { class: "hidden flex-col gap-7 lg:flex",
            if results.top.is_some() || !tracks.is_empty() {
                div { class: if results.top.is_some() { "grid grid-cols-[5fr_7fr] gap-6" } else { "grid" },
                    if let Some(top) = results.top.clone() {
                        section { class: "flex flex-col gap-3.5",
                            SectionHead { title: "Hasil teratas" }
                            TopHitCard {
                                hit: top.clone(),
                                on_open: {
                                    let top = top.clone();
                                    move |_| opener.remember(&top)
                                },
                                on_play: {
                                    let top = top.clone();
                                    move |_| play_hit(player, &top, &top_tracks, &top_ctx)
                                },
                            }
                        }
                    }
                    if !tracks.is_empty() {
                        section { class: "flex min-w-0 flex-col gap-1.5",
                            SectionHead { title: "Lagu", on_more: move |_| on_filter.call(Filter::Tracks) }
                            HitList { hits: tracks.iter().cloned().map(SearchHit::Track).collect::<Vec<_>>(), context: context.clone(), opener, plain: true }
                        }
                    }
                }
            }
            TileSection { title: "Artis", hits: results.artists.items.iter().cloned().map(SearchHit::Artist).collect::<Vec<_>>(), opener, on_more: move |_| on_filter.call(Filter::Artists) }
            TileSection { title: "Album", hits: results.albums.items.iter().cloned().map(SearchHit::Album).collect::<Vec<_>>(), opener, on_more: move |_| on_filter.call(Filter::Albums) }
            TileSection { title: "Playlist", hits: results.playlists.items.iter().cloned().map(SearchHit::Playlist).collect::<Vec<_>>(), opener, on_more: move |_| on_filter.call(Filter::Playlists) }
            if !results.uploads.items.is_empty() {
                section { class: "flex flex-col gap-1.5",
                    SectionHead { title: "Upload kamu", on_more: move |_| on_filter.call(Filter::Uploads) }
                    HitList { hits: results.uploads.items.iter().take(SECTION).cloned().map(SearchHit::Track).collect::<Vec<_>>(), context: context.clone(), opener, plain: true }
                }
            }
            TileSection { title: "Profil", hits: results.users.items.iter().cloned().map(SearchHit::User).collect::<Vec<_>>(), opener, on_more: move |_| on_filter.call(Filter::Users) }
        }
    }
}

#[component]
fn TypedResults(
    hits: Vec<SearchHit>,
    filter: Filter,
    context: PlayContext,
    opener: Opener,
    has_more: bool,
    loading: bool,
    on_more: EventHandler<()>,
) -> Element {
    let songs = matches!(filter, Filter::Tracks | Filter::Uploads);
    rsx! {
        if songs {
            HitList { hits: hits.clone(), context: context.clone(), opener, plain: true }
        } else {
            div { class: "lg:hidden", HitList { hits: hits.clone(), context: context.clone(), opener } }
            div { class: "hidden grid-cols-5 gap-4 lg:grid",
                for hit in hits.iter() {
                    HitTile { key: "{hit_key(hit)}", hit: hit.clone(), opener }
                }
            }
        }
        if has_more {
            div { class: "flex justify-center",
                Button { variant: Variant::Outline, small: true, loading, onclick: move |_| on_more.call(()), "Muat lagi" }
            }
        }
    }
}

/// Rows of hits; songs play the list's songs from the tapped one.
#[component]
fn HitList(hits: Vec<SearchHit>, context: PlayContext, opener: Opener, #[props(default)] plain: bool) -> Element {
    let player = use_player();
    let tracks = tracks_of(&hits);
    rsx! {
        div { class: "flex flex-col gap-1", role: "list",
            for hit in hits.iter() {
                div { key: "{hit_key(hit)}", role: "listitem",
                    HitRow {
                        hit: hit.clone(),
                        plain,
                        on_open: {
                            let hit = hit.clone();
                            move |_| opener.remember(&hit)
                        },
                        on_play: {
                            let hit = hit.clone();
                            let tracks = tracks.clone();
                            let context = context.clone();
                            move |_| play_hit(player, &hit, &tracks, &context)
                        },
                    }
                }
            }
        }
    }
}

#[component]
fn TileSection(title: String, hits: Vec<SearchHit>, opener: Opener, on_more: EventHandler<()>) -> Element {
    if hits.is_empty() {
        return rsx! {};
    }
    rsx! {
        TileShelf { title, on_more,
            for hit in hits.iter() {
                HitTile { key: "{hit_key(hit)}", hit: hit.clone(), opener }
            }
        }
    }
}

#[component]
fn HitTile(hit: SearchHit, opener: Opener) -> Element {
    let route = hit_route(&hit).unwrap_or(Route::Home {});
    let h = hit.clone();
    rsx! {
        MediaTile {
            title: hit_title(&hit),
            subtitle: hit_subtitle(&hit),
            art: hit_art(&hit),
            round: hit_round(&hit),
            action: TileAction::Go(route),
            on_open: move |_| opener.remember(&h),
        }
    }
}

fn play_hit(player: crate::player::Player, hit: &SearchHit, tracks: &[TrackSummary], context: &PlayContext) {
    if let SearchHit::Track(t) = hit {
        let i = tracks.iter().position(|x| x.id == t.id).unwrap_or(0);
        if tracks.is_empty() {
            player.play_track(t.clone(), context.clone());
        } else {
            player.play_list(tracks.to_vec(), i, context.clone());
        }
    }
}

fn hit_key(hit: &SearchHit) -> String {
    match hit {
        SearchHit::Track(t) => format!("t{}", t.id),
        SearchHit::Artist(a) => format!("a{}", a.id),
        SearchHit::Album(a) => format!("b{}", a.id),
        SearchHit::Playlist(p) => format!("p{}", p.id),
        SearchHit::User(u) => format!("u{}", u.id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::{ArtistId, ArtistSummary, Page};

    fn artist(name: &str) -> ArtistSummary {
        ArtistSummary { id: ArtistId::default(), name: name.into(), image_url: None, track_count: 1 }
    }

    #[test]
    fn mixed_list_starts_with_the_top_result_and_skips_its_repeat() {
        let a = artist("Kala Biru");
        let r = SearchResults {
            query: "kala".into(),
            top: Some(SearchHit::Artist(a.clone())),
            artists: Page { items: vec![a], next_cursor: None },
            ..Default::default()
        };
        let list = mixed(&r);
        assert_eq!(list.len(), 1, "the top artist is not listed twice");
        assert!(!no_results(&r));
    }

    #[test]
    fn empty_results_are_detected_and_typed_pages_carry_their_cursor() {
        let r = SearchResults::default();
        assert!(no_results(&r));
        let r = SearchResults { users: Page { items: Vec::new(), next_cursor: Some("c2".into()) }, ..Default::default() };
        assert_eq!(typed(&r, Filter::Users).1.as_deref(), Some("c2"));
        assert_eq!(typed(&r, Filter::Tracks).1, None);
    }
}
