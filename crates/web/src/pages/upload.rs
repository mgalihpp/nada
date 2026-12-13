//! Upload lagu in two steps. Step 1 (`/upload`) shows the file requirements and the picker; once
//! files are picked they join the app-wide `Uploads` queue (so they keep uploading while the user
//! browses) and step 2 (`/upload/detail`) opens for the details. Desktop shows the file list
//! beside the form; mobile shows the current file on top and the full list in a bottom sheet.
//! Nothing on these pages is sticky: on phones the mini player and tab bar own the bottom edge.

use api_types::{Category, FieldError, Visibility};
use dioxus::prelude::*;

use crate::routes::Route;
use crate::ui::a_controls::Switch;
use crate::ui::button::{Button, Variant};
use crate::ui::cover::{Art, Cover};
use crate::ui::icon::{Icon, IconName};
use crate::ui::overlay::Sheet;
use crate::uploads::{Details, Item, Phase, Uploads, lyrics_synced};

const FILE_INPUT: &str = "upload-files";
const COVER_INPUT: &str = "upload-cover";
pub const ACCEPT: &str = ".mp3,.m4a,.flac,.wav,.ogg,audio/*";

fn field_error(errs: &[FieldError], field: &str) -> Option<String> {
    errs.iter()
        .find(|e| e.field == field)
        .map(|e| e.message.clone())
}

/// Hidden file input shared by every "pick files" control on a page; picking adds the files to
/// the queue and moves on to step 2.
#[component]
fn FileInput() -> Element {
    let uploads = use_context::<Uploads>();
    let nav = use_navigator();
    let route = use_route::<Route>();
    let on_detail = matches!(route, Route::UploadDetail {});
    rsx! {
        input {
            id: FILE_INPUT,
            r#type: "file",
            multiple: true,
            accept: ACCEPT,
            class: "sr-only",
            onchange: move |_| {
                let files = crate::platform::upload::files_of_input(FILE_INPUT);
                if !files.is_empty() {
                    uploads.add(files);
                    if !on_detail {
                        nav.push(Route::UploadDetail {});
                    }
                }
            },
        }
    }
}

/// Page title as in `PageHeading`, with an optional back link and the step indicator under it.
#[component]
fn UploadHeading(step: u8, #[props(default)] back: Option<Route>) -> Element {
    use_effect(|| crate::platform::dom::set_title("Upload lagu | Nada"));
    rsx! {
        header { class: "flex flex-col gap-4 px-4 pt-6 pb-5 lg:px-8 lg:pt-8 lg:pb-6",
            div { class: "flex items-center gap-1",
                if let Some(to) = back {
                    Link {
                        to,
                        class: "press -ml-2 flex size-10 flex-none items-center justify-center rounded-full text-ink hover:bg-surface-3",
                        "aria-label": "Kembali",
                        Icon { name: IconName::Back, size: 24 }
                    }
                }
                h1 { class: "text-28 font-extrabold tracking-tight text-ink lg:text-32",
                    "Upload lagu"
                }
            }
            Stepper { step }
        }
    }
}

#[component]
fn Stepper(step: u8) -> Element {
    rsx! {
        ol {
            class: "flex items-center justify-center gap-2.5 text-13 font-bold",
            "aria-label": "Langkah upload",
            StepItem { n: 1, step, label: "Pilih file" }
            li {
                class: if step >= 2 { "h-0.5 w-8 rounded-full bg-amber" } else { "h-0.5 w-8 rounded-full bg-line" },
                "aria-hidden": "true",
            }
            StepItem { n: 2, step, label: "Isi detail" }
        }
    }
}

#[component]
fn StepItem(n: u8, step: u8, label: String) -> Element {
    rsx! {
        li {
            class: "flex items-center gap-2",
            class: if n == step { "text-ink" } else if n < step { "text-ink-2" } else { "text-ink-3" },
            "aria-current": if n == step { Some("step") } else { None },
            if n < step {
                span { class: "flex size-6 items-center justify-center rounded-full bg-surface-3 text-success",
                    Icon { name: IconName::Check, size: 14 }
                }
            } else {
                span {
                    class: "flex size-6 items-center justify-center rounded-full text-12 font-extrabold",
                    class: if n == step { "bg-amber text-night" } else { "bg-surface-3 text-ink-2" },
                    "{n}"
                }
            }
            "{label}"
        }
    }
}

/// Step 1: what a file must be, and the picker.
#[component]
pub fn UploadPage() -> Element {
    let uploads = use_context::<Uploads>();
    let pending = uploads
        .items()
        .iter()
        .filter(|i| i.phase.awaiting_details())
        .count();
    rsx! {
        div { class: "pb-8",
            UploadHeading { step: 1 }
            div { class: "flex flex-col gap-6 px-4 lg:mx-auto lg:w-full lg:max-w-[944px] lg:gap-7 lg:px-8",
                FileInput {}
                // Files picked earlier still wait for details: say so first, not under the list.
                if pending > 0 {
                    Link {
                        to: Route::UploadDetail {},
                        class: "press flex items-center gap-3 rounded-12 bg-amber/12 px-4 py-3 text-14 text-ink hover:bg-amber/18",
                        Icon {
                            name: IconName::Edit,
                            size: 20,
                            class: "flex-none text-amber",
                        }
                        span { class: "min-w-0 flex-1 font-semibold",
                            "{pending} lagu belum diisi detailnya"
                        }
                        span { class: "flex-none font-bold text-amber", "Lanjut isi" }
                    }
                }
                DropZone {}
                Requirements {}
                label {
                    r#for: FILE_INPUT,
                    class: "press flex h-[52px] cursor-pointer items-center justify-center gap-2 rounded-full bg-amber text-15 font-extrabold text-night focus-within:ring-2 focus-within:ring-amber lg:hidden",
                    Icon { name: IconName::Upload, size: 20 }
                    "Pilih file lagu"
                }
            }
        }
    }
}

/// D11 dashed drop target, desktop only.
#[component]
fn DropZone() -> Element {
    let uploads = use_context::<Uploads>();
    let nav = use_navigator();
    let mut over = use_signal(|| false);
    rsx! {
        div {
            class: "hidden h-60 flex-col items-center justify-center gap-2.5 rounded-16 border-2 border-dashed text-center transition-[scale,background-color,border-color] duration-200 ease-out lg:flex",
            class: if over() { "scale-[1.02] border-amber bg-amber-dark" } else { "border-line bg-surface-2" },
            ondragover: move |e| {
                e.prevent_default();
                over.set(true);
            },
            ondragleave: move |_| over.set(false),
            ondrop: move |e| {
                e.prevent_default();
                over.set(false);
                let files = crate::platform::upload::files_of_drop(&e.data());
                if !files.is_empty() {
                    uploads.add(files);
                    nav.push(Route::UploadDetail {});
                }
            },
            span {
                class: "flex size-14 items-center justify-center rounded-full bg-amber text-night transition-transform duration-200",
                class: if over() { "-translate-y-1" } else { "" },
                Icon { name: IconName::Upload, size: 26 }
            }
            span { class: "text-18 font-extrabold text-ink", "Seret file lagu ke sini" }
            span { class: "text-14 text-ink-2",
                "atau "
                label {
                    r#for: FILE_INPUT,
                    class: "cursor-pointer font-bold text-amber hover:underline",
                    "pilih dari komputer"
                }
            }
        }
    }
}

#[component]
fn Requirements() -> Element {
    let rows = [
        (IconName::Note, "Format", "MP3, M4A, FLAC, WAV, atau OGG."),
        (
            IconName::Info,
            "Ukuran",
            "Maks 100 MB per file. Boleh banyak sekaligus.",
        ),
        (
            IconName::Lock,
            "Privat dulu",
            "Cuma kamu yang dengar sampai kamu jadikan publik.",
        ),
        (
            IconName::UserCheck,
            "Hak lagu",
            "Buat publik, lagunya harus milikmu atau kamu punya izin.",
        ),
    ];
    rsx! {
        section {
            class: "flex flex-col rounded-16 bg-surface-1 px-4 pt-1 lg:bg-transparent lg:px-0",
            "aria-labelledby": "upload-req",
            h2 {
                id: "upload-req",
                class: "pt-3.5 pb-1.5 text-14 font-extrabold text-ink lg:pt-0 lg:pb-2 lg:text-16",
                "Syarat file"
            }
            for (icon, title, body) in rows {
                div {
                    key: "{title}",
                    class: "flex items-start gap-3.5 border-b border-surface-3 py-3 last:border-b-0 lg:last:border-b",
                    span { class: "flex-none pt-px text-amber",
                        Icon { name: icon, size: 18 }
                    }
                    span { class: "flex flex-col gap-0.5",
                        span { class: "text-14 font-bold text-ink", "{title}" }
                        span { class: "text-13 leading-[19px] text-ink-2", "{body}" }
                    }
                }
            }
        }
    }
}

/// Step 2: details of the picked files.
#[component]
pub fn UploadDetailPage() -> Element {
    let uploads = use_context::<Uploads>();
    let nav = use_navigator();
    let items = uploads.items();
    let mut errors = use_signal(Vec::<(u64, Vec<FieldError>)>::new);
    let mut sheet = use_signal(|| false);
    let categories =
        use_resource(|| async { crate::api::catalog::categories().await.unwrap_or_default() });
    let categories = categories.read().clone().unwrap_or_default();

    let pending = items.iter().filter(|i| i.phase.awaiting_details()).count();
    let sending = items
        .iter()
        .any(|i| matches!(i.phase, Phase::Sending { .. }));
    // Every waiting file is saved at once, so one with an empty required field blocks the button.
    let incomplete = items
        .iter()
        .any(|i| i.phase.awaiting_details() && i.details.missing_required());
    let blocked = sending || incomplete;
    let hint = if incomplete {
        Some("Isi judul dulu, dan centang hak lagu kalau publik.")
    } else if sending {
        Some("Tunggu upload selesai dulu ya.")
    } else {
        None
    };
    let selected = uploads.selected().filter(|i| i.phase.awaiting_details());
    let finished = items.iter().any(|i| i.phase.finished());

    // Nothing picked: back to step 1. Otherwise keep a file that still needs details selected.
    use_effect(move || {
        let items = uploads.items();
        if items.is_empty() {
            nav.replace(Route::Upload {});
            return;
        }
        let current = uploads
            .selected()
            .is_some_and(|i| i.phase.awaiting_details());
        if !current {
            if let Some(first) = items.iter().find(|i| i.phase.awaiting_details()) {
                uploads.select(first.key);
            }
        }
    });

    let save = move |_| {
        let blocked = uploads.save_all();
        if let Some((key, _)) = blocked.first() {
            uploads.select(*key);
        }
        errors.set(blocked);
    };
    let cancel_all = move |_| {
        for item in uploads
            .items()
            .into_iter()
            .filter(|i| i.phase.awaiting_details())
        {
            uploads.cancel(item.key);
        }
    };
    let save_label = if pending > 1 {
        format!("Simpan {pending} lagu")
    } else {
        "Simpan".to_string()
    };
    let selected_key = selected.as_ref().map(|s| s.key);
    let file_list = |on_pick: Option<EventHandler<()>>| {
        rsx! {
            for item in items.iter() {
                FileRow {
                    key: "{item.key}",
                    item: item.clone(),
                    selected: selected_key == Some(item.key),
                    on_pick,
                }
            }
            if finished {
                div { class: "flex items-center justify-between pt-1 text-13",
                    Link {
                        to: Route::MyUploads {},
                        class: "font-semibold text-amber hover:underline",
                        "Lihat di Upload kamu"
                    }
                    button {
                        class: "press text-ink-2 hover:text-ink",
                        onclick: move |_| uploads.clear_finished(),
                        "Bersihkan yang selesai"
                    }
                }
            }
        }
    };
    // Desktop: above the form, right-aligned and sticky. Mobile: at the end of the form, stacked
    // and not sticky, so the mini player and tab bar keep the bottom edge.
    let actions = |class: &'static str| {
        rsx! {
            div { class,
                div { class: "flex flex-col gap-2.5 lg:flex-row-reverse lg:justify-start",
                    Button {
                        full: true,
                        class: "lg:w-auto",
                        disabled: blocked,
                        onclick: save,
                        "{save_label}"
                    }
                    Button {
                        full: true,
                        class: "lg:w-auto",
                        variant: Variant::Outline,
                        onclick: cancel_all,
                        "Batal"
                    }
                }
                if let Some(hint) = hint {
                    p { class: "pt-2 text-center text-12 text-ink-2 lg:text-right",
                        "{hint}"
                    }
                }
            }
        }
    };
    let add_more = rsx! {
        label {
            r#for: FILE_INPUT,
            class: "press flex h-11 cursor-pointer items-center justify-center gap-2 rounded-full border border-line text-14 font-bold text-ink hover:bg-surface-3 focus-within:ring-2 focus-within:ring-amber",
            Icon { name: IconName::Plus, size: 18 }
            "Tambah file"
        }
    };

    rsx! {
        div { class: "pb-8",
            UploadHeading { step: 2, back: Some(Route::Upload {}) }
            FileInput {}
            div { class: "grid grid-cols-1 items-start gap-5 px-4 lg:grid-cols-[320px_minmax(0,1fr)] lg:gap-6 lg:mx-auto lg:w-full lg:max-w-[1264px] lg:px-8",
                // Desktop: the whole list beside the form.
                aside {
                    class: "hidden flex-col gap-2.5 lg:flex",
                    "aria-label": "File yang diupload",
                    div { class: "flex items-center justify-between px-0.5",
                        span { class: "text-14 font-bold text-ink", "{items.len()} file" }
                        label {
                            r#for: FILE_INPUT,
                            class: "cursor-pointer text-13 font-bold text-amber hover:underline",
                            "+ Tambah file"
                        }
                    }
                    {file_list(None)}
                }
                div { class: "flex min-w-0 flex-col gap-5",
                    if selected.is_some() {
                        {actions("sticky top-0 z-10 hidden bg-surface-1 py-3 lg:block")}
                    }
                    // Mobile: the current file, tap to switch in the sheet.
                    if let Some(item) = selected.as_ref() {
                        CurrentFile {
                            item: item.clone(),
                            index: items.iter().position(|i| i.key == item.key).unwrap_or(0) + 1,
                            total: items.len(),
                            onclick: move |_| sheet.set(true),
                        }
                    }
                    match selected {
                        Some(item) => {
                            let errs = errors
                                .read()
                                .iter()
                                .find(|(k, _)| *k == item.key)
                                .map(|(_, e)| e.clone())
                                .unwrap_or_default();
                            rsx! {
                                div { class: "flex flex-col lg:rounded-16 lg:bg-surface-2 lg:p-6",
                                    DetailsForm {
                                        key: "{item.key}",
                                        item,
                                        categories: categories.clone(),
                                        errs,
                                    }
                                    {actions("pt-2 lg:hidden")}
                                }
                            }
                        }
                        None => rsx! {
                            Finished {
                                any_saved: finished
                                    || items.iter().any(|i| matches!(i.phase, Phase::Saving | Phase::Processing)),
                            }
                            div { class: "flex flex-col gap-2.5 lg:hidden", {file_list(None)} }
                        },
                    }
                }
            }
        }
        if sheet() {
            Sheet {
                label: "Daftar file",
                on_close: move |_| sheet.set(false),
                header: rsx! {
                    h2 { class: "px-4 pb-2 text-18 font-extrabold text-ink", "{items.len()} file" }
                },
                div { class: "flex flex-col gap-2.5 px-4 pb-2",
                    {file_list(Some(EventHandler::new(move |_| sheet.set(false))))}
                    {add_more}
                }
            }
        }
    }
}

/// Shown on step 2 once no file waits for details.
#[component]
fn Finished(any_saved: bool) -> Element {
    rsx! {
        div { class: "flex flex-col items-center gap-3 rounded-16 border border-line px-6 py-10 text-center",
            p { class: "text-16 font-bold text-ink",
                if any_saved {
                    "Detail lagu sudah disimpan"
                } else {
                    "Nggak ada file yang bisa diisi"
                }
            }
            div { class: "flex flex-wrap justify-center gap-2.5",
                if any_saved {
                    Link {
                        to: Route::MyUploads {},
                        class: "press inline-flex h-11 items-center rounded-full bg-amber px-5 text-14 font-bold text-night",
                        "Lihat di Upload kamu"
                    }
                }
                Link {
                    to: Route::Upload {},
                    class: "press inline-flex h-11 items-center rounded-full border border-line px-5 text-14 font-bold text-ink hover:bg-surface-3",
                    "Upload lagu lain"
                }
            }
        }
    }
}

/// Mobile header of step 2: the file being edited and a button to switch files.
#[component]
fn CurrentFile(
    item: Item,
    index: usize,
    total: usize,
    onclick: EventHandler<MouseEvent>,
) -> Element {
    rsx! {
        button {
            class: "tap flex w-full items-center gap-3 rounded-12 border border-surface-3 bg-surface-2 p-3 text-left lg:hidden",
            "aria-label": "Ganti file, sekarang {item.details.title}",
            onclick: move |e| onclick.call(e),
            UploadRing { phase: item.phase.clone() }
            span { class: "flex min-w-0 flex-1 flex-col gap-0.5",
                span { class: "truncate text-14 font-bold text-ink", "{item.details.title}" }
                span { class: "text-12 text-ink-2", "{index} dari {total} file" }
            }
            span { class: "flex h-8 flex-none items-center gap-1 rounded-full bg-surface-3 px-3 text-13 font-bold text-ink",
                "Ganti"
                Icon { name: IconName::Down, size: 14 }
            }
        }
    }
}

fn status_text(item: &Item) -> (String, &'static str) {
    match &item.phase {
        Phase::Rejected(why) => (why.clone(), "text-danger"),
        Phase::Sending { sent, total } => {
            let pct = if *total == 0 { 0 } else { sent * 100 / total };
            let eta = Uploads::eta(item)
                .map(|s| format!(" · {}", crate::format::eta(s)))
                .unwrap_or_default();
            (format!("Mengirim {pct}%{eta}"), "text-ink-2")
        }
        Phase::Uploaded => ("Terkirim".into(), "text-success"),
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
            svg {
                class: "absolute inset-0 size-10 -rotate-90",
                view_box: "0 0 40 40",
                circle {
                    cx: "20",
                    cy: "20",
                    r: "{R}",
                    fill: "none",
                    stroke_width: "3",
                    class: "stroke-surface-3",
                }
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
            span {
                key: "{tone}",
                class: "absolute inset-0 flex items-center justify-center {tone}",
                Icon { name: icon, size: 18 }
            }
        }
    }
}

#[component]
fn FileRow(item: Item, selected: bool, on_pick: Option<EventHandler<()>>) -> Element {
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
    let close_label = if item.phase.finished() {
        "Hapus dari daftar"
    } else {
        "Batalkan upload"
    };
    // The bar only matters while something moves; settled files show the status text alone.
    let show_bar = matches!(
        item.phase,
        Phase::Sending { .. } | Phase::Saving | Phase::Processing
    );
    let name = if selectable {
        item.details.title.clone()
    } else {
        item.name.clone()
    };
    rsx! {
        div {
            class: "anim-rise flex flex-col gap-2.5 rounded-12 border bg-surface-2 p-3 transition-colors duration-200",
            class: if selected { "border-amber" } else { "border-surface-3" },
            class: if selectable { "tap cursor-pointer" } else { "" },
            onclick: move |_| {
                if selectable {
                    uploads.select(key);
                    if let Some(f) = on_pick {
                        f.call(());
                    }
                }
            },
            div { class: "flex items-center gap-3",
                UploadRing { phase: item.phase.clone() }
                div { class: "min-w-0 flex-1",
                    p { class: "truncate text-14 font-semibold text-ink", "{name}" }
                    p { class: "truncate text-12", "aria-live": "polite",
                        span { class: "text-ink-2", "{size} · " }
                        span { class: tone, "{status}" }
                    }
                }
                if matches!(item.phase, Phase::Failed(_)) && item.upload.is_some() {
                    Button {
                        small: true,
                        variant: Variant::Outline,
                        onclick: move |e: MouseEvent| {
                            e.stop_propagation();
                            uploads.retry(key);
                        },
                        "Coba lagi"
                    }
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
            if show_bar {
                div {
                    class: "relative h-1.5 w-full overflow-hidden rounded-full bg-surface-3",
                    role: "progressbar",
                    "aria-label": "{label}",
                    "aria-valuemin": "0",
                    "aria-valuemax": "100",
                    "aria-valuenow": pct.map(|p| format!("{p:.0}")),
                    if pct.is_some() {
                        div {
                            class: "h-full rounded-full transition-[width] duration-300 ease-out {bar}",
                            style: "width: {pct.unwrap_or(0.0):.1}%",
                        }
                    } else {
                        div { class: "absolute inset-y-0 rounded-full {bar}" }
                    }
                }
            }
        }
    }
}

/// A titled group of the form, split from the next by a rule.
#[component]
fn FormSection(title: String, children: Element) -> Element {
    rsx! {
        section { class: "flex flex-col gap-3.5 border-b border-surface-3 py-5 first:pt-0 last:border-b-0 lg:gap-4 lg:py-6",
            h2 { class: "text-15 font-extrabold text-ink lg:text-16", "{title}" }
            {children}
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
                visibility: if public() {
                    Visibility::Public
                } else {
                    Visibility::Private
                },
                rights: rights(),
            },
        );
    });

    let pick_cover = move |_| {
        if let Some(file) = crate::platform::upload::files_of_input(COVER_INPUT)
            .into_iter()
            .next()
        {
            uploads.set_cover(key, file);
        }
    };
    let art = match &item.cover_url {
        Some(url) => Art::Image {
            small: url.clone(),
            medium: url.clone(),
            large: url.clone(),
        },
        None => Art::Placeholder(key),
    };
    let cover_ready = item.upload.is_some();
    let lyrics_error = field_error(&errs, "lyrics_lrc");
    let rights_error = field_error(&errs, "rights_confirmed");
    let lyric_hint = match lyrics_synced(&lyrics()) {
        Some(true) => Some(("Liriknya bakal jalan barengan sama lagu.", "text-success")),
        Some(false) => Some((
            "Nggak ada timestamp, lirik tampil sebagai teks biasa.",
            "text-ink-2",
        )),
        None => None,
    };
    rsx! {
        div { class: "flex flex-col",
            FormSection { title: "Info dasar",
                // Phones: "Sampul" over the preview, the upload button beside it, fields below.
                // Wider: fields beside the cover.
                div { class: "grid grid-cols-[104px_minmax(0,1fr)] items-center gap-x-4 gap-y-3.5 lg:grid-cols-[160px_minmax(0,1fr)] lg:items-start lg:gap-x-5",
                    div { class: "flex flex-col gap-2",
                        span { class: "text-13 font-semibold text-ink", "Sampul" }
                        div { class: "relative flex",
                            Cover {
                                art,
                                size: 300,
                                class: "size-26 rounded-10! lg:size-40",
                            }
                            label {
                                class: "press absolute right-1.5 bottom-1.5 flex size-9 cursor-pointer items-center justify-center rounded-full bg-night/80 text-ink focus-within:ring-2 focus-within:ring-amber",
                                title: "Pilih sampul",
                                input {
                                    id: COVER_INPUT,
                                    r#type: "file",
                                    class: "sr-only",
                                    accept: "image/jpeg,image/png,image/webp",
                                    "aria-label": "Pilih sampul",
                                    disabled: !cover_ready,
                                    onchange: pick_cover,
                                }
                                Icon { name: IconName::Image, size: 18 }
                            }
                        }
                    }
                    div { class: "flex pt-6 lg:hidden",
                        label {
                            r#for: COVER_INPUT,
                            class: "press flex h-9 items-center gap-2 rounded-full border border-line px-4 text-14 font-bold text-ink",
                            class: if cover_ready { "cursor-pointer" } else { "opacity-40" },
                            Icon { name: IconName::Upload, size: 16 }
                            "Unggah sampul"
                        }
                    }
                    div { class: "col-span-2 flex flex-col gap-3.5 lg:col-span-1",
                        crate::ui::a_auth::TextField {
                            id: "upload-title",
                            label: "Judul",
                            value: title,
                            error: field_error(&errs, "title"),
                        }
                        crate::ui::a_auth::TextField {
                            id: "upload-artist",
                            label: "Artis",
                            value: artist,
                            placeholder: "Kosongkan kalau artisnya kamu",
                            error: field_error(&errs, "artist"),
                        }
                    }
                }
            }
            FormSection { title: "Album & kategori",
                // Phones: Kategori | Album, then No. lagu | Tahun. Wider: all four on one line.
                div { class: "grid grid-cols-2 gap-3 sm:grid-cols-[1fr_1fr_96px_96px]",
                    div { class: "flex flex-col gap-2",
                        label {
                            class: "text-13 font-semibold text-ink",
                            r#for: "upload-cat",
                            "Kategori"
                        }
                        select {
                            id: "upload-cat",
                            class: "h-12 w-full rounded-10 border border-line bg-surface-2 px-3 text-15 text-ink",
                            onchange: move |e| category.set(e.value()),
                            option { value: "", selected: category().is_empty(), "Pilih kategori" }
                            for c in categories.iter() {
                                option {
                                    key: "{c.slug}",
                                    value: "{c.slug}",
                                    selected: category() == c.slug,
                                    "{c.name}"
                                }
                            }
                        }
                    }
                    crate::ui::a_auth::TextField {
                        id: "upload-album",
                        label: "Album",
                        value: album,
                        error: field_error(&errs, "album"),
                    }
                    crate::ui::a_auth::TextField {
                        id: "upload-no",
                        label: "No. lagu",
                        value: track_no,
                        kind: "number",
                        error: field_error(&errs, "track_no"),
                    }
                    crate::ui::a_auth::TextField {
                        id: "upload-year",
                        label: "Tahun",
                        value: year,
                        kind: "number",
                        placeholder: "2024",
                        error: field_error(&errs, "year"),
                    }
                }
            }
            section { class: "flex flex-col gap-2.5 border-b border-surface-3 py-5 lg:py-6",
                label {
                    class: "text-15 font-extrabold text-ink lg:text-16",
                    r#for: "upload-lyrics",
                    "Lirik "
                    span { class: "text-13 font-medium text-ink-2", "opsional" }
                }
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
            FormSection { title: "Siapa yang bisa dengar",
                div { class: "flex items-center justify-between gap-4 text-14",
                    div { class: "flex flex-col",
                        span { class: "font-semibold text-ink", "Publik" }
                        span { class: "text-12 text-ink-2",
                            if public() {
                                "Semua pengguna Nada bisa nemu lagu ini"
                            } else {
                                "Cuma kamu yang bisa dengerin"
                            }
                        }
                    }
                    Switch {
                        label: "Publik",
                        on: public(),
                        onchange: move |v| public.set(v),
                    }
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
                        span {
                            "Saya pemilik hak lagu ini, atau punya izin buat membagikannya ke semua pengguna Nada."
                        }
                    }
                    if let Some(err) = rights_error.clone() {
                        span { class: "text-12 text-danger", role: "alert", "{err}" }
                    }
                }
            }
        }
    }
}
