//! Beranda. Stub: the screen builder fills this in.

use dioxus::prelude::*;

use crate::ui::page::PageHeading;

#[component]
pub fn HomePage() -> Element {
    rsx! {
        PageHeading { title: "Beranda", subtitle: "Lagu buat kamu, rilisan baru dan tangga lagu minggu ini." }
    }
}
