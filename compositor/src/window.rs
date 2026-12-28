//! Windows, their frames and the sizes they are drawn with.

use crate::*;

/// What a drawn title bar was drawn for: width, focus, hovered button and theme.
pub(crate) type BarLook = (i32, bool, Option<usize>, u64);

// Dusk theme.
pub(crate) const BACKGROUND: u32 = 0x221f2b;
pub(crate) const TITLE: i32 = 28;
pub(crate) const BORDER: i32 = 2;
pub(crate) const RADIUS: i32 = 12;

/// Where title-bar button `n` sits across a window `width` wide; 0 is the rightmost.
pub(crate) fn button_centre(width: i32, n: usize) -> f32 {
    (width - 20 - 28 * n as i32) as f32
}

pub(crate) fn col(c: u32) -> [f32; 4] {
    let f = |s: u32| ((c >> s) & 0xff) as f32 / 255.0;
    [f(16), f(8), f(0), 1.0]
}

render_elements! {
    pub(crate) Elem<R> where R: ImportAll + ImportMem;
    Surface = WaylandSurfaceRenderElement<R>,
    Mem = MemoryRenderBufferRenderElement<R>,
    Solid = SolidColorRenderElement,
    // A window stretched while it changes size.
    Scaled = RescaleRenderElement<WaylandSurfaceRenderElement<R>>,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Place {
    Center,
    Left,
    Right,
    Free,
    Max,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Zone {
    Client,
    Title,
    Edge { l: bool, r: bool, b: bool },
}

#[derive(Clone, Copy)]
pub(crate) enum GrabKind {
    Move,
    Resize { l: bool, r: bool, b: bool },
}

pub(crate) struct Grab {
    pub(crate) kind: GrabKind,
    pub(crate) start: Point<f64, Logical>,
    pub(crate) frame: Rectangle<i32, Logical>,
}

pub(crate) const BTN_LEFT: u32 = 0x110;
pub(crate) const EDGE: f64 = 6.0;
pub(crate) const MIN_W: i32 = 240;
pub(crate) const MIN_H: i32 = 140;

pub(crate) fn zone_at(f: &Rectangle<i32, Logical>, p: Point<f64, Logical>) -> Zone {
    let (x, y) = (p.x - f.loc.x as f64, p.y - f.loc.y as f64);
    if y < TITLE as f64 {
        return Zone::Title;
    }
    let (l, r, b) = (
        x < EDGE,
        x >= f.size.w as f64 - EDGE,
        y >= f.size.h as f64 - 8.0,
    );
    if l || r || b {
        Zone::Edge { l, r, b }
    } else {
        Zone::Client
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Action {
    SnapLeft,
    SnapRight,
    Spawn,
    Close,
    Lock,
    Settings,
    Quit,
    Menu,
    /// A key the compositor took without doing anything, such as Super going down.
    Ignore,
    Cycle,
    Workspace(usize),
    Move(usize),
    Vt(i32),
    Volume(&'static str),
}

pub(crate) struct Win {
    pub(crate) id: u32,
    /// Has drawn something, so it is on screen.
    pub(crate) mapped: bool,
    pub(crate) motion: Option<motion::Motion>,
    pub(crate) minimised: bool,
    /// Where to go back to from maximised.
    pub(crate) restore: Option<(Place, Rectangle<i32, Logical>)>,
    pub(crate) workspace: usize,
    /// Which screen it is on.
    pub(crate) screen: usize,
    pub(crate) window: Window,
    pub(crate) place: Place,
    pub(crate) foreign: ForeignToplevelHandle,
    pub(crate) frame: Rectangle<i32, Logical>,
    pub(crate) logged: Rectangle<i32, Logical>,
    pub(crate) bar: Vec<(MemoryRenderBuffer, BarLook)>,
    pub(crate) sides: [SolidColorBuffer; 3],
}
