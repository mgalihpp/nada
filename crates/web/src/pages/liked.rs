//! Lagu disukai. Stub: the screen builder fills this in.

use dioxus::prelude::*;

use crate::ui::page::PageHeading;

#[component]
pub fn LikedPage() -> Element {
    rsx! {
        PageHeading { title: "Lagu disukai", subtitle: "Semua lagu yang kamu simpan." }
    }
}
