//! Admin. Invites (one-time code shown once), users (activate/deactivate), categories
//! (create/edit/delete) and hiding a track by id. Everyone else gets a 403 empty state.

use api_types::{AdminUser, Category, CategoryInput, CreateInviteRequest, FieldError, Invite, TrackId};
use dioxus::prelude::*;

use crate::api::ApiError;
use crate::routes::Route;
use crate::session::use_session;
use crate::store::use_store;
use crate::ui::a_auth::{field_error, TextField};
use crate::ui::a_controls::{Avatar, Segmented, Switch};
use crate::ui::button::{Button, Chip, IconButton, Tag, Variant};
use crate::ui::icon::{Icon, IconName};
use crate::ui::layer::use_ui;
use crate::ui::overlay::{Dialog, DialogActions};
use crate::ui::page::PageHeading;
use crate::ui::state::{EmptyState, ErrorState, SkeletonRows};
use crate::ui::toast::use_toaster;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Invites,
    Users,
    Categories,
    Tracks,
}

const TABS: [(Tab, &str); 4] = [(Tab::Invites, "Undangan"), (Tab::Users, "Pengguna"), (Tab::Categories, "Kategori"), (Tab::Tracks, "Lagu")];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"];

/// "19 Des 2026", local date.
fn date(ts: api_types::Timestamp) -> String {
    let offset = time::UtcOffset::from_whole_seconds(crate::platform::a_clock::utc_offset_seconds() as i32).unwrap_or(time::UtcOffset::UTC);
    let d = ts.to_offset(offset);
    format!("{} {} {}", d.day(), MONTHS[d.month() as usize - 1], d.year())
}

#[component]
pub fn AdminPage() -> Element {
    let session = use_session();
    let mut tab = use_signal(|| Tab::Invites);
    if !session.is_admin() {
        return rsx! { Forbidden {} };
    }
    rsx! {
        PageHeading { title: "Admin", subtitle: "Undangan, pengguna, kategori, dan moderasi lagu." }
        div { class: "no-scrollbar flex gap-2 overflow-x-auto px-4 pb-4 lg:px-8", role: "tablist", "aria-label": "Bagian admin",
            for (t, label) in TABS {
                Chip { key: "{label}", label, active: tab() == t, onclick: move |_| tab.set(t) }
            }
        }
        div { class: "px-4 pb-8 lg:px-8",
            match tab() {
                Tab::Invites => rsx! { Invites {} },
                Tab::Users => rsx! { Users {} },
                Tab::Categories => rsx! { Categories {} },
                Tab::Tracks => rsx! { Tracks {} },
            }
        }
    }
}

#[component]
fn Forbidden() -> Element {
    use_effect(|| crate::platform::dom::set_title("Khusus admin | Nada"));
    rsx! {
        EmptyState { icon: IconName::Lock, title: "Khusus admin", body: "Halaman ini cuma buat admin Nada. Kalau butuh undangan, minta ke admin.",
            Link { to: Route::Home {}, class: "press inline-flex h-11 items-center rounded-full bg-amber px-5 text-15 font-bold text-night", "Ke Beranda" }
        }
    }
}

/// Loading, 403 and error states shared by the sections.
fn failed(e: &ApiError, retry: EventHandler<()>) -> Element {
    if e.status() == Some(403) {
        return rsx! { Forbidden {} };
    }
    rsx! { ErrorState { error: e.clone(), on_retry: retry } }
}

fn card() -> &'static str {
    "rounded-12 bg-surface-2"
}

#[component]
fn Invites() -> Element {
    let store = use_store();
    let ui = use_ui();
    let toaster = use_toaster();
    let mut days = use_signal(|| "7".to_string());
    let mut fresh = use_signal(|| None::<Invite>);
    let mut busy = use_signal(|| false);
    let mut list = use_resource(move || {
        let _ = store.epoch();
        async { crate::api::admin::invites().await }
    });
    let create = move |_| {
        busy.set(true);
        let req = CreateInviteRequest { days_valid: days.read().parse().ok() };
        spawn(async move {
            match crate::api::admin::create_invite(&req).await {
                Ok(inv) => {
                    fresh.set(Some(inv));
                    list.restart();
                }
                Err(e) => toaster.error(e.message()),
            }
            busy.set(false);
        });
    };
    let now = crate::platform::now_unix();
    rsx! {
        section { class: "flex flex-col gap-4",
            div { class: "flex flex-wrap items-center gap-3 {card()} p-4",
                span { class: "flex-1 text-15 font-semibold", "Undangan baru berlaku" }
                Segmented {
                    label: "Masa berlaku",
                    options: vec![("1".into(), "1 hari".into()), ("7".into(), "7 hari".into()), ("30".into(), "30 hari".into())],
                    value: days(),
                    onchange: move |v| days.set(v),
                }
                Button { icon: IconName::Plus, loading: busy(), onclick: create, "Buat undangan" }
            }
            if let Some(code) = fresh().and_then(|i| i.code) {
                div { class: "flex flex-wrap items-center gap-3 rounded-12 border border-amber bg-amber-dark p-4", role: "status",
                    div { class: "flex min-w-0 flex-1 flex-col gap-1",
                        span { class: "text-12 font-bold tracking-[.08em] text-amber-soft", "KODE UNDANGAN" }
                        code { class: "break-all text-20 font-extrabold text-amber select-all", "{code}" }
                        span { class: "text-13 text-amber-soft", "Kode ini cuma ditampilkan sekali. Salin sekarang." }
                    }
                    Button {
                        variant: Variant::Primary,
                        small: true,
                        onclick: move |_| {
                            let c = code.clone();
                            spawn(async move {
                                if crate::platform::dom::copy_text(&c).await {
                                    toaster.info("Kode disalin");
                                } else {
                                    toaster.error("Kode nggak bisa disalin");
                                }
                            });
                        },
                        "Salin"
                    }
                    IconButton { icon: IconName::Close, label: "Tutup kode", size: 36, icon_size: 18, class: "text-amber-soft", onclick: move |_| fresh.set(None) }
                }
            }
            match &*list.read() {
                None => rsx! { SkeletonRows { count: 4 } },
                Some(Err(e)) => failed(e, EventHandler::new(move |_| list.restart())),
                Some(Ok(items)) if items.is_empty() => rsx! {
                    EmptyState { icon: IconName::Mail, title: "Belum ada undangan", body: "Buat undangan, lalu kirim kodenya ke teman." }
                },
                Some(Ok(items)) => rsx! {
                    ul { class: "flex flex-col {card()}",
                        for inv in items.clone() {
                            li { key: "{inv.id}", class: "flex min-h-14 items-center gap-3 border-t border-surface-3 px-4 py-2 first:border-t-0",
                                div { class: "flex min-w-0 flex-1 flex-col",
                                    span { class: "text-15 font-semibold", "Dibuat {date(inv.created_at)}" }
                                    span { class: "text-13 text-ink-2", "Berlaku sampai {date(inv.expires_at)}" }
                                }
                                if let Some(u) = &inv.used_by {
                                    Link { to: Route::Profile { username: u.username.clone() }, class: "text-13 font-semibold text-ink-2 hover:text-ink", "Dipakai @{u.username}" }
                                } else if inv.expires_at.unix_timestamp() < now {
                                    Tag { label: "Kedaluwarsa" }
                                } else {
                                    Tag { label: "Aktif", accent: true }
                                }
                                IconButton {
                                    icon: IconName::Trash,
                                    label: "Hapus undangan",
                                    onclick: move |_| {
                                        let id = inv.id;
                                        ui.confirm("Hapus undangan?", "Kode undangan ini nggak bisa dipakai lagi.", "Hapus", move || {
                                            // The confirm dialog unmounts before this runs, so the task must outlive it.
                                            dioxus::core::spawn_forever(async move {
                                                match crate::api::admin::delete_invite(id).await {
                                                    Ok(_) => {
                                                        toaster.info("Undangan dihapus");
                                                        list.restart();
                                                    }
                                                    Err(e) => toaster.error(e.message()),
                                                }
                                            });
                                        });
                                    },
                                }
                            }
                        }
                    }
                },
            }
        }
    }
}

#[component]
fn Users() -> Element {
    let session = use_session();
    let store = use_store();
    let toaster = use_toaster();
    let mut list = use_resource(move || {
        let _ = store.epoch();
        async { crate::api::admin::users().await }
    });
    let mut pending = use_signal(|| None::<api_types::UserId>);
    let me = session.me().map(|m| m.id);
    match &*list.read() {
        None => rsx! { SkeletonRows { count: 6 } },
        Some(Err(e)) => failed(e, EventHandler::new(move |_| list.restart())),
        Some(Ok(users)) if users.is_empty() => rsx! { EmptyState { icon: IconName::User, title: "Belum ada pengguna" } },
        Some(Ok(users)) => rsx! {
            ul { class: "flex flex-col {card()}",
                for AdminUser { user, is_active } in users.clone() {
                    li { key: "{user.id}", class: "flex min-h-16 items-center gap-3 border-t border-surface-3 px-4 py-2 first:border-t-0",
                        Avatar { name: user.display_name.clone(), url: user.avatar_url.clone(), size: 40 }
                        div { class: "flex min-w-0 flex-1 flex-col",
                            Link { to: Route::Profile { username: user.username.clone() }, class: "truncate text-15 font-semibold hover:underline", "{user.display_name}" }
                            span { class: "truncate text-13 text-ink-2", "@{user.username} · {user.email}" }
                        }
                        if user.role == api_types::Role::Admin {
                            Tag { label: "Admin", accent: true }
                        }
                        if !is_active {
                            Tag { label: "Nonaktif" }
                        }
                        Button {
                            variant: if is_active { Variant::Outline } else { Variant::Neutral },
                            small: true,
                            disabled: me == Some(user.id),
                            loading: pending() == Some(user.id),
                            onclick: move |_| {
                                let id = user.id;
                                pending.set(Some(id));
                                spawn(async move {
                                    match crate::api::admin::set_user_active(id, !is_active).await {
                                        Ok(_) => {
                                            toaster.info(if is_active { "Akun dinonaktifkan" } else { "Akun diaktifkan" });
                                            list.restart();
                                        }
                                        Err(e) => toaster.error(e.message()),
                                    }
                                    pending.set(None);
                                });
                            },
                            if is_active { "Nonaktifkan" } else { "Aktifkan" }
                        }
                    }
                }
            }
        },
    }
}

#[component]
fn Categories() -> Element {
    let store = use_store();
    let ui = use_ui();
    let toaster = use_toaster();
    let mut list = use_resource(move || {
        let _ = store.epoch();
        async { crate::api::catalog::categories().await }
    });
    // `Some(None)` is the create form; `Some(Some(_))` edits that category at that position.
    let mut editing = use_signal(|| None::<Option<(Category, i32)>>);
    let body = match &*list.read() {
        None => rsx! { SkeletonRows { count: 6 } },
        Some(Err(e)) => failed(e, EventHandler::new(move |_| list.restart())),
        Some(Ok(cats)) if cats.is_empty() => rsx! { EmptyState { icon: IconName::Grid, title: "Belum ada kategori", body: "Kategori bantu orang jelajah lagu di Cari." } },
        Some(Ok(cats)) => rsx! {
            ul { class: "flex flex-col {card()}",
                for (i, c) in cats.clone().into_iter().enumerate() {
                    li { key: "{c.id}", class: "flex min-h-14 items-center gap-3 border-t border-surface-3 px-4 py-2 first:border-t-0",
                        span { class: "size-8 flex-none rounded-8", style: "background:{c.color}", "aria-hidden": "true" }
                        div { class: "flex min-w-0 flex-1 flex-col",
                            span { class: "truncate text-15 font-semibold", "{c.name}" }
                            span { class: "truncate text-13 text-ink-2", "/{c.slug} · {crate::format::songs(c.track_count)}" }
                        }
                        if c.is_mood {
                            Tag { label: "Mood" }
                        }
                        IconButton {
                            icon: IconName::Edit,
                            label: "Ubah {c.name}",
                            onclick: {
                                let c = c.clone();
                                move |_| editing.set(Some(Some((c.clone(), i as i32))))
                            },
                        }
                        IconButton {
                            icon: IconName::Trash,
                            label: "Hapus {c.name}",
                            onclick: move |_| {
                                let slug = c.slug.clone();
                                ui.confirm(&format!("Hapus kategori {}?", c.name), "Lagu di kategori ini jadi tanpa kategori.", "Hapus", move || {
                                    let slug = slug.clone();
                                    dioxus::core::spawn_forever(async move {
                                        match crate::api::admin::delete_category(&slug).await {
                                            Ok(_) => {
                                                toaster.info("Kategori dihapus");
                                                store.invalidate();
                                            }
                                            Err(e) => toaster.error(e.message()),
                                        }
                                    });
                                });
                            },
                        }
                    }
                }
            }
        },
    };
    let next_order = list.read().as_ref().and_then(|r| r.as_ref().ok()).map_or(0, |c| c.len() as i32);
    rsx! {
        section { class: "flex flex-col gap-4",
            div { class: "flex justify-end",
                Button { icon: IconName::Plus, onclick: move |_| editing.set(Some(None)), "Kategori baru" }
            }
            {body}
        }
        if let Some(target) = editing() {
            CategoryForm {
                existing: target.clone().map(|(c, _)| c),
                order: target.map_or(next_order, |(_, i)| i),
                on_close: move |saved: bool| {
                    editing.set(None);
                    if saved {
                        store.invalidate();
                    }
                },
            }
        }
    }
}

#[component]
fn CategoryForm(existing: Option<Category>, order: i32, on_close: EventHandler<bool>) -> Element {
    let toaster = use_toaster();
    let e = existing.clone();
    let slug = use_signal(|| e.as_ref().map(|c| c.slug.clone()).unwrap_or_default());
    let name = use_signal(|| e.as_ref().map(|c| c.name.clone()).unwrap_or_default());
    let mut color = use_signal(|| e.as_ref().map_or("#A99BFF".to_string(), |c| c.color.clone()));
    let mut is_mood = use_signal(|| e.as_ref().is_some_and(|c| c.is_mood));
    let mut sort = use_signal(|| e.as_ref().map_or(order, |c| c.sort_order));
    let description = use_signal(|| e.as_ref().and_then(|c| c.description.clone()).unwrap_or_default());
    let mut busy = use_signal(|| false);
    let mut errors = use_signal(Vec::<FieldError>::new);
    let old_slug = existing.as_ref().map(|c| c.slug.clone());
    let submit = move |ev: FormEvent| {
        ev.prevent_default();
        let input = CategoryInput {
            slug: slug.read().trim().to_lowercase(),
            name: name.read().trim().to_string(),
            color: color.read().trim().to_string(),
            is_mood: is_mood(),
            sort_order: sort(),
            description: Some(description.read().trim().to_string()).filter(|d| !d.is_empty()),
        };
        let mut errs = Vec::new();
        if input.slug.is_empty() || !input.slug.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
            errs.push(FieldError::new("slug", "Pakai huruf kecil, angka, atau tanda minus"));
        }
        if input.name.is_empty() {
            errs.push(FieldError::new("name", "Wajib diisi"));
        }
        errors.set(errs.clone());
        if !errs.is_empty() {
            return;
        }
        busy.set(true);
        let old = old_slug.clone();
        spawn(async move {
            let res = match &old {
                Some(s) => crate::api::admin::update_category(s, &input).await,
                None => crate::api::admin::create_category(&input).await,
            };
            match res {
                Ok(_) => {
                    toaster.info(if old.is_some() { "Kategori disimpan" } else { "Kategori dibuat" });
                    on_close.call(true);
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
    rsx! {
        Dialog { title: if existing.is_some() { "Ubah kategori" } else { "Kategori baru" }, on_close: move |_| on_close.call(false),
            form { class: "mt-5 flex flex-col gap-4", onsubmit: submit, novalidate: true,
                TextField { id: "cat-name", label: "Nama", value: name, autofocus: true, error: field_error(&errs, "name") }
                TextField { id: "cat-slug", label: "Alamat kategori", value: slug, placeholder: "lofi-santai", error: field_error(&errs, "slug") }
                TextField { id: "cat-desc", label: "Deskripsi (opsional)", value: description, placeholder: "Lagu buat nemenin patah hati", error: field_error(&errs, "description") }
                div { class: "flex items-end gap-3",
                    div { class: "flex flex-1 flex-col gap-2",
                        label { class: "text-13 font-semibold", r#for: "cat-color", "Warna" }
                        input {
                            id: "cat-color",
                            r#type: "color",
                            class: "h-12 w-full cursor-pointer rounded-10 border border-line bg-surface-1 p-1",
                            value: "{color}",
                            oninput: move |e| color.set(e.value()),
                        }
                        if let Some(err) = field_error(&errs, "color") {
                            span { class: "text-12 text-danger", role: "alert", "{err}" }
                        }
                    }
                    div { class: "flex w-28 flex-col gap-2",
                        label { class: "text-13 font-semibold", r#for: "cat-sort", "Urutan" }
                        input {
                            id: "cat-sort",
                            r#type: "number",
                            class: "h-12 w-full rounded-10 border border-line bg-surface-1 px-3.5 text-15 text-ink",
                            value: "{sort}",
                            oninput: move |e| sort.set(e.value().parse().unwrap_or(0)),
                        }
                    }
                }
                div { class: "flex items-center justify-between gap-4",
                    span { class: "flex flex-col",
                        span { class: "text-15 font-semibold", "Kategori mood" }
                        span { class: "text-13 text-ink-2", "Tampil sebagai pilihan mood di Beranda" }
                    }
                    Switch { label: "Kategori mood", on: is_mood(), onchange: move |v| is_mood.set(v) }
                }
                DialogActions {
                    Button { variant: Variant::Ghost, onclick: move |_| on_close.call(false), "Batal" }
                    Button { submit: true, loading: busy(), "Simpan" }
                }
            }
        }
    }
}

#[component]
fn Tracks() -> Element {
    let toaster = use_toaster();
    let store = use_store();
    let id = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| None::<bool>);
    let mut run = move |hidden: bool| {
        let raw = id.read().trim().to_string();
        let Ok(track) = raw.parse::<TrackId>() else {
            error.set(Some("Kode lagu nggak valid. Salin ulang dari halaman lagu.".into()));
            return;
        };
        error.set(None);
        busy.set(Some(hidden));
        spawn(async move {
            match crate::api::admin::set_track_hidden(track, hidden).await {
                Ok(_) => {
                    toaster.info(if hidden { "Lagu disembunyikan" } else { "Lagu ditampilkan lagi" });
                    store.invalidate();
                }
                Err(e) if e.is_not_found() => error.set(Some("Lagu dengan ID itu nggak ada.".into())),
                Err(e) => error.set(Some(e.message())),
            }
            busy.set(None);
        });
    };
    rsx! {
        section { class: "flex max-w-[560px] flex-col gap-4 {card()} p-4",
            div { class: "flex items-start gap-3",
                span { class: "flex size-10 flex-none items-center justify-center rounded-full bg-surface-3 text-ink-2", Icon { name: IconName::Eye, size: 20 } }
                div { class: "flex flex-col gap-1",
                    h2 { class: "text-18 font-extrabold", "Sembunyikan lagu" }
                    p { class: "text-14 text-ink-2", "Lagu yang disembunyikan hilang dari cari, beranda, dan playlist orang lain. Pemiliknya masih bisa lihat." }
                }
            }
            form {
                class: "flex flex-col gap-3",
                onsubmit: move |e| {
                    e.prevent_default();
                    run(true);
                },
                novalidate: true,
                TextField { id: "track-id", label: "ID lagu", value: id, placeholder: "01a2b3c4-...", error: error() }
                div { class: "flex flex-wrap gap-2",
                    Button { submit: true, variant: Variant::Danger, loading: busy() == Some(true), disabled: busy().is_some(), "Sembunyikan" }
                    Button { variant: Variant::Outline, loading: busy() == Some(false), disabled: busy().is_some(), onclick: move |_| run(false), "Tampilkan lagi" }
                }
            }
        }
    }
}
