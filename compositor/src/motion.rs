//! Window animations: opening, moving and resizing to a new place, and sliding in with a workspace.
//! Only the picture moves; a window's real place changes at once, so input is never behind.

use std::{
    sync::LazyLock,
    time::{Duration, Instant},
};

use smithay::{
    backend::renderer::utils::with_renderer_surface_state,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Point, Rectangle},
};

use crate::{Demo, Win};

const LENGTH: Duration = Duration::from_millis(220);
/// The length of a motion, stretched by KIT_MOTION_SLOW so that its middle can be looked at, as the
/// shell's own animations are.
fn length() -> Duration {
    static LENGTH_NOW: LazyLock<Duration> = LazyLock::new(|| {
        let slow = std::env::var("KIT_MOTION_SLOW")
            .ok()
            .and_then(|v| v.parse::<u32>().ok());
        LENGTH * slow.unwrap_or(1).max(1)
    });
    *LENGTH_NOW
}

/// How far below its place a new window starts, so it is seen to rise into it.
const RISE: f64 = 16.0;
/// The power of the ease-out curve: higher starts faster and settles longer.
const EASE: i32 = 3;

/// How far along a motion is drawn at time `t` of 0 to 1: fast at first, then settling.
fn eased(t: f64) -> f64 {
    1.0 - (1.0 - t).powi(EASE)
}

pub struct Motion {
    start: Instant,
    /// Where the window is drawn at the start. Both ends are real rectangles, so the picture in
    /// between always has a valid size.
    from: Rectangle<f64, Logical>,
    /// Where the window belongs. Only animated while the frame is still this.
    to: Rectangle<f64, Logical>,
    fade: bool,
}

impl Win {
    /// Where to draw the whole window now, and how solid. Its real frame is already in place;
    /// during a move the picture, title bar and borders all follow this rectangle.
    pub(crate) fn drawn(&self) -> (Rectangle<f64, Logical>, f32) {
        let frame = self.frame.to_f64();
        let Some(motion) = &self.motion else {
            return (frame, 1.0);
        };
        // The frame was changed by something else (a drag): show it as it is.
        if motion.to != frame {
            return (frame, 1.0);
        }
        let t = (motion.start.elapsed().as_secs_f64() / length().as_secs_f64()).min(1.0);
        let e = eased(t);
        let lerp = |a: f64, b: f64| a + (b - a) * e;
        let loc = (
            lerp(motion.from.loc.x, motion.to.loc.x),
            lerp(motion.from.loc.y, motion.to.loc.y),
        );
        let size = (
            lerp(motion.from.size.w, motion.to.size.w),
            lerp(motion.from.size.h, motion.to.size.h),
        );
        let alpha = if motion.fade { e as f32 } else { 1.0 };
        (Rectangle::new(loc.into(), size.into()), alpha)
    }

    fn start(&mut self, from: Rectangle<f64, Logical>, fade: bool) {
        self.motion = Some(Motion {
            start: Instant::now(),
            from,
            to: self.frame.to_f64(),
            fade,
        });
    }
}

impl Demo {
    /// A window is drawn from its first picture on, rising into place.
    /// Returns whether the window has just appeared.
    pub(crate) fn appear(&mut self, root: &WlSurface) -> bool {
        let animate = self.animate;
        let Some(window) = self
            .windows
            .iter_mut()
            .find(|w| w.window.toplevel().is_some_and(|t| t.wl_surface() == root))
        else {
            return false;
        };
        if window.mapped
            || !with_renderer_surface_state(root, |s| s.buffer().is_some()).unwrap_or(false)
        {
            return false;
        }
        window.mapped = true;
        if animate {
            eprintln!("kit-compositor: animate open");
            let mut from = window.frame.to_f64();
            from.loc.y += RISE;
            window.start(from, true);
        }
        true
    }

    /// Moves and resizes a window from `from`, where it is drawn now, to its frame.
    pub(crate) fn glide(window: &mut Win, from: Rectangle<f64, Logical>, animate: bool) {
        if animate && window.mapped && from != window.frame.to_f64() {
            eprintln!("kit-compositor: animate move");
            window.start(from, false);
        }
    }

    /// Both workspaces move together: the old one leaves as the new one arrives.
    pub(crate) fn slide(&mut self, from: usize, forward: bool) {
        self.leaving = None;
        if !self.animate {
            return;
        }
        let width = f64::from(self.extent().w);
        let side = if forward { 1.0 } else { -1.0 };
        let workspace = self.workspace;
        for window in self.windows.iter_mut().filter(|w| !w.minimised) {
            if window.workspace == workspace {
                let mut start = window.frame.to_f64();
                start.loc.x -= side * width;
                window.start(start, false);
            }
        }
        self.leaving = Some((from, Instant::now(), -side * width));
        eprintln!("kit-compositor: animate workspace");
    }

    /// How far a window of the workspace being left is from its place, while it is still on screen.
    pub(crate) fn leaving_offset(&self, window: &Win) -> Option<Point<f64, Logical>> {
        let (from, start, to) = self.leaving?;
        if window.workspace != from || window.minimised || !window.mapped {
            return None;
        }
        let t = start.elapsed().as_secs_f64() / length().as_secs_f64();
        (t < 1.0).then(|| (to * eased(t), 0.0).into())
    }

    /// Where to draw the wallpaper: once when still, and once per workspace while they slide.
    pub(crate) fn background_offsets(&self) -> Vec<Point<f64, Logical>> {
        // With two screens the sliding pictures would cross into each other.
        if let Some((_, start, to)) = self.leaving
            && self.screens.len() == 1
        {
            let t = start.elapsed().as_secs_f64() / length().as_secs_f64();
            if t < 1.0 {
                let old = to * eased(t);
                return vec![(old, 0.0).into(), (old - to, 0.0).into()];
            }
        }
        vec![(0.0, 0.0).into()]
    }
}
