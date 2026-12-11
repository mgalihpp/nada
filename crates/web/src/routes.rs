//! Every URL of the app. Routes inside `AppShell` need a session; the rest are the auth flow.

// The derive's generated parser for the catch-all route trips this lint.
#![allow(unreachable_code)]

use api_types::{AlbumId, ArtistId, PlaylistId};
use dioxus::prelude::*;

use crate::pages::*;
use crate::shell::AppShell;

#[derive(Routable, Clone, PartialEq, Debug)]
#[rustfmt::skip]
pub enum Route {
    #[layout(AppShell)]
        #[route("/", HomePage)]
        Home {},
        #[route("/search?:q", SearchPage)]
        Search { q: String },
        #[route("/genre/:slug", GenrePage)]
        Genre { slug: String },
        #[route("/library", LibraryPage)]
        Library {},
        #[route("/liked", LikedPage)]
        Liked {},
        #[route("/uploads/mine", MyUploadsPage)]
        MyUploads {},
        #[route("/playlist/:id", PlaylistPage)]
        Playlist { id: PlaylistId },
        #[route("/album/:id", AlbumPage)]
        Album { id: AlbumId },
        #[route("/artist/:id", ArtistPage)]
        Artist { id: ArtistId },
        #[route("/upload", UploadPage)]
        Upload {},
        #[route("/user/:username", ProfilePage)]
        Profile { username: String },
        #[route("/settings", SettingsPage)]
        Settings {},
        #[route("/history", HistoryPage)]
        History {},
        #[route("/admin", AdminPage)]
        Admin {},
    #[end_layout]
    #[route("/login?:next", LoginPage)]
    Login { next: String },
    #[route("/register?:invite", RegisterPage)]
    Register { invite: String },
    #[route("/welcome", WelcomePage)]
    Welcome {},
    #[route("/onboarding", OnboardingPage)]
    Onboarding {},
    #[route("/reset?:token", ResetPage)]
    Reset { token: String },
    #[route("/:..segments", NotFoundPage)]
    NotFound { segments: Vec<String> },
}

impl Route {
    /// Routes that render without a session.
    pub fn is_public(&self) -> bool {
        matches!(self, Route::Login { .. } | Route::Register { .. } | Route::Welcome {} | Route::Reset { .. })
    }

    pub fn search(q: impl Into<String>) -> Route {
        Route::Search { q: q.into() }
    }

    pub fn login_then(next: &Route) -> Route {
        let next = next.to_string();
        Route::Login { next: if next == "/" { String::new() } else { next } }
    }
}

#[component]
fn NotFoundPage(segments: Vec<String>) -> Element {
    let _ = segments;
    rsx! {
        crate::ui::page::AuthFrame { title: "Halaman nggak ketemu", subtitle: "Link-nya mungkin salah atau udah dihapus.",
            Link { to: Route::Home {}, class: "press mt-6 inline-flex h-11 items-center rounded-full bg-amber px-5 font-bold text-night", "Ke Beranda" }
        }
    }
}
