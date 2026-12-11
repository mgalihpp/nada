//! Album. Stub: the screen builder fills this in.

use api_types::AlbumId;
use dioxus::prelude::*;

use crate::ui::page::PageHeading;

#[component]
pub fn AlbumPage(id: AlbumId) -> Element {
    rsx! {
        PageHeading { title: "Album", subtitle: "{id}" }
    }
}
