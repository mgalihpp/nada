//! Profil (D13, M20) at /user/:username. Header with avatar, stats, follow or edit, share;
//! then top artists and tracks (own profile only), public playlists and public uploads.

use api_types::{validate as v, FieldError, Me, PlayContext, PlaySource, PlaylistSummary, UpdateMeRequest, UserProfile, UserRef};
use dioxus::prelude::*;

use crate::routes::Route;
use crate::session::use_session;
use crate::store::use_store;
use crate::ui::a_auth::{field_error, TextField};
use crate::ui::a_controls::Avatar;
use crate::ui::button::{Button, IconButton, Variant};
use crate::ui::cover::{Art, Cover};
use crate::ui::icon::IconName;
use crate::ui::overlay::{Dialog, DialogActions};
use crate::ui::state::{EmptyState, ErrorState, Skeleton, SkeletonRows};
use crate::ui::toast::use_toaster;
use crate::ui::track::TrackList;

/// "38 jam" from an hour up, "45 mnt" below it.
pub fn listened(minutes: i64) -> String {
    if minutes >= 60 { format!("{} jam", crate::format::count(minutes / 60)) } else { format!("{minutes} mnt") }
}

#[derive(Clone, Copy, PartialEq)]
enum Follows {
    Followers,
    Following,
}

#[component]
pub fn ProfilePage(username: String) -> Element {
    let store = use_store();
    let mut profile = use_resource(use_reactive!(|username| {
        let _ = store.epoch();
        async move { crate::api::users::profile(&username).await }
    }));
    let t = username.clone();
    use_effect(use_reactive!(|t| crate::platform::dom::set_title(&format!("@{t} | Nada"))));
    match &*profile.read() {
        None => rsx! { ProfileSkeleton {} },
        Some(Err(e)) if e.is_not_found() => rsx! {
            EmptyState { icon: IconName::User, title: "Pengguna nggak ketemu", body: "Username-nya mungkin udah diganti.",
                Link { to: Route::Home {}, class: "press inline-flex h-11 items-center rounded-full bg-amber px-5 text-15 font-bold text-night", "Ke Beranda" }
            }
        },
        Some(Err(e)) => rsx! { ErrorState { error: e.clone(), on_retry: move |_| profile.restart() } },
        Some(Ok(p)) => rsx! { Profile { profile: p.clone() } },
    }
}

#[component]
fn Profile(profile: UserProfile) -> Element {
    let session = use_session();
    let store = use_store();
    let toaster = use_toaster();
    let nav = use_navigator();
    let mut editing = use_signal(|| false);
    let mut list = use_signal(|| None::<Follows>);
    let mut follow_busy = use_signal(|| false);
    let p = profile.clone();
    let user = p.user.clone();
    let s = p.stats.clone();

    let username = user.username.clone();
    let toggle_follow = move |_| {
        let (name, following) = (username.clone(), profile.following);
        follow_busy.set(true);
        spawn(async move {
            let res = if following { crate::api::users::unfollow(&name).await } else { crate::api::users::follow(&name).await };
            match res {
                Ok(_) => {
                    toaster.info(if following { format!("Berhenti mengikuti @{name}") } else { format!("Kamu mengikuti @{name}") });
                    store.invalidate();
                }
                Err(e) => toaster.error(e.message()),
            }
            follow_busy.set(false);
        });
    };
    let username = user.username.clone();
    let share = move |_| {
        let link = format!("{}/user/{}", crate::platform::dom::origin(), username);
        spawn(async move {
            if crate::platform::dom::copy_text(&link).await {
                toaster.info("Link profil disalin");
            } else {
                toaster.error("Link nggak bisa disalin. Salin dari address bar, ya.");
            }
        });
    };

    // Stat tiles: own profile leads with listening; the 4th tile only fits on desktop.
    let tiles: Vec<(IconName, String, &str, &str)> = if p.is_me {
        vec![
            (IconName::Clock, listened(s.minutes_listened_30d), "Didengar bulan ini", "Bulan ini"),
            (IconName::Library, crate::format::count(s.public_playlists), "Playlist publik", "Playlist"),
            (IconName::Upload, crate::format::count(s.uploads), "Lagu diupload", "Upload"),
            (IconName::Note, crate::format::count(s.plays_30d), "Diputar bulan ini", "Diputar"),
        ]
    } else {
        vec![
            (IconName::Library, crate::format::count(s.public_playlists), "Playlist publik", "Playlist"),
            (IconName::Upload, crate::format::count(s.uploads), "Lagu diupload", "Upload"),
            (IconName::User, crate::format::count(s.followers), "Pengikut", "Pengikut"),
            (IconName::UserCheck, crate::format::count(s.following), "Mengikuti", "Mengikuti"),
        ]
    };
    let counts = rsx! {
        button { r#type: "button", class: "hover:underline", onclick: move |_| list.set(Some(Follows::Followers)),
            crate::ui::Stat { icon: IconName::User, value: crate::format::count(s.followers), label: "pengikut" }
        }
        button { r#type: "button", class: "hover:underline", onclick: move |_| list.set(Some(Follows::Following)),
            crate::ui::Stat { icon: IconName::UserCheck, value: crate::format::count(s.following), label: "mengikuti" }
        }
    };
    let action = if p.is_me {
        rsx! { Button { variant: Variant::Outline, small: true, icon: IconName::Edit, onclick: move |_| editing.set(true), "Edit profil" } }
    } else if p.following {
        rsx! { Button { variant: Variant::Outline, small: true, loading: follow_busy(), onclick: toggle_follow, "Mengikuti" } }
    } else {
        rsx! { Button { small: true, loading: follow_busy(), onclick: toggle_follow, "Ikuti" } }
    };
    let ctx = |label: &str| PlayContext { source: PlaySource::Other, label: label.to_string(), href: Some(format!("/user/{}", user.username)) };
    let nothing = p.public_playlists.is_empty() && p.public_uploads.is_empty() && p.top_artists.is_empty() && p.top_tracks.is_empty();

    // With an avatar colour the whole top (back row and header) fades from it into the page, in
    // both themes; without one, the fixed lilac gradient on desktop stays.
    let (top_style, header_bg) = match &p.avatar_color {
        Some(c) => (format!("background: linear-gradient(180deg, color-mix(in srgb, {c} 55%, var(--fade-to, var(--bg))) 0%, var(--fade-to, var(--bg)) 100%);"), ""),
        None => (
            String::new(),
            "lg:bg-[linear-gradient(180deg,#3B2A6E_0%,var(--surface-1)_100%)] light:lg:bg-[linear-gradient(180deg,#DDD5FF_0%,var(--surface-1)_100%)]",
        ),
    };

    rsx! {
        div { class: "lg:[--fade-to:var(--surface-1)]", style: "{top_style}",
        div { class: "flex items-center justify-between px-5 pt-2 lg:hidden",
            IconButton { icon: IconName::Back, label: "Kembali", class: "bg-surface-2 text-ink", onclick: move |_| nav.go_back() }
            if p.is_me {
                Link { to: Route::Settings {}, class: "press flex size-11 items-center justify-center rounded-full bg-surface-2 text-ink", "aria-label": "Pengaturan",
                    crate::ui::icon::Icon { name: IconName::Sliders, size: 22 }
                }
            }
        }
        header { class: "flex flex-col items-center gap-2.5 px-5 pt-0 pb-[22px] text-center lg:flex-row lg:items-end lg:gap-7 lg:px-7 lg:pt-8 lg:pb-7 lg:text-left {header_bg}",
            Avatar { name: user.display_name.clone(), url: user.avatar_url.clone(), size: 120, class: "lg:hidden" }
            Avatar { name: user.display_name.clone(), url: user.avatar_url.clone(), size: 180, class: "hidden shadow-cover lg:flex" }
            div { class: "flex min-w-0 flex-col items-center gap-2.5 lg:items-start",
                span { class: "hidden text-12 font-bold tracking-[.08em] lg:block", "PROFIL" }
                h1 { class: "-mb-[0.15em] max-w-full truncate pb-[0.15em] text-[calc(1.625rem*var(--text-scale))] font-extrabold lg:text-[calc(4.5rem*var(--text-scale))] lg:leading-[1.06] lg:tracking-[-0.03em]", "{user.display_name}" }
                crate::ui::Stats { class: "justify-center text-13 text-ink-2 lg:hidden", {counts.clone()} }
                crate::ui::Stats { class: "hidden! text-14 lg:flex!",
                    span { "@{user.username}" }
                    crate::ui::Stat { icon: IconName::Library, value: crate::format::count(s.public_playlists), label: "playlist publik" }
                    {counts}
                }
                if let Some(bio) = p.bio.clone().filter(|b| !b.trim().is_empty()) {
                    p { class: "max-w-[560px] text-14 text-ink-2", "{bio}" }
                }
            }
            div { class: "flex items-center gap-2 lg:ml-auto",
                {action}
                IconButton { icon: IconName::Share, label: "Salin link profil", size: 36, icon_size: 18, class: "border border-line text-ink", onclick: share }
            }
        }
        }
        div { class: "flex flex-col gap-[22px] px-5 pb-8 lg:gap-7 lg:px-7",
            div { class: "grid grid-cols-3 gap-2 lg:grid-cols-4 lg:gap-3",
                for (i, (icon, value, long, short)) in tiles.into_iter().enumerate() {
                    div { key: "{i}", class: if i == 3 { "hidden flex-col gap-1 rounded-12 bg-surface-2 p-4 lg:flex" } else { "flex flex-col gap-0.5 rounded-12 bg-surface-2 p-3 lg:gap-1 lg:p-4" },
                        span { class: "text-18 font-extrabold lg:text-24", "{value}" }
                        span { class: "flex items-center gap-1 text-11 text-ink-2 lg:hidden",
                            crate::ui::icon::Icon { name: icon, size: 13 }
                            "{short}"
                        }
                        span { class: "hidden items-center gap-1.5 text-12 text-ink-2 lg:flex",
                            crate::ui::icon::Icon { name: icon, size: 14 }
                            "{long}"
                        }
                    }
                }
            }
            if !p.top_artists.is_empty() {
                Section { title: "Artis teratas bulan ini", note: "Cuma kamu yang bisa lihat",
                    div { class: "grid grid-cols-3 gap-4 lg:grid-cols-5",
                        for (i, a) in p.top_artists.iter().take(5).enumerate() {
                            Link {
                                key: "{a.id}",
                                to: Route::Artist { id: a.id },
                                class: if i >= 3 { "tap hidden min-w-0 flex-col items-center gap-2.5 rounded-12 p-1 hover:bg-surface-2 lg:flex" } else { "flex min-w-0 flex-col items-center gap-2.5 rounded-12 p-1 hover:bg-surface-2" },
                                Cover { art: Art::artist(a), size: 128, round: true, class: "aspect-square w-full max-w-[128px]" }
                                span { class: "max-w-full truncate text-14 font-bold", "{a.name}" }
                                span { class: "-mt-2 text-12 text-ink-2", "Artis" }
                            }
                        }
                    }
                }
            }
            if !p.top_tracks.is_empty() {
                Section { title: "Lagu teratas bulan ini", note: "Cuma kamu yang bisa lihat",
                    div { class: "-mx-3", TrackList { tracks: p.top_tracks.clone(), context: ctx("Lagu teratas kamu"), numbered: true } }
                }
            }
            if !p.public_playlists.is_empty() {
                Section { title: "Playlist publik",
                    div { class: "flex flex-col gap-0.5 lg:grid lg:grid-cols-5 lg:gap-4",
                        for pl in p.public_playlists.clone() {
                            PlaylistTile { key: "{pl.id}", playlist: pl }
                        }
                    }
                }
            }
            if !p.public_uploads.is_empty() {
                Section { title: "Upload publik",
                    div { class: "-mx-3", TrackList { tracks: p.public_uploads.clone(), context: ctx(&format!("Upload {}", user.display_name)) } }
                }
            }
            if nothing {
                EmptyState {
                    icon: IconName::Note,
                    title: if p.is_me { "Profil kamu masih kosong" } else { "Belum ada yang dibagikan" },
                    body: if p.is_me { "Bikin playlist publik atau upload lagu publik biar muncul di sini." } else { "Playlist dan upload publik @{user.username} bakal muncul di sini." },
                }
            }
        }
        if editing() {
            if let Some(me) = session.me() {
                EditProfile { me, bio: p.bio.clone().unwrap_or_default(), on_close: move |_| editing.set(false) }
            }
        }
        if let Some(kind) = list() {
            FollowList { username: user.username.clone(), kind, on_close: move |_| list.set(None) }
        }
    }
}

#[component]
fn Section(title: String, #[props(default)] note: String, children: Element) -> Element {
    rsx! {
        section { class: "flex flex-col gap-3.5",
            div { class: "flex flex-col",
                h2 { class: "text-20 font-extrabold lg:text-22", "{title}" }
                if !note.is_empty() {
                    span { class: "mt-1 text-12 text-ink-2", "{note}" }
                }
            }
            {children}
        }
    }
}

/// Mobile: 52 px cover row. Desktop: 128 px card.
#[component]
fn PlaylistTile(playlist: PlaylistSummary) -> Element {
    rsx! {
        Link {
            to: Route::Playlist { id: playlist.id },
            class: "tap flex min-h-14 min-w-0 items-center gap-3 rounded-8 hover:bg-surface-2 lg:flex-col lg:items-start lg:gap-2.5 lg:p-1",
            Cover { art: Art::playlist(&playlist), size: 128, class: "size-[52px] lg:aspect-square lg:size-auto lg:w-full" }
            span { class: "flex min-w-0 flex-1 flex-col gap-[3px] lg:w-full",
                span { class: "truncate text-15 font-semibold lg:text-14 lg:font-bold", "{playlist.title}" }
                span { class: "flex text-13 text-ink-2 lg:text-12",
                    crate::ui::Stat { icon: IconName::Note, value: crate::format::count(playlist.track_count), label: "lagu" }
                }
            }
        }
    }
}

#[component]
fn FollowList(username: String, kind: Follows, on_close: EventHandler<()>) -> Element {
    let nav = use_navigator();
    let mut users = use_resource(use_reactive!(|username, kind| async move {
        match kind {
            Follows::Followers => crate::api::users::followers(&username).await,
            Follows::Following => crate::api::users::following(&username).await,
        }
    }));
    let title = if kind == Follows::Followers { "Pengikut" } else { "Mengikuti" };
    let body = match &*users.read() {
        None => rsx! { SkeletonRows { count: 4 } },
        Some(Err(e)) => rsx! { ErrorState { error: e.clone(), on_retry: move |_| users.restart() } },
        Some(Ok(list)) if list.is_empty() => rsx! {
            p { class: "py-6 text-center text-15 text-ink-2", if kind == Follows::Followers { "Belum ada pengikut." } else { "Belum mengikuti siapa pun." } }
        },
        Some(Ok(list)) => rsx! {
            ul { class: "flex flex-col",
                for u in list.clone() {
                    UserRow {
                        key: "{u.id}",
                        user: u.clone(),
                        onopen: move |name: String| {
                            on_close.call(());
                            nav.push(Route::Profile { username: name });
                        },
                    }
                }
            }
        },
    };
    rsx! {
        Dialog { title, on_close,
            div { class: "mt-4 -mx-2", {body} }
        }
    }
}

#[component]
fn UserRow(user: UserRef, onopen: EventHandler<String>) -> Element {
    let name = user.username.clone();
    rsx! {
        li {
            button {
                r#type: "button",
                class: "tap flex w-full items-center gap-3 rounded-8 px-2 py-2 text-left hover:bg-surface-3",
                onclick: move |_| onopen.call(name.clone()),
                Avatar { name: user.display_name.clone(), url: user.avatar_url.clone(), size: 44 }
                span { class: "flex min-w-0 flex-col",
                    span { class: "truncate text-15 font-semibold", "{user.display_name}" }
                    span { class: "truncate text-13 text-ink-2", "@{user.username}" }
                }
            }
        }
    }
}

const AVATAR_INPUT: &str = "avatar-input";

#[component]
fn EditProfile(me: Me, bio: String, on_close: EventHandler<()>) -> Element {
    let session = use_session();
    let store = use_store();
    let toaster = use_toaster();
    let nav = use_navigator();
    let display_name = use_signal(|| me.display_name.clone());
    let username = use_signal(|| me.username.clone());
    let mut bio_text = use_signal(|| bio.clone());
    let mut avatar = use_signal(|| me.avatar_url.clone());
    let mut busy = use_signal(|| false);
    let mut photo_busy = use_signal(|| false);
    let mut errors = use_signal(Vec::<FieldError>::new);

    let mut applied = move |me: Me| {
        avatar.set(me.avatar_url.clone());
        session.update_me(me);
        store.invalidate();
    };
    let pick = move |_| {
        let Some(file) = crate::platform::upload::files_of_input(AVATAR_INPUT).into_iter().next() else { return };
        if file.size > v::IMAGE_MAX_BYTES {
            toaster.error("Fotonya kebesaran. Maksimal 10 MB.");
            return;
        }
        photo_busy.set(true);
        spawn(async move {
            match crate::platform::upload::read_bytes(&file).await {
                Some(bytes) => match crate::api::me::put_avatar(bytes, &file.mime).await {
                    Ok(me) => {
                        applied(me);
                        toaster.info("Foto profil diganti");
                    }
                    Err(e) => toaster.error(e.message()),
                },
                None => toaster.error("Foto nggak bisa dibaca."),
            }
            photo_busy.set(false);
        });
    };
    let remove = move |_| {
        photo_busy.set(true);
        spawn(async move {
            match crate::api::me::delete_avatar().await {
                Ok(me) => {
                    applied(me);
                    toaster.info("Foto profil dihapus");
                }
                Err(e) => toaster.error(e.message()),
            }
            photo_busy.set(false);
        });
    };
    let original = me.clone();
    let original_bio = bio.clone();
    let submit = move |e: FormEvent| {
        e.prevent_default();
        let name = username.read().trim().to_lowercase();
        let dn = display_name.read().trim().to_string();
        let b = bio_text.read().trim().to_string();
        let errs = v::collect([
            v::username(&name),
            v::required_text("display_name", &dn, v::DISPLAY_NAME_MAX),
            v::optional_text("bio", &b, v::DESCRIPTION_MAX),
        ]);
        errors.set(errs.clone());
        if !errs.is_empty() {
            return;
        }
        let req = UpdateMeRequest {
            display_name: (dn != original.display_name).then_some(dn),
            username: (name != original.username).then(|| name.clone()),
            bio: (b != original_bio).then_some(b),
        };
        if req.display_name.is_none() && req.username.is_none() && req.bio.is_none() {
            on_close.call(());
            return;
        }
        let renamed = req.username.is_some();
        busy.set(true);
        spawn(async move {
            match crate::api::me::update_me(&req).await {
                Ok(me) => {
                    let new_name = me.username.clone();
                    applied(me);
                    toaster.info("Profil disimpan");
                    on_close.call(());
                    if renamed {
                        nav.replace(Route::Profile { username: new_name });
                    }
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
    let bio_error = field_error(&errs, "bio");
    rsx! {
        Dialog { title: "Edit profil", on_close, wide: true,
            form { class: "mt-5 flex flex-col gap-4", onsubmit: submit, novalidate: true,
                div { class: "flex items-center gap-4",
                    Avatar { name: display_name(), url: avatar(), size: 88 }
                    div { class: "flex flex-wrap gap-2",
                        label {
                            class: "press inline-flex h-9 cursor-pointer items-center gap-2 rounded-full border border-line px-4 text-14 font-bold text-ink hover:bg-surface-3 focus-within:ring-2 focus-within:ring-amber",
                            input { id: AVATAR_INPUT, r#type: "file", class: "sr-only", accept: "image/jpeg,image/png,image/webp", disabled: photo_busy(), onchange: pick }
                            if photo_busy() { "Menyimpan..." } else { "Ganti foto" }
                        }
                        if avatar().is_some() {
                            Button { variant: Variant::Ghost, small: true, disabled: photo_busy(), onclick: remove, "Hapus foto" }
                        }
                    }
                }
                TextField { id: "display-name", label: "Nama tampilan", value: display_name, autocomplete: "nickname", error: field_error(&errs, "display_name") }
                TextField { id: "username", label: "Username", value: username, autocomplete: "username", error: field_error(&errs, "username") }
                div { class: "flex flex-col gap-2",
                    label { class: "text-13 font-semibold text-ink", r#for: "bio", "Bio" }
                    textarea {
                        id: "bio",
                        class: "min-h-24 w-full rounded-10 border bg-surface-1 px-3.5 py-3 text-15 text-ink placeholder:text-ink-3",
                        class: if bio_error.is_some() { "border-danger" } else { "border-line" },
                        placeholder: "Ceritain dikit soal selera musik kamu",
                        maxlength: "{v::DESCRIPTION_MAX}",
                        "aria-invalid": bio_error.is_some(),
                        value: "{bio_text}",
                        oninput: move |e| bio_text.set(e.value()),
                    }
                    if let Some(err) = bio_error.clone() {
                        span { class: "text-12 text-danger", role: "alert", "{err}" }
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

#[component]
fn ProfileSkeleton() -> Element {
    rsx! {
        div { class: "flex flex-col items-center gap-3 px-5 pt-14 pb-6 lg:flex-row lg:items-end lg:gap-7 lg:px-7 lg:pt-8", role: "status", "aria-label": "Memuat profil",
            Skeleton { class: "size-[120px] rounded-full! lg:size-[180px]" }
            div { class: "flex flex-col items-center gap-3 lg:items-start",
                Skeleton { class: "h-8 w-48 lg:h-16 lg:w-80" }
                Skeleton { class: "h-4 w-40" }
            }
        }
        div { class: "grid grid-cols-3 gap-2 px-5 lg:grid-cols-4 lg:gap-3 lg:px-7",
            for i in 0..4 {
                Skeleton { key: "{i}", class: if i == 3 { "hidden h-20 rounded-12! lg:block" } else { "h-16 rounded-12! lg:h-20" } }
            }
        }
        div { class: "mt-6", SkeletonRows { count: 4 } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listening_time_rounds_down_to_hours_from_an_hour_up() {
        assert_eq!(listened(0), "0 mnt");
        assert_eq!(listened(59), "59 mnt");
        assert_eq!(listened(60), "1 jam");
        assert_eq!(listened(38 * 60 + 40), "38 jam");
    }
}
