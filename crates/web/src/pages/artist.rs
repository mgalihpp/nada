//! Artis. Stub: the screen builder fills this in.

use api_types::ArtistId;
use dioxus::prelude::*;

use crate::ui::page::PageHeading;

#[component]
pub fn ArtistPage(id: ArtistId) -> Element {
    rsx! {
        PageHeading { title: "Artis", subtitle: "{id}" }
    }
}
