//! Koleksi kamu. Stub: the screen builder fills this in.

use dioxus::prelude::*;

use crate::ui::page::PageHeading;

#[component]
pub fn LibraryPage() -> Element {
    rsx! {
        PageHeading { title: "Koleksi kamu", subtitle: "Playlist, album dan artis yang kamu simpan." }
    }
}
