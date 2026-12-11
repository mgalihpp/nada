//! Playlist. Stub: the screen builder fills this in.

use api_types::PlaylistId;
use dioxus::prelude::*;

use crate::ui::page::PageHeading;

#[component]
pub fn PlaylistPage(id: PlaylistId) -> Element {
    rsx! {
        PageHeading { title: "Playlist", subtitle: "{id}" }
    }
}
