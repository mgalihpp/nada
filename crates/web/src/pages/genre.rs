//! Genre. Stub: the screen builder fills this in.

use dioxus::prelude::*;

use crate::ui::page::PageHeading;

#[component]
pub fn GenrePage(slug: String) -> Element {
    let _ = &slug;
    rsx! {
        PageHeading { title: "Genre", subtitle: "Lagu dan playlist di kategori ini." }
    }
}
