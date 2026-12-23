//! Minimal demo window manager for river 0.5.x. Floats windows centred, Alt+Left/Right snap,
//! Alt+Enter kitty, Alt+Q close, and draws a dusk-coloured title bar above every window.
use std::fs::File;
use std::io::Write;
use std::os::fd::AsFd;
use std::process::Command;

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_buffer, wl_compositor, wl_registry, wl_shm, wl_shm_pool, wl_surface};
use wayland_client::{Connection, Dispatch, QueueHandle, event_created_child};

#[allow(clippy::all, non_camel_case_types, missing_docs, unused_imports, reason = "generated")]
mod wm {
    pub mod __interfaces {
        use wayland_client::backend as wayland_backend;
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocol/river-window-management-v1.xml");
    }
    use self::__interfaces::*;
    use wayland_client;
    use wayland_client::protocol::*;
    wayland_scanner::generate_client_code!("protocol/river-window-management-v1.xml");
}
#[allow(clippy::all, non_camel_case_types, missing_docs, unused_imports, reason = "generated")]
mod xkb {
    pub mod __interfaces {
        use crate::wm::__interfaces::*;
        use wayland_client::backend as wayland_backend;
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocol/river-xkb-bindings-v1.xml");
    }
    use self::__interfaces::*;
    use wayland_client;
    use crate::wm::*;
    use wayland_client::protocol::*;
    wayland_scanner::generate_client_code!("protocol/river-xkb-bindings-v1.xml");
}
#[allow(clippy::all, non_camel_case_types, missing_docs, unused_imports, reason = "generated")]
mod layer {
    pub mod __interfaces {
        use crate::wm::__interfaces::*;
        use wayland_client::backend as wayland_backend;
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocol/river-layer-shell-v1.xml");
    }
    use self::__interfaces::*;
    use crate::wm::*;
    use wayland_client;
    use wayland_client::protocol::*;
    wayland_scanner::generate_client_code!("protocol/river-layer-shell-v1.xml");
}
mod river {
    pub use crate::layer::*;
    pub use crate::wm::*;
    pub use crate::xkb::*;
}
use river::{
    river_decoration_v1::RiverDecorationV1, river_node_v1::RiverNodeV1, river_output_v1::{self, RiverOutputV1},
    river_seat_v1::{self, RiverSeatV1}, river_window_manager_v1::{self, RiverWindowManagerV1},
    river_window_v1::{self, RiverWindowV1}, river_xkb_binding_v1::{self, RiverXkbBindingV1},
    river_xkb_bindings_v1::RiverXkbBindingsV1,
};

// Dusk theme.
const BACKGROUND: u32 = 0x221f2b;
const SURFACE: u32 = 0x35303f;
const MUTED: u32 = 0xb8aec2;
const ACCENT: u32 = 0xf6b76b;
const TITLE: i32 = 28;
const BORDER: i32 = 2;
const BAR: i32 = 36; // Kit's bar, reserved at the top.
const RADIUS: i32 = 12;
const XK_LEFT: u32 = 0xff51;
const XK_RIGHT: u32 = 0xff53;
const XK_RETURN: u32 = 0xff0d;
const XK_Q: u32 = 0x71;

#[derive(Clone, Copy, PartialEq)]
enum Place { Center, Left, Right }

struct Win {
    proxy: RiverWindowV1,
    node: Option<RiverNodeV1>,
    surface: Option<wl_surface::WlSurface>,
    deco: Option<RiverDecorationV1>,
    deco_key: (i32, bool),
    new: bool,
    place: Place,
    want: (i32, i32),
    size: (i32, i32),
    raise: bool,
    logged: (i32, i32, i32, i32),
}

#[derive(Clone, Copy)]
enum Action { SnapLeft, SnapRight, Spawn, Close }

impl Action {
    fn name(self) -> &'static str {
        match self { Self::SnapLeft => "snap-left", Self::SnapRight => "snap-right", Self::Spawn => "spawn", Self::Close => "close" }
    }
}

struct State {
    compositor: wl_compositor::WlCompositor,
    shm: wl_shm::WlShm,
    wm: RiverWindowManagerV1,
    xkb: RiverXkbBindingsV1,
    layer: river::river_layer_shell_v1::RiverLayerShellV1,
    seat: Option<RiverSeatV1>,
    bindings: Vec<(RiverXkbBindingV1, Action)>,
    bindings_enabled: bool,
    windows: Vec<Win>,
    focused: Option<RiverWindowV1>,
    focus_dirty: bool,
    output: (i32, i32),
    pending: Vec<Action>,
}

fn rgba(c: u32) -> (u32, u32, u32, u32) {
    let s = |v: u32| (v & 0xff) * 0x0101_0101;
    (s(c >> 16), s(c >> 8), s(c), 0xffff_ffff)
}

impl State {
    fn index(&self, p: &RiverWindowV1) -> Option<usize> { self.windows.iter().position(|w| &w.proxy == p) }
    fn is_focused(&self, p: &RiverWindowV1) -> bool { self.focused.as_ref() == Some(p) }

    fn manage(&mut self) {
        if !self.bindings_enabled {
            for (b, _) in &self.bindings { b.enable(); }
            self.bindings_enabled = true;
        }
        let (ow, oh) = self.output;
        let area_h = oh - BAR;
        for w in &mut self.windows {
            if w.new {
                w.new = false;
                w.proxy.use_ssd();
                w.want = (ow * 55 / 100, area_h * 65 / 100);
                w.proxy.propose_dimensions(w.want.0, w.want.1);
            }
        }
        let actions = std::mem::take(&mut self.pending);
        for a in &actions { eprintln!("river-wm: action {}", a.name()); }
        for a in actions {
            let focus = self.focused.clone();
            let Some(i) = focus.as_ref().and_then(|f| self.index(f)) else {
                if let Action::Spawn = a { spawn(); }
                continue;
            };
            match a {
                Action::Spawn => spawn(),
                Action::Close => self.windows[i].proxy.close(),
                Action::SnapLeft | Action::SnapRight => {
                    let w = &mut self.windows[i];
                    w.place = if matches!(a, Action::SnapLeft) { Place::Left } else { Place::Right };
                    w.want = (ow / 2 - 2 * BORDER, area_h - TITLE - 2 * BORDER);
                    w.proxy.propose_dimensions(w.want.0, w.want.1);
                }
            }
        }
        if self.focus_dirty {
            self.focus_dirty = false;
            if let (Some(seat), Some(f)) = (&self.seat, &self.focused) { seat.focus_window(f); }
        }
    }

    fn render(&mut self, qh: &QueueHandle<Self>) {
        let (ow, oh) = self.output;
        let focused = self.focused.clone();
        for i in 0..self.windows.len() {
            let is_focus = focused.as_ref() == Some(&self.windows[i].proxy);
            let compositor = self.compositor.clone();
            let shm = self.shm.clone();
            let w = &mut self.windows[i];
            let (mut ww, mut wh) = w.size;
            if ww <= 0 || wh <= 0 { continue; }
            ww += 0; wh += 0;
            let x = match w.place {
                Place::Center => (ow - ww) / 2,
                Place::Left => BORDER,
                Place::Right => ow - ww - BORDER,
            };
            let y = match w.place {
                Place::Center => BAR + TITLE + ((oh - BAR - TITLE - wh) / 2).max(0),
                _ => BAR + TITLE + BORDER,
            };
            let node = w.node.get_or_insert_with(|| w.proxy.get_node(qh, ()));
            node.set_position(x, y);
            if w.logged != (x, y, ww, wh) { w.logged = (x, y, ww, wh); eprintln!("river-wm: window at {x},{y} size {ww}x{wh} focus={is_focus}"); }
            if w.raise || is_focus { node.place_top(); w.raise = false; }
            let (r, g, b, a) = rgba(if is_focus { ACCENT } else { SURFACE });
            w.proxy.set_borders(river_window_v1::Edges::from_bits_truncate(15), BORDER, r, g, b, a);
            let surface = w.surface.get_or_insert_with(|| compositor.create_surface(qh, ()));
            let deco = w.deco.get_or_insert_with(|| w.proxy.get_decoration_above(surface, qh, ()));
            deco.set_offset(-BORDER, -TITLE - BORDER);
            if w.deco_key != (ww, is_focus) {
                w.deco_key = (ww, is_focus);
                deco.sync_next_commit();
                draw_title(surface, &shm, ww + 2 * BORDER, TITLE + BORDER, is_focus, qh);
            }
        }
    }
}

fn spawn() {
    match Command::new("kitty").arg("-o").arg("background_opacity=0.85").arg("-o").arg("confirm_os_window_close=0").spawn() {
        Ok(mut child) => { std::thread::spawn(move || { let _ = child.wait(); }); }
        Err(e) => eprintln!("river-wm: cannot start kitty: {e}"),
    }
}

/// Paints a title bar: rounded top corners, window buttons as dots, premultiplied ARGB.
fn draw_title(surface: &wl_surface::WlSurface, shm: &wl_shm::WlShm, w: i32, h: i32, focus: bool, qh: &QueueHandle<State>) {
    let fill = if focus { SURFACE } else { BACKGROUND };
    let mut px = vec![0u8; (w * h * 4) as usize];
    let dots = [(18, if focus { ACCENT } else { MUTED }), (36, MUTED), (54, MUTED)];
    for y in 0..h {
        for x in 0..w {
            let mut color = Some(fill);
            // Round the two top corners.
            for cx in [RADIUS, w - RADIUS] {
                let inside_corner = (x < RADIUS && cx == RADIUS) || (x >= w - RADIUS && cx != RADIUS);
                let (dx, dy) = (x - cx, y - RADIUS);
                if inside_corner && y < RADIUS && dx * dx + dy * dy > RADIUS * RADIUS { color = None; }
            }
            if let Some(c) = color {
                for (dot_x, dot_c) in dots {
                    let (dx, dy) = (x - dot_x, y - (h / 2 + 1));
                    if dx * dx + dy * dy <= 25 { color = Some(dot_c); }
                    let _ = c;
                }
            }
            let i = ((y * w + x) * 4) as usize;
            if let Some(c) = color {
                px[i..i + 4].copy_from_slice(&[c as u8, (c >> 8) as u8, (c >> 16) as u8, 0xff]);
            }
        }
    }
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    let path = format!("{dir}/river-wm-{}-{}", std::process::id(), w);
    let Ok(mut file) = File::options().read(true).write(true).create(true).truncate(true).open(&path) else { return };
    let _ = std::fs::remove_file(&path);
    if file.write_all(&px).is_err() { return; }
    let pool = shm.create_pool(file.as_fd(), px.len() as i32, qh, ());
    let buffer = pool.create_buffer(0, w, h, w * 4, wl_shm::Format::Argb8888, qh, ());
    pool.destroy();
    surface.attach(Some(&buffer), 0, 0);
    surface.damage_buffer(0, 0, w, h);
    surface.commit();
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<RiverWindowManagerV1, ()> for State {
    fn event(s: &mut Self, _: &RiverWindowManagerV1, e: river_window_manager_v1::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        use river_window_manager_v1::Event as E;
        match e {
            E::Window { id } => {
                s.focused = Some(id.clone());
                s.focus_dirty = true;
                s.windows.push(Win { proxy: id, node: None, surface: None, deco: None, deco_key: (0, false), new: true,
                    place: Place::Center, want: (0, 0), size: (0, 0), raise: true, logged: (0, 0, 0, 0) });
            }
            E::Output { id } => {
                let o = s.layer.get_output(&id, qh, ());
                o.set_default();
            }
            E::Seat { id } => {
                for (key, action) in [(XK_LEFT, Action::SnapLeft), (XK_RIGHT, Action::SnapRight), (XK_RETURN, Action::Spawn), (XK_Q, Action::Close)] {
                    let b = s.xkb.get_xkb_binding(&id, key, river_seat_v1::Modifiers::Mod1, qh, bindings_index(s.bindings.len()));
                    s.bindings.push((b, action));
                }
                s.layer.get_seat(&id, qh, ());
                s.seat = Some(id);
            }
            E::ManageStart => { s.manage(); s.wm.manage_finish(); }
            E::RenderStart => { s.render(qh); s.wm.render_finish(); }
            E::Unavailable => { eprintln!("river-wm: another window manager is running"); std::process::exit(1); }
            E::Finished => std::process::exit(0),
            _ => {}
        }
    }
    event_created_child!(State, RiverWindowManagerV1, [
        river_window_manager_v1::EVT_WINDOW_OPCODE => (RiverWindowV1, ()),
        river_window_manager_v1::EVT_OUTPUT_OPCODE => (RiverOutputV1, ()),
        river_window_manager_v1::EVT_SEAT_OPCODE => (RiverSeatV1, ()),
    ]);
}

fn bindings_index(i: usize) -> usize { i }


impl Dispatch<RiverWindowV1, ()> for State {
    fn event(s: &mut Self, p: &RiverWindowV1, e: river_window_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        use river_window_v1::Event as E;
        let Some(i) = s.index(p) else { return };
        match e {
            E::Dimensions { width, height } => s.windows[i].size = (width, height),
            E::Closed => {
                let w = s.windows.remove(i);
                if let Some(d) = w.deco { d.destroy(); }
                if let Some(sf) = w.surface { sf.destroy(); }
                if let Some(n) = w.node { n.destroy(); }
                w.proxy.destroy();
                if s.focused.as_ref() == Some(p) {
                    s.focused = s.windows.last().map(|w| w.proxy.clone());
                    s.focus_dirty = true;
                    if let Some(w) = s.windows.last_mut() { w.raise = true; }
                }
                s.wm.manage_dirty();
            }
            _ => {}
        }
    }
}

impl Dispatch<RiverOutputV1, ()> for State {
    fn event(s: &mut Self, _: &RiverOutputV1, e: river_output_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let river_output_v1::Event::Dimensions { width, height } = e { s.output = (width, height); eprintln!("river-wm: output {width}x{height}"); }
    }
}

impl Dispatch<RiverSeatV1, ()> for State {
    fn event(s: &mut Self, _: &RiverSeatV1, e: river_seat_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let river_seat_v1::Event::WindowInteraction { window } = e {
            if !s.is_focused(&window) {
                s.focused = Some(window.clone());
                s.focus_dirty = true;
                if let Some(i) = s.index(&window) { s.windows[i].raise = true; }
                s.wm.manage_dirty();
            }
        }
    }
}

impl Dispatch<RiverXkbBindingV1, usize> for State {
    fn event(s: &mut Self, b: &RiverXkbBindingV1, e: river_xkb_binding_v1::Event, _: &usize, _: &Connection, _: &QueueHandle<Self>) {
        if let river_xkb_binding_v1::Event::Pressed = e {
            if let Some((_, a)) = s.bindings.iter().find(|(x, _)| x == b) {
                s.pending.push(*a);
                s.wm.manage_dirty();
            }
        }
    }
}

macro_rules! ignore {
    ($($ty:ty),*) => {$(
        impl Dispatch<$ty, ()> for State {
            fn event(_: &mut Self, _: &$ty, _: <$ty as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
        }
    )*};
}
ignore!(wl_compositor::WlCompositor, wl_shm::WlShm, wl_shm_pool::WlShmPool, wl_surface::WlSurface,
    RiverNodeV1, RiverDecorationV1, RiverXkbBindingsV1, river::river_layer_shell_v1::RiverLayerShellV1,
    river::river_layer_shell_output_v1::RiverLayerShellOutputV1, river::river_layer_shell_seat_v1::RiverLayerShellSeatV1);

impl Dispatch<wl_buffer::WlBuffer, ()> for State {
    fn event(_: &mut Self, b: &wl_buffer::WlBuffer, e: wl_buffer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_buffer::Event::Release = e { b.destroy(); }
    }
}

fn main() {
    let conn = Connection::connect_to_env().expect("no wayland display");
    let (globals, mut queue) = registry_queue_init::<State>(&conn).expect("registry");
    let qh = queue.handle();
    let wm: RiverWindowManagerV1 = globals.bind(&qh, 1..=3, ()).expect("river_window_manager_v1 missing: not running under river");
    let mut state = State {
        compositor: globals.bind(&qh, 4..=6, ()).expect("wl_compositor"),
        shm: globals.bind(&qh, 1..=1, ()).expect("wl_shm"),
        xkb: globals.bind(&qh, 1..=1, ()).expect("river_xkb_bindings_v1"),
        layer: globals.bind(&qh, 1..=1, ()).expect("river_layer_shell_v1"),
        wm, seat: None, bindings: vec![], bindings_enabled: false, windows: vec![], focused: None,
        focus_dirty: false, output: (1280, 800), pending: vec![],
    };
    eprintln!("river-wm: started");
    loop {
        queue.blocking_dispatch(&mut state).expect("river connection lost");
    }
}
