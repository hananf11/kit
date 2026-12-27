//! Dragging a window to an edge: left or right for half the screen, the top to fill it.

use smithay::{
    input::pointer::CursorIcon,
    utils::{Logical, Point, Rectangle},
};

use crate::{Demo, GrabKind, Place, Zone, zone_at};

/// How close to the edge the pointer must get.
const REACH: f64 = 12.0;

impl Demo {
    /// Where a window dropped at `p` would go, if the pointer is at an edge.
    pub(crate) fn snap_at(&self, p: Point<f64, Logical>) -> Option<Place> {
        let i = self.screen_at(p);
        let screen = self.geometry(i).to_f64();
        if p.x <= screen.loc.x + REACH {
            Some(Place::Left)
        } else if p.x >= screen.loc.x + screen.size.w - REACH {
            Some(Place::Right)
        } else if p.y <= f64::from(self.zone(i).loc.y) + REACH {
            Some(Place::Max)
        } else {
            None
        }
    }

    /// The area a place covers, on the screen the pointer is on.
    pub(crate) fn area(&self, place: Place) -> Rectangle<i32, Logical> {
        let z = self.zone(self.screen_at(self.pos));
        match place {
            Place::Left => Rectangle::new(z.loc, (z.size.w / 2, z.size.h).into()),
            Place::Right => Rectangle::new(
                (z.loc.x + z.size.w / 2, z.loc.y).into(),
                (z.size.w - z.size.w / 2, z.size.h).into(),
            ),
            _ => z,
        }
    }

    /// The pointer shape for moving or resizing, under or during a drag.
    pub(crate) fn window_cursor(&self) -> Option<CursorIcon> {
        let edges = |l: bool, r: bool, b: bool| match (l, r, b) {
            (true, _, true) => CursorIcon::SwResize,
            (_, true, true) => CursorIcon::SeResize,
            (_, _, true) => CursorIcon::SResize,
            (true, _, _) => CursorIcon::WResize,
            _ => CursorIcon::EResize,
        };
        if let Some(grab) = &self.grab {
            return Some(match grab.kind {
                GrabKind::Move => CursorIcon::Grabbing,
                GrabKind::Resize { l, r, b } => edges(l, r, b),
            });
        }
        if self.locked || self.layer_focus(self.pos).is_some() {
            return None;
        }
        let window = &self.windows[self.hit(self.pos)?];
        match zone_at(&window.frame, self.pos) {
            Zone::Edge { l, r, b } => Some(edges(l, r, b)),
            Zone::Title => Some(CursorIcon::Default),
            Zone::Client => None,
        }
    }
}
