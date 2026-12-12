//! Nada web app (Dioxus 0.7, WebAssembly).
#![forbid(unsafe_code)]

pub mod api;
pub mod app;
pub mod format;
pub mod gesture;
pub mod hotkeys;
pub mod pages;
pub mod platform;
pub mod player;
pub mod prefs;
pub mod routes;
pub mod session;
pub mod shell;
pub mod store;
pub mod ui;
pub mod uploads;

pub use app::App;

/// State for app-wide contexts. Owned by the root scope, which is where `spawn_forever`
/// tasks run, so player and session tasks may write it without ownership warnings.
pub(crate) fn use_root_signal<T: 'static>(init: impl FnOnce() -> T) -> dioxus::prelude::Signal<T> {
    use dioxus::prelude::*;
    use_hook(|| Signal::new_in_scope(init(), ScopeId::ROOT))
}
