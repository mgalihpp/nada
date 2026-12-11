//! Cari. Stub: the screen builder fills this in.

use dioxus::prelude::*;

use crate::ui::page::PageHeading;

#[component]
pub fn SearchPage(q: String) -> Element {
    let _ = &q;
    rsx! {
        PageHeading { title: "Cari", subtitle: "Cari lagu, artis, album, playlist atau orang." }
    }
}
