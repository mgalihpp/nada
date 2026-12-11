//! Pengaturan. Stub: the screen builder fills this in.

use dioxus::prelude::*;

use crate::ui::page::PageHeading;

#[component]
pub fn SettingsPage() -> Element {
    rsx! {
        PageHeading { title: "Pengaturan", subtitle: "Tampilan, pemutaran dan akun." }
    }
}
