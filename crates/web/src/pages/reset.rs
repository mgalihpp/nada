//! Atur ulang kata sandi. Stub: the screen builder fills this in.

use dioxus::prelude::*;

use crate::ui::page::AuthFrame;

#[component]
pub fn ResetPage(token: String) -> Element {
    let _ = &token;
    rsx! {
        AuthFrame { title: "Atur ulang kata sandi", subtitle: "Bikin kata sandi baru buat akunmu." }
    }
}
