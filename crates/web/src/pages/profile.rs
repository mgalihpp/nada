//! Profil. Stub: the screen builder fills this in.

use dioxus::prelude::*;

use crate::ui::page::PageHeading;

#[component]
pub fn ProfilePage(username: String) -> Element {
    rsx! {
        PageHeading { title: "Profil", subtitle: "{username}" }
    }
}
