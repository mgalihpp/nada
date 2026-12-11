//! Admin. Stub: the screen builder fills this in.

use dioxus::prelude::*;

use crate::ui::page::PageHeading;

#[component]
pub fn AdminPage() -> Element {
    rsx! {
        PageHeading { title: "Admin", subtitle: "Undangan, pengguna, kategori dan lagu." }
    }
}
