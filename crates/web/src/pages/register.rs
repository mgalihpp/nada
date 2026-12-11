//! Daftar. Stub: the screen builder fills this in.

use dioxus::prelude::*;

use crate::ui::page::AuthFrame;

#[component]
pub fn RegisterPage(invite: String) -> Element {
    let _ = &invite;
    rsx! {
        AuthFrame { title: "Daftar", subtitle: "Butuh kode undangan dari teman." }
    }
}
