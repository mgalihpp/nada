//! Upload kamu. Stub: the screen builder fills this in.

use dioxus::prelude::*;

use crate::ui::page::PageHeading;

#[component]
pub fn MyUploadsPage() -> Element {
    rsx! {
        PageHeading { title: "Upload kamu", subtitle: "Lagu yang kamu unggah dan statusnya." }
    }
}
