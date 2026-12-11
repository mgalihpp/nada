//! Selamat datang di Nada. Stub: the screen builder fills this in.

use dioxus::prelude::*;

use crate::ui::page::AuthFrame;

#[component]
pub fn WelcomePage() -> Element {
    rsx! {
        AuthFrame { title: "Selamat datang di Nada", subtitle: "Dengerin, simpan dan bagikan musik bareng teman." }
    }
}
