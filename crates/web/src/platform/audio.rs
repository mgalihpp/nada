//! The audio engine: one pair of `<audio>` elements created once and appended to `<body>`, so no
//! render, route change or dialog can ever remove them. The second element exists for crossfade
//! and for preloading the next track. Element events go out through a channel.

use futures_channel::mpsc::UnboundedSender;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AudioEvent {
    Time { position_ms: u32, duration_ms: u32 },
    Playing,
    Paused,
    Waiting,
    Ended,
    /// `MediaError.code`: 2 network, 3 decode, 4 source not supported (also a 403 on an expired URL).
    Error { code: u16 },
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use std::cell::RefCell;

    use futures_channel::mpsc::UnboundedSender;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;
    use web_sys::HtmlAudioElement;

    use super::AudioEvent;

    struct Engine {
        els: [HtmlAudioElement; 2],
        active: usize,
        volume: f32,
        tx: UnboundedSender<AudioEvent>,
        fade_epoch: u32,
        preloaded: Option<String>,
        _closures: Vec<Closure<dyn FnMut(web_sys::Event)>>,
    }

    thread_local! {
        static ENGINE: RefCell<Option<Engine>> = const { RefCell::new(None) };
    }

    fn with<R>(f: impl FnOnce(&mut Engine) -> R) -> Option<R> {
        ENGINE.with(|e| e.try_borrow_mut().ok().and_then(|mut e| e.as_mut().map(f)))
    }

    fn element(doc: &web_sys::Document, id: &str) -> HtmlAudioElement {
        if let Some(el) = doc.get_element_by_id(id).and_then(|e| e.dyn_into::<HtmlAudioElement>().ok()) {
            return el;
        }
        let el: HtmlAudioElement = doc.create_element("audio").expect("create audio").unchecked_into();
        el.set_id(id);
        el.set_preload("auto");
        let _ = el.set_attribute("aria-hidden", "true");
        let _ = el.set_attribute("style", "display:none");
        if let Some(body) = doc.body() {
            let _ = body.append_child(&el);
        }
        el
    }

    pub fn attach(tx: UnboundedSender<AudioEvent>) {
        let replaced = with(|e| e.tx = tx.clone()).is_some();
        if replaced {
            return;
        }
        let doc = web_sys::window().and_then(|w| w.document()).expect("document");
        let els = [element(&doc, "nada-audio-a"), element(&doc, "nada-audio-b")];
        let mut closures = Vec::new();
        for (idx, el) in els.iter().enumerate() {
            for name in ["timeupdate", "durationchange", "playing", "pause", "waiting", "ended", "error"] {
                let el2 = el.clone();
                let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |_ev: web_sys::Event| {
                    let event = match name {
                        "timeupdate" | "durationchange" => AudioEvent::Time {
                            position_ms: secs_to_ms(el2.current_time()),
                            duration_ms: secs_to_ms(el2.duration()),
                        },
                        "playing" => AudioEvent::Playing,
                        "pause" => AudioEvent::Paused,
                        "waiting" => AudioEvent::Waiting,
                        "ended" => AudioEvent::Ended,
                        _ => AudioEvent::Error { code: el2.error().map(|e| e.code()).unwrap_or(0) },
                    };
                    with(|e| {
                        if e.active == idx {
                            let _ = e.tx.unbounded_send(event);
                        }
                    });
                });
                let _ = el.add_event_listener_with_callback(name, cb.as_ref().unchecked_ref());
                closures.push(cb);
            }
        }
        ENGINE.with(|e| {
            *e.borrow_mut() =
                Some(Engine { els, active: 0, volume: 1.0, tx, fade_epoch: 0, preloaded: None, _closures: closures })
        });
    }

    fn secs_to_ms(s: f64) -> u32 {
        if s.is_finite() && s > 0.0 { (s * 1000.0) as u32 } else { 0 }
    }

    fn start(el: &HtmlAudioElement) {
        if let Ok(promise) = el.play() {
            wasm_bindgen_futures::spawn_local(async move {
                if wasm_bindgen_futures::JsFuture::from(promise).await.is_err() {
                    // Autoplay blocked or the source failed; the UI shows paused.
                    with(|e| {
                        let _ = e.tx.unbounded_send(AudioEvent::Paused);
                    });
                }
            });
        }
    }

    pub fn load(url: &str, start_ms: u32, autoplay: bool) {
        with(|e| {
            e.fade_epoch += 1;
            let other = &e.els[1 - e.active];
            if !other.paused() {
                other.pause().ok();
            }
            let el = &e.els[e.active];
            el.set_volume(e.volume as f64);
            if el.src() != url {
                el.set_src(url);
            }
            el.set_current_time(start_ms as f64 / 1000.0);
            if autoplay {
                start(el);
            } else {
                el.pause().ok();
            }
        });
    }

    pub fn play() {
        with(|e| start(&e.els[e.active]));
    }

    pub fn pause() {
        with(|e| {
            e.els[e.active].pause().ok();
        });
    }

    pub fn stop() {
        with(|e| {
            e.fade_epoch += 1;
            for el in &e.els {
                el.pause().ok();
                el.remove_attribute("src").ok();
                el.load();
            }
            e.preloaded = None;
        });
    }

    pub fn seek(ms: u32) {
        with(|e| e.els[e.active].set_current_time(ms as f64 / 1000.0));
    }

    /// iOS keeps media volume on the hardware buttons: `volume` reads back as 1 whatever is set.
    /// Probed once on a detached element.
    pub fn volume_settable() -> bool {
        thread_local! {
            static SETTABLE: bool = HtmlAudioElement::new().is_ok_and(|el| {
                el.set_volume(0.5);
                (el.volume() - 0.5).abs() < 0.01
            });
        }
        SETTABLE.with(|s| *s)
    }

    pub fn set_volume(v: f32) {
        with(|e| {
            e.volume = v.clamp(0.0, 1.0);
            e.els[e.active].set_volume(e.volume as f64);
        });
    }

    pub fn position_ms() -> u32 {
        with(|e| secs_to_ms(e.els[e.active].current_time())).unwrap_or(0)
    }

    pub fn is_playing() -> bool {
        with(|e| !e.els[e.active].paused()).unwrap_or(false)
    }

    /// Starts fetching `url` on the idle element so the next track starts at once.
    pub fn preload(url: &str) {
        with(|e| {
            if e.preloaded.as_deref() == Some(url) {
                return;
            }
            let idle = &e.els[1 - e.active];
            idle.set_src(url);
            idle.load();
            e.preloaded = Some(url.to_string());
        });
    }

    /// Plays `url` on the idle element while the current one fades out over `fade_ms`.
    pub fn crossfade(url: &str, fade_ms: u32) {
        let Some(epoch) = with(|e| {
            e.fade_epoch += 1;
            let next = 1 - e.active;
            let idle = &e.els[next];
            if e.preloaded.as_deref() != Some(url) {
                idle.set_src(url);
            }
            e.preloaded = None;
            idle.set_current_time(0.0);
            idle.set_volume(0.0);
            start(idle);
            e.active = next;
            e.fade_epoch
        }) else {
            return;
        };
        wasm_bindgen_futures::spawn_local(async move {
            let steps = (fade_ms / 50).max(1);
            for k in 1..=steps {
                gloo_timers::future::TimeoutFuture::new(50).await;
                let alive = with(|e| {
                    if e.fade_epoch != epoch {
                        return false;
                    }
                    let t = k as f64 / steps as f64;
                    e.els[e.active].set_volume(e.volume as f64 * t);
                    e.els[1 - e.active].set_volume(e.volume as f64 * (1.0 - t));
                    true
                })
                .unwrap_or(false);
                if !alive {
                    return;
                }
            }
            with(|e| {
                if e.fade_epoch == epoch {
                    e.els[1 - e.active].pause().ok();
                    e.els[e.active].set_volume(e.volume as f64);
                }
            });
        });
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use futures_channel::mpsc::UnboundedSender;

    use super::AudioEvent;

    pub fn attach(_: UnboundedSender<AudioEvent>) {}
    pub fn load(_: &str, _: u32, _: bool) {}
    pub fn play() {}
    pub fn pause() {}
    pub fn stop() {}
    pub fn seek(_: u32) {}
    pub fn set_volume(_: f32) {}
    pub fn volume_settable() -> bool {
        true
    }
    pub fn position_ms() -> u32 {
        0
    }
    pub fn is_playing() -> bool {
        false
    }
    pub fn preload(_: &str) {}
    pub fn crossfade(_: &str, _: u32) {}
}

/// Creates the elements on first call; later calls only redirect events to `tx`.
pub fn attach(tx: UnboundedSender<AudioEvent>) {
    imp::attach(tx)
}

pub use imp::{crossfade, is_playing, load, pause, play, position_ms, preload, seek, set_volume, stop, volume_settable};
