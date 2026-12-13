//! Document and window helpers. Listeners deliver into channels, never into signals: browser
//! callbacks run outside the Dioxus runtime, so a coroutine on the other end applies changes.

use api_types::{TextSize, Theme};
use futures_channel::mpsc::UnboundedSender;

use crate::hotkeys::KeyInput;

/// Keeps a window listener alive; dropping it removes the listener.
pub struct Listener {
    #[cfg(target_arch = "wasm32")]
    _inner: Vec<ListenerInner>,
}

#[cfg(target_arch = "wasm32")]
struct ListenerInner {
    target: web_sys::EventTarget,
    event: &'static str,
    closure: wasm_bindgen::closure::Closure<dyn FnMut(web_sys::Event)>,
}

#[cfg(target_arch = "wasm32")]
impl Drop for ListenerInner {
    fn drop(&mut self) {
        use wasm_bindgen::JsCast;
        let _ = self.target.remove_event_listener_with_callback(self.event, self.closure.as_ref().unchecked_ref());
    }
}

#[cfg(target_arch = "wasm32")]
fn listen(target: web_sys::EventTarget, event: &'static str, f: impl FnMut(web_sys::Event) + 'static) -> ListenerInner {
    use wasm_bindgen::JsCast;
    let closure = wasm_bindgen::closure::Closure::<dyn FnMut(web_sys::Event)>::new(f);
    let _ = target.add_event_listener_with_callback(event, closure.as_ref().unchecked_ref());
    ListenerInner { target, event, closure }
}

#[cfg(target_arch = "wasm32")]
fn window() -> web_sys::Window {
    web_sys::window().expect("running in a browser")
}

/// Global keydown. Keys that map to a shortcut are sent and their default action prevented.
pub fn on_hotkey(tx: UnboundedSender<crate::hotkeys::Hotkey>) -> Listener {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        let inner = listen(window().into(), "keydown", move |ev| {
            let Some(k) = ev.dyn_ref::<web_sys::KeyboardEvent>() else { return };
            // A focused control (slider, drag handle) already used the key.
            if ev.default_prevented() {
                return;
            }
            if k.is_composing() || k.repeat() && k.key() != "ArrowLeft" && k.key() != "ArrowRight" {
                return;
            }
            let input = KeyInput {
                key: k.key(),
                shift: k.shift_key(),
                ctrl: k.ctrl_key(),
                meta: k.meta_key(),
                alt: k.alt_key(),
                in_text_field: target_is_text_field(&ev),
            };
            if let Some(action) = crate::hotkeys::action(&input) {
                ev.prevent_default();
                let _ = tx.unbounded_send(action);
            }
        });
        Listener { _inner: vec![inner] }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (tx, KeyInput::default());
        Listener {}
    }
}

#[cfg(target_arch = "wasm32")]
fn target_is_text_field(ev: &web_sys::Event) -> bool {
    use wasm_bindgen::JsCast;
    let Some(el) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok()) else { return false };
    let tag = el.tag_name().to_ascii_uppercase();
    if tag == "TEXTAREA" || tag == "SELECT" || el.is_content_editable() {
        return true;
    }
    if tag == "INPUT" {
        let kind = el.get_attribute("type").unwrap_or_default().to_ascii_lowercase();
        return !matches!(kind.as_str(), "checkbox" | "radio" | "range" | "button" | "submit");
    }
    false
}

/// Sends `true`/`false` whenever the browser goes online or offline.
pub fn on_connectivity(tx: UnboundedSender<bool>) -> Listener {
    #[cfg(target_arch = "wasm32")]
    {
        let t1 = tx.clone();
        let a = listen(window().into(), "online", move |_| {
            let _ = t1.unbounded_send(true);
        });
        let b = listen(window().into(), "offline", move |_| {
            let _ = tx.unbounded_send(false);
        });
        Listener { _inner: vec![a, b] }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = tx;
        Listener {}
    }
}

/// While `busy` holds true, reloading or closing the tab asks first with the browser's own
/// "Leave site? / Reload site?" dialog. Browsers show their own text, not ours.
pub fn guard_unload(busy: std::rc::Rc<std::cell::Cell<bool>>) -> Listener {
    #[cfg(target_arch = "wasm32")]
    {
        let inner = listen(window().into(), "beforeunload", move |ev| {
            if busy.get() {
                ev.prevent_default();
                // Older Chrome and Safari only ask when returnValue is set.
                let _ = js_sys::Reflect::set(&ev, &"returnValue".into(), &"".into());
            }
        });
        Listener { _inner: vec![inner] }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = busy;
        Listener {}
    }
}

/// Sends when the OS light/dark preference flips (for theme "Sistem").
pub fn on_system_theme(tx: UnboundedSender<()>) -> Listener {
    #[cfg(target_arch = "wasm32")]
    {
        let Ok(Some(mq)) = window().match_media("(prefers-color-scheme: dark)") else { return Listener { _inner: vec![] } };
        let inner = listen(mq.into(), "change", move |_| {
            let _ = tx.unbounded_send(());
        });
        Listener { _inner: vec![inner] }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = tx;
        Listener {}
    }
}

pub fn is_online() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        window().navigator().on_line()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        true
    }
}

pub fn prefers_dark() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        window().match_media("(prefers-color-scheme: dark)").ok().flatten().map(|m| m.matches()).unwrap_or(true)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        true
    }
}

/// Puts theme, text size and motion classes on `<html>`.
pub fn apply_prefs(theme: Theme, text: TextSize, reduce_motion: bool) {
    let dark = match theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::System => prefers_dark(),
    };
    #[cfg(target_arch = "wasm32")]
    {
        let Some(root) = window().document().and_then(|d| d.document_element()) else { return };
        let list = root.class_list();
        let _ = list.toggle_with_force("dark", dark);
        let _ = list.toggle_with_force("light", !dark);
        let _ = list.toggle_with_force("text-size-small", text == TextSize::Small);
        let _ = list.toggle_with_force("text-size-large", text == TextSize::Large);
        let _ = list.toggle_with_force("reduce-motion", reduce_motion);
        let _ = root.set_attribute("lang", "id");
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (dark, text, reduce_motion);
}

/// Sets the tab title. Done through the DOM because Dioxus' `Title` uses eval, which the
/// server's CSP forbids.
pub fn set_title(title: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(doc) = window().document() {
        doc.set_title(title);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = title;
}

/// Removes the static splash from `index.html`, which covers the page until the WASM runs.
pub fn remove_boot_splash() {
    #[cfg(target_arch = "wasm32")]
    if let Some(el) = window().document().and_then(|doc| doc.get_element_by_id("boot-splash")) {
        el.remove();
    }
}

pub fn register_service_worker() {
    #[cfg(target_arch = "wasm32")]
    {
        // Browsers only expose service workers in a secure context (HTTPS or localhost).
        // Over plain HTTP navigator.serviceWorker is undefined and calling into it crashes the app.
        let win = window();
        if !win.is_secure_context() {
            return;
        }
        let _ = win.navigator().service_worker().register("/sw.js");
    }
}

/// Short haptic tick for long press and swipes (Android; iOS ignores it).
pub fn vibrate(ms: u32) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsValue;
        let nav: JsValue = window().navigator().into();
        if let Ok(f) = js_sys::Reflect::get(&nav, &"vibrate".into())
            && let Some(f) = wasm_bindgen::JsCast::dyn_ref::<js_sys::Function>(&f)
        {
            let _ = f.call1(&nav, &JsValue::from(ms));
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = ms;
}

/// Touch feel for every `.press` and `.tap` control, bound once for the app's lifetime: the
/// pressed state (`is-pressed`, so it also shows where `:active` does not, as on iOS), a ripple
/// from the touch point (`--rx`/`--ry` and the `rippling` class, see `tailwind.css`) and a
/// light haptic tick when a finger taps a `.press` button. Disabled controls get none.
pub fn install_touch_feedback() -> Listener {
    #[cfg(target_arch = "wasm32")]
    {
        use std::cell::RefCell;
        use std::rc::Rc;
        use wasm_bindgen::JsCast;

        const CONTROL: &str = ".press, .tap";

        fn control_of(ev: &web_sys::Event) -> Option<web_sys::HtmlElement> {
            let target = ev.target()?.dyn_into::<web_sys::Element>().ok()?;
            let el = target.closest(CONTROL).ok()??;
            let off = el.has_attribute("disabled")
                || el.get_attribute("aria-disabled").as_deref() == Some("true");
            if off {
                None
            } else {
                el.dyn_into::<web_sys::HtmlElement>().ok()
            }
        }

        let pressed: Rc<RefCell<Option<web_sys::HtmlElement>>> = Rc::new(RefCell::new(None));
        let touch: Rc<RefCell<bool>> = Rc::new(RefCell::new(false));
        let doc: web_sys::EventTarget = window().document().expect("document").into();

        let (p, t) = (pressed.clone(), touch.clone());
        let down = listen(doc.clone(), "pointerdown", move |ev| {
            let Some(pe) = ev.dyn_ref::<web_sys::PointerEvent>() else {
                return;
            };
            *t.borrow_mut() = pe.pointer_type() == "touch";
            if pe.button() > 0 {
                return;
            }
            let Some(el) = control_of(&ev) else { return };
            let rect = el.get_bounding_client_rect();
            let style = el.style();
            let _ = style.set_property(
                "--rx",
                &format!("{:.0}px", pe.client_x() as f64 - rect.left()),
            );
            let _ = style.set_property(
                "--ry",
                &format!("{:.0}px", pe.client_y() as f64 - rect.top()),
            );
            let list = el.class_list();
            let _ = list.remove_1("rippling");
            // Reading layout restarts the animation when the same control is tapped again.
            let _ = el.offset_width();
            let _ = list.add_2("rippling", "is-pressed");
            let done = el.clone();
            gloo_timers::callback::Timeout::new(560, move || {
                let _ = done.class_list().remove_1("rippling");
            })
            .forget();
            if let Some(prev) = p.borrow_mut().replace(el) {
                let _ = prev.class_list().remove_1("is-pressed");
            }
        });

        let mut inner = vec![down];
        for event in ["pointerup", "pointercancel", "dragstart"] {
            let p = pressed.clone();
            inner.push(listen(doc.clone(), event, move |_| {
                if let Some(el) = p.borrow_mut().take() {
                    let _ = el.class_list().remove_1("is-pressed");
                }
            }));
        }
        // A finger that starts a scroll ends in `pointercancel`, which clears the press.
        let t = touch.clone();
        inner.push(listen(doc.clone(), "click", move |ev| {
            if !*t.borrow() {
                return;
            }
            let Some(el) = control_of(&ev) else { return };
            let calm = window()
                .document()
                .and_then(|d| d.document_element())
                .is_some_and(|r| r.class_list().contains("reduce-motion"));
            if el.class_list().contains("press") && !calm {
                vibrate(8);
            }
        }));
        // iOS only applies `:active` when the page listens for touches.
        inner.push(listen(doc, "touchstart", |_| {}));
        Listener { _inner: inner }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        Listener {}
    }
}

/// Keeps forms above the on-screen keyboard, bound once for the app's lifetime.
///
/// - Adds `interactive-widget=resizes-content` to the viewport meta, so Android Chrome shrinks
///   the layout when the keyboard opens instead of drawing over it.
/// - Writes the keyboard height to `--kb` on `<html>`. iOS Safari ignores
///   `interactive-widget` and draws the keyboard over `fixed` elements, so sheets and dialogs
///   lift themselves by `--kb` (see `ui::overlay`).
/// - When a field takes focus, scrolls its form into view with the submit button visible.
///   If the form is taller than the space above the keyboard, the field comes first.
pub fn install_keyboard_aware() -> Listener {
    #[cfg(target_arch = "wasm32")]
    {
        use std::cell::Cell;
        use std::rc::Rc;
        use wasm_bindgen::JsCast;

        const EDITABLE: &str = "input:not([type=checkbox]):not([type=radio]):not([type=button]):not([type=submit]):not([type=range]):not([type=file]), textarea, select, [contenteditable=true]";
        const MARGIN: f64 = 16.0;

        let doc = window().document().expect("document");
        if let Ok(Some(meta)) = doc.query_selector("meta[name=viewport]") {
            let content = meta.get_attribute("content").unwrap_or_default();
            if !content.contains("interactive-widget") {
                let _ = meta.set_attribute("content", &format!("{content}, interactive-widget=resizes-content"));
            }
        }

        fn keyboard_inset() -> f64 {
            let win = window();
            let Some(vv) = win.visual_viewport() else { return 0.0 };
            let inner = win.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
            (inner - vv.height() - vv.offset_top()).max(0.0)
        }

        fn set_inset() {
            let inset = keyboard_inset();
            if let Some(root) = window().document().and_then(|d| d.document_element()) {
                let style = root.unchecked_into::<web_sys::HtmlElement>().style();
                if inset > 1.0 {
                    let _ = style.set_property("--kb", &format!("{inset:.0}px"));
                } else {
                    let _ = style.remove_property("--kb");
                }
            }
        }

        fn reveal_active() {
            let win = window();
            let Some(el) = win.document().and_then(|d| d.active_element()) else { return };
            if !el.matches(EDITABLE).unwrap_or(false) {
                return;
            }
            let visible = win
                .visual_viewport()
                .map(|vv| vv.height())
                .or_else(|| win.inner_height().ok().and_then(|v| v.as_f64()))
                .unwrap_or(0.0);
            let scroll = |target: &web_sys::Element, block: web_sys::ScrollLogicalPosition| {
                let opts = web_sys::ScrollIntoViewOptions::new();
                opts.set_block(block);
                opts.set_behavior(web_sys::ScrollBehavior::Smooth);
                target.scroll_into_view_with_scroll_into_view_options(&opts);
            };
            match el.closest("form").ok().flatten() {
                // The whole form fits: bring its bottom (the submit button) above the keyboard.
                Some(form) if form.get_bounding_client_rect().height() + MARGIN * 2.0 <= visible => {
                    scroll(&form, web_sys::ScrollLogicalPosition::End)
                }
                _ => scroll(&el, web_sys::ScrollLogicalPosition::Center),
            }
        }

        let timer: Rc<Cell<i32>> = Rc::new(Cell::new(0));
        let schedule = {
            let timer = timer.clone();
            move |delay: i32| {
                let win = window();
                win.clear_timeout_with_handle(timer.get());
                let cb = wasm_bindgen::closure::Closure::once_into_js(reveal_active);
                let id = win.set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), delay).unwrap_or(0);
                timer.set(id);
            }
        };

        let mut inner = Vec::new();
        let on_focus = schedule.clone();
        inner.push(listen(doc.clone().into(), "focusin", move |ev| {
            let editable = ev.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()).is_some_and(|el| el.matches(EDITABLE).unwrap_or(false));
            if editable {
                // Wait for the keyboard to finish opening.
                on_focus(350);
            }
        }));
        if let Some(vv) = window().visual_viewport() {
            let on_resize = schedule.clone();
            inner.push(listen(vv.clone().into(), "resize", move |_| {
                set_inset();
                on_resize(50);
            }));
            inner.push(listen(vv.into(), "scroll", |_| set_inset()));
        }
        Listener { _inner: inner }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        Listener {}
    }
}

/// Copies text to the clipboard. Returns false when the browser refuses.
pub async fn copy_text(text: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::{JsCast, JsValue};
        let nav: JsValue = window().navigator().into();
        let Ok(clip) = js_sys::Reflect::get(&nav, &"clipboard".into()) else { return false };
        let Ok(write) = js_sys::Reflect::get(&clip, &"writeText".into()) else { return false };
        let Some(write) = write.dyn_ref::<js_sys::Function>() else { return false };
        let Ok(promise) = write.call1(&clip, &JsValue::from_str(text)) else { return false };
        wasm_bindgen_futures::JsFuture::from(js_sys::Promise::from(promise)).await.is_ok()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = text;
        false
    }
}

/// `http://host:port` of the app, for share links.
pub fn origin() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        window().location().origin().unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        String::new()
    }
}

pub fn scroll_top(id: &str) -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        window().document().and_then(|d| d.get_element_by_id(id)).map(|e| e.scroll_top() as f64).unwrap_or(0.0)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = id;
        0.0
    }
}

pub fn set_scroll_top(id: &str, y: f64) {
    #[cfg(target_arch = "wasm32")]
    if let Some(e) = window().document().and_then(|d| d.get_element_by_id(id)) {
        e.set_scroll_top(y as i32);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (id, y);
}

/// Smoothly scrolls the element with `id` to the top of its scroll area, for in-page links.
pub fn scroll_to(id: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(e) = window().document().and_then(|d| d.get_element_by_id(id)) {
        let opts = web_sys::ScrollIntoViewOptions::new();
        opts.set_block(web_sys::ScrollLogicalPosition::Start);
        opts.set_behavior(web_sys::ScrollBehavior::Smooth);
        e.scroll_into_view_with_scroll_into_view_options(&opts);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = id;
}

pub fn focus(id: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        if let Some(e) = window().document().and_then(|d| d.get_element_by_id(id)).and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok()) {
            let _ = e.focus();
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = id;
}

/// Viewport size in CSS px, for gesture thresholds.
pub fn viewport() -> (f64, f64) {
    #[cfg(target_arch = "wasm32")]
    {
        let w = window();
        let width = w.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(390.0);
        let height = w.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(844.0);
        (width, height)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        (390.0, 844.0)
    }
}

/// Keeps the CSS variable `--mobile-chrome` equal to the height the fixed mobile dock covers at
/// the bottom of the screen, so sticky bars can sit just above it.
pub fn track_dock_height(id: &'static str) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        let Some(el) = window().document().and_then(|d| d.get_element_by_id(id)) else { return };
        let target = el.clone();
        let update = move |_: js_sys::Array, _: web_sys::ResizeObserver| {
            let pad = window()
                .get_computed_style(&target)
                .ok()
                .flatten()
                .and_then(|s| s.get_property_value("padding-top").ok())
                .and_then(|v| v.trim_end_matches("px").parse::<f64>().ok())
                .unwrap_or(0.0);
            let h = (target.get_bounding_client_rect().height() - pad).max(0.0);
            if let Some(root) = window().document().and_then(|d| d.document_element()).and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok()) {
                let _ = root.style().set_property("--mobile-chrome", &format!("{h}px"));
            }
        };
        let closure = wasm_bindgen::closure::Closure::<dyn FnMut(js_sys::Array, web_sys::ResizeObserver)>::new(update);
        if let Ok(observer) = web_sys::ResizeObserver::new(closure.as_ref().unchecked_ref()) {
            observer.observe(&el);
        }
        closure.forget();
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = id;
}

/// `(left, width)` of an element in client px, for seek bars.
pub fn rect_x(id: &str) -> Option<(f64, f64)> {
    #[cfg(target_arch = "wasm32")]
    {
        let r = window().document()?.get_element_by_id(id)?.get_bounding_client_rect();
        Some((r.left(), r.width()))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = id;
        None
    }
}
