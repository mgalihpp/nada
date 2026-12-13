//! Root component. Creates every app-wide context once (toasts, session, settings, store, UI,
//! player), so none of them restart on navigation, then hands the screen to the router.

use dioxus::prelude::*;

use crate::platform::dom;
use crate::player::Player;
use crate::prefs::Prefs;
use crate::routes::Route;
use crate::session::{Auth, Session};
use crate::store::Store;
use crate::ui::layer::Ui;
use crate::ui::toast::{ToastHost, Toaster};

// In the built index.html <head>, not inserted by the app: the browser then loads the CSS
// before first paint instead of after the WASM boots, so nothing renders unstyled.
const TAILWIND: Asset = asset!("/assets/tailwind.css", AssetOptions::css().with_static_head(true));
const FONT: Asset = asset!("/assets/fonts/plus-jakarta-sans-latin-wght-normal.woff2");

#[component]
pub fn App() -> Element {
    let toaster = Toaster::provide();
    let session = Session::provide();
    let prefs = Prefs::provide();
    let store = Store::provide(toaster);
    let uploads = crate::uploads::Uploads::provide(store, toaster);
    // Uploading, or picked files still waiting for details: leaving the tab would lose them.
    let unload_busy = use_hook(|| std::rc::Rc::new(std::cell::Cell::new(false)));
    use_hook({
        let busy = unload_busy.clone();
        move || std::rc::Rc::new(dom::guard_unload(busy))
    });
    use_effect(move || {
        let busy = uploads.items().iter().any(|i| i.phase.lost_on_unload());
        unload_busy.set(busy);
    });
    Ui::provide();
    Player::provide(prefs, session, toaster);
    use_hook(dom::register_service_worker);
    // After the first render, so the app's own Splash is already on screen underneath.
    use_effect(dom::remove_boot_splash);
    use_hook(|| std::rc::Rc::new(dom::install_touch_feedback()));
    use_hook(|| std::rc::Rc::new(dom::install_keyboard_aware()));

    // Server settings replace the local copy once per sign-in.
    let mut synced_for = use_signal(|| None::<api_types::UserId>);
    use_effect(move || {
        if let Auth::Authed(me) = &*session.auth.read()
            && *synced_for.peek() != Some(me.id)
        {
            synced_for.set(Some(me.id));
            prefs.load_from_server();
        }
    });

    rsx! {
        document::Link { rel: "preload", href: FONT, r#as: "font", r#type: "font/woff2", crossorigin: "anonymous" }
        document::Style {
            "@font-face{{font-family:'Plus Jakarta Sans';src:url('{FONT}') format('woff2');font-weight:200 800;font-style:normal;font-display:swap}}"
        }
        document::Link { rel: "manifest", href: "/manifest.webmanifest" }
        document::Link { rel: "icon", r#type: "image/svg+xml", href: "/icons/favicon.svg" }
        document::Link { rel: "icon", r#type: "image/png", sizes: "32x32", href: "/icons/favicon-32.png" }
        document::Link { rel: "icon", r#type: "image/png", sizes: "16x16", href: "/icons/favicon-16.png" }
        document::Link { rel: "apple-touch-icon", href: "/icons/apple-touch-icon.png" }
        document::Meta { name: "theme-color", content: "#0B0C10" }
        document::Meta { name: "description", content: "Nada, tempat dengerin dan berbagi musik bareng teman." }
        Router::<Route> {}
        ToastHost {}
    }
}
