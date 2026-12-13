//! Upload lagu (D11 desktop, M19 mobile). Files go into the app-wide `Uploads` queue, so they
//! keep uploading while the user browses. Desktop shows the list and the selected file's details
//! side by side; mobile shows the list first and the details after "Lanjut isi detail".

use api_types::{Category, FieldError, Visibility};
use dioxus::prelude::*;

use crate::routes::Route;
use crate::ui::a_controls::Switch;
use crate::ui::button::{Button, Variant};
use crate::ui::cover::{Art, Cover};
use crate::ui::icon::{Icon, IconName};
use crate::ui::page::PageHeading;
use crate::ui::state::InfoBadge;
use crate::uploads::{Details, Item, Phase, Uploads, lyrics_synced};

const FILE_INPUT: &str = "upload-files";
const COVER_INPUT: &str = "upload-cover";
const ACCEPT: &str = ".mp3,.m4a,.flac,.wav,.ogg,audio/*";

fn field_error(errs: &[FieldError], field: &str) -> Option<String> {
    errs.iter().find(|e| e.field == field).map(|e| e.message.clone())
}

#[component]
pub fn UploadPage() -> Element {
    let uploads = use_context::<Uploads>();
    let items = uploads.items();
    let mut errors = use_signal(Vec::<(u64, Vec<FieldError>)>::new);
    let mut mobile_details = use_signal(|| false);
    let categories = use_resource(|| async { crate::api::catalog::categories().await.unwrap_or_default() });
    let categories = categories.read().clone().unwrap_or_default();

    let pending = items.iter().filter(|i| i.phase.awaiting_details()).count();
    let sending = items.iter().any(|i| matches!(i.phase, Phase::Sending { .. }));
    let selected = uploads.selected().filter(|i| i.phase.awaiting_details());
    let finished = items.iter().any(|i| i.phase.finished());

    let pick = move |_| uploads.add(crate::platform::upload::files_of_input(FILE_INPUT));
    let save = move |_| {
        let blocked = uploads.save_all();
        if let Some((key, _)) = blocked.first() {
            uploads.select(*key);
        } else {
            mobile_details.set(false);
        }
        errors.set(blocked);
    };
    let cancel_all = move |_| {
        for item in uploads.items().into_iter().filter(|i| i.phase.awaiting_details()) {
            uploads.cancel(item.key);
        }
        mobile_details.set(false);
    };
    let save_label = if pending > 0 { format!("Simpan {pending} lagu") } else { "Simpan".to_string() };
    let file_input = rsx! {
        input { id: FILE_INPUT, r#type: "file", multiple: true, accept: ACCEPT, class: "sr-only", onchange: pick }
    };

    rsx! {
        // Phones: fill the space between the top bar (64px) and the player and tab bar (180px).
        div { class: "flex min-h-[calc(100svh_-_244px)] flex-col lg:min-h-full",
            PageHeading { title: "Upload lagu" }
            div { class: "grid flex-1 grid-cols-1 gap-6 px-4 pb-8 lg:grid-cols-2 lg:px-8",
                // List: always on desktop, hidden on mobile while the details are open.
                // On mobile, with nothing picked yet, the button sits in the middle of the screen.
                div {
                    class: if mobile_details() { "hidden flex-col gap-3 lg:flex" } else { "flex flex-col gap-3" },
                    class: if items.is_empty() { "justify-center lg:justify-start" } else { "" },
                    {file_input}
                    DropZone {}
                    if items.is_empty() {
                        InfoBadge { "Lagu baru otomatis privat sampai kamu ubah." }
                    }
                    for item in items.iter() {
                        FileRow { key: "{item.key}", item: item.clone(), selected: selected.as_ref().is_some_and(|s| s.key == item.key) }
                    }
                    if finished {
                        div { class: "flex items-center justify-between pt-1 text-13",
                            Link { to: Route::MyUploads {}, class: "font-semibold text-amber hover:underline", "Lihat di Upload kamu" }
                            button { class: "press text-ink-2 hover:text-ink", onclick: move |_| uploads.clear_finished(), "Bersihkan yang selesai" }
                        }
                    }
                    if pending > 0 {
                        div { class: "sticky bottom-[calc(var(--mobile-chrome,0px)+12px)] mt-2 lg:hidden",
                            Button { full: true, onclick: move |_| mobile_details.set(true), "Lanjut isi detail" }
                        }
                    }
                }
                // Details of the selected file.
                div { class: if mobile_details() { "flex flex-col gap-4" } else { "hidden flex-col gap-4 lg:flex" },
                    if mobile_details() {
                        div { class: "flex items-center gap-2 lg:hidden",
                            button {
                                class: "press flex size-10 items-center justify-center rounded-full text-ink",
                                "aria-label": "Kembali ke daftar file",
                                onclick: move |_| mobile_details.set(false),
                                Icon { name: IconName::Back, size: 22 }
                            }
                            h2 { class: "text-18 font-bold text-ink", "Isi judul & sampul" }
                        }
                    }
                    if let (Some(item), true) = (selected.as_ref(), pending > 1) {
                        FilePicker { items: items.clone(), current: item.key }
                    }
                    match selected {
                        Some(item) => {
                            let errs = errors.read().iter().find(|(k, _)| *k == item.key).map(|(_, e)| e.clone()).unwrap_or_default();
                            rsx! {
                                DetailsForm { key: "{item.key}", item, categories: categories.clone(), errs }
                            }
                        }
                        None => rsx! {
                            div { class: "flex flex-1 items-center justify-center rounded-16 border border-line p-8 text-center text-14 text-ink-2",
                                if items.is_empty() { "Pilih file lagu dulu, detailnya diisi di sini." } else { "Pilih file di daftar buat isi detailnya." }
                            }
                        },
                    }
                    if pending > 0 {
                        div { class: "sticky bottom-[var(--mobile-chrome,0px)] z-10 -mx-4 mt-auto flex flex-col gap-2 border-t border-line/60 bg-bg px-4 py-3 lg:static lg:mx-0 lg:border-0 lg:bg-transparent lg:px-0 lg:py-0 lg:pt-2",
                            div { class: "flex justify-end gap-2.5 max-lg:[&>*]:flex-1",
                                Button { variant: Variant::Outline, onclick: cancel_all, "Batal" }
                                Button { disabled: sending, onclick: save, "{save_label}" }
                            }
                            if sending {
                                InfoBadge { "Upload masih jalan." }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// D11 dashed drop target; on mobile (M19) a plain "Pilih file lagu" button.
#[component]
fn DropZone() -> Element {
    let uploads = use_context::<Uploads>();
    let mut over = use_signal(|| false);
    rsx! {
        div {
            class: "hidden h-[180px] flex-col items-center justify-center gap-1.5 rounded-16 border-2 border-dashed text-center transition-[scale,background-color,border-color] duration-200 ease-out lg:flex",
            class: if over() { "scale-[1.02] border-amber bg-amber-dark" } else { "border-line bg-surface-1" },
            ondragover: move |e| {
                e.prevent_default();
                over.set(true);
            },
            ondragleave: move |_| over.set(false),
            ondrop: move |e| {
                e.prevent_default();
                over.set(false);
                uploads.add(crate::platform::upload::files_of_drop(&e.data()));
            },
            span { class: if over() { "text-amber transition-transform duration-200 -translate-y-1" } else { "text-amber transition-transform duration-200" },
                Icon { name: IconName::Upload, size: 28 }
            }
            span { class: "text-16 font-bold text-ink", "Seret file lagu ke sini" }
            span { class: "text-13 text-ink-2", "atau" }
            label { r#for: FILE_INPUT, class: "cursor-pointer text-14 font-bold text-amber hover:underline", "pilih dari komputer" }
            span { class: "mt-1 text-12 text-ink-3", "MP3, M4A, FLAC, WAV, OGG · maks 100 MB" }
        }
        div { class: "flex flex-col gap-2 lg:hidden",
            label {
                r#for: FILE_INPUT,
                class: "press flex h-12 cursor-pointer items-center justify-center gap-2 rounded-full bg-amber font-bold text-night",
                Icon { name: IconName::Upload, size: 20 }
                "Pilih file lagu"
            }
            span { class: "text-center text-12 text-ink-2", "MP3, M4A, FLAC, WAV, OGG · maks 100 MB" }
        }
    }
}

fn status_text(item: &Item) -> (String, &'static str) {
    match &item.phase {
        Phase::Rejected(why) => (why.clone(), "text-danger"),
        Phase::Sending { sent, total } => {
            let pct = if *total == 0 { 0 } else { sent * 100 / total };
            let eta = Uploads::eta(item).map(|s| format!(" · {}", crate::format::eta(s))).unwrap_or_default();
            (format!("Mengirim {pct}%{eta}"), "text-ink-2")
        }
        Phase::Uploaded => ("Terkirim. Tinggal isi detailnya".into(), "text-success"),
        Phase::Saving => ("Menyimpan detail…".into(), "text-ink-2"),
        Phase::Processing => ("Lagi disiapin biar bisa diputar…".into(), "text-amber"),
        Phase::Ready(_) => ("Siap diputar".into(), "text-success"),
        Phase::Failed(why) => (why.clone(), "text-danger"),
    }
}

/// How far along a file is, for the ring and the bar: a share of the transfer while sending,
/// `None` while the server works with no figure to show.
fn progress(phase: &Phase) -> Option<f64> {
    match phase {
        Phase::Sending { sent, total } if *total > 0 => {
            Some((*sent as f64 / *total as f64).clamp(0.0, 1.0))
        }
        Phase::Sending { .. } => Some(0.0),
        Phase::Saving | Phase::Processing => None,
        _ => Some(1.0),
    }
}

/// The badge left of a file: a ring that fills while sending, spins while the server works,
/// and turns into a tick (or a warning) at the end.
#[component]
fn UploadRing(phase: Phase) -> Element {
    const R: f64 = 17.0;
    let circ = 2.0 * std::f64::consts::PI * R;
    let failed = matches!(phase, Phase::Failed(_) | Phase::Rejected(_));
    let done = matches!(phase, Phase::Ready(_) | Phase::Uploaded);
    let busy = matches!(phase, Phase::Saving | Phase::Processing);
    let offset = progress(&phase)
        .map(|p| circ * (1.0 - p))
        .unwrap_or(circ * 0.72);
    let stroke = if failed {
        "stroke-danger"
    } else if done {
        "stroke-success"
    } else {
        "stroke-amber"
    };
    let (icon, tone) = if failed {
        (IconName::Alert, "text-danger")
    } else if done {
        (IconName::Check, "text-success anim-done")
    } else {
        (IconName::Note, "text-ink-2")
    };
    rsx! {
        div { class: "relative size-10 flex-none", "aria-hidden": "true",
            svg { class: "absolute inset-0 size-10 -rotate-90", view_box: "0 0 40 40",
                circle { cx: "20", cy: "20", r: "{R}", fill: "none", stroke_width: "3", class: "stroke-surface-3" }
                g { class: if busy { "ring-spin" } else { "" },
                    circle {
                        class: "ring-progress {stroke}",
                        cx: "20",
                        cy: "20",
                        r: "{R}",
                        fill: "none",
                        stroke_width: "3",
                        stroke_linecap: "round",
                        stroke_dasharray: "{circ:.2}",
                        stroke_dashoffset: "{offset:.2}",
                    }
                }
            }
            span { key: "{tone}", class: "absolute inset-0 flex items-center justify-center {tone}",
                Icon { name: icon, size: 18 }
            }
        }
    }
}

#[component]
fn FileRow(item: Item, selected: bool) -> Element {
    let uploads = use_context::<Uploads>();
    let key = item.key;
    let (status, tone) = status_text(&item);
    let pct = progress(&item.phase).map(|p| p * 100.0);
    let bar = match &item.phase {
        Phase::Sending { .. } => "bg-amber bar-stripes",
        Phase::Rejected(_) | Phase::Failed(_) => "bg-danger",
        Phase::Processing | Phase::Saving => "bg-amber bar-indeterminate",
        _ => "bg-success",
    };
    let label = match pct {
        Some(p) => format!("{} {p:.0}%", item.name),
        None => format!("{} lagi diproses", item.name),
    };
    let selectable = item.phase.awaiting_details();
    let size = crate::format::bytes(item.size);
    let close_label = if item.phase.finished() { "Hapus dari daftar" } else { "Batalkan upload" };
    rsx! {
        div {
            class: "anim-rise flex flex-col gap-2.5 rounded-12 border bg-surface-2 p-3.5 transition-colors duration-200",
            class: if selected { "border-amber" } else { "border-line" },
            class: if selectable { "tap cursor-pointer" } else { "" },
            onclick: move |_| {
                if selectable {
                    uploads.select(key);
                }
            },
            div { class: "flex items-center gap-3",
                UploadRing { phase: item.phase.clone() }
                div { class: "min-w-0 flex-1",
                    p { class: "truncate text-14 font-semibold text-ink", "{item.name}" }
                    p { class: "text-12", "aria-live": "polite",
                        span { class: "text-ink-2", "{size} · " }
                        span { class: tone, "{status}" }
                    }
                }
                if matches!(item.phase, Phase::Failed(_)) && item.upload.is_some() {
                    Button { small: true, variant: Variant::Outline, onclick: move |e: MouseEvent| {
                        e.stop_propagation();
                        uploads.retry(key);
                    }, "Coba lagi" }
                }
                button {
                    class: "press flex size-8 flex-none items-center justify-center rounded-full text-ink-2 hover:text-ink",
                    "aria-label": "{close_label} {item.name}",
                    onclick: move |e| {
                        e.stop_propagation();
                        uploads.cancel(key);
                    },
                    Icon { name: IconName::Close, size: 18 }
                }
            }
            div {
                class: "relative h-1.5 w-full overflow-hidden rounded-full bg-surface-3",
                role: "progressbar",
                "aria-label": "{label}",
                "aria-valuemin": "0",
                "aria-valuemax": "100",
                "aria-valuenow": pct.map(|p| format!("{p:.0}")),
                if pct.is_some() {
                    div { class: "h-full rounded-full transition-[width] duration-300 ease-out {bar}", style: "width: {pct.unwrap_or(0.0):.1}%" }
                } else {
                    div { class: "absolute inset-y-0 rounded-full {bar}" }
                }
            }
        }
    }
}

/// With several files waiting, lets mobile users switch files without going back to the list.
#[component]
fn FilePicker(items: Vec<Item>, current: u64) -> Element {
    let uploads = use_context::<Uploads>();
    rsx! {
        div { class: "flex gap-2 overflow-x-auto lg:hidden",
            for item in items.into_iter().filter(|i| i.phase.awaiting_details()) {
                button {
                    key: "{item.key}",
                    class: "press h-9 max-w-48 flex-none truncate rounded-full px-4 text-13 font-semibold",
                    class: if item.key == current { "bg-inverse text-on-inverse" } else { "bg-surface-2 text-ink" },
                    onclick: move |_| uploads.select(item.key),
                    "{item.details.title}"
                }
            }
        }
    }
}

#[component]
fn DetailsForm(item: Item, categories: Vec<Category>, errs: Vec<FieldError>) -> Element {
    let uploads = use_context::<Uploads>();
    let key = item.key;
    let d = item.details.clone();
    let title = use_signal(|| d.title.clone());
    let artist = use_signal(|| d.artist.clone());
    let album = use_signal(|| d.album.clone());
    let mut category = use_signal(|| d.category.clone());
    let track_no = use_signal(|| d.track_no.clone());
    let year = use_signal(|| d.year.clone());
    let mut lyrics = use_signal(|| d.lyrics.clone());
    let mut public = use_signal(|| d.visibility == Visibility::Public);
    let mut rights = use_signal(|| d.rights);

    use_effect(move || {
        uploads.set_details(
            key,
            Details {
                title: title(),
                artist: artist(),
                album: album(),
                category: category(),
                track_no: track_no(),
                year: year(),
                lyrics: lyrics(),
                visibility: if public() { Visibility::Public } else { Visibility::Private },
                rights: rights(),
            },
        );
    });

    let pick_cover = move |_| {
        if let Some(file) = crate::platform::upload::files_of_input(COVER_INPUT).into_iter().next() {
            uploads.set_cover(key, file);
        }
    };
    let art = match &item.cover_url {
        Some(url) => Art::Image { small: url.clone(), medium: url.clone(), large: url.clone() },
        None => Art::Placeholder(key),
    };
    let lyrics_error = field_error(&errs, "lyrics_lrc");
    let rights_error = field_error(&errs, "rights_confirmed");
    let lyric_hint = match lyrics_synced(&lyrics()) {
        Some(true) => Some(("Liriknya bakal jalan barengan sama lagu.", "text-success")),
        Some(false) => Some(("Nggak ada timestamp, lirik tampil sebagai teks biasa.", "text-ink-2")),
        None => None,
    };
    rsx! {
        div { class: "flex flex-col gap-4",
            div { class: "flex gap-4",
                div { class: "relative flex flex-none self-start",
                    Cover { art, size: 300, class: "size-28 rounded-10! lg:size-32" }
                    label {
                        class: "press absolute right-1.5 bottom-1.5 flex size-9 cursor-pointer items-center justify-center rounded-full bg-night/80 text-ink focus-within:ring-2 focus-within:ring-amber",
                        title: "Pilih sampul",
                        input { id: COVER_INPUT, r#type: "file", class: "sr-only", accept: "image/jpeg,image/png,image/webp", "aria-label": "Pilih sampul", disabled: item.upload.is_none(), onchange: pick_cover }
                        Icon { name: IconName::Image, size: 18 }
                    }
                }
                div { class: "flex flex-1 flex-col gap-3",
                    crate::ui::a_auth::TextField { id: "upload-title", label: "Judul", value: title, error: field_error(&errs, "title") }
                    crate::ui::a_auth::TextField { id: "upload-artist", label: "Artis", value: artist, placeholder: "Kosongkan kalau artisnya kamu", error: field_error(&errs, "artist") }
                }
            }
            // Phones: Kategori | Album, then No. lagu | Tahun. Wider: all four on one line.
            div { class: "grid grid-cols-2 gap-3 sm:grid-cols-[1fr_1fr_88px_88px]",
                div { class: "flex flex-col gap-2",
                    label { class: "text-13 font-semibold text-ink", r#for: "upload-cat", "Kategori" }
                    select {
                        id: "upload-cat",
                        class: "h-12 w-full rounded-10 border border-line bg-surface-2 px-3 text-15 text-ink",
                        onchange: move |e| category.set(e.value()),
                        option { value: "", selected: category().is_empty(), "Pilih kategori" }
                        for c in categories.iter() {
                            option { key: "{c.slug}", value: "{c.slug}", selected: category() == c.slug, "{c.name}" }
                        }
                    }
                }
                crate::ui::a_auth::TextField { id: "upload-album", label: "Album", value: album, error: field_error(&errs, "album") }
                crate::ui::a_auth::TextField { id: "upload-no", label: "No. lagu", value: track_no, kind: "number", error: field_error(&errs, "track_no") }
                crate::ui::a_auth::TextField { id: "upload-year", label: "Tahun", value: year, kind: "number", placeholder: "2024", error: field_error(&errs, "year") }
            }
            div { class: "flex flex-col gap-2",
                label { class: "text-13 font-semibold text-ink", r#for: "upload-lyrics", "Lirik (opsional)" }
                textarea {
                    id: "upload-lyrics",
                    class: "h-28 w-full resize-y rounded-10 border bg-surface-1 p-3 font-mono text-13 text-ink placeholder:text-ink-3",
                    class: if lyrics_error.is_some() { "border-danger" } else { "border-line" },
                    placeholder: "[00:12.40] Lampu jalan mulai nyala satu-satu",
                    spellcheck: "false",
                    value: "{lyrics}",
                    oninput: move |e| lyrics.set(e.value()),
                }
                if let Some(err) = lyrics_error.clone() {
                    span { class: "text-12 text-danger", role: "alert", "{err}" }
                } else if let Some((hint, tone)) = lyric_hint {
                    span { class: "text-12 {tone}", "{hint}" }
                }
            }
            div { class: "flex items-center justify-between gap-4 text-14",
                div { class: "flex flex-col",
                    span { class: "font-semibold text-ink", "Publik" }
                    span { class: "text-12 text-ink-2",
                        if public() { "Semua pengguna Nada bisa nemu lagu ini" } else { "Cuma kamu yang bisa dengerin" }
                    }
                }
                Switch { label: "Publik", on: public(), onchange: move |v| public.set(v) }
            }
            if public() {
                label { class: "flex cursor-pointer items-start gap-3 rounded-10 bg-amber-dark p-3 text-14 text-amber-soft",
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
    }
}
