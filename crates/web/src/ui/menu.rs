//! Everything `Ui::overlay` can show: the song menu (D12 on desktop, M16 sheet on mobile, M17
//! for a multi-selection), the playlist picker, "Playlist baru" (M18), the shortcuts dialog
//! and confirmations. `OverlayHost` is mounted once by the shell.

use api_types::{CreatePlaylistRequest, LibraryFilter, LibraryItem, LibraryQuery, PlaylistId, PlaylistSummary, TrackId, TrackSummary};
use dioxus::core::spawn_forever;
use dioxus::prelude::*;

use super::button::{Button, Variant};
use super::cover::{Art, Cover};
use super::icon::IconName;
use super::layer::{use_ui, Confirm, Overlay};
use super::overlay::{ContextMenu, Dialog, DialogActions, MenuItem, Sheet};
use super::toast::{use_toaster, Toaster};
use crate::player::use_player;
use crate::routes::Route;
use crate::session::use_session;
use crate::store::{use_store, Store};

#[component]
pub fn OverlayHost() -> Element {
    let ui = use_ui();
    let overlay = ui.overlay.read().clone();
    let close = move |_| ui.close();
    match overlay {
        None => rsx! {},
        Some(Overlay::SongMenu { tracks, at, playlist }) => rsx! { SongActionMenu { tracks, at, playlist } },
        Some(Overlay::AddToPlaylist { tracks }) => rsx! {
            Sheet {
                label: "Tambah ke playlist",
                on_close: close,
                header: rsx! {
                    h2 { class: "px-4 pb-2 text-18 font-extrabold text-ink", "Tambah ke playlist" }
                },
                PlaylistPicker { tracks, tall: true }
            }
        },
        Some(Overlay::CreatePlaylist { tracks }) => rsx! { PlaylistCreateDialog { tracks } },
        Some(Overlay::Shortcuts) => rsx! { KeyboardShortcutsDialog {} },
        Some(Overlay::Confirm(c)) => rsx! { ConfirmDialog { confirm: c } },
    }
}

/// Song actions for one or more tracks.
#[component]
fn SongActionMenu(tracks: Vec<TrackSummary>, at: Option<(f64, f64)>, playlist: Option<PlaylistId>) -> Element {
    let ui = use_ui();
    let player = use_player();
    let store = use_store();
    let toaster = use_toaster();
    let nav = use_navigator();
    let mut submenu = use_signal(|| false);
    let desktop = at.is_some();
    let single = (tracks.len() == 1).then(|| tracks[0].clone());
    let all_liked = tracks.iter().all(|t| store.liked(t));
    let done = move || {
        ui.close();
        let mut s = ui.selection;
        s.set(Vec::new());
    };

    let t = tracks.clone();
    let queue = move |_| {
        player.add_to_queue(t.clone());
        done();
    };
    let t = tracks.clone();
    let next = move |_| {
        player.play_next(t.clone());
        done();
    };
    let t = tracks.clone();
    let to_playlist = move |_| {
        if desktop {
            submenu.set(true);
        } else {
            ui.open(Overlay::AddToPlaylist { tracks: t.clone() });
        }
    };
    let t = tracks.clone();
    let like = move |_| {
        for tr in &t {
            store.set_liked(tr.id, !all_liked);
        }
        done();
    };
    let t = tracks.clone();
    let download = move |_| {
        let t = t.clone();
        done();
        toaster.info(if t.len() == 1 { "Mengunduh lagu…".to_string() } else { format!("Mengunduh {} lagu…", t.len()) });
        spawn_forever(async move {
            let mut ok = 0;
            for tr in &t {
                if let Ok(pb) = crate::api::tracks::playback(tr.id).await
                    && crate::platform::offline::download(tr.id, &pb.url).await
                {
                    store.set_downloaded(tr.id, true);
                    ok += 1;
                }
            }
            if ok == t.len() {
                toaster.info("Siap diputar offline");
            } else {
                toaster.error(format!(
                    "{} lagu belum kesimpan buat didengar offline",
                    t.len() - ok
                ));
            }
        });
    };
    let t = tracks.clone();
    let all_downloaded = tracks.iter().all(|tr| store.is_downloaded(tr.id));
    let forget = move |_| {
        let t = t.clone();
        done();
        spawn_forever(async move {
            for tr in &t {
                if crate::platform::offline::remove(tr.id).await {
                    store.set_downloaded(tr.id, false);
                }
            }
            toaster.info("Unduhan dihapus");
        });
    };
    let t = tracks.clone();
    let remove = move |_| {
        if let Some(pl) = playlist {
            remove_from_playlist(pl, t.clone(), store, toaster);
        }
        done();
    };

    let header = match &single {
        Some(t) => rsx! {
            div { class: "flex items-center gap-3 px-4 pb-3",
                Cover { art: Art::track(t), size: 48, class: "size-12" }
                div { class: "min-w-0",
                    p { class: "truncate text-15 font-bold text-ink", "{t.title}" }
                    p { class: "truncate text-13 text-ink-2", "{t.artist.name}" }
                }
            }
        },
        None => rsx! {
            p { class: "px-4 pb-3 text-15 font-bold text-ink", "{tracks.len()} lagu dipilih" }
        },
    };

    let items = rsx! {
        MenuItem { icon: IconName::Queue, label: "Tambah ke antrean", hint: "Q", tall: !desktop, onclick: queue }
        MenuItem { icon: IconName::Next, label: "Putar berikutnya", tall: !desktop, onclick: next }
        MenuItem { icon: IconName::Plus, label: "Tambah ke playlist", hint: "›", tall: !desktop, active: submenu(), onclick: to_playlist }
        MenuItem {
            icon: if all_liked { IconName::HeartFilled } else { IconName::Heart },
            label: if all_liked { "Hapus dari Lagu disukai" } else { "Simpan ke Lagu disukai" },
            hint: "L",
            tall: !desktop,
            onclick: like,
        }
        if all_downloaded {
            MenuItem { icon: IconName::Trash, label: "Hapus unduhan", tall: !desktop, onclick: forget }
        } else {
            MenuItem { icon: IconName::Download, label: "Unduh buat offline", tall: !desktop, onclick: download }
        }
        if let Some(t) = single.clone() {
            if !desktop {
                MenuItem {
                    icon: IconName::Check,
                    label: "Pilih beberapa lagu",
                    tall: true,
                    onclick: move |_| {
                        ui.close();
                        let mut s = ui.selection;
                        s.set(vec![t.id]);
                    },
                }
            }
        }
        if let Some(t) = single.clone() {
            MenuItem {
                icon: IconName::User,
                label: "Buka artis",
                tall: !desktop,
                onclick: move |_| {
                    done();
                    nav.push(Route::Artist { id: t.artist.id });
                },
            }
        }
        if let Some(album) = single.as_ref().and_then(|t| t.album.clone()) {
            MenuItem {
                icon: IconName::Library,
                label: "Buka album",
                tall: !desktop,
                onclick: move |_| {
                    done();
                    nav.push(Route::Album { id: album.id });
                },
            }
        }
        if let Some(t) = single.clone() {
            MenuItem {
                icon: IconName::Share,
                label: "Bagikan",
                tall: !desktop,
                onclick: move |_| {
                    let link = match &t.album {
                        Some(a) => format!("{}{}", crate::platform::dom::origin(), Route::Album { id: a.id }),
                        None => format!("{}{}", crate::platform::dom::origin(), Route::Artist { id: t.artist.id }),
                    };
                    let text = format!("{} - {} {link}", t.title, t.artist.name);
                    done();
                    spawn_forever(async move {
                        if crate::platform::dom::copy_text(&text).await {
                            toaster.info("Link disalin");
                        } else {
                            toaster.error("Link nggak bisa disalin");
                        }
                    });
                },
            }
        }
        if playlist.is_some() {
            div { class: "my-1 h-px bg-surface-3" }
            MenuItem { icon: IconName::Trash, label: "Hapus dari playlist ini", hint: "Del", danger: true, tall: !desktop, onclick: remove }
        }
    };

    match at {
        Some((x, y)) => {
            let sub_left = {
                let (vw, _) = crate::platform::dom::viewport();
                if x + super::overlay::MENU_W * 2.0 + 16.0 > vw { -244.0 } else { super::overlay::MENU_W - 4.0 }
            };
            rsx! {
                ContextMenu { x, y, label: "Opsi lagu", on_close: move |_| ui.close(),
                    {items}
                    if submenu() {
                        div {
                            class: "anim-fade absolute top-0 w-[240px] rounded-12 border border-surface-3 bg-surface-2 p-1.5 shadow-menu",
                            style: "left:{sub_left}px",
                            PlaylistPicker { tracks: tracks.clone(), tall: false }
                        }
                    }
                }
            }
        }
        None => rsx! {
            Sheet { label: "Opsi lagu", on_close: move |_| ui.close(), header: header.clone(),
                div { role: "menu", class: "px-2", {items} }
            }
        },
    }
}

/// Own playlists with a filter box and "Playlist baru" on top.
#[component]
fn PlaylistPicker(tracks: Vec<TrackSummary>, tall: bool) -> Element {
    let ui = use_ui();
    let store = use_store();
    let session = use_session();
    let toaster = use_toaster();
    let mut filter = use_signal(String::new);
    let me = session.me().map(|m| m.id);
    let lists = use_resource(move || async move {
        let _ = store.epoch();
        let q = LibraryQuery { filter: LibraryFilter::Playlists, ..Default::default() };
        crate::api::library::library(&q).await.map(|l| {
            l.items
                .into_iter()
                .filter_map(|i| match i {
                    LibraryItem::Playlist { playlist, .. } if Some(playlist.owner.id) == me => Some(playlist),
                    _ => None,
                })
                .collect::<Vec<PlaylistSummary>>()
        })
    });
    let needle = filter.read().to_lowercase();
    let t = tracks.clone();
    rsx! {
        div { class: "px-1",
            input {
                class: "mb-1 h-10 w-full rounded-8 border border-line bg-surface-1 px-3 text-14 text-ink placeholder:text-ink-3",
                placeholder: "Cari playlist",
                "aria-label": "Cari playlist",
                value: "{filter}",
                oninput: move |e| filter.set(e.value()),
                onclick: move |e| e.stop_propagation(),
            }
        }
        MenuItem {
            icon: IconName::Plus,
            label: "Playlist baru",
            tall,
            onclick: move |_| ui.open(Overlay::CreatePlaylist { tracks: t.clone() }),
        }
        div { class: "my-1 h-px bg-surface-3" }
        div { class: "scroll-thin max-h-[300px] overflow-y-auto",
            match &*lists.read() {
                None => rsx! { p { class: "px-3 py-2 text-14 text-ink-2", "Memuat…" } },
                Some(Err(e)) => rsx! { p { class: "px-3 py-2 text-14 text-danger", "{e.message()}" } },
                Some(Ok(pls)) => rsx! {
                    for p in pls.iter().filter(|p| needle.is_empty() || p.title.to_lowercase().contains(&needle)).cloned() {
                        button {
                            key: "{p.id}",
                            class: "tap flex w-full items-center gap-3 rounded-8 px-2 py-1.5 text-left hover:bg-surface-3",
                            onclick: {
                                let tracks = tracks.clone();
                                let p = p.clone();
                                move |_| {
                                    add_to_playlist(p.id, p.title.clone(), tracks.iter().map(|t| t.id).collect(), store, toaster);
                                    ui.close();
                                    let mut s = ui.selection;
                                    s.set(Vec::new());
                                }
                            },
                            Cover { art: Art::playlist(&p), size: 40, class: "size-10" }
                            span { class: "min-w-0 flex-1",
                                span { class: "block truncate text-14 font-semibold text-ink", "{p.title}" }
                                span { class: "block text-12 text-ink-2", "{crate::format::songs(p.track_count)}" }
                            }
                        }
                    }
                },
            }
        }
    }
}

fn add_to_playlist(id: PlaylistId, title: String, track_ids: Vec<TrackId>, store: Store, toaster: Toaster) {
    spawn_forever(async move {
        match crate::api::playlists::add_tracks(id, track_ids, Vec::new()).await {
            Ok(res) if res.added.is_empty() => toaster.info(format!("Udah ada di {title}")),
            Ok(res) => {
                store.invalidate();
                let added = res.added;
                toaster.undo(format!("Ditambahkan ke {title}"), move || {
                    let added = added.clone();
                    spawn_forever(async move {
                        let _ = crate::api::playlists::remove_tracks(id, added).await;
                        store.invalidate();
                    });
                });
            }
            Err(e) => toaster.error(e.message()),
        }
    });
}

/// Removes tracks and offers Undo that puts them back at their old positions.
fn remove_from_playlist(id: PlaylistId, tracks: Vec<TrackSummary>, store: Store, toaster: Toaster) {
    spawn_forever(async move {
        let ids: Vec<TrackId> = tracks.iter().map(|t| t.id).collect();
        let positions: Vec<f64> = match crate::api::playlists::get_playlist(id).await {
            Ok(p) => ids.iter().filter_map(|i| p.tracks.iter().find(|pt| pt.track.id == *i).map(|pt| pt.position)).collect(),
            Err(_) => Vec::new(),
        };
        match crate::api::playlists::remove_tracks(id, ids.clone()).await {
            Ok(_) => {
                store.invalidate();
                let positions = if positions.len() == ids.len() { positions } else { Vec::new() };
                toaster.undo("Dihapus dari playlist", move || {
                    let (ids, positions) = (ids.clone(), positions.clone());
                    spawn_forever(async move {
                        let _ = crate::api::playlists::add_tracks(id, ids, positions).await;
                        store.invalidate();
                    });
                });
            }
            Err(e) => toaster.error(e.message()),
        }
    });
}

/// "Playlist baru" (M18). Adds the given tracks to the new playlist and opens it.
#[component]
fn PlaylistCreateDialog(tracks: Vec<TrackSummary>) -> Element {
    let ui = use_ui();
    let store = use_store();
    let toaster = use_toaster();
    let nav = use_navigator();
    let mut title = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let submit = move |e: FormEvent| {
        e.prevent_default();
        let name = title.read().trim().to_string();
        if let Some(err) = api_types::validate::required_text("title", &name, api_types::validate::TITLE_MAX) {
            error.set(Some(if name.is_empty() { "Kasih nama dulu ya".to_string() } else { err.message }));
            return;
        }
        busy.set(true);
        let track_ids = tracks.iter().map(|t| t.id).collect();
        spawn(async move {
            let req = CreatePlaylistRequest { title: name, description: None, visibility: None, track_ids, category: None };
            match crate::api::playlists::create(&req).await {
                Ok(p) => {
                    store.invalidate();
                    ui.close();
                    toaster.info(format!("Playlist {} dibuat", p.playlist.title));
                    nav.push(Route::Playlist { id: p.playlist.id });
                }
                Err(e) => {
                    busy.set(false);
                    error.set(Some(e.field("title").map(str::to_string).unwrap_or_else(|| e.message())));
                }
            }
        });
    };
    let invalid = error.read().is_some();
    rsx! {
        Dialog { title: "Playlist baru", on_close: move |_| ui.close(),
            form { class: "mt-4", onsubmit: submit,
                label { class: "text-14 font-semibold text-ink-2", r#for: "playlist-title", "Nama playlist" }
                input {
                    id: "playlist-title",
                    class: "mt-1 h-11 w-full rounded-10 border bg-surface-1 px-3 text-15 text-ink",
                    class: if invalid { "border-danger" } else { "border-line" },
                    maxlength: "200",
                    autofocus: true,
                    "aria-invalid": invalid,
                    "aria-describedby": "playlist-title-error",
                    value: "{title}",
                    oninput: move |e| {
                        title.set(e.value());
                        error.set(None);
                    },
                }
                p { id: "playlist-title-error", class: "mt-1 min-h-5 text-13 text-danger", role: "alert",
                    if let Some(err) = error.read().clone() {
                        "{err}"
                    }
                }
                DialogActions {
                    Button { variant: Variant::Outline, onclick: move |_| ui.close(), "Batal" }
                    Button { submit: true, loading: busy(), "Bikin" }
                }
            }
        }
    }
}

#[component]
fn KeyboardShortcutsDialog() -> Element {
    let ui = use_ui();
    rsx! {
        Dialog { title: "Pintasan keyboard", wide: true, on_close: move |_| ui.close(),
            dl { class: "mt-4 grid grid-cols-[auto_1fr] gap-x-6 gap-y-3",
                for (keys, what) in crate::hotkeys::TABLE.iter() {
                    dt { key: "{keys}",
                        kbd { class: "inline-flex h-7 min-w-7 items-center justify-center rounded-6 bg-surface-3 px-2 text-13 font-bold text-ink", "{keys}" }
                    }
                    dd { class: "self-center text-15 text-ink-2", "{what}" }
                }
            }
        }
    }
}

#[component]
fn ConfirmDialog(confirm: Confirm) -> Element {
    let ui = use_ui();
    let run = confirm.run.clone();
    rsx! {
        Dialog { title: confirm.title.clone(), on_close: move |_| ui.close(),
            p { class: "mt-2 text-15 text-ink-2", "{confirm.body}" }
            div { class: "mt-6 flex justify-end gap-2",
                Button { variant: Variant::Outline, onclick: move |_| ui.close(), "Batal" }
                Button {
                    variant: if confirm.danger { Variant::Danger } else { Variant::Primary },
                    onclick: move |_| {
                        ui.close();
                        // The dialog unmounts on close; run in the app scope so tasks the callback spawns survive.
                        dioxus::core::Runtime::current().in_scope(dioxus::core::ScopeId::APP, || run());
                    },
                    "{confirm.confirm}"
                }
            }
        }
    }
}
