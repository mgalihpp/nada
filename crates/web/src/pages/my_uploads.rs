//! Upload kamu (`/uploads/mine`): every upload with its status. Processing rows refresh every
//! 3 s until they are ready (PRD flow 5); failed rows show the reason and "Coba lagi". Ready
//! rows play on tap, and the owner edits metadata, changes the cover or deletes the song.

use api_types::{
    Category, PageQuery, PlayContext, PlaySource, TrackId, TrackMetadataInput, TrackStatus, UploadStatus, Visibility,
    validate as v,
};
use dioxus::prelude::*;

use crate::pages::playlist::visibility_label;
use crate::player::use_player;
use crate::routes::Route;
use crate::session::use_session;
use crate::store::use_store;
use crate::ui::c_header::{PlayButton, ShuffleButton, DEFAULT_TINT};
use crate::ui::a_auth::{field_error, TextField};
use crate::ui::a_controls::Segmented;
use crate::ui::button::{Button, IconButton, Tag, Variant};
use crate::ui::cover::{Art, Cover};
use crate::ui::icon::{Icon, IconName};
use crate::ui::layer::use_ui;
use crate::ui::overlay::{Dialog, DialogActions};
use crate::ui::state::{EmptyState, ErrorState, Skeleton, SkeletonRows};
use crate::ui::toast::use_toaster;
use crate::ui::track::EqBars;

const PAGE: u32 = 50;
const POLL_MS: u32 = 3_000;
const COVER_INPUT: &str = "track-cover-input";

/// True while any upload waits for the worker, so the list keeps polling. Sessions stuck in
/// `uploading` (file never finished) do not count: they would poll forever.
pub fn needs_poll(items: &[UploadStatus]) -> bool {
    items.iter().any(|u| u.status == TrackStatus::Processing)
}

fn display_title(u: &UploadStatus) -> String {
    u.track.as_ref().map(|t| t.title.clone()).unwrap_or_else(|| u.filename.clone())
}

#[component]
pub fn MyUploadsPage() -> Element {
    let store = use_store();
    let mut uploads = use_resource(move || {
        let _ = store.epoch();
        async move { crate::api::uploads::mine(&PageQuery { cursor: None, limit: Some(PAGE) }).await }
    });
    let mut editing = use_signal(|| None::<TrackId>);
    use_effect(move || crate::platform::dom::set_title("Upload kamu | Nada"));

    // Scope-bound: stops when the page unmounts. `restart` keeps the old list on screen.
    use_future(move || async move {
        loop {
            crate::platform::sleep(POLL_MS).await;
            let busy = matches!(&*uploads.peek(), Some(Ok(p)) if needs_poll(&p.items));
            if busy {
                uploads.restart();
            }
        }
    });

    let state = uploads.read().clone();
    let context = PlayContext { source: PlaySource::Library, label: "Upload kamu".into(), href: Some("/uploads/mine".into()) };
    let (ready, total, processing) = match &state {
        Some(Ok(page)) => (
            page.items.iter().filter_map(|u| u.track.clone().filter(|_| u.status == TrackStatus::Ready)).collect::<Vec<_>>(),
            Some(page.items.len()),
            page.items.iter().filter(|u| matches!(u.status, TrackStatus::Uploading | TrackStatus::Processing)).count(),
        ),
        _ => (Vec::new(), None, 0),
    };
    let body = match state {
        None => rsx! { SkeletonRows { count: 6 } },
        Some(Err(e)) => rsx! { ErrorState { title: "Daftar upload kamu belum bisa ditampilin", error: Some(e), on_retry: move |_| uploads.restart() } },
        Some(Ok(page)) if page.items.is_empty() => rsx! {
            EmptyState { icon: IconName::Upload, title: "Kamu belum upload lagu", body: "Lagu yang kamu upload muncul di sini, lengkap sama statusnya.",
                Link { to: Route::Upload {}, class: "press inline-flex h-11 items-center rounded-full bg-amber px-5 font-bold text-night", "Upload lagu" }
            }
        },
        Some(Ok(page)) => {
            let ready = ready.clone();
            rsx! {
                ul { class: "-mx-2 -mt-3 flex flex-col gap-1",
                    for u in page.items.iter() {
                        UploadRow { key: "{u.id}", upload: u.clone(), ready: ready.clone(), on_edit: move |id| editing.set(Some(id)) }
                    }
                }
                if page.next_cursor.is_some() {
                    p { class: "text-center text-13 text-ink-3", "Menampilkan {PAGE} upload terbaru." }
                }
            }
        }
    };

    rsx! {
        div { class: "pb-6",
            UploadsHeader { total, processing }
            div { class: "flex flex-col gap-6 px-5 lg:gap-7 lg:px-7",
                div { class: "flex items-center gap-2 lg:gap-4",
                    PlayButton { tracks: ready.clone(), context: context.clone(), label: "Putar Upload kamu" }
                    ShuffleButton { tracks: ready, context, accent: true }
                    Link {
                        to: Route::Upload {},
                        class: "press ml-auto inline-flex h-10 flex-none items-center gap-2 whitespace-nowrap rounded-full border border-line px-4 text-14 font-bold text-ink hover:border-ink-2 lg:px-5",
                        Icon { name: IconName::Upload, size: 18 }
                        "Upload lagu"
                    }
                }
                {body}
            }
        }
        if let Some(id) = editing() {
            EditTrack { key: "{id}", id, on_close: move |_| editing.set(None) }
        }
    }
}

/// Same banner as Lagu disukai: the user's own list, tinted with their avatar colour.
#[component]
fn UploadsHeader(total: Option<usize>, processing: usize) -> Element {
    let nav = use_navigator();
    let tint = use_session().me().and_then(|m| m.avatar_color).unwrap_or_else(|| DEFAULT_TINT.to_string());
    rsx! {
        header { class: "dark banner anim-fade flex flex-col gap-3.5 px-5 pt-2 pb-4 lg:flex-row lg:items-end lg:gap-6 lg:px-7 lg:pt-6 lg:pb-6", style: "--tint:{tint}",
            div { class: "lg:hidden",
                IconButton { icon: IconName::Back, label: "Kembali", class: "bg-black/30 text-white", onclick: move |_| nav.go_back() }
            }
            span { class: "flex size-[160px] flex-none items-center justify-center self-center rounded-8 bg-amber text-night shadow-[0_16px_40px_rgba(0,0,0,.5)] lg:size-[200px] lg:self-auto",
                Icon { name: IconName::Upload, size: 64 }
            }
            div { class: "flex min-w-0 flex-col gap-1.5 text-white lg:gap-2.5",
                span { class: "hidden text-12 font-bold tracking-[.08em] lg:block", "PLAYLIST" }
                h1 { class: "text-24 font-extrabold lg:text-[60px] lg:leading-[64px] lg:tracking-[-0.03em]", "Upload kamu" }
                crate::ui::Stats { class: "banner-text text-13 font-semibold text-white/80 lg:text-14",
                    if let Some(n) = total {
                        crate::ui::Stat { icon: IconName::Note, value: crate::format::count(n as i64), label: "lagu" }
                    }
                    if processing > 0 {
                        crate::ui::Stat { icon: IconName::Clock, value: processing.to_string(), label: "lagi diproses" }
                    }
                }
            }
        }
        div { class: "banner-fade lg:[--fade-to:var(--surface-1)]", style: "--tint:{tint}", "aria-hidden": "true" }
    }
}

#[component]
fn StatusBadge(status: TrackStatus, #[props(default)] file_sent: bool) -> Element {
    match status {
        // A ready track is the normal case: only states that need attention get a badge.
        TrackStatus::Ready => rsx! {},
        TrackStatus::Failed => rsx! {
            span { class: "inline-flex flex-none items-center gap-1 text-12 font-bold text-danger", Icon { name: IconName::Alert, size: 14 } "Belum berhasil" }
        },
        TrackStatus::Processing => rsx! {
            span { class: "inline-flex flex-none items-center gap-1.5 text-12 font-bold text-amber",
                span { class: "size-3 animate-spin rounded-full border-2 border-current border-t-transparent", "aria-hidden": "true" }
                "Diproses"
            }
        },
        // The file is all there; only the details were never saved.
        TrackStatus::Uploading if file_sent => rsx! {
            span { class: "inline-flex flex-none items-center gap-1 text-12 font-bold text-amber", Icon { name: IconName::Edit, size: 14 } "Detail belum diisi" }
        },
        TrackStatus::Uploading => rsx! {
            span { class: "inline-flex flex-none items-center gap-1.5 text-12 font-bold text-ink-2",
                span { class: "size-3 animate-spin rounded-full border-2 border-current border-t-transparent", "aria-hidden": "true" }
                "Belum selesai diunggah"
            }
        },
    }
}

#[component]
fn UploadRow(upload: UploadStatus, ready: Vec<api_types::TrackSummary>, on_edit: EventHandler<TrackId>) -> Element {
    let player = use_player();
    let store = use_store();
    let toaster = use_toaster();
    let ui = use_ui();
    let mut retrying = use_signal(|| false);
    let u = upload.clone();
    let title = display_title(&u);
    let track_id = u.track_id;
    let is_ready = u.status == TrackStatus::Ready;
    let current = player.current_id() == Some(track_id);
    let art = u.track.as_ref().map(Art::track).unwrap_or_else(|| Art::seeded(&track_id.to_string()));
    let artist = u.track.as_ref().map(|t| t.artist.name.clone()).unwrap_or_default();
    let size = format!("{:.1} MB", u.size_bytes as f64 / 1_048_576.0).replace('.', ",");
    let visibility = u.track.as_ref().map(|t| visibility_label(t.visibility));
    let index = ready.iter().position(|t| t.id == track_id);
    let upload_id = u.id;
    let uploads = use_context::<crate::uploads::Uploads>();
    let nav = use_navigator();
    // Left unfinished (tab closed mid-upload, or details never saved): pick it up again.
    let file_sent = u.bytes_received == u.size_bytes;
    let resend_input = format!("resend-{upload_id}");
    let fill_details = {
        let u = u.clone();
        move |_| {
            uploads.resume(&u, None);
            nav.push(Route::UploadDetail {});
        }
    };
    let resend = {
        let u = u.clone();
        let input = resend_input.clone();
        move |_| {
            let Some(file) = crate::platform::upload::files_of_input(&input).into_iter().next() else { return };
            if file.size != u.size_bytes {
                toaster.error(format!("Pilih file yang sama: {}", u.filename));
                return;
            }
            uploads.resume(&u, Some(file));
            nav.push(Route::UploadDetail {});
        }
    };
    let play = move |_| {
        if let Some(i) = index {
            let context = PlayContext { source: PlaySource::Library, label: "Upload kamu".into(), href: Some("/uploads/mine".into()) };
            player.play_list(ready.clone(), i, context);
        }
    };
    let retry = move |_| {
        retrying.set(true);
        spawn(async move {
            match crate::api::uploads::retry(upload_id).await {
                Ok(_) => {
                    toaster.info("Diproses ulang");
                    store.invalidate();
                }
                Err(e) => toaster.error(e.message()),
            }
            retrying.set(false);
        });
    };
    let del_title = title.clone();
    let delete = move |_| {
        let t = del_title.clone();
        ui.confirm("Hapus lagu?", &format!("{t} dihapus dari Nada, termasuk dari playlist orang lain. Ini nggak bisa dibatalkan."), "Hapus", move || {
            let t = t.clone();
            dioxus::core::spawn_forever(async move {
                match crate::api::tracks::delete_track(track_id).await {
                    Ok(_) => {
                        toaster.info(format!("{t} dihapus"));
                        store.invalidate();
                    }
                    Err(e) => toaster.error(e.message()),
                }
            });
        });
    };
    let title_tone = if current { "text-amber" } else { "text-ink" };
    rsx! {
        li { class: "group flex min-h-16 items-center gap-1 rounded-8 hover:bg-surface-2",
            button {
                r#type: "button",
                class: "tap flex min-w-0 flex-1 items-center gap-3 rounded-8 px-2 py-1.5 text-left disabled:cursor-default",
                disabled: !is_ready,
                "aria-label": if is_ready { "Putar {title}" } else { "{title}" },
                onclick: play,
                div { class: "relative",
                    Cover { art, size: 64, class: "size-12 lg:size-14" }
                    if current {
                        span { class: "absolute inset-0 flex items-center justify-center rounded-6 bg-black/40",
                            EqBars { paused: !player.is_playing() }
                        }
                    }
                }
                span { class: "flex min-w-0 flex-1 flex-col gap-1",
                    span { class: "truncate text-15 font-semibold {title_tone}", "{title}" }
                    span { class: "flex min-w-0 items-center gap-2 text-13 text-ink-2",
                        StatusBadge { status: u.status, file_sent }
                        if !artist.is_empty() {
                            span { class: "truncate", "{artist}" }
                        }
                        span { class: "hidden sm:inline", "· {size}" }
                    }
                    if u.status == TrackStatus::Failed {
                        span { class: "text-12 text-danger", {u.fail_reason.clone().unwrap_or_else(|| "Lagu nggak bisa diproses.".into())} }
                    }
                }
                if let Some(vl) = visibility {
                    span { class: "hidden lg:inline-flex", Tag { label: vl, accent: vl == "Publik" } }
                }
            }
            if u.status == TrackStatus::Failed {
                Button { variant: Variant::Outline, small: true, icon: IconName::Repeat, loading: retrying(), onclick: retry, "Coba lagi" }
            }
            if u.status == TrackStatus::Uploading && file_sent {
                Button { variant: Variant::Outline, small: true, onclick: fill_details, "Isi detail" }
            }
            if u.status == TrackStatus::Uploading && !file_sent {
                label {
                    class: "press inline-flex h-9 cursor-pointer items-center justify-center gap-2 whitespace-nowrap rounded-full border border-line px-4 text-14 font-bold text-ink hover:bg-surface-2 focus-within:ring-2 focus-within:ring-amber",
                    title: "Pilih lagi file {u.filename}",
                    input { id: "{resend_input}", r#type: "file", class: "sr-only", accept: crate::pages::upload::ACCEPT, onchange: resend }
                    Icon { name: IconName::Upload, size: 16 }
                    "Kirim ulang"
                }
            }
            if u.track.is_some() && u.status != TrackStatus::Uploading {
                IconButton { icon: IconName::Edit, label: "Edit {title}", icon_size: 20, onclick: move |_| on_edit.call(track_id) }
            }
            IconButton { icon: IconName::Trash, label: "Hapus {title}", icon_size: 20, onclick: delete }
        }
    }
}

/// Loads what the edit form needs that the list does not carry: track number and lyrics.
#[component]
fn EditTrack(id: TrackId, on_close: EventHandler<()>) -> Element {
    let data = use_resource(move || async move {
        let detail = crate::api::tracks::get_track(id).await?;
        let lrc = if detail.track.has_lyrics { crate::api::tracks::lyrics(id).await.ok().and_then(|l| l.lrc) } else { None };
        Ok::<_, crate::api::ApiError>((detail, lrc.unwrap_or_default()))
    });
    let categories = use_resource(|| async { crate::api::catalog::categories().await.unwrap_or_default() });
    let state = data.read().clone();
    match state {
        None => rsx! {
            Dialog { title: "Edit lagu", on_close, wide: true,
                div { class: "mt-5 flex flex-col gap-4", role: "status", "aria-label": "Memuat",
                    Skeleton { class: "h-32 w-32" }
                    Skeleton { class: "h-12 w-full" }
                    Skeleton { class: "h-12 w-full" }
                }
            }
        },
        Some(Err(e)) => rsx! {
            Dialog { title: "Edit lagu", on_close,
                p { class: "mt-3 text-14 text-ink-2", "{e.message()}" }
            }
        },
        Some(Ok((detail, lrc))) => rsx! {
            EditForm { detail, lrc, categories: categories.read().clone().unwrap_or_default(), on_close }
        },
    }
}

#[component]
fn EditForm(detail: api_types::TrackDetail, lrc: String, categories: Vec<Category>, on_close: EventHandler<()>) -> Element {
    let store = use_store();
    let toaster = use_toaster();
    let t = detail.track.clone();
    let id = t.id;
    let title = use_signal(|| t.title.clone());
    let artist = use_signal(|| t.artist.name.clone());
    let album = use_signal(|| t.album.as_ref().map(|a| a.title.clone()).unwrap_or_default());
    let mut category = use_signal(|| t.category.as_ref().map(|c| c.slug.clone()).unwrap_or_default());
    let track_no = use_signal(|| detail.track_no.map(|n| n.to_string()).unwrap_or_default());
    let year = use_signal(|| detail.album_year.map(|y| y.to_string()).unwrap_or_default());
    let mut lyrics = use_signal(|| lrc.clone());
    let mut visibility = use_signal(|| t.visibility);
    let mut rights = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut cover_busy = use_signal(|| false);
    let mut cover = use_signal(|| Art::track(&t));
    let mut errors = use_signal(Vec::<api_types::FieldError>::new);
    let to_public = visibility() == Visibility::Public && t.visibility != Visibility::Public;

    let pick_cover = move |_| {
        let Some(file) = crate::platform::upload::files_of_input(COVER_INPUT).into_iter().next() else { return };
        if file.size > v::IMAGE_MAX_BYTES {
            toaster.error("Gambarnya kebesaran. Maksimal 10 MB.");
            return;
        }
        cover_busy.set(true);
        spawn(async move {
            match crate::platform::upload::read_bytes(&file).await {
                Some(bytes) => match crate::api::tracks::put_cover(id, bytes, &file.mime).await {
                    Ok(d) => {
                        cover.set(Art::track(&d.track));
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

    let original = detail.clone();
    let original_lrc = lrc.clone();
    let submit = move |e: FormEvent| {
        e.prevent_default();
        let o = &original.track;
        let (ti, ar, al) = (title.read().trim().to_string(), artist.read().trim().to_string(), album.read().trim().to_string());
        let ly = lyrics.read().trim().to_string();
        let no_text = track_no.read().trim().to_string();
        let no = no_text.parse::<u32>().ok();
        let year_text = year.read().trim().to_string();
        let yr = year_text.parse::<i32>().ok().filter(|y| v::year("year", *y).is_none());
        let mut errs = v::collect([
            v::required_text("title", &ti, v::TITLE_MAX),
            v::required_text("artist", &ar, v::TITLE_MAX),
            v::optional_text("album", &al, v::TITLE_MAX),
            v::lyrics(&ly),
        ]);
        if !no_text.is_empty() && no.is_none() {
            errs.push(api_types::FieldError { field: "track_no".into(), message: "Isi pakai angka".into() });
        }
        if !year_text.is_empty() && yr.is_none() {
            errs.push(api_types::FieldError { field: "year".into(), message: "Tahun 4 angka, misalnya 2024".into() });
        }
        let going_public = visibility() == Visibility::Public && o.visibility != Visibility::Public;
        if going_public && !rights() {
            errs.push(api_types::FieldError { field: "rights_confirmed".into(), message: "Centang dulu kalau kamu pemilik hak lagu ini".into() });
        }
        errors.set(errs.clone());
        if !errs.is_empty() {
            return;
        }
        let cat = category();
        let input = TrackMetadataInput {
            title: (ti != o.title).then_some(ti),
            artist: (ar != o.artist.name).then_some(ar),
            album: (al != o.album.as_ref().map(|a| a.title.clone()).unwrap_or_default()).then_some(al),
            category: (!cat.is_empty() && Some(&cat) != o.category.as_ref().map(|c| &c.slug)).then_some(cat),
            track_no: (no != original.track_no).then_some(no).flatten(),
            year: (yr != original.album_year).then_some(yr).flatten(),
            lyrics_lrc: (ly != original_lrc.trim()).then_some(ly),
            visibility: (visibility() != o.visibility).then_some(visibility()),
            rights_confirmed: going_public && rights(),
        };
        if input == TrackMetadataInput::default() {
            on_close.call(());
            return;
        }
        busy.set(true);
        spawn(async move {
            match crate::api::tracks::update(id, &input).await {
                Ok(_) => {
                    toaster.info("Lagu disimpan");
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
    let lyrics_error = field_error(&errs, "lyrics_lrc").or_else(|| field_error(&errs, "lyrics"));
    let rights_error = field_error(&errs, "rights_confirmed");
    let options: Vec<(String, String)> = [Visibility::Private, Visibility::Unlisted, Visibility::Public]
        .iter()
        .map(|v| (v.as_str().to_string(), visibility_label(*v).to_string()))
        .collect();
    let vis_hint = match visibility() {
        Visibility::Private => "Cuma kamu yang bisa dengerin.",
        Visibility::Unlisted => "Nggak muncul di pencarian, tapi bisa dibuka lewat link.",
        Visibility::Public => "Semua pengguna Nada bisa nemu lagu ini.",
    };
    rsx! {
        Dialog { title: "Edit lagu", on_close, wide: true,
            form { class: "mt-5 flex flex-col gap-4", onsubmit: submit, novalidate: true,
                div { class: "flex flex-col gap-4 sm:flex-row sm:items-start",
                    div { class: "relative flex-none self-start",
                        Cover { art: cover(), size: 300, class: "size-32 rounded-10!" }
                        label {
                            class: "press absolute right-1.5 bottom-1.5 flex size-9 cursor-pointer items-center justify-center rounded-full bg-night/80 text-ink focus-within:ring-2 focus-within:ring-amber",
                            title: "Ganti sampul",
                            input { id: COVER_INPUT, r#type: "file", class: "sr-only", accept: "image/jpeg,image/png,image/webp", "aria-label": "Ganti sampul", disabled: cover_busy(), onchange: pick_cover }
                            if cover_busy() {
                                span { class: "size-4 animate-spin rounded-full border-2 border-current border-t-transparent", "aria-hidden": "true" }
                            } else {
                                Icon { name: IconName::Image, size: 18 }
                            }
                        }
                    }
                    div { class: "flex flex-1 flex-col gap-3",
                        TextField { id: "track-edit-title", label: "Judul", value: title, error: field_error(&errs, "title") }
                        TextField { id: "track-edit-artist", label: "Artis", value: artist, error: field_error(&errs, "artist") }
                    }
                }
                // Phones: Kategori | Album, then No. lagu | Tahun. Wider: all four on one line.
                div { class: "grid grid-cols-2 gap-3 sm:grid-cols-[1fr_1fr_88px_88px]",
                    div { class: "flex flex-col gap-2",
                        label { class: "text-13 font-semibold text-ink", r#for: "track-edit-cat", "Kategori" }
                        select {
                            id: "track-edit-cat",
                            class: "h-12 w-full rounded-10 border border-line bg-surface-2 px-3 text-15 text-ink",
                            onchange: move |e| category.set(e.value()),
                            option { value: "", selected: category().is_empty(), "Pilih kategori" }
                            for c in categories.iter() {
                                option { key: "{c.slug}", value: "{c.slug}", selected: category() == c.slug, "{c.name}" }
                            }
                        }
                    }
                    TextField { id: "track-edit-album", label: "Album", value: album, error: field_error(&errs, "album") }
                    TextField { id: "track-edit-no", label: "No. lagu", value: track_no, kind: "number", error: field_error(&errs, "track_no") }
                    TextField { id: "track-edit-year", label: "Tahun", value: year, kind: "number", placeholder: "2024", error: field_error(&errs, "year") }
                }
                div { class: "flex flex-col gap-2",
                    label { class: "text-13 font-semibold text-ink", r#for: "track-edit-lyrics", "Lirik (opsional)" }
                    textarea {
                        id: "track-edit-lyrics",
                        class: "h-28 w-full resize-y rounded-10 border bg-surface-1 p-3 font-mono text-13 text-ink placeholder:text-ink-3",
                        class: if lyrics_error.is_some() { "border-danger" } else { "border-line" },
                        placeholder: "[00:12.40] Lampu jalan mulai nyala satu-satu",
                        spellcheck: "false",
                        "aria-invalid": lyrics_error.is_some(),
                        value: "{lyrics}",
                        oninput: move |e| lyrics.set(e.value()),
                    }
                    if let Some(err) = lyrics_error.clone() {
                        span { class: "text-12 text-danger", role: "alert", "{err}" }
                    }
                }
                div { class: "flex flex-col gap-2",
                    span { class: "text-13 font-semibold text-ink", "Siapa yang bisa dengerin" }
                    div { class: "flex flex-wrap items-center gap-3",
                        Segmented {
                            label: "Visibilitas lagu",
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
                    if to_public {
                        // Appears below the fold; bring it up past the sticky buttons so it is seen.
                        label {
                            class: "mt-1 flex scroll-mb-28 cursor-pointer items-start gap-3 rounded-10 bg-amber-dark p-3 text-14 text-amber-soft",
                            onmounted: move |e: MountedEvent| {
                                spawn(async move {
                                    let opts = ScrollToOptions {
                                        behavior: ScrollBehavior::Smooth,
                                        vertical: ScrollLogicalPosition::Nearest,
                                        ..ScrollToOptions::default()
                                    };
                                    let _ = e.scroll_to_with_options(opts).await;
                                });
                            },
                            input {
                                r#type: "checkbox",
                                class: "mt-0.5 size-5 flex-none accent-amber",
                                checked: rights(),
                                "aria-invalid": rights_error.is_some(),
                                onchange: move |e| rights.set(e.checked()),
                            }
                            span { "Saya pemilik hak lagu ini, atau punya izin buat membagikannya ke semua pengguna Nada." }
                        }
                        if let Some(err) = rights_error.clone() {
                            span { class: "text-12 text-danger", role: "alert", "{err}" }
                        }
                    }
                }
                DialogActions {
                    Button { variant: Variant::Ghost, onclick: move |_| on_close.call(()), "Batal" }
                    Button { submit: true, loading: busy(), "Simpan" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polling_runs_only_while_something_is_unfinished() {
        let item = |status| UploadStatus {
            id: Default::default(),
            track_id: Default::default(),
            filename: "a.mp3".into(),
            size_bytes: 1,
            bytes_received: 1,
            status,
            fail_reason: None,
            track: None,
            created_at: time::OffsetDateTime::UNIX_EPOCH,
        };
        assert!(!needs_poll(&[item(TrackStatus::Ready), item(TrackStatus::Failed)]));
        assert!(needs_poll(&[item(TrackStatus::Ready), item(TrackStatus::Processing)]));
        assert!(!needs_poll(&[item(TrackStatus::Uploading)]));
        assert!(!needs_poll(&[]));
    }
}
