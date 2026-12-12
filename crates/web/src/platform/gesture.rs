//! Pointer plumbing for gestures. Components wire `onpointerdown/move/up` to these trackers;
//! the decisions come from the pure `crate::gesture` module.

use dioxus::prelude::*;

use crate::gesture::{self, Axis, Sample, Swipe};

/// Directions a surface may follow while dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Allow {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Drag {
    pub dx: f64,
    pub dy: f64,
    pub axis: Option<Axis>,
    pub active: bool,
}

fn sample(e: &PointerEvent) -> Sample {
    let p = e.client_coordinates();
    Sample { x: p.x, y: p.y, t: super::now_ms() }
}

/// Keeps pointer events coming to the element under the finger while it drags.
///
/// Dioxus listens on its root element, so `current_target` is that root. Capturing there
/// retargets later moves to the root, which has no handler, and the drag stops. Capture the
/// element the event fired on instead: later events bubble from it to the handler.
pub fn capture_pointer(e: &PointerEvent) {
    #[cfg(target_arch = "wasm32")]
    {
        use dioxus::web::WebEventExt;
        use wasm_bindgen::JsCast;
        let ev: web_sys::PointerEvent = e.data().as_web_event();
        if let Some(el) = ev.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
            let _ = el.set_pointer_capture(ev.pointer_id());
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = e;
}

/// The scrollable ancestor of a drag handle, scrolled while the pointer rests near its edge.
#[derive(Clone)]
pub struct ScrollBox {
    #[cfg(target_arch = "wasm32")]
    el: web_sys::Element,
}

/// Finds the nearest scrollable ancestor of the element the event fired on.
pub fn scroll_box(e: &PointerEvent) -> Option<ScrollBox> {
    #[cfg(target_arch = "wasm32")]
    {
        use dioxus::web::WebEventExt;
        use wasm_bindgen::JsCast;
        let ev: web_sys::PointerEvent = e.data().as_web_event();
        let win = web_sys::window()?;
        let mut cur = ev.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok())?.parent_element();
        while let Some(el) = cur {
            let overflow = win.get_computed_style(&el).ok().flatten().and_then(|s| s.get_property_value("overflow-y").ok()).unwrap_or_default();
            if matches!(overflow.as_str(), "auto" | "scroll") && el.scroll_height() > el.client_height() {
                return Some(ScrollBox { el });
            }
            cur = el.parent_element();
        }
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = e;
        None
    }
}

impl ScrollBox {
    /// One frame of edge scrolling for a pointer at `y`. Returns how far the content moved.
    pub fn step(&self, y: f64) -> f64 {
        #[cfg(target_arch = "wasm32")]
        {
            const ZONE: f64 = 64.0;
            const MAX: f64 = 16.0;
            let rect = self.el.get_bounding_client_rect();
            let view = super::dom::viewport().1;
            let (top, bottom) = (rect.top().max(0.0), rect.bottom().min(view));
            let speed = if y < top + ZONE {
                -((top + ZONE - y) / ZONE).min(1.5) * MAX
            } else if y > bottom - ZONE {
                ((y - (bottom - ZONE)) / ZONE).min(1.5) * MAX
            } else {
                0.0
            };
            if speed == 0.0 {
                return 0.0;
            }
            let step = if speed > 0.0 { speed.ceil() } else { speed.floor() } as i32;
            let before = self.el.scroll_top();
            self.el.set_scroll_top(before + step);
            f64::from(self.el.scroll_top() - before)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = y;
            0.0
        }
    }
}

/// While `drag` is active, scrolls `area` when the pointer rests near its top or bottom edge
/// and tells the drag how far the list moved.
pub fn autoscroll_while_dragging(area: ScrollBox, mut drag: Signal<Option<crate::gesture::Drag>>) {
    dioxus::core::spawn_forever(async move {
        loop {
            super::sleep(16).await;
            let Some(d) = drag.peek().as_ref().copied() else { break };
            let delta = area.step(d.y);
            if delta != 0.0 {
                drag.set(Some(d.scroll(delta)));
            }
        }
    });
}

#[derive(Clone, Copy)]
pub struct SwipeTracker {
    samples: Signal<Vec<Sample>>,
    pub drag: Signal<Drag>,
    allow: Allow,
    /// Set when a drag ends, so the click the browser fires afterwards is ignored.
    swallow_click: Signal<bool>,
}

pub fn use_swipe(allow: Allow) -> SwipeTracker {
    SwipeTracker { samples: use_signal(Vec::new), drag: use_signal(Drag::default), allow, swallow_click: use_signal(|| false) }
}

impl SwipeTracker {
    pub fn down(mut self, e: &PointerEvent) {
        if e.pointer_type() == "mouse" && e.trigger_button() != Some(dioxus::html::input_data::MouseButton::Primary) {
            return;
        }
        self.swallow_click.set(false);
        self.samples.set(vec![sample(e)]);
        self.drag.set(Drag { active: true, ..Drag::default() });
    }

    pub fn moved(mut self, e: &PointerEvent) {
        if !self.drag.peek().active {
            return;
        }
        let s = sample(e);
        let first = {
            let mut samples = self.samples.write();
            samples.push(s);
            if samples.len() > 64 {
                let end = samples.len() - 32;
                samples.drain(1..end);
            }
            samples[0]
        };
        let locked = self.drag.peek().axis;
        let axis = locked.or_else(|| gesture::lock_axis(first, s));
        if locked.is_none() && axis.is_some() {
            // Capture only once it is a drag, so taps still reach buttons inside.
            capture_pointer(e);
        }
        let (dx, dy) = (s.x - first.x, s.y - first.y);
        let a = self.allow;
        let (dx, dy) = match axis {
            Some(Axis::Horizontal) => (gesture::follow(dx, a.left, a.right), 0.0),
            Some(Axis::Vertical) => (0.0, gesture::follow(dy, a.up, a.down)),
            None => (0.0, 0.0),
        };
        self.drag.set(Drag { dx, dy, axis, active: true });
    }

    /// Ends the drag and returns the committed swipe, if any.
    pub fn up(mut self, e: &PointerEvent) -> Option<Swipe> {
        if !self.drag.peek().active {
            return None;
        }
        self.samples.write().push(sample(e));
        let axis = self.drag.peek().axis;
        let samples = self.samples.peek().clone();
        self.drag.set(Drag::default());
        let axis = axis?;
        self.swallow_click.set(true);
        let (w, h) = super::dom::viewport();
        let swipe = gesture::release(&samples, axis, if axis == Axis::Horizontal { w } else { h })?;
        let a = self.allow;
        let allowed = match swipe {
            Swipe::Left => a.left,
            Swipe::Right => a.right,
            Swipe::Up => a.up,
            Swipe::Down => a.down,
        };
        allowed.then_some(swipe)
    }

    pub fn cancel(mut self) {
        self.drag.set(Drag::default());
    }

    /// Call first in `onclick`: false when the click only ends a drag.
    pub fn is_tap(mut self) -> bool {
        let swallow = *self.swallow_click.peek();
        if swallow {
            self.swallow_click.set(false);
        }
        !swallow
    }

    /// Inline transform that follows the finger. At rest it is `transform: none`, never empty:
    /// Dioxus leaves the previous inline style in place when `style` becomes `""`, which kept
    /// a released surface stuck where the finger let go. `transition: revert-layer` undoes the
    /// drag's `transition: none`, so the surface springs back with its class transition.
    pub fn transform(&self) -> String {
        let d = self.drag.read();
        if !d.active || (d.dx == 0.0 && d.dy == 0.0) {
            return "transform: none; transition: revert-layer;".to_string();
        }
        format!("transform: translate3d({}px, {}px, 0); transition: none;", d.dx, d.dy)
    }
}

/// Long press: fires after 500 ms without moving, with a light vibration.
#[derive(Clone, Copy)]
pub struct LongPress {
    start: Signal<Option<Sample>>,
    epoch: Signal<u32>,
    fired: Signal<bool>,
}

pub fn use_long_press() -> LongPress {
    LongPress { start: use_signal(|| None), epoch: use_signal(|| 0), fired: use_signal(|| false) }
}

impl LongPress {
    pub fn down(mut self, e: &PointerEvent, on_fire: impl FnOnce(f64, f64) + 'static) {
        if e.pointer_type() == "mouse" {
            return;
        }
        let s = sample(e);
        self.start.set(Some(s));
        self.fired.set(false);
        let epoch = *self.epoch.peek() + 1;
        self.epoch.set(epoch);
        spawn(async move {
            super::sleep(gesture::LONG_PRESS_MS as u32).await;
            if *self.epoch.peek() == epoch && self.start.peek().is_some() {
                self.fired.set(true);
                self.start.set(None);
                super::dom::vibrate(12);
                on_fire(s.x, s.y);
            }
        });
    }

    pub fn moved(mut self, e: &PointerEvent) {
        let start = *self.start.peek();
        if let Some(start) = start {
            let now = sample(e);
            if (now.x - start.x).hypot(now.y - start.y) >= gesture::SLOP_PX {
                self.start.set(None);
            }
        }
    }

    /// Ends the press. Returns true when the long press fired, so the click can be ignored.
    pub fn up(mut self) -> bool {
        self.start.set(None);
        let fired = *self.fired.peek();
        self.fired.set(false);
        fired
    }
}

/// Double tap detector.
#[derive(Clone, Copy)]
pub struct DoubleTap {
    last: Signal<Option<Sample>>,
}

pub fn use_double_tap() -> DoubleTap {
    DoubleTap { last: use_signal(|| None) }
}

impl DoubleTap {
    /// Feed every pointerup; returns true on the second tap.
    pub fn tap(mut self, e: &PointerEvent) -> bool {
        let now = sample(e);
        let hit = self.last.peek().is_some_and(|prev| gesture::is_double_tap(prev, now));
        self.last.set(if hit { None } else { Some(now) });
        hit
    }
}
