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
        #[route("/upload/detail", UploadDetailPage)]
        UploadDetail {},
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
    #[route("/onboarding?:next", OnboardingPage)]
    Onboarding { next: String },
    #[route("/reset?:token", ResetPage)]
    Reset { token: String },
    #[route("/privacy", PrivacyPage)]
    Privacy {},
    #[route("/terms", TermsPage)]
    Terms {},
    #[route("/credits", CreditsPage)]
    Credits {},
    #[route("/:..segments", NotFoundPage)]
    NotFound { segments: Vec<String> },
}

impl Route {
    /// Routes that render without a session.
    pub fn is_public(&self) -> bool {
        matches!(
            self,
            Route::Login { .. }
                | Route::Register { .. }
                | Route::Welcome {}
                | Route::Reset { .. }
                | Route::Privacy {}
                | Route::Terms {}
                | Route::Credits {}
        )
    }

    pub fn search(q: impl Into<String>) -> Route {
        Route::Search { q: q.into() }
    }

    pub fn login_then(next: &Route) -> Route {
        Route::Login { next: Route::next_param(next) }
    }

    pub fn onboarding_then(next: &Route) -> Route {
        Route::Onboarding { next: Route::next_param(next) }
    }

    fn next_param(next: &Route) -> String {
        let next = next.to_string();
        if next == "/" { String::new() } else { next }
    }

    /// Where a `?next=` value leads after sign-in or onboarding. Only in-app pages that need a
    /// session qualify, so a crafted link cannot bounce the user elsewhere.
    pub fn after(next: &str) -> Route {
        next.parse::<Route>()
            .ok()
            .filter(|r| !r.is_public() && !matches!(r, Route::Onboarding { .. }))
            .unwrap_or(Route::Home {})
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_only_leads_to_private_in_app_pages() {
        assert_eq!(Route::after("/library"), Route::Library {});
        assert_eq!(Route::after(""), Route::Home {});
        assert_eq!(Route::after("https://evil.example/x"), Route::Home {});
        assert_eq!(Route::after("/login?next=%2Flibrary"), Route::Home {});
        assert_eq!(Route::after("/onboarding?next=%2Flibrary"), Route::Home {});
        assert_eq!(Route::after("/privacy"), Route::Home {});
        assert_eq!("/terms".parse::<Route>().ok(), Some(Route::Terms {}));
        assert_eq!("/credits".parse::<Route>().ok(), Some(Route::Credits {}));
        let to = Route::onboarding_then(&Route::Library {});
        assert_eq!(to, Route::Onboarding { next: "/library".into() });
    }
}
