//! Playlist (D07, M10). Everyone gets the header, play, shuffle and the share link; others can
//! save it to Koleksi. The owner edits details and the cover, deletes it (confirm, then Undo),
//! reorders by dragging a row's handle, and removes songs from the song menu with Undo.

use api_types::{
    Category, PlayContext, PlaySource, Playlist, PlaylistId, PlaylistTrack, UpdatePlaylistRequest, Visibility,
    validate as v,
};
use dioxus::prelude::*;

use crate::routes::Route;
use crate::store::use_store;
use crate::ui::a_auth::{field_error, TextField};
use crate::ui::a_controls::Segmented;
use crate::ui::button::{Button, IconButton, Variant};
use crate::ui::c_header::{set_saved, CollectionHeader, CollectionSkeleton, PlayButton, ShuffleButton, DEFAULT_TINT};
use crate::ui::c_library::delete_playlist_later;
use crate::ui::c_playlist::{after_of, moved, PlaylistRows, PlaylistTable};
use crate::ui::cover::Art;
use crate::ui::icon::{Icon, IconName};
use crate::ui::layer::use_ui;
use crate::ui::overlay::{Dialog, DialogActions};
use crate::ui::state::{EmptyState, ErrorState, InfoBadge};
use crate::ui::toast::use_toaster;

const COVER_INPUT: &str = "playlist-cover-input";

pub fn visibility_label(v: Visibility) -> &'static str {
    match v {
        Visibility::Private => "Pribadi",
        Visibility::Unlisted => "Unlisted",
        Visibility::Public => "Publik",
    }
}

#[component]
pub fn PlaylistPage(id: PlaylistId) -> Element {
    let store = use_store();
    let mut playlist = use_resource(use_reactive!(|id| {
        let _ = store.epoch();
        async move { crate::api::playlists::get_playlist(id).await }
    }));
    let state = playlist.read().clone();
    match state {
        None => rsx! { CollectionSkeleton {} },
        Some(Err(e)) => rsx! {
            div { class: "px-5 pt-6 lg:px-7",
                ErrorState { title: "Playlist ini belum bisa dibuka", error: Some(e), on_retry: move |_| playlist.restart() }
            }
        },
        Some(Ok(p)) => rsx! { PlaylistBody { key: "{p.playlist.id}", playlist: p } },
    }
}

#[component]
fn PlaylistBody(playlist: Playlist) -> Element {
    let store = use_store();
    let toaster = use_toaster();
    let ui = use_ui();
    let nav = use_navigator();
    let p = playlist.playlist.clone();
    let id = p.id;
    let owner = playlist.is_owner;
    let saved = use_signal(|| playlist.saved);
    let mut editing = use_signal(|| false);
    let mut reordering = use_signal(|| false);
    let mut cover_busy = use_signal(|| false);
    // Optimistic order after a drag, until the refetch brings the server's.
    let mut order = use_signal(|| None::<Vec<PlaylistTrack>>);
    let server_rows = playlist.tracks.clone();
    use_effect(use_reactive!(|server_rows| {
        let _ = server_rows;
        order.set(None);
    }));
    let title = p.title.clone();
    use_effect(use_reactive!(|title| crate::platform::dom::set_title(&format!("{title} | Nada"))));

    let rows = order().unwrap_or_else(|| playlist.tracks.clone());
    let tracks: Vec<_> = rows.iter().map(|r| r.track.clone()).collect();
    let href = format!("/playlist/{id}");
    let context = PlayContext { source: PlaySource::Playlist, label: p.title.clone(), href: Some(href.clone()) };
    let menu_playlist = owner.then_some(id);

    let rows_now = rows.clone();
    let on_move = move |(from, to): (usize, usize)| {
        let next = moved(&rows_now, from, to);
        let track_id = next[to].track.id;
        let after = after_of(&next, to).map(|r| r.track.id);
        order.set(Some(next));
        spawn(async move {
            match crate::api::playlists::reorder(id, track_id, after).await {
                Ok(_) => store.invalidate(),
                Err(e) => {
                    order.set(None);
                    toaster.error(e.message());
                }
            }
        });
    };

    let share = move |_| {
        let url = format!("{}{}", crate::platform::dom::origin(), href);
        spawn(async move {
            if crate::platform::dom::copy_text(&url).await {
                toaster.info("Link playlist disalin");
            } else {
                toaster.error("Link-nya belum kesalin. Coba sekali lagi");
            }
        });
    };
    let id_text = id.to_string();
    let toggle_save = move |_| set_saved(store, toaster, api_types::LibraryKind::Playlist, id_text.clone(), !saved(), saved);
    let del_title = p.title.clone();
    let count = p.track_count;
    let delete = move |_| {
        let t = del_title.clone();
        let body = format!("{t} dan {count} lagunya hilang dari koleksi kamu. Lagu yang kamu upload tetap aman.");
        ui.confirm("Hapus playlist?", &body, "Hapus", move || {
            delete_playlist_later(store, toaster, id, &t);
            nav.replace(Route::Library {});
        });
    };
    let pick_cover = move |_| {
        let Some(file) = crate::platform::upload::files_of_input(COVER_INPUT).into_iter().next() else { return };
        if file.size > v::IMAGE_MAX_BYTES {
            toaster.error("Gambarnya kebesaran. Maksimal 10 MB.");
            return;
        }
        cover_busy.set(true);
        spawn(async move {
            match crate::platform::upload::read_bytes(&file).await {
                Some(bytes) => match crate::api::playlists::put_cover(id, bytes, &file.mime).await {
                    Ok(_) => {
                        toaster.info("Sampul diganti");
                        store.invalidate();
                    }
                    Err(e) => toaster.error(e.message()),
                },
                None => toaster.error("Gambar nggak bisa dibaca."),
            }
            cover_busy.set(false);
        });
    };

    let vis = visibility_label(p.visibility);
    let tint = p.cover.as_ref().and_then(|c| c.color.clone()).unwrap_or_else(|| DEFAULT_TINT.to_string());
    let songs = crate::format::count(p.track_count);
    let total = crate::format::total(playlist.duration_ms);
    let owner_ref = p.owner.clone();
    let save_label = if saved() { "Hapus dari koleksi" } else { "Simpan ke koleksi" };

    let secondary = rsx! {
        if owner {
            IconButton { icon: IconName::Edit, label: "Edit detail playlist", onclick: move |_| editing.set(true) }
        } else {
            IconButton { icon: if saved() { IconName::HeartFilled } else { IconName::Heart }, label: save_label, pressed: Some(saved()), active: saved(), onclick: toggle_save }
        }
        IconButton { icon: IconName::Share, label: "Salin link playlist", onclick: share }
        if owner {
            IconButton { icon: IconName::Trash, label: "Hapus playlist", onclick: delete }
        }
    };

    rsx! {
        div { class: "pb-6",
            CollectionHeader {
                art: Art::playlist(&p),
                overline: format!("Playlist {}", vis.to_lowercase()),
                title: p.title.clone(),
                description: playlist.description.clone(),
                tint,
                meta: rsx! {
                    Link { to: Route::Profile { username: owner_ref.username.clone() }, class: "font-bold text-ink hover:underline", "{owner_ref.display_name}" }
                    crate::ui::Stats { class: "text-ink-2",
                        crate::ui::Stat { icon: IconName::Note, value: songs.clone(), label: "lagu" }
                        crate::ui::Stat { icon: IconName::Clock, value: total.clone(), label: "durasi", bare: true }
                    }
                },
                mobile_meta: rsx! {
                    Link { to: Route::Profile { username: owner_ref.username.clone() }, class: "text-14 font-bold text-ink", "{owner_ref.display_name}" }
                    crate::ui::Stats { class: "text-13 text-ink-2",
                        span { "{vis}" }
                        crate::ui::Stat { icon: IconName::Note, value: songs.clone(), label: "lagu" }
                        crate::ui::Stat { icon: IconName::Clock, value: total.clone(), label: "durasi", bare: true }
                    }
                },
                cover_action: rsx! {
                    if owner {
                        label {
                            class: "press absolute right-1.5 bottom-1.5 flex size-9 cursor-pointer items-center justify-center rounded-full bg-night/80 text-ink focus-within:ring-2 focus-within:ring-amber",
                            title: "Ganti sampul",
                            input {
                                id: COVER_INPUT,
                                r#type: "file",
                                class: "sr-only",
                                accept: "image/jpeg,image/png,image/webp",
                                "aria-label": "Ganti sampul",
                                disabled: cover_busy(),
                                onchange: pick_cover,
                            }
                            if cover_busy() {
                                span { class: "size-4 animate-spin rounded-full border-2 border-current border-t-transparent", "aria-hidden": "true" }
                            } else {
                                Icon { name: IconName::Image, size: 18 }
                            }
                        }
                    }
                },
            }
            div { class: "flex flex-col gap-6 px-5 lg:gap-7 lg:px-7",
                div { class: if owner && rows.len() > 1 { "-ml-2.5 flex items-center gap-1 lg:ml-0 lg:gap-4 max-[399px]:gap-0" } else { "-ml-2.5 flex items-center gap-1 lg:ml-0 lg:gap-4" },
                    div { class: "hidden lg:block", PlayButton { tracks: tracks.clone(), context: context.clone(), label: "Putar {p.title}" } }
                    div { class: "hidden lg:block", ShuffleButton { tracks: tracks.clone(), context: context.clone(), accent: true } }
                    {secondary}
                    span { class: "flex-1" }
                    if owner && rows.len() > 1 {
                        Button {
                            variant: if reordering() { Variant::Primary } else { Variant::Ghost },
                            small: true,
                            icon: IconName::Drag,
                            class: if reordering() { "lg:hidden" } else { "lg:hidden max-[399px]:px-2.5" },
                            onclick: move |_| reordering.toggle(),
                            if reordering() {
                                "Selesai"
                            } else {
                                span { class: "max-[399px]:sr-only", "Urutkan" }
                            }
                        }
                    }
                    div { class: "flex items-center gap-1 lg:hidden",
                        if !reordering() {
                            ShuffleButton { tracks: tracks.clone(), context: context.clone(), accent: true }
                            PlayButton { tracks: tracks.clone(), context: context.clone(), label: "Putar {p.title}" }
                        }
                    }
                }
                if rows.is_empty() {
                    EmptyState {
                        icon: IconName::Note,
                        title: "Playlist ini masih kosong",
                        body: if owner { "Cari lagu, terus pilih Tambah ke playlist dari menu lagunya." } else { "Pemilik playlist belum nambahin lagu." },
                        if owner {
                            Link { to: Route::search(""), class: "press inline-flex h-11 items-center rounded-full bg-amber px-5 font-bold text-night", "Cari lagu" }
                        }
                    }
                } else {
                    div { class: "-mx-2 -mt-3.5 lg:hidden",
                        PlaylistRows { rows: rows.clone(), context: context.clone(), playlist: menu_playlist, reordering: reordering(), on_move: on_move.clone() }
                    }
                    div { class: "-mt-3 hidden lg:block",
                        PlaylistTable { rows: rows.clone(), context: context.clone(), playlist: menu_playlist, on_move: owner.then_some(EventHandler::new(on_move)) }
                    }
                    if owner {
                        p { class: "-mt-3 hidden items-center gap-2.5 text-12 text-ink-3 lg:flex",
                            Icon { name: IconName::Drag, size: 16 }
                            "Seret pegangan di nomor lagu buat ubah urutan, atau fokus pegangannya lalu tekan panah atas bawah."
                        }
                    }
                }
            }
        }
        if editing() {
            EditPlaylist { playlist: playlist.clone(), on_close: move |_| editing.set(false) }
        }
    }
}

#[component]
fn EditPlaylist(playlist: Playlist, on_close: EventHandler<()>) -> Element {
    let store = use_store();
    let toaster = use_toaster();
    let p = playlist.playlist.clone();
    let id = p.id;
    let title = use_signal(|| p.title.clone());
    let mut description = use_signal(|| playlist.description.clone().unwrap_or_default());
    let mut visibility = use_signal(|| p.visibility);
    let original_cat = playlist.category.as_ref().map(|c| c.slug.clone()).unwrap_or_default();
    let mut category = use_signal(|| original_cat.clone());
    let mut busy = use_signal(|| false);
    let mut errors = use_signal(Vec::<api_types::FieldError>::new);
    let categories = use_resource(|| async { crate::api::catalog::categories().await.unwrap_or_default() });

    let original = playlist.clone();
    let submit = move |e: FormEvent| {
        e.prevent_default();
        let t = title.read().trim().to_string();
        let d = description.read().trim().to_string();
        let errs = v::collect([v::required_text("title", &t, v::TITLE_MAX), v::optional_text("description", &d, v::DESCRIPTION_MAX)]);
        errors.set(errs.clone());
        if !errs.is_empty() {
            return;
        }
        let o = &original;
        let req = UpdatePlaylistRequest {
            title: (t != o.playlist.title).then_some(t),
            description: (d != o.description.clone().unwrap_or_default()).then_some(d),
            visibility: (visibility() != o.playlist.visibility).then_some(visibility()),
            category: (category() != original_cat).then_some(category()),
        };
        if req == UpdatePlaylistRequest::default() {
            on_close.call(());
            return;
        }
        busy.set(true);
        spawn(async move {
            match crate::api::playlists::update(id, &req).await {
                Ok(_) => {
                    toaster.info("Playlist disimpan");
                    store.invalidate();
                    on_close.call(());
                }
                Err(e) => {
                    busy.set(false);
                    if e.fields().is_empty() {
                        toaster.error(e.message());
                    }
                    errors.set(e.fields().to_vec());
                }
            }
        });
    };
    let errs = errors.read().clone();
    let desc_error = field_error(&errs, "description");
    let options: Vec<(String, String)> = [Visibility::Private, Visibility::Unlisted, Visibility::Public]
        .iter()
        .map(|v| (v.as_str().to_string(), visibility_label(*v).to_string()))
        .collect();
    let cats: Vec<Category> = categories.read().clone().unwrap_or_default();
    let vis_hint = match visibility() {
        Visibility::Private => "Cuma kamu yang bisa lihat.",
        Visibility::Unlisted => "Siapa aja yang punya link-nya bisa buka.",
        Visibility::Public => "Muncul di profil, pencarian dan halaman kategori.",
    };
    rsx! {
        Dialog { title: "Edit detail playlist", on_close, wide: true,
            form { class: "mt-5 flex flex-col gap-4", onsubmit: submit, novalidate: true,
                TextField { id: "playlist-edit-title", label: "Nama playlist", value: title, autofocus: true, error: field_error(&errs, "title") }
                div { class: "flex flex-col gap-2",
                    label { class: "text-13 font-semibold text-ink", r#for: "playlist-edit-desc", "Deskripsi" }
                    textarea {
                        id: "playlist-edit-desc",
                        class: "min-h-24 w-full rounded-10 border bg-surface-1 px-3.5 py-3 text-15 text-ink placeholder:text-ink-3",
                        class: if desc_error.is_some() { "border-danger" } else { "border-line" },
                        placeholder: "Ceritain playlist ini buat apa",
                        maxlength: "{v::DESCRIPTION_MAX}",
                        "aria-invalid": desc_error.is_some(),
                        value: "{description}",
                        oninput: move |e| description.set(e.value()),
                    }
                    if let Some(err) = desc_error.clone() {
                        span { class: "text-12 text-danger", role: "alert", "{err}" }
                    }
                }
                div { class: "flex flex-col gap-2",
                    span { class: "text-13 font-semibold text-ink", "Siapa yang bisa lihat" }
                    div { class: "flex flex-wrap items-center gap-3",
                        Segmented {
                            label: "Visibilitas playlist",
                            options,
                            value: visibility().as_str().to_string(),
                            onchange: move |s: String| {
                                if let Some(v) = Visibility::parse(&s) {
                                    visibility.set(v);
                                }
                            },
                        }
                        span { class: "text-12 text-ink-2", "{vis_hint}" }
                    }
                }
                div { class: "flex flex-col gap-2",
                    label { class: "text-13 font-semibold text-ink", r#for: "playlist-edit-cat", "Kategori" }
                    select {
                        id: "playlist-edit-cat",
                        class: "h-12 w-full rounded-10 border border-line bg-surface-1 px-3 text-15 text-ink",
                        value: "{category}",
                        onchange: move |e| category.set(e.value()),
                        option { value: "", selected: category().is_empty(), "Tanpa kategori" }
                        for c in cats.iter() {
                            option { key: "{c.slug}", value: "{c.slug}", selected: category() == c.slug, "{c.name}" }
                        }
                    }
                    InfoBadge { "Kalau playlist ini publik, orang lain bisa nemuin dia lewat kategori ini." }
                }
                DialogActions {
                    Button { variant: Variant::Ghost, onclick: move |_| on_close.call(()), "Batal" }
                    Button { submit: true, loading: busy(), "Simpan" }
                }
            }
        }
    }
}
