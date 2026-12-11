//! Pilih artis favoritmu. Stub: the screen builder fills this in.

use dioxus::prelude::*;

use crate::ui::page::AuthFrame;

#[component]
pub fn OnboardingPage() -> Element {
    rsx! {
        AuthFrame { title: "Pilih artis favoritmu", subtitle: "Biar Beranda langsung pas sama selera kamu." }
    }
}
