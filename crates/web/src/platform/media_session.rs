//! Media Session: lock screen, notification and media keys. web-sys gates this API behind
//! `web_sys_unstable_apis`, so it goes through `js_sys::Reflect` instead.

use futures_channel::mpsc::UnboundedSender;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MediaAction {
    Play,
    Pause,
    Next,
    Previous,
    SeekTo(u32),
    SeekBy(i32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Metadata {
    pub title: String,
    pub artist: String,
    pub album: String,
    /// `(url, "300x300")` pairs.
    pub artwork: Vec<(String, String)>,
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use std::cell::RefCell;

    use futures_channel::mpsc::UnboundedSender;
    use js_sys::{Array, Object, Reflect};
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};

    use super::{MediaAction, Metadata};

    type Handler = Closure<dyn FnMut(JsValue)>;
    thread_local! {
        static HANDLERS: RefCell<Vec<Handler>> = const { RefCell::new(Vec::new()) };
    }

    fn session() -> Option<JsValue> {
        let nav: JsValue = web_sys::window()?.navigator().into();
        let s = Reflect::get(&nav, &"mediaSession".into()).ok()?;
        (!s.is_undefined()).then_some(s)
    }

    fn call(target: &JsValue, method: &str, args: &[JsValue]) {
        let Ok(f) = Reflect::get(target, &method.into()) else { return };
        let Some(f) = f.dyn_ref::<js_sys::Function>() else { return };
        let arr: Array = args.iter().collect();
        let _ = f.apply(target, &arr);
    }

    fn set(obj: &Object, key: &str, value: impl Into<JsValue>) {
        let _ = Reflect::set(obj, &key.into(), &value.into());
    }

    pub fn install(tx: UnboundedSender<MediaAction>) {
        let Some(s) = session() else { return };
        let mut held = Vec::new();
        let actions = ["play", "pause", "nexttrack", "previoustrack", "seekto", "seekbackward", "seekforward"];
        for name in actions {
            let tx = tx.clone();
            let cb = Closure::<dyn FnMut(JsValue)>::new(move |details: JsValue| {
                let num = |k: &str| Reflect::get(&details, &k.into()).ok().and_then(|v| v.as_f64());
                let action = match name {
                    "play" => MediaAction::Play,
                    "pause" => MediaAction::Pause,
                    "nexttrack" => MediaAction::Next,
                    "previoustrack" => MediaAction::Previous,
                    "seekto" => MediaAction::SeekTo((num("seekTime").unwrap_or(0.0) * 1000.0) as u32),
                    "seekbackward" => MediaAction::SeekBy(-((num("seekOffset").unwrap_or(10.0) * 1000.0) as i32)),
                    _ => MediaAction::SeekBy((num("seekOffset").unwrap_or(10.0) * 1000.0) as i32),
                };
                let _ = tx.unbounded_send(action);
            });
            call(&s, "setActionHandler", &[name.into(), cb.as_ref().clone()]);
            held.push(cb);
        }
        HANDLERS.with(|h| *h.borrow_mut() = held);
    }

    pub fn set_metadata(meta: Option<&Metadata>) {
        let Some(s) = session() else { return };
        let Some(meta) = meta else {
            let _ = Reflect::set(&s, &"metadata".into(), &JsValue::NULL);
            return;
        };
        let init = Object::new();
        set(&init, "title", meta.title.as_str());
        set(&init, "artist", meta.artist.as_str());
        set(&init, "album", meta.album.as_str());
        let art = Array::new();
        for (src, sizes) in &meta.artwork {
            let a = Object::new();
            set(&a, "src", src.as_str());
            set(&a, "sizes", sizes.as_str());
            art.push(&a);
        }
        set(&init, "artwork", art);
        let Some(window) = web_sys::window() else { return };
        let Ok(ctor) = Reflect::get(&window, &"MediaMetadata".into()) else { return };
        let Some(ctor) = ctor.dyn_ref::<js_sys::Function>() else { return };
        if let Ok(md) = Reflect::construct(ctor, &Array::of1(&init)) {
            let _ = Reflect::set(&s, &"metadata".into(), &md);
        }
    }

    pub fn set_playing(playing: bool) {
        if let Some(s) = session() {
            let _ = Reflect::set(&s, &"playbackState".into(), &(if playing { "playing" } else { "paused" }).into());
        }
    }

    pub fn set_position(position_ms: u32, duration_ms: u32) {
        let Some(s) = session() else { return };
        if duration_ms == 0 {
            return;
        }
        let state = Object::new();
        set(&state, "duration", duration_ms as f64 / 1000.0);
        set(&state, "position", (position_ms.min(duration_ms)) as f64 / 1000.0);
        set(&state, "playbackRate", 1.0);
        call(&s, "setPositionState", &[state.into()]);
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use futures_channel::mpsc::UnboundedSender;

    use super::{MediaAction, Metadata};

    pub fn install(_: UnboundedSender<MediaAction>) {}
    pub fn set_metadata(_: Option<&Metadata>) {}
    pub fn set_playing(_: bool) {}
    pub fn set_position(_: u32, _: u32) {}
}

pub fn install(tx: UnboundedSender<MediaAction>) {
    imp::install(tx)
}

pub use imp::{set_metadata, set_playing, set_position};
