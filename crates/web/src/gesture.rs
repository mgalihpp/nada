//! Gesture math from pointer samples. The platform layer feeds samples; this module decides.
//! Thresholds follow the PRD: a swipe commits past 30% of the surface or on a fast fling.

/// One pointer position at a time, in CSS px and milliseconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub x: f64,
    pub y: f64,
    pub t: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Swipe {
    Left,
    Right,
    Up,
    Down,
}

/// Share of the surface a drag must cover to commit.
pub const COMMIT_RATIO: f64 = 0.3;
/// Release speed that commits regardless of distance, px per ms.
pub const FLING_VELOCITY: f64 = 0.5;
/// Movement before a drag picks an axis; below it a press is still a tap.
pub const SLOP_PX: f64 = 10.0;
pub const LONG_PRESS_MS: f64 = 500.0;
pub const DOUBLE_TAP_MS: f64 = 300.0;
pub const DOUBLE_TAP_PX: f64 = 30.0;
/// Velocity is measured over the tail of the gesture only.
const VELOCITY_WINDOW_MS: f64 = 100.0;

/// Locks a drag to the axis it mostly moves along, once it leaves the slop radius.
pub fn lock_axis(start: Sample, now: Sample) -> Option<Axis> {
    let (dx, dy) = (now.x - start.x, now.y - start.y);
    if dx.hypot(dy) < SLOP_PX {
        return None;
    }
    Some(if dx.abs() > dy.abs() { Axis::Horizontal } else { Axis::Vertical })
}

/// Velocity along `axis` at release, px/ms, from samples in the last 100 ms.
pub fn velocity(samples: &[Sample], axis: Axis) -> f64 {
    let Some(last) = samples.last() else { return 0.0 };
    let first = samples.iter().find(|s| last.t - s.t <= VELOCITY_WINDOW_MS).unwrap_or(last);
    let dt = last.t - first.t;
    if dt <= 0.0 {
        return 0.0;
    }
    match axis {
        Axis::Horizontal => (last.x - first.x) / dt,
        Axis::Vertical => (last.y - first.y) / dt,
    }
}

/// Decides the swipe at release. `extent` is the surface size along the locked axis
/// (width for horizontal, height for vertical).
pub fn release(samples: &[Sample], axis: Axis, extent: f64) -> Option<Swipe> {
    let (first, last) = (samples.first()?, samples.last()?);
    let delta = match axis {
        Axis::Horizontal => last.x - first.x,
        Axis::Vertical => last.y - first.y,
    };
    let v = velocity(samples, axis);
    let far = extent > 0.0 && delta.abs() >= extent * COMMIT_RATIO;
    // A fling only counts when it moves the same way as the drag.
    let fling = v.abs() >= FLING_VELOCITY && v.signum() == delta.signum() && delta.abs() >= SLOP_PX;
    if !(far || fling) {
        return None;
    }
    Some(match (axis, delta > 0.0) {
        (Axis::Horizontal, true) => Swipe::Right,
        (Axis::Horizontal, false) => Swipe::Left,
        (Axis::Vertical, true) => Swipe::Down,
        (Axis::Vertical, false) => Swipe::Up,
    })
}

/// Drag offset to render while the finger is down, clamped so the surface only follows the
/// directions the gesture allows (e.g. the mini player only follows upward drags).
pub fn follow(delta: f64, allow_negative: bool, allow_positive: bool) -> f64 {
    match (delta < 0.0, allow_negative, allow_positive) {
        (true, true, _) | (false, _, true) => delta,
        _ => 0.0,
    }
}

/// True when a press held this long without moving past the slop is a long press.
pub fn is_long_press(start: Sample, now: Sample) -> bool {
    now.t - start.t >= LONG_PRESS_MS && (now.x - start.x).hypot(now.y - start.y) < SLOP_PX
}

pub fn is_double_tap(prev: Sample, now: Sample) -> bool {
    now.t - prev.t <= DOUBLE_TAP_MS && (now.x - prev.x).hypot(now.y - prev.y) <= DOUBLE_TAP_PX
}

/// Target index for a row dragged by `dy` px from `from`, in a list of `len` rows of `row_h`.
pub fn reorder_target(from: usize, dy: f64, row_h: f64, len: usize) -> usize {
    if len == 0 || row_h <= 0.0 {
        return 0;
    }
    let shift = (dy / row_h).round() as i64;
    (from as i64 + shift).clamp(0, len as i64 - 1) as usize
}

/// A row being dragged by its handle: where it started, where the pointer started, how far it moved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drag {
    pub from: usize,
    /// Pointer y when the drag began.
    pub y0: f64,
    /// Pointer y now.
    pub y: f64,
    /// How far the list scrolled under the pointer since the drag began.
    pub scrolled: f64,
    /// Distance the row moved: pointer travel plus scroll.
    pub dy: f64,
}

impl Drag {
    pub fn start(from: usize, y: f64) -> Self {
        Drag { from, y0: y, y, scrolled: 0.0, dy: 0.0 }
    }

    pub fn pointer(self, y: f64) -> Self {
        Drag { y, dy: y - self.y0 + self.scrolled, ..self }
    }

    pub fn scroll(self, delta: f64) -> Self {
        Drag { scrolled: self.scrolled + delta, dy: self.dy + delta, ..self }
    }
}

/// Vertical offset in px for row `index` while `drag` is active: the dragged row follows the
/// pointer (kept inside the list), the rows it passes slide one row out of its way.
pub fn row_offset(index: usize, drag: Option<Drag>, row_h: f64, len: usize) -> f64 {
    let Some(d) = drag else { return 0.0 };
    if index == d.from {
        let (lo, hi) = (-(d.from as f64) * row_h, (len.saturating_sub(1 + d.from)) as f64 * row_h);
        return d.dy.clamp(lo, hi);
    }
    let to = reorder_target(d.from, d.dy, row_h, len);
    if d.from < to && index > d.from && index <= to {
        -row_h
    } else if d.from > to && index >= to && index < d.from {
        row_h
    } else {
        0.0
    }
}

/// Inline style for a row of a list being reordered. Never empty at rest: Dioxus keeps the old
/// inline style when `style` becomes `""`, which would leave a dropped row shifted.
pub fn row_style(index: usize, drag: Option<Drag>, row_h: f64, len: usize) -> String {
    let Some(d) = drag else { return "transform:none".to_string() };
    let y = row_offset(index, Some(d), row_h, len);
    if index == d.from {
        format!("transform:translateY({y}px);transition:none;position:relative;z-index:5")
    } else {
        format!("transform:translateY({y}px);transition:transform .16s ease")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(x: f64, y: f64, t: f64) -> Sample {
        Sample { x, y, t }
    }

    #[test]
    fn axis_locks_only_after_slop() {
        assert_eq!(lock_axis(s(0., 0., 0.), s(4., 5., 10.)), None);
        assert_eq!(lock_axis(s(0., 0., 0.), s(30., 5., 10.)), Some(Axis::Horizontal));
        assert_eq!(lock_axis(s(0., 0., 0.), s(3., -40., 10.)), Some(Axis::Vertical));
    }

    #[test]
    fn slow_drag_commits_only_past_thirty_percent() {
        let short = [s(0., 300., 0.), s(0., 250., 400.), s(0., 220., 800.)];
        assert_eq!(release(&short, Axis::Vertical, 844.), None, "80 px of 844 is under 30%");
        let long = [s(0., 600., 0.), s(0., 400., 400.), s(0., 300., 900.)];
        assert_eq!(release(&long, Axis::Vertical, 844.), Some(Swipe::Up), "300 px is past 253 px");
    }

    #[test]
    fn fast_fling_commits_on_a_short_distance() {
        let fling = [s(100., 0., 0.), s(80., 0., 20.), s(40., 0., 60.)];
        assert_eq!(release(&fling, Axis::Horizontal, 390.), Some(Swipe::Left));
    }

    #[test]
    fn fling_against_the_drag_direction_does_not_commit() {
        let back = [s(0., 0., 0.), s(60., 0., 500.), s(40., 0., 520.)];
        assert_eq!(release(&back, Axis::Horizontal, 390.), None);
    }

    #[test]
    fn velocity_uses_the_tail_window() {
        let samples = [s(0., 0., 0.), s(10., 0., 1000.), s(60., 0., 1050.)];
        assert!((velocity(&samples, Axis::Horizontal) - 1.0).abs() < 1e-9);
        assert_eq!(velocity(&[], Axis::Horizontal), 0.0);
    }

    #[test]
    fn follow_clamps_disallowed_directions() {
        assert_eq!(follow(-40., true, false), -40.);
        assert_eq!(follow(40., true, false), 0.);
        assert_eq!(follow(40., false, true), 40.);
    }

    #[test]
    fn long_press_and_double_tap() {
        assert!(is_long_press(s(0., 0., 0.), s(3., 3., 520.)));
        assert!(!is_long_press(s(0., 0., 0.), s(30., 0., 520.)), "moving cancels it");
        assert!(!is_long_press(s(0., 0., 0.), s(0., 0., 300.)));
        assert!(is_double_tap(s(10., 10., 0.), s(15., 12., 250.)));
        assert!(!is_double_tap(s(10., 10., 0.), s(15., 12., 400.)));
    }

    #[test]
    fn rows_slide_out_of_the_way() {
        let d = Some(Drag { dy: 130., ..Drag::start(1, 0.) });
        assert_eq!(row_offset(0, d, 60., 5), 0.0);
        assert_eq!(row_offset(2, d, 60., 5), -60.0);
        assert_eq!(row_offset(3, d, 60., 5), -60.0);
        assert_eq!(row_offset(4, d, 60., 5), 0.0);
        assert_eq!(row_offset(1, d, 60., 5), 130.0);
        let up = Some(Drag { dy: -70., ..Drag::start(3, 0.) });
        assert_eq!(row_offset(2, up, 60., 5), 60.0);
        assert_eq!(row_offset(1, up, 60., 5), 0.0);
        assert_eq!(row_offset(3, Some(Drag { dy: 900., ..Drag::start(3, 0.) }), 60., 5), 60.0);
    }

    #[test]
    fn scrolling_keeps_the_row_under_the_pointer() {
        let d = Drag::start(2, 100.).pointer(180.).scroll(40.);
        assert_eq!(d.dy, 120.0);
        assert_eq!(d.pointer(180.).dy, 120.0);
    }

    #[test]
    fn reorder_target_rounds_and_clamps() {
        assert_eq!(reorder_target(2, 70., 60., 5), 3);
        assert_eq!(reorder_target(2, -500., 60., 5), 0);
        assert_eq!(reorder_target(2, 500., 60., 5), 4);
        assert_eq!(reorder_target(0, 10., 60., 0), 0);
    }
}
