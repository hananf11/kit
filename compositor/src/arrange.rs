//! Where screens may sit beside each other: touching, so the pointer can cross, and never
//! overlapping.

use smithay::utils::{Logical, Point, Rectangle};

type Screen = Rectangle<i32, Logical>;

fn overlap(a: Screen, b: Screen) -> bool {
    a.loc.x < b.loc.x + b.size.w
        && b.loc.x < a.loc.x + a.size.w
        && a.loc.y < b.loc.y + b.size.h
        && b.loc.y < a.loc.y + a.size.h
}

/// The nearest place to `moved` that shares part of an edge with one of `others`.
fn snap(moved: Screen, others: &[Screen]) -> Point<i32, Logical> {
    let at = moved.loc;
    others
        .iter()
        .flat_map(|o| {
            // Along the shared edge, keep at least one pixel of contact.
            let y =
                at.y.clamp(o.loc.y - moved.size.h + 1, o.loc.y + o.size.h - 1);
            let x =
                at.x.clamp(o.loc.x - moved.size.w + 1, o.loc.x + o.size.w - 1);
            [
                Point::from((o.loc.x - moved.size.w, y)),
                Point::from((o.loc.x + o.size.w, y)),
                Point::from((x, o.loc.y - moved.size.h)),
                Point::from((x, o.loc.y + o.size.h)),
            ]
        })
        .filter(|&loc| {
            let placed = Rectangle::new(loc, moved.size);
            !others.iter().any(|&o| overlap(placed, o))
        })
        .min_by_key(|loc: &Point<i32, Logical>| {
            let (dx, dy) = (i64::from(loc.x - at.x), i64::from(loc.y - at.y));
            dx * dx + dy * dy
        })
        .unwrap_or(at)
}

/// Settles every screen against the ones before it, `first` leading, and moves the whole
/// arrangement so that it starts at 0,0.
pub(crate) fn settle(wanted: &[Screen], first: usize) -> Vec<Point<i32, Logical>> {
    let mut placed: Vec<(usize, Screen)> = Vec::new();
    let order = std::iter::once(first).chain((0..wanted.len()).filter(|&i| i != first));
    for i in order {
        let Some(&screen) = wanted.get(i) else {
            continue;
        };
        let others: Vec<Screen> = placed.iter().map(|p| p.1).collect();
        let loc = if others.is_empty() {
            screen.loc
        } else {
            snap(screen, &others)
        };
        placed.push((i, Rectangle::new(loc, screen.size)));
    }
    let left = placed.iter().map(|p| p.1.loc.x).min().unwrap_or(0);
    let top = placed.iter().map(|p| p.1.loc.y).min().unwrap_or(0);
    placed.sort_by_key(|p| p.0);
    placed
        .iter()
        .map(|p| (p.1.loc.x - left, p.1.loc.y - top).into())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(x: i32, y: i32, w: i32, h: i32) -> Screen {
        Rectangle::new((x, y).into(), (w, h).into())
    }

    #[test]
    fn a_gap_is_closed() {
        let got = settle(&[screen(0, 0, 100, 80), screen(300, 10, 100, 80)], 0);
        assert_eq!(got, vec![(0, 0).into(), (100, 10).into()]);
    }

    #[test]
    fn an_overlap_is_pushed_apart() {
        let got = settle(&[screen(0, 0, 100, 80), screen(60, 0, 100, 80)], 0);
        assert_eq!(got, vec![(0, 0).into(), (100, 0).into()]);
    }

    #[test]
    fn a_screen_can_go_on_the_left_or_above() {
        let got = settle(&[screen(0, 0, 100, 80), screen(-120, 0, 100, 80)], 0);
        assert_eq!(got, vec![(100, 0).into(), (0, 0).into()]);
        let got = settle(&[screen(0, 0, 100, 80), screen(10, -200, 100, 80)], 0);
        assert_eq!(got, vec![(0, 80).into(), (10, 0).into()]);
    }

    #[test]
    fn corners_alone_do_not_count_as_touching() {
        let got = settle(&[screen(0, 0, 100, 80), screen(100, 80, 100, 80)], 0);
        assert_ne!(got[1], (100, 80).into());
    }
}
