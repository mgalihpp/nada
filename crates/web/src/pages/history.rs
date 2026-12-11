//! Baru diputar. Stub: the screen builder fills this in.

use dioxus::prelude::*;

use crate::ui::page::PageHeading;

#[component]
pub fn HistoryPage() -> Element {
    rsx! {
        PageHeading { title: "Baru diputar", subtitle: "Lagu yang kamu dengar belakangan ini." }
    }
}
