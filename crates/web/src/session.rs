//! Who is signed in. The access token stays in `api` memory; this holds the `Me` the UI reads.
//! `Checking` only exists until the startup refresh answers, so a mid-session refresh never
//! swaps the shell (and the audio) for a loader.

use api_types::{AuthResponse, Me, Role};
use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use futures_util::StreamExt;

use crate::api::{self, SessionEvent};

#[derive(Debug, Clone, PartialEq)]
pub enum Auth {
    Checking,
    /// The startup refresh got no answer (server down, no network). Not a sign-out: the
    /// refresh cookie may still be good, so the shell offers "Coba lagi".
    Unreachable,
    Anonymous,
    Authed(Me),
}

#[derive(Clone, Copy)]
pub struct Session {
    pub auth: Signal<Auth>,
    /// Onboarding is offered once per app run, not on every navigation.
    pub onboarding_offered: Signal<bool>,
}

pub fn use_session() -> Session {
    use_context()
}

impl Session {
    /// Creates the session in the root component and starts the silent startup refresh.
    pub fn provide() -> Session {
        let auth = crate::use_root_signal(|| Auth::Checking);
        let onboarding_offered = crate::use_root_signal(|| false);
        let session = use_context_provider(|| Session { auth, onboarding_offered });
        use_hook(move || {
            let (tx, mut rx) = futures_channel::mpsc::unbounded::<SessionEvent>();
            api::set_session_listener(move |ev| {
                let _ = tx.unbounded_send(ev);
            });
            spawn_forever(async move {
                while let Some(ev) = rx.next().await {
                    let mut auth = session.auth;
                    match ev {
                        SessionEvent::Refreshed(me) => auth.set(Auth::Authed(me)),
                        SessionEvent::Ended => auth.set(Auth::Anonymous),
                    }
                }
            });
            session.check();
        });
        session
    }

    /// Silent refresh with the cookie. Gives up after 10 s so a dead server never leaves the
    /// user on the splash.
    pub fn check(self) {
        let mut auth = self.auth;
        auth.set(Auth::Checking);
        spawn_forever(async move {
            let refresh = std::pin::pin!(api::refresh());
            let timeout = std::pin::pin!(crate::platform::sleep(10_000));
            let next = match futures_util::future::select(refresh, timeout).await {
                futures_util::future::Either::Left((Ok(res), _)) => Auth::Authed(res.user),
                futures_util::future::Either::Left((Err(e), _)) if e.is_network() || e.status().is_some_and(|s| s >= 500) => Auth::Unreachable,
                futures_util::future::Either::Left((Err(_), _)) => Auth::Anonymous,
                futures_util::future::Either::Right(_) => Auth::Unreachable,
            };
            auth.set(next);
        });
    }

    pub fn me(&self) -> Option<Me> {
        match &*self.auth.read() {
            Auth::Authed(me) => Some(me.clone()),
            _ => None,
        }
    }

    pub fn is_authed(&self) -> bool {
        matches!(*self.auth.read(), Auth::Authed(_))
    }

    pub fn is_admin(&self) -> bool {
        matches!(&*self.auth.read(), Auth::Authed(me) if me.role == Role::Admin)
    }

    /// Call after a successful login or register.
    pub fn signed_in(mut self, res: AuthResponse) {
        self.auth.set(Auth::Authed(res.user));
    }

    /// Call when `/me` changes (profile edit, onboarding done).
    pub fn update_me(mut self, me: Me) {
        self.auth.set(Auth::Authed(me));
    }

    /// Ends the session on the server and here. Playback stops with it.
    pub fn sign_out(mut self) {
        crate::platform::audio::stop();
        spawn_forever(async move {
            let _ = api::auth::logout().await;
        });
        self.auth.set(Auth::Anonymous);
    }
}
