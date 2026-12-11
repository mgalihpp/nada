//! Unggah lagu. Stub: the screen builder fills this in.

use dioxus::prelude::*;

use crate::ui::page::PageHeading;

#[component]
pub fn UploadPage() -> Element {
    rsx! {
        PageHeading { title: "Unggah lagu", subtitle: "Seret file audio ke sini atau pilih dari perangkat." }
    }
}
