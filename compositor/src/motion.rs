//! Window animations: opening, gliding to a new place and sliding in with a workspace. Only the
//! picture moves; a window's real place changes at once, so input is never behind.

use std::time::{Duration, Instant};

use smithay::{
    backend::renderer::utils::with_renderer_surface_state,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Point},
};

use crate::{Demo, Win};

const LENGTH: Duration = Duration::from_millis(220);

pub struct Motion {
    start: Instant,
    /// Where the window is drawn from, relative to where it belongs.
    offset: Point<f64, Logical>,
    fade: bool,
}

impl Win {
    /// How far from its place to draw the window now, and how solid.
    pub(crate) fn moving(&self) -> (Point<f64, Logical>, f32) {
        let Some(motion) = &self.motion else {
            return ((0.0, 0.0).into(), 1.0);
        };
        let t = (motion.start.elapsed().as_secs_f64() / LENGTH.as_secs_f64()).min(1.0);
        // Fast at first, then settling.
        let left = (1.0 - t).powi(3);
        let offset: Point<f64, Logical> = (motion.offset.x * left, motion.offset.y * left).into();
        (
            offset,
            if motion.fade {
                (1.0 - left) as f32
            } else {
                1.0
            },
        )
    }

    fn start(&mut self, offset: impl Into<Point<f64, Logical>>, fade: bool) {
        self.motion = Some(Motion {
            start: Instant::now(),
            offset: offset.into(),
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
            window.start((0.0, 16.0), true);
        }
        true
    }

    pub(crate) fn glide(window: &mut Win, from: Point<i32, Logical>, animate: bool) {
        let to = window.frame.loc;
        if animate && window.mapped && from != to {
            eprintln!("kit-compositor: animate move");
            window.start(((from.x - to.x) as f64, (from.y - to.y) as f64), false);
        }
    }

    /// Both workspaces move together: the old one leaves as the new one arrives.
    pub(crate) fn slide(&mut self, from: usize, forward: bool) {
        self.leaving = None;
        if !self.animate {
            return;
        }
        let width = f64::from(self.screen().w);
        let side = if forward { 1.0 } else { -1.0 };
        let workspace = self.workspace;
        for window in self.windows.iter_mut().filter(|w| !w.minimised) {
            if window.workspace == workspace {
                window.start((side * width, 0.0), false);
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
        let t = start.elapsed().as_secs_f64() / LENGTH.as_secs_f64();
        (t < 1.0).then(|| (to * (1.0 - (1.0 - t).powi(3)), 0.0).into())
    }

    /// Where to draw the wallpaper: once when still, and once per workspace while they slide.
    pub(crate) fn background_offsets(&self) -> Vec<Point<f64, Logical>> {
        if let Some((_, start, to)) = self.leaving {
            let t = start.elapsed().as_secs_f64() / LENGTH.as_secs_f64();
            if t < 1.0 {
                let old = to * (1.0 - (1.0 - t).powi(3));
                return vec![(old, 0.0).into(), (old - to, 0.0).into()];
            }
        }
        vec![(0.0, 0.0).into()]
    }
}
