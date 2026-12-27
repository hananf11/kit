//! Proof-of-concept Kit compositor on Smithay (rev 8a27023), run nested via the winit backend.
//! Floats windows centred, Alt+Left/Right snap, Alt+Enter kitty, Alt+Q close, compositor-drawn dusk
//! title bars, wlr layer-shell, ext-foreign-toplevel-list and ext-session-lock.
mod control;
mod cursor;
mod drm;
mod snap;
mod motion;
mod palette;
mod scale;

use std::{ffi::OsString, process::{Child, Command}, sync::Arc, time::{Duration, Instant}};

use smithay::{
    backend::{
        input::{
            AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputEvent, KeyState,
            KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent,
        },
        renderer::{
            damage::OutputDamageTracker,
            element::{
                AsRenderElements, Kind,
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
                solid::{SolidColorBuffer, SolidColorRenderElement},
                surface::{WaylandSurfaceRenderElement, render_elements_from_surface_tree},
            },
            gles::GlesRenderer,
            ExportMem, ImportAll, ImportMem,
            utils::on_commit_buffer_handler,
        },
        winit::{self, WinitEvent, WinitInput},
        allocator::Fourcc,
    },
    delegate_dispatch2,
    desktop::{
        LayerSurface, PopupKeyboardGrab, PopupKind, PopupManager, PopupPointerGrab, PopupUngrabStrategy, Window,
        find_popup_root_surface, get_popup_toplevel_coords, WindowSurfaceType, layer_map_for_output,
        utils::send_frames_surface_tree,
    },
    input::{
        Seat, SeatHandler, SeatState,
        dnd::{DnDGrab, DndGrabHandler, GrabType, Source},
        keyboard::{FilterResult, keysyms},
        pointer::{AxisFrame, ButtonEvent, CursorImageStatus, Focus, MotionEvent},
    },
    output::{Mode as OutMode, Output, PhysicalProperties, Subpixel},
    reexports::{
        calloop::{EventLoop, Interest, LoopSignal, Mode, PostAction, generic::Generic, timer::{TimeoutAction, Timer}},
        wayland_protocols::xdg::{
            decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode as DecoMode,
            shell::server::xdg_toplevel,
        },
        wayland_server::{
            Client, Display, DisplayHandle, Resource,
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::{wl_buffer, wl_output::WlOutput, wl_seat, wl_surface::WlSurface},
        },
    },
    render_elements,
    utils::{Logical, Physical, Point, Rectangle, SERIAL_COUNTER, Scale, Serial, Transform},
    wayland::{
        buffer::BufferHandler,
        dmabuf::{DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier},
        compositor::{CompositorClientState, CompositorHandler, CompositorState, get_parent, is_sync_subsurface, with_states},
        image_capture_source::{
            ImageCaptureSource, ImageCaptureSourceHandler, ImageCaptureSourceState,
            OutputCaptureSourceHandler, OutputCaptureSourceState,
        },
        image_copy_capture::{
            BufferConstraints, CaptureFailureReason, Frame, ImageCopyCaptureHandler, ImageCopyCaptureState, Session,
            SessionRef,
        },
        idle_inhibit::{IdleInhibitHandler, IdleInhibitManagerState},
        foreign_toplevel_list::{ForeignToplevelHandle, ForeignToplevelListHandler, ForeignToplevelListState},
        output::OutputHandler,
        selection::{
            SelectionHandler,
            data_device::{DataDeviceHandler, DataDeviceState, WaylandDndGrabHandler, set_data_device_focus},
        },
        session_lock::{LockSurface, SessionLockHandler, SessionLockManagerState, SessionLocker},
        shell::{
            wlr_layer::{KeyboardInteractivity, Layer, LayerSurface as WlrLayerSurface, LayerSurfaceData, WlrLayerShellHandler, WlrLayerShellState},
            xdg::{
                PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
                XdgToplevelSurfaceData,
                decoration::{XdgDecorationHandler, XdgDecorationState},
            },
        },
        shm::{ShmHandler, ShmState},
        socket::ListeningSocketSource,
    },
};

// Dusk theme.
const BACKGROUND: u32 = 0x221f2b;
const TITLE: i32 = 28;
const BORDER: i32 = 2;
const RADIUS: i32 = 12;


/// Where title-bar button `n` sits across a window `width` wide; 0 is the rightmost.
fn button_centre(width: i32, n: usize) -> f32 {
    (width - 20 - 28 * n as i32) as f32
}

fn col(c: u32) -> [f32; 4] {
    let f = |s: u32| ((c >> s) & 0xff) as f32 / 255.0;
    [f(16), f(8), f(0), 1.0]
}

render_elements! {
    Elem<R> where R: ImportAll + ImportMem;
    Surface = WaylandSurfaceRenderElement<R>,
    Mem = MemoryRenderBufferRenderElement<R>,
    Solid = SolidColorRenderElement,
}

#[derive(Clone, Copy, PartialEq)]
enum Place { Center, Left, Right, Free, Max }

#[derive(Clone, Copy, PartialEq)]
enum Zone { Client, Title, Edge { l: bool, r: bool, b: bool } }

#[derive(Clone, Copy)]
enum GrabKind { Move, Resize { l: bool, r: bool, b: bool } }

struct Grab { kind: GrabKind, start: Point<f64, Logical>, frame: Rectangle<i32, Logical> }

const BTN_LEFT: u32 = 0x110;
const EDGE: f64 = 6.0;
const MIN_W: i32 = 240;
const MIN_H: i32 = 140;

fn zone_at(f: &Rectangle<i32, Logical>, p: Point<f64, Logical>) -> Zone {
    let (x, y) = (p.x - f.loc.x as f64, p.y - f.loc.y as f64);
    if y < TITLE as f64 { return Zone::Title; }
    let (l, r, b) = (x < EDGE, x >= f.size.w as f64 - EDGE, y >= f.size.h as f64 - 8.0);
    if l || r || b { Zone::Edge { l, r, b } } else { Zone::Client }
}

#[derive(Clone, Copy)]
enum Action { SnapLeft, SnapRight, Spawn, Close, Lock, Settings, Quit, Menu, Cycle, Workspace(usize), Move(usize), Vt(i32) }

struct Win {
    id: u32,
    /// Has drawn something, so it is on screen.
    mapped: bool,
    motion: Option<motion::Motion>,
    minimised: bool,
    /// Where to go back to from maximised.
    restore: Option<(Place, Rectangle<i32, Logical>)>,
    workspace: usize,
    window: Window,
    place: Place,
    foreign: ForeignToplevelHandle,
    frame: Rectangle<i32, Logical>,
    logged: Rectangle<i32, Logical>,
    bar: Option<(MemoryRenderBuffer, (i32, bool, Option<usize>, u64))>,
    sides: [SolidColorBuffer; 3],
}

struct Demo {
    start: Instant,
    socket: OsString,
    dh: DisplayHandle,
    signal: LoopSignal,
    output: Output,
    popups: PopupManager,
    windows: Vec<Win>, // bottom to top; the last one is focused
    workspace: usize,
    next_id: u32,
    watchers: Vec<std::os::unix::net::UnixStream>,
    published: String,
    palette: palette::Palette,
    animate: bool,
    /// The workspace sliding off screen: which, since when and how far.
    leaving: Option<(usize, Instant, f64)>,
    theme_read: Option<std::time::SystemTime>,
    locked: bool,
    lock_surfaces: Vec<LockSurface>,
    compositor_state: CompositorState,
    xdg_shell_state: XdgShellState,
    deco_state: XdgDecorationState,
    layer_state: WlrLayerShellState,
    shm_state: ShmState,
    _output_state: smithay::wayland::output::OutputManagerState,
    seat_state: SeatState<Demo>,
    data_device_state: DataDeviceState,
    foreign: ForeignToplevelListState,
    lock_state: SessionLockManagerState,
    seat: Seat<Demo>,
    _capture_source: ImageCaptureSourceState,
    _output_source: OutputCaptureSourceState,
    copy_state: ImageCopyCaptureState,
    sessions: Vec<Session>,
    captures: Vec<Frame>,
    pos: Point<f64, Logical>,
    cursor_seen: bool,
    cursors: cursor::Cursors,
    cursor: CursorImageStatus,
    /// The half of the screen a dragged window would take.
    snap: Option<(Place, smithay::backend::renderer::element::solid::SolidColorBuffer)>,
    grab: Option<Grab>,
    log_ptr: bool,
    /// Lock after this long without input; `None` turns auto-lock off.
    idle_limit: Option<Duration>,
    last_input: Instant,
    /// Surfaces asking to stay awake, such as a playing video.
    inhibitors: Vec<WlSurface>,
    locker: Option<Child>,
    locker_started: Instant,
    drm: Option<drm::Drm>,
    dmabuf: DmabufState,
}

impl Demo {
    fn start_locker(&mut self) {
        if self.locker.is_some() {
            return;
        }
        // The lock command arrives as words in KIT_LOCK.
        let words = std::env::var_os("KIT_LOCK")
            .map(|c| c.to_string_lossy().split_whitespace().map(String::from).collect::<Vec<_>>())
            .unwrap_or_else(|| vec!["swaylock".into(), "-c".into(), "221F2B".into()]);
        self.locker_started = Instant::now();
        match Command::new(&words[0]).args(&words[1..]).env_remove("DISPLAY").spawn() {
            Ok(child) => self.locker = Some(child),
            Err(err) => eprintln!("kit-compositor: failed to start the lock screen: {err}"),
        }
    }

    /// Runs twice a second: auto-lock, and a new lock screen if one dies while locked.
    fn tick(&mut self) {
        self.follow_theme();
        if let Some(child) = &mut self.locker {
            if !matches!(child.try_wait(), Ok(None)) {
                self.locker = None;
            }
        }
        self.inhibitors.retain(|s| s.is_alive());
        if !self.inhibitors.is_empty() {
            self.last_input = Instant::now();
        }
        if self.locked {
            // The session stays locked and blank until a new lock screen takes over.
            if self.locker.is_none() && self.locker_started.elapsed() > Duration::from_secs(2) {
                eprintln!("kit-compositor: lock screen is gone, starting another");
                self.lock_surfaces.clear();
                self.start_locker();
            }
        } else if self.idle_limit.is_some_and(|limit| self.last_input.elapsed() >= limit) {
            eprintln!("kit-compositor: idle, locking");
            self.last_input = Instant::now();
            self.start_locker();
        }
    }

    fn zone(&self) -> Rectangle<i32, Logical> {
        let mut map = layer_map_for_output(&self.output);
        map.arrange();
        map.non_exclusive_zone()
    }

    /// Computes every window's frame from its placement, tells clients their size and focus.
    fn layout(&mut self) {
        let z = self.zone();
        let top = self.top();
        let dragging = self.grab.is_some();
        let animate = self.animate;
        for (i, w) in self.windows.iter_mut().enumerate() {
            let (fx, fy, fw, fh) = match w.place {
                Place::Center => {
                    let (fw, fh) = (z.size.w * 55 / 100, z.size.h * 65 / 100);
                    (z.loc.x + (z.size.w - fw) / 2, z.loc.y + (z.size.h - fh) / 2, fw, fh)
                }
                Place::Max => (z.loc.x, z.loc.y, z.size.w, z.size.h),
                Place::Left => (z.loc.x, z.loc.y, z.size.w / 2, z.size.h),
                Place::Right => (z.loc.x + z.size.w / 2, z.loc.y, z.size.w - z.size.w / 2, z.size.h),
                // Never under the bar, where the title bar could not be grabbed again.
                Place::Free => (w.frame.loc.x, w.frame.loc.y.max(z.loc.y), w.frame.size.w, w.frame.size.h),
            };
            let want = Rectangle::new((fx, fy).into(), (fw, fh).into());
            w.frame = want;
            if !dragging && w.logged != want {
                if w.logged.size.w > 0 {
                    Self::glide(w, w.logged.loc, animate);
                }
                w.logged = want;
                eprintln!("kit-compositor: window at {fx},{fy} size {fw}x{fh}");
            }
            let size = (fw - 2 * BORDER, fh - TITLE - BORDER);
            let top_level = w.window.toplevel().unwrap();
            top_level.with_pending_state(|s| {
                s.size = Some(size.into());
                s.decoration_mode = Some(DecoMode::ServerSide);
            });
            w.window.set_activated(Some(i) == top);
            if top_level.is_initial_configure_sent() {
                top_level.send_pending_configure();
            }
        }
        self.focus_top();
        self.publish();
    }

    /// A menu or prompt on top that asks for the whole keyboard.
    fn keyboard_layer(&self) -> Option<WlSurface> {
        let map = layer_map_for_output(&self.output);
        let found = [Layer::Overlay, Layer::Top].into_iter().flat_map(|layer| map.layers_on(layer)).find(|l| {
            l.cached_state().keyboard_interactivity == KeyboardInteractivity::Exclusive
        });
        found.map(|l| l.wl_surface().clone())
    }

    fn focus_top(&mut self) {
        let surface = if self.locked {
            self.lock_surfaces.last().map(|l| l.wl_surface().clone())
        } else if let Some(layer) = self.keyboard_layer() {
            Some(layer)
        } else {
            self.top().and_then(|i| self.windows[i].window.toplevel()).map(|t| t.wl_surface().clone())
        };
        let kb = self.seat.get_keyboard().unwrap();
        eprintln!("kit-compositor: keyboard focus -> {}", if self.locked { "lock surface" } else if surface.is_some() { "window" } else { "none" });
        kb.set_focus(self, surface, SERIAL_COUNTER.next_serial());
    }

    fn act(&mut self, a: Action) {
        eprintln!("kit-compositor: action {}", match a {
            Action::SnapLeft => "snap-left", Action::SnapRight => "snap-right",
            Action::Menu => "menu", Action::Cycle => "next window", Action::Workspace(_) => "workspace", Action::Move(_) => "move to workspace", Action::Spawn => "spawn", Action::Close => "close", Action::Lock => "lock", Action::Settings => "settings", Action::Quit => "quit", Action::Vt(_) => "switch console",
        });
        let top = self.top();
        match (a, top.map(|i| &mut self.windows[i])) {
            (Action::Spawn, _) => {
                if let Err(err) = Command::new("kitty").env_remove("DISPLAY").spawn() {
                    eprintln!("kit-compositor: failed to start the terminal (kitty): {err}");
                }
            }
            (Action::SnapLeft, Some(w)) => w.place = Place::Left,
            (Action::SnapRight, Some(w)) => w.place = Place::Right,
            (Action::Close, Some(w)) => w.window.toplevel().unwrap().send_close(),
            (Action::Lock, _) => self.start_locker(),
            (Action::Menu, _) => self.toggle_menu(),
            (Action::Cycle, _) => self.cycle(),
            (Action::Workspace(n), _) => self.switch_workspace(n),
            (Action::Move(n), _) => self.move_to_workspace(n),
            (Action::Quit, _) => self.signal.stop(),
            (Action::Settings, _) => {
                let command = std::env::var("KIT_SETTINGS").unwrap_or_else(|_| "kit open settings".into());
                let words: Vec<&str> = command.split_whitespace().collect();
                if let Err(err) = Command::new(words[0]).args(&words[1..]).env_remove("DISPLAY").spawn() {
                    eprintln!("kit-compositor: failed to open settings: {err}");
                }
            }
            _ => {}
        }
        self.layout();
    }

    fn hit(&self, p: Point<f64, Logical>) -> Option<usize> {
        (0..self.windows.len()).rev().filter(|&i| self.visible(&self.windows[i])).find(|&i| {
            let f = self.windows[i].frame;
            p.x >= f.loc.x as f64 && p.y >= f.loc.y as f64 && p.x < (f.loc.x + f.size.w) as f64 && p.y < (f.loc.y + f.size.h) as f64
        })
    }

    fn layer_focus(&self, p: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
        let map = layer_map_for_output(&self.output);
        for layer in [Layer::Overlay, Layer::Top] {
            if let Some(l) = map.layer_under(layer, p) {
                let g = map.layer_geometry(l).unwrap();
                if let Some((s, loc)) = l.surface_under(p - g.loc.to_f64(), WindowSurfaceType::ALL) {
                    return Some((s, (g.loc + loc).to_f64()));
                }
            }
        }
        None
    }

    /// Quickshell's PopupWindow never takes an xdg_popup grab, so the compositor dismisses popups itself:
    /// a press that lands neither on a popup surface nor on its parent layer surface sends popup_done.
    fn dismiss_popups_outside(&mut self, p: Point<f64, Logical>) {
        let mut roots: Vec<WlSurface> = self.windows.iter().map(|w| w.window.toplevel().unwrap().wl_surface().clone()).collect();
        roots.extend(layer_map_for_output(&self.output).layers().map(|l| l.wl_surface().clone()));
        let on_popup = self.focus_under(p).is_some_and(|(s, _)| self.popups.find_popup(&s).is_some());
        let on_layer = self.layer_focus(p).is_some();
        if on_popup || on_layer { return; }
        for root in roots {
            for (popup, _) in PopupManager::popups_for_surface(&root) {
                eprintln!("kit-compositor: popup dismissed (outside click)");
                let _ = PopupManager::dismiss_popup(&root, &popup);
            }
        }
    }

    fn popup_under(&self, p: Point<f64, Logical>) -> bool {
        self.windows.iter().any(|w| {
            let cloc: Point<i32, Logical> = (w.frame.loc.x + BORDER, w.frame.loc.y + TITLE).into();
            w.window.surface_under(p - cloc.to_f64(), WindowSurfaceType::POPUP).is_some()
        })
    }

    fn unconstrain_popup(&self, popup: &PopupSurface) {
        let kind = PopupKind::Xdg(popup.clone());
        let Ok(root) = find_popup_root_surface(&kind) else { return };
        let layer_loc = {
            let map = layer_map_for_output(&self.output);
            map.layer_for_surface(&root, WindowSurfaceType::TOPLEVEL).and_then(|l| map.layer_geometry(l)).map(|g| g.loc)
        };
        let origin = match layer_loc {
            Some(l) => l,
            None => match self.windows.iter().find(|w| w.window.toplevel().is_some_and(|t| t.wl_surface() == &root)) {
                Some(w) => (w.frame.loc.x + BORDER, w.frame.loc.y + TITLE).into(),
                None => return,
            },
        };
        let size = self.output.current_mode().unwrap().size;
        let mut target = Rectangle::from_size((size.w, size.h).into());
        target.loc -= get_popup_toplevel_coords(&kind);
        target.loc -= origin;
        popup.with_pending_state(|s| s.geometry = s.positioner.get_unconstrained_geometry(target));
    }

    fn focus_under(&self, p: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
        if self.locked {
            return self.lock_surfaces.last().map(|l| (l.wl_surface().clone(), (0.0, 0.0).into()));
        }
        if let Some(f) = self.layer_focus(p) { return Some(f); }
        for w in self.windows.iter().rev().filter(|w| self.visible(w)) {
            let cloc: Point<i32, Logical> = (w.frame.loc.x + BORDER, w.frame.loc.y + TITLE).into();
            if let Some((s, loc)) = w.window.surface_under(p - cloc.to_f64(), WindowSurfaceType::POPUP) {
                return Some((s, (cloc + loc).to_f64()));
            }
        }
        let w = &self.windows[self.hit(p)?];
        if zone_at(&w.frame, p) != Zone::Client { return None; }
        let origin: Point<i32, Logical> = (w.frame.loc.x + BORDER, w.frame.loc.y + TITLE).into();
        let origin = origin - w.window.geometry().loc;
        let (s, loc) = w.window.surface_under(p - origin.to_f64(), WindowSurfaceType::ALL)?;
        Some((s, (origin + loc).to_f64()))
    }

    fn pointer_motion(&mut self, p: Point<f64, Logical>, time: smithay::backend::input::InputTime) {
        self.last_input = Instant::now();
        let size = self.screen();
        let p: Point<f64, Logical> = (p.x.clamp(0.0, size.w as f64 - 1.0), p.y.clamp(0.0, size.h as f64 - 1.0)).into();
        self.pos = p;
        self.cursor_seen = true;
        if self.log_ptr { eprintln!("kit-compositor: pointer at {:.0},{:.0}", p.x, p.y); }
        if let Some(g) = &self.grab {
            let (dx, dy) = ((p.x - g.start.x).round() as i32, (p.y - g.start.y).round() as i32);
            let f = g.frame;
            let (mut x, mut y, mut w, mut h) = (f.loc.x, f.loc.y, f.size.w, f.size.h);
            match g.kind {
                GrabKind::Move => { x += dx; y = (y + dy).max(0); }
                GrabKind::Resize { l, r, b } => {
                    if r { w = (f.size.w + dx).max(MIN_W); }
                    if l { w = (f.size.w - dx).max(MIN_W); x = f.loc.x + f.size.w - w; }
                    if b { h = (f.size.h + dy).max(MIN_H); }
                }
            }
            let moving = matches!(g.kind, GrabKind::Move);
            if let Some(win) = self.windows.last_mut() {
                win.frame = Rectangle::new((x, y).into(), (w, h).into());
                win.place = Place::Free;
            }
            self.layout();
            let target = self.snap_at(p).filter(|_| moving);
            if target != self.snap.as_ref().map(|s| s.0) {
                self.snap = target.map(|place| {
                    if self.log_ptr { eprintln!("kit-compositor: snap preview"); }
                    let area = self.area(place);
                    let mut colour = col(self.palette.accent);
                    // Premultiplied and faint, so what is under it shows.
                    for part in &mut colour { *part *= 0.22; }
                    (place, SolidColorBuffer::new(area.size, colour))
                });
            }

        }
        let focus = if self.grab.is_some() { None } else { self.focus_under(p) };
        let ptr = self.seat.get_pointer().unwrap();
        ptr.motion(self, focus, &MotionEvent { location: p, serial: SERIAL_COUNTER.next_serial(), time });
        ptr.frame(self);
    }

    /// Scrolling, from a wheel or a touchpad.
    fn pointer_axis<B: InputBackend>(&mut self, event: B::PointerAxisEvent) {
        self.last_input = Instant::now();
        let source = event.source();
        let mut frame = AxisFrame::new(Event::time(&event)).source(source);
        for axis in [Axis::Horizontal, Axis::Vertical] {
            // Wheels report clicks (120 each), touchpads a distance.
            let clicks = event.amount_v120(axis);
            let amount = event.amount(axis).unwrap_or_else(|| clicks.unwrap_or(0.0) * 15.0 / 120.0);
            if amount != 0.0 {
                frame = frame.value(axis, amount);
                if let Some(clicks) = clicks {
                    frame = frame.v120(axis, clicks as i32);
                }
            } else if source == AxisSource::Finger {
                frame = frame.stop(axis);
            }
        }
        if self.log_ptr { eprintln!("kit-compositor: scroll {:?}", frame.axis); }
        let ptr = self.seat.get_pointer().unwrap();
        ptr.axis(self, frame);
        ptr.frame(self);
    }

    /// Tells whatever is now under the pointer that it is there, without the mouse moving.
    fn refocus_pointer(&mut self) {
        if !self.cursor_seen || self.grab.is_some() {
            return;
        }
        let under = self.focus_under(self.pos);
        let ptr = self.seat.get_pointer().unwrap();
        let time = smithay::backend::input::InputTime::from_millis(self.start.elapsed().as_millis() as u32);
        ptr.motion(self, under, &MotionEvent { location: self.pos, serial: SERIAL_COUNTER.next_serial(), time });
        ptr.frame(self);
    }

    fn pointer_button(&mut self, button: u32, state: ButtonState, time: smithay::backend::input::InputTime) {
        self.last_input = Instant::now();
        let p = self.pos;
        if state == ButtonState::Pressed && !self.locked { self.dismiss_popups_outside(p); }
        if state == ButtonState::Pressed && button == BTN_LEFT && !self.locked && self.grab.is_none()
            && self.layer_focus(p).is_none()
            && !self.popup_under(p)
        {
            if let Some((i, button)) = self.button_at(p) {
                self.press_button(i, button);
                return;
            }
            if let Some(i) = self.hit(p) {
                if i + 1 != self.windows.len() {
                    let w = self.windows.remove(i);
                    self.windows.push(w);
                    eprintln!("kit-compositor: click focus window {i} raised");
                    self.layout();
                }
                let frame = self.windows.last().unwrap().frame;
                let kind = match zone_at(&frame, p) {
                    Zone::Title => Some(GrabKind::Move),
                    Zone::Edge { l, r, b } => Some(GrabKind::Resize { l, r, b }),
                    Zone::Client => None,
                };
                if let Some(kind) = kind {
                    // Dragging a snapped or maximised window away gives it back its own size.
                    let frame = match (kind, self.windows.last_mut()) {
                        (GrabKind::Move, Some(w)) if matches!(w.place, Place::Left | Place::Right | Place::Max) => {
                            let size = w.restore.take().map_or_else(|| (frame.size.w * 2 / 3, frame.size.h * 2 / 3).into(), |r| r.1.size);
                            // Keep the pointer the same way along the title bar.
                            let along = (p.x - f64::from(frame.loc.x)) / f64::from(frame.size.w);
                            let x = (p.x - along * f64::from(size.w)).round() as i32;
                            Rectangle::new((x, frame.loc.y).into(), size)
                        }
                        _ => frame,
                    };
                    eprintln!("kit-compositor: grab {}", if matches!(kind, GrabKind::Move) { "move" } else { "resize" });
                    self.grab = Some(Grab { kind, start: p, frame });
                    // The client loses pointer focus for the duration of the grab.
                    let ptr = self.seat.get_pointer().unwrap();
                    ptr.motion(self, None, &MotionEvent { location: p, serial: SERIAL_COUNTER.next_serial(), time });
                    ptr.frame(self);
                    return;
                }
            }
        }
        if state == ButtonState::Released && self.grab.is_some() {
            let grabbed = self.grab.take();
            if let (Some((place, _)), Some(start)) = (self.snap.take(), grabbed.map(|g| g.frame)) {
                if let Some(window) = self.windows.last_mut() {
                    window.restore = Some((Place::Free, start));
                    window.place = place;
                    eprintln!("kit-compositor: snapped by dragging");
                }
            }
            eprintln!("kit-compositor: grab end");
            self.layout(); // logs the committed geometry
            self.pointer_motion(p, time);
            return;
        }
        if self.log_ptr { eprintln!("kit-compositor: button {button:#x} {}", if state == ButtonState::Pressed { "down" } else { "up" }); }
        let ptr = self.seat.get_pointer().unwrap();
        ptr.button(self, &ButtonEvent { serial: SERIAL_COUNTER.next_serial(), time, button, state });
        ptr.frame(self);
    }

    /// The window and title-bar button under the pointer.
    fn button_at(&self, p: Point<f64, Logical>) -> Option<(usize, usize)> {
        if self.locked || self.layer_focus(p).is_some() {
            return None;
        }
        let i = self.hit(p)?;
        let f = self.windows[i].frame;
        let (x, y) = ((p.x - f.loc.x as f64) as f32, (p.y - f.loc.y as f64) as f32);
        if y >= TITLE as f32 {
            return None;
        }
        (0..3).find(|&n| (x - button_centre(f.size.w, n)).abs() <= 13.0).map(|n| (i, n))
    }

    fn press_button(&mut self, i: usize, button: usize) {
        let mut window = self.windows.remove(i);
        match button {
            0 => {
                if let Some(t) = window.window.toplevel() { t.send_close(); }
                self.windows.push(window);
            }
            1 => {
                match window.restore.take() {
                    Some((place, frame)) if window.place == Place::Max => (window.place, window.frame) = (place, frame),
                    _ => {
                        window.restore = Some((window.place, window.frame));
                        window.place = Place::Max;
                    }
                }
                self.windows.push(window);
            }
            // Lowest in the stack, so Alt+Tab brings it straight back.
            _ => {
                window.minimised = true;
                self.windows.insert(0, window);
            }
        }
        eprintln!("kit-compositor: title button {button}");
        self.layout();
    }

    fn title_bar(&mut self, i: usize) -> MemoryRenderBuffer {
        let focused = Some(i) == self.top();
        let hovered = self.button_at(self.pos).filter(|h| h.0 == i).map(|h| h.1);
        let factor = self.scale();
        let palette = self.palette;
        let w = &mut self.windows[i];
        let key = (w.frame.size.w, focused, hovered, factor.to_bits());
        if let Some((b, k)) = &w.bar {
            if *k == key { return b.clone(); }
        }
        let width = key.0;
        let k_ = factor as f32;
        let (px_w, px_h) = ((width as f64 * factor).round() as i32, (TITLE as f64 * factor).round() as i32);
        let border = col(if focused { palette.accent } else { palette.surface });
        let fill = col(palette.surface);
        let dot = col(palette.muted);
        let mut px = vec![0u8; (px_w * px_h * 4) as usize];
        // Coverage of a rounded-top rectangle inset by `inset`, with a 1px soft edge.
        let cover = |x: f32, y: f32, inset: f32| -> f32 {
            let r = (RADIUS as f32 - inset).max(0.0);
            let (x0, x1, y0) = (inset, width as f32 - inset, inset);
            let (cx, cy) = (x.clamp(x0 + r, x1 - r), y.max(y0 + r));
            let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
            let edge = (x - x0).min(x1 - x).min(y - y0);
            if y > y0 + r { return ((edge + 0.5).clamp(0.0, 1.0)).min(1.0); }
            (r - d + 0.5).clamp(0.0, 1.0).min((edge + 0.5).clamp(0.0, 1.0))
        };
        for y in 0..px_h {
            for x in 0..px_w {
                let (fx, fy) = ((x as f32 + 0.5) / k_, (y as f32 + 0.5) / k_);
                let outer = cover(fx, fy, 0.0);
                let inner = cover(fx, fy, BORDER as f32);
                let mut c = [0.0f32; 3];
                for k in 0..3 { c[k] = border[k] * (outer - inner) + fill[k] * inner; }
                // Close, maximise, minimise, from the right.
                for n in 0..3 {
                    let (dx, dy) = (fx - button_centre(width, n), fy - TITLE as f32 / 2.0);
                    if hovered == Some(n) {
                        let disc = (11.5 - dx.hypot(dy)).clamp(0.0, 1.0) * inner;
                        let under = if n == 0 { col(palette.danger) } else { dot };
                        let strength = if n == 0 { 1.0 } else { 0.3 };
                        for k in 0..3 { c[k] = c[k] * (1.0 - disc * strength) + under[k] * disc * strength; }
                    }
                    let distance = match n {
                        // A cross: distance to either diagonal.
                        0 => if dx.abs().max(dy.abs()) <= 4.5 { (dx - dy).abs().min((dx + dy).abs()) / 1.414 } else { 9.0 },
                        // A square outline.
                        1 => (dx.abs().max(dy.abs()) - 4.0).abs(),
                        // A line low down.
                        _ => if dx.abs() <= 4.5 { (dy - 3.0).abs() } else { 9.0 },
                    };
                    let mark = (1.4 - distance).clamp(0.0, 1.0) * inner;
                    let ink = if hovered == Some(n) && n == 0 { fill } else { dot };
                    for k in 0..3 { c[k] = c[k] * (1.0 - mark) + ink[k] * mark; }
                }
                let a = outer;
                let o = ((y * px_w + x) * 4) as usize;
                // Argb8888 little-endian, premultiplied: B G R A.
                px[o] = (c[2] * 255.0) as u8;
                px[o + 1] = (c[1] * 255.0) as u8;
                px[o + 2] = (c[0] * 255.0) as u8;
                px[o + 3] = (a * 255.0) as u8;
            }
        }
        let buf = MemoryRenderBuffer::from_slice(
            &px, smithay::backend::allocator::Fourcc::Argb8888, (px_w, px_h), 1, Transform::Normal, None,
        );
        w.bar = Some((buf.clone(), key));
        buf
    }

    fn elements(&mut self, r: &mut GlesRenderer) -> Vec<Elem<GlesRenderer>> {
        let mut out: Vec<Elem<GlesRenderer>> = Vec::new();
        let factor = self.scale();
        let scale = Scale::from(factor);
        self.cursor_elements(r, &mut out);
        if self.locked {
            for l in &self.lock_surfaces {
                out.extend(render_elements_from_surface_tree(r, l.wl_surface(), (0, 0), factor, 1.0, Kind::Unspecified));
            }
            return out;
        }
        let layers = |out: &mut Vec<Elem<GlesRenderer>>, r: &mut GlesRenderer, wanted: &[Layer], output: &Output| {
            let map = layer_map_for_output(output);
            for &layer in wanted {
                for l in map.layers_on(layer).rev() {
                    let loc = map.layer_geometry(l).unwrap().loc;
                    out.extend(l.render_elements::<Elem<GlesRenderer>>(r, loc.to_physical_precise_round(factor), scale, 1.0));
                }
            }
        };
        layers(&mut out, r, &[Layer::Overlay, Layer::Top], &self.output);
        if let Some((place, buffer)) = &self.snap {
            let at = self.area(*place).loc.to_f64().to_physical(factor).to_i32_round();
            out.push(Elem::Solid(SolidColorRenderElement::from_buffer(buffer, at, scale, 1.0, Kind::Unspecified)));
        }
        let top = self.top();
        for i in (0..self.windows.len()).rev() {
            let leaving = self.leaving_offset(&self.windows[i]);
            if leaving.is_none() && (!self.visible(&self.windows[i]) || !self.windows[i].mapped) {
                continue;
            }
            let bar = self.title_bar(i);
            let focused = Some(i) == top;
            let w = &mut self.windows[i];
            let f = w.frame;
            let (offset, alpha) = leaving.map_or_else(|| w.moving(), |offset| (offset, 1.0));
            let shift = offset.to_physical(factor).to_i32_round();
            let cloc: Point<i32, Logical> = (f.loc.x + BORDER, f.loc.y + TITLE).into();
            let origin: Point<i32, Logical> = cloc - w.window.geometry().loc;
            let at: Point<i32, Physical> = origin.to_physical_precise_round(factor);
            out.extend(w.window.render_elements::<Elem<GlesRenderer>>(r, at + shift, scale, alpha));
            let bc = if focused { self.palette.accent } else { self.palette.surface };
            let (ch, cw) = (f.size.h - TITLE, f.size.w);
            let sides = [
                ((BORDER, ch), (f.loc.x, f.loc.y + TITLE)),
                ((BORDER, ch), (f.loc.x + cw - BORDER, f.loc.y + TITLE)),
                ((cw, BORDER), (f.loc.x, f.loc.y + f.size.h - BORDER)),
            ];
            for (k, (size, pos)) in sides.into_iter().enumerate() {
                w.sides[k].update(size, col(bc));
                let p: Point<i32, Physical> = Point::<i32, Logical>::from(pos).to_f64().to_physical(factor).to_i32_round();
                out.push(Elem::Solid(SolidColorRenderElement::from_buffer(&w.sides[k], p + shift, scale, alpha, Kind::Unspecified)));
            }
            let p: Point<f64, Physical> = (f.loc.to_f64() + offset).to_physical(factor);
            // Drawn in screen pixels, shown at its logical size.
            let shown = Some((f.size.w, TITLE).into());
            let pixels = ((f.size.w as f64 * factor).round(), (TITLE as f64 * factor).round());
            let whole = Some(Rectangle::from_size(pixels.into()));
            if let Ok(e) = MemoryRenderBufferRenderElement::from_buffer(r, p, &bar, Some(alpha), whole, shown, Kind::Unspecified) {
                out.push(Elem::Mem(e));
            }
        }
        layers(&mut out, r, &[Layer::Bottom, Layer::Background], &self.output);
        out
    }

    fn send_frames(&self) {
        let t = self.start.elapsed();
        let o = self.output.clone();
        for w in &self.windows {
            w.window.send_frame(&o, t, Some(std::time::Duration::ZERO), |_, _| Some(o.clone()));
        }
        for l in &self.lock_surfaces {
            send_frames_surface_tree(l.wl_surface(), &o, t, Some(std::time::Duration::ZERO), |_, _| Some(o.clone()));
        }
        let map = layer_map_for_output(&o);
        for l in map.layers() {
            l.send_frame(&o, t, Some(std::time::Duration::ZERO), |_, _| Some(o.clone()));
        }
    }

    fn key(&mut self, code: smithay::input::keyboard::Keycode, state: KeyState, time: smithay::backend::input::InputTime) {
        self.last_input = Instant::now();
        let kb = self.seat.get_keyboard().unwrap();
        let real_screen = self.drm.is_some();
        let workspace = self.workspace;
        let act = kb.input::<Action, _>(self, code, state, SERIAL_COUNTER.next_serial(), time, |_, mods, h| {
            if state != KeyState::Pressed { return FilterResult::Forward; }
            // Ctrl+Alt+F1..F12: always available, so there is a way out to a text console.
            let sym = h.modified_sym().raw();
            if (keysyms::KEY_XF86Switch_VT_1..=keysyms::KEY_XF86Switch_VT_12).contains(&sym) {
                return FilterResult::Intercept(Action::Vt((sym - keysyms::KEY_XF86Switch_VT_1) as i32 + 1));
            }
            if mods.ctrl && mods.alt && sym == keysyms::KEY_BackSpace { return FilterResult::Intercept(Action::Quit); }
            if !(if real_screen { mods.logo } else { mods.alt }) { return FilterResult::Forward; }
            // Unshifted, so Shift+1 is still "1".
            let key = h.raw_latin_sym_or_raw_current_sym().map_or(sym, |k| k.raw());
            if (keysyms::KEY_1..=keysyms::KEY_9).contains(&key) {
                let n = (key - keysyms::KEY_1) as usize;
                return FilterResult::Intercept(if mods.shift { Action::Move(n) } else { Action::Workspace(n) });
            }
            match h.modified_sym().raw() {
                keysyms::KEY_space | keysyms::KEY_d => FilterResult::Intercept(Action::Menu),
                keysyms::KEY_Tab => FilterResult::Intercept(Action::Cycle),
                keysyms::KEY_Prior => FilterResult::Intercept(Action::Workspace(workspace.saturating_sub(1))),
                keysyms::KEY_Next => FilterResult::Intercept(Action::Workspace(workspace + 1)),
                keysyms::KEY_Left => FilterResult::Intercept(Action::SnapLeft),
                keysyms::KEY_Right => FilterResult::Intercept(Action::SnapRight),
                keysyms::KEY_Return => FilterResult::Intercept(Action::Spawn),
                keysyms::KEY_q => FilterResult::Intercept(Action::Close),
                keysyms::KEY_l => FilterResult::Intercept(Action::Lock),
                keysyms::KEY_s => FilterResult::Intercept(Action::Settings),
                _ => FilterResult::Forward,
            }
        });
        match act {
            // A text console asks for its own login, so switching is safe while locked.
            Some(Action::Vt(vt)) => {
                if let Some(d) = &mut self.drm { d.switch_vt(vt); }
            }
            Some(a) if !self.locked => self.act(a),
            _ => {}
        }
    }

    fn title_of(surface: &ToplevelSurface) -> (String, String) {
        with_states(surface.wl_surface(), |s| {
            let a = s.data_map.get::<XdgToplevelSurfaceData>().unwrap().lock().unwrap();
            (a.title.clone().unwrap_or_default(), a.app_id.clone().unwrap_or_default())
        })
    }

    fn sync_foreign(&mut self, surface: &ToplevelSurface) {
        let (title, app) = Self::title_of(surface);
        if let Some(w) = self.windows.iter().find(|w| w.window.toplevel() == Some(surface)) {
            w.foreign.send_title(&title);
            w.foreign.send_app_id(&app);
            w.foreign.send_done();
        }
    }
}

// ---- protocol handlers ----

impl CompositorHandler for Demo {
    fn compositor_state(&mut self) -> &mut CompositorState { &mut self.compositor_state }
    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client.get_data::<ClientState>().unwrap().compositor
    }
    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        self.popups.commit(surface);
        if let Some(PopupKind::Xdg(popup)) = self.popups.find_popup(surface) {
            if !popup.is_initial_configure_sent() {
                let g = popup.with_pending_state(|s| s.geometry);
                eprintln!("kit-compositor: popup mapped at {},{} size {}x{} (relative to parent)", g.loc.x, g.loc.y, g.size.w, g.size.h);
                popup.send_configure().ok();
            }
        }
        let mut appeared = false;
        if !is_sync_subsurface(surface) {
            let mut root = surface.clone();
            while let Some(p) = get_parent(&root) { root = p; }
            appeared = self.appear(&root);
            if let Some(w) = self.windows.iter().find(|w| w.window.toplevel().unwrap().wl_surface() == &root) {
                w.window.on_commit();
                if !w.window.toplevel().unwrap().is_initial_configure_sent() {
                    w.window.toplevel().unwrap().send_configure();
                }
            }
        }
        if appeared {
            self.refocus_pointer();
        }
        let is_layer = layer_map_for_output(&self.output).layer_for_surface(surface, smithay::desktop::WindowSurfaceType::TOPLEVEL).is_some();
        if is_layer {
            let sent = with_states(surface, |s| s.data_map.get::<LayerSurfaceData>().unwrap().lock().unwrap().initial_configure_sent);
            let mut map = layer_map_for_output(&self.output);
            map.arrange();
            if !sent {
                map.layer_for_surface(surface, smithay::desktop::WindowSurfaceType::TOPLEVEL).unwrap().layer_surface().send_configure();
            }
            drop(map);
            self.layout();
        }
    }
}
impl BufferHandler for Demo { fn buffer_destroyed(&mut self, _: &wl_buffer::WlBuffer) {} }
impl ShmHandler for Demo { fn shm_state(&self) -> &ShmState { &self.shm_state } }

impl XdgShellHandler for Demo {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState { &mut self.xdg_shell_state }
    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        let foreign = self.foreign.new_toplevel::<Self>("", "");
        self.next_id += 1;
        self.windows.push(Win {
            id: self.next_id,
            mapped: false,
            motion: None,
            minimised: false,
            restore: None,
            workspace: self.workspace,
            window: Window::new_wayland_window(surface),
            place: Place::Center,
            foreign,
            frame: Rectangle::default(),
            logged: Rectangle::default(),
            bar: None,
            sides: Default::default(),
        });
        self.layout();
    }
    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        eprintln!("kit-compositor: toplevel destroyed");
        if let Some(i) = self.windows.iter().position(|w| w.window.toplevel() == Some(&surface)) {
            let w = self.windows.remove(i);
            self.foreign.remove_toplevel(&w.foreign);
        }
        self.layout();
    }
    fn title_changed(&mut self, s: ToplevelSurface) { self.sync_foreign(&s); self.publish(); }
    fn app_id_changed(&mut self, s: ToplevelSurface) { self.sync_foreign(&s); self.publish(); }
    fn new_popup(&mut self, surface: PopupSurface, _: PositionerState) {
        self.unconstrain_popup(&surface);
        if let Err(e) = self.popups.track_popup(PopupKind::Xdg(surface)) {
            eprintln!("kit-compositor: failed to track popup: {e}");
        }
    }
    fn reposition_request(&mut self, surface: PopupSurface, positioner: PositionerState, token: u32) {
        surface.with_pending_state(|s| {
            s.geometry = positioner.get_geometry();
            s.positioner = positioner;
        });
        self.unconstrain_popup(&surface);
        surface.send_repositioned(token);
    }
    fn popup_destroyed(&mut self, _: PopupSurface) { eprintln!("kit-compositor: popup destroyed"); }
    fn grab(&mut self, surface: PopupSurface, seat: wl_seat::WlSeat, serial: Serial) {
        let Some(seat) = Seat::<Demo>::from_resource(&seat) else { return };
        let kind = PopupKind::Xdg(surface);
        let Ok(root) = find_popup_root_surface(&kind) else { return };
        eprintln!("kit-compositor: popup grab requested");
        let Ok(mut grab) = self.popups.grab_popup::<Demo>(root, kind, &seat, serial) else { return };
        if let Some(kb) = seat.get_keyboard() {
            if kb.is_grabbed() && !(kb.has_grab(serial) || kb.has_grab(grab.previous_serial().unwrap_or(serial))) {
                grab.ungrab(PopupUngrabStrategy::All);
                return;
            }
            kb.set_focus(self, grab.current_grab(), serial);
            kb.set_grab(self, PopupKeyboardGrab::new(&grab), serial);
        }
        if let Some(ptr) = seat.get_pointer() {
            if ptr.is_grabbed() && !(ptr.has_grab(serial) || ptr.has_grab(grab.previous_serial().unwrap_or_else(|| grab.serial()))) {
                grab.ungrab(PopupUngrabStrategy::All);
                return;
            }
            ptr.set_grab(self, PopupPointerGrab::new(&grab), serial, Focus::Keep);
        }
    }
    fn move_request(&mut self, _: ToplevelSurface, _: wl_seat::WlSeat, _: Serial) {}
    fn resize_request(&mut self, _: ToplevelSurface, _: wl_seat::WlSeat, _: Serial, _: xdg_toplevel::ResizeEdge) {}
}

impl XdgDecorationHandler for Demo {
    fn new_decoration(&mut self, t: ToplevelSurface) {
        t.with_pending_state(|s| s.decoration_mode = Some(DecoMode::ServerSide));
    }
    fn request_mode(&mut self, t: ToplevelSurface, _: DecoMode) { self.new_decoration(t); }
    fn unset_mode(&mut self, t: ToplevelSurface) { self.new_decoration(t); }
}

impl WlrLayerShellHandler for Demo {
    fn shell_state(&mut self) -> &mut WlrLayerShellState { &mut self.layer_state }
    fn new_layer_surface(&mut self, s: WlrLayerSurface, _: Option<WlOutput>, _: Layer, ns: String) {
        eprintln!("kit-compositor: layer surface mapped ns={ns}");
        layer_map_for_output(&self.output).map_layer(&LayerSurface::new(s, ns)).unwrap();
    }
    fn layer_destroyed(&mut self, s: WlrLayerSurface) {
        let mut map = layer_map_for_output(&self.output);
        let l = map.layers().find(|l| l.layer_surface() == &s).cloned();
        if let Some(l) = l { map.unmap_layer(&l); }
        drop(map);
        self.layout();
    }
}

impl ForeignToplevelListHandler for Demo {
    fn foreign_toplevel_list_state(&mut self) -> &mut ForeignToplevelListState { &mut self.foreign }
}

impl SessionLockHandler for Demo {
    fn lock_state(&mut self) -> &mut SessionLockManagerState { &mut self.lock_state }
    fn lock(&mut self, confirmation: SessionLocker) {
        eprintln!("kit-compositor: session locked");
        self.locked = true;
        confirmation.lock();
        self.focus_top();
    }
    fn unlock(&mut self) {
        eprintln!("kit-compositor: session unlocked");
        self.locked = false;
        self.lock_surfaces.clear();
        self.last_input = Instant::now();
        self.focus_top();
    }
    fn new_surface(&mut self, surface: LockSurface, _: WlOutput) {
        let size = self.screen();
        surface.with_pending_state(|s| s.size = Some((size.w as u32, size.h as u32).into()));
        surface.send_configure();
        self.lock_surfaces.push(surface);
        self.focus_top();
    }
}

impl IdleInhibitHandler for Demo {
    fn inhibit(&mut self, surface: WlSurface) {
        eprintln!("kit-compositor: idle inhibited");
        self.inhibitors.push(surface);
    }
    fn uninhibit(&mut self, surface: WlSurface) {
        self.inhibitors.retain(|s| *s != surface);
        self.last_input = Instant::now();
    }
}

impl DmabufHandler for Demo {
    fn dmabuf_state(&mut self) -> &mut DmabufState { &mut self.dmabuf }
    fn dmabuf_imported(&mut self, _: &DmabufGlobal, buffer: smithay::backend::allocator::dmabuf::Dmabuf, notifier: ImportNotifier) {
        let imported = self.drm.as_mut()
            .is_some_and(|d| smithay::backend::renderer::ImportDma::import_dmabuf(&mut d.renderer, &buffer, None).is_ok());
        if imported {
            let _ = notifier.successful::<Demo>();
        } else {
            notifier.failed();
        }
    }
}

impl SeatHandler for Demo {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;
    fn seat_state(&mut self) -> &mut SeatState<Self> { &mut self.seat_state }
    fn cursor_image(&mut self, _: &Seat<Self>, status: CursorImageStatus) {
        self.set_cursor(status);
    }
    fn focus_changed(&mut self, seat: &Seat<Self>, f: Option<&WlSurface>) {
        let client = f.and_then(|s| self.dh.get_client(s.id()).ok());
        set_data_device_focus(&self.dh, seat, client);
    }
}
impl SelectionHandler for Demo { type SelectionUserData = (); }
impl DataDeviceHandler for Demo {
    fn data_device_state(&mut self) -> &mut DataDeviceState { &mut self.data_device_state }
}
impl DndGrabHandler for Demo {}
impl WaylandDndGrabHandler for Demo {
    fn dnd_requested<S: Source>(&mut self, source: S, _: Option<WlSurface>, seat: Seat<Self>, serial: Serial, t: GrabType) {
        match (t, seat.get_pointer()) {
            (GrabType::Pointer, Some(p)) if p.grab_start_data().is_some() => {
                let g = DnDGrab::new_pointer(&self.dh, p.grab_start_data().unwrap(), source, seat);
                p.set_grab(self, g, serial, Focus::Keep);
            }
            _ => source.cancel(),
        }
    }
}
impl OutputHandler for Demo {}
impl ImageCaptureSourceHandler for Demo {}
impl OutputCaptureSourceHandler for Demo {
    fn output_capture_source_state(&mut self) -> &mut OutputCaptureSourceState { &mut self._output_source }
    fn output_source_created(&mut self, source: ImageCaptureSource, output: &Output) {
        source.user_data().insert_if_missing(|| output.downgrade());
    }
}
impl ImageCopyCaptureHandler for Demo {
    fn image_copy_capture_state(&mut self) -> &mut ImageCopyCaptureState { &mut self.copy_state }
    fn capture_constraints(&mut self, _: &ImageCaptureSource) -> Option<BufferConstraints> {
        use smithay::reexports::wayland_server::protocol::wl_shm::Format;
        let size = self.output.current_mode()?.size;
        Some(BufferConstraints {
            dma: None,
            size: (size.w, size.h).into(),
            shm: vec![Format::Argb8888, Format::Xrgb8888],
        })
    }
    fn new_session(&mut self, session: Session) { self.sessions.push(session); }
    // Frames are filled from the next redraw, while the framebuffer is bound.
    fn frame(&mut self, _: &SessionRef, frame: Frame) {
        self.captures.push(frame);
    }
}
impl smithay::wayland::pointer_constraints::PointerConstraintsHandler for Demo {}
delegate_dispatch2!(Demo);

#[derive(Default)]
struct ClientState { compositor: CompositorClientState }
impl ClientData for ClientState {
    fn initialized(&self, _: ClientId) {}
    fn disconnected(&self, _: ClientId, _: DisconnectReason) {}
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::from_default_env()).init();
    let mut event_loop: EventLoop<'static, Demo> = EventLoop::try_new()?;
    let display: Display<Demo> = Display::new()?;
    let dh = display.handle();

    let output = Output::new("winit".into(), PhysicalProperties {
        size: (0, 0).into(), subpixel: Subpixel::Unknown, make: "Kit".into(), model: "demo".into(), serial_number: "0".into(),
    });
    output.create_global::<Demo>(&dh);

    let mut seat_state = SeatState::new();
    let mut seat = seat_state.new_wl_seat(&dh, "kit-demo");
    seat.add_keyboard(Default::default(), 200, 25)?;
    seat.add_pointer();

    let source = ListeningSocketSource::new_auto()?;
    let socket = source.socket_name().to_os_string();
    let mut state = Demo {
        start: Instant::now(), socket: socket.clone(), dh: dh.clone(), signal: event_loop.get_signal(),
        output: output.clone(), popups: PopupManager::default(), windows: vec![], locked: false, lock_surfaces: vec![],
        compositor_state: CompositorState::new::<Demo>(&dh),
        xdg_shell_state: XdgShellState::new::<Demo>(&dh),
        deco_state: XdgDecorationState::new::<Demo>(&dh),
        layer_state: WlrLayerShellState::new::<Demo>(&dh),
        shm_state: ShmState::new::<Demo>(&dh, vec![]),
        _output_state: smithay::wayland::output::OutputManagerState::new_with_xdg_output::<Demo>(&dh),
        seat_state,
        data_device_state: DataDeviceState::new::<Demo>(&dh),
        foreign: ForeignToplevelListState::new::<Demo>(&dh),
        lock_state: SessionLockManagerState::new::<Demo, _>(&dh, |_| true),
        seat,
        _capture_source: ImageCaptureSourceState::new(),
        _output_source: OutputCaptureSourceState::new::<Demo>(&dh),
        copy_state: ImageCopyCaptureState::new::<Demo>(&dh),
        sessions: vec![],
        captures: vec![],
        pos: (0.0, 0.0).into(),
        cursor_seen: false,
        cursors: Default::default(),
        cursor: CursorImageStatus::default_named(),
        workspace: 0,
        next_id: 1,
        watchers: vec![],
        published: String::new(),
        palette: Default::default(),
        animate: true,
        leaving: None,
        theme_read: None,
        grab: None,
        snap: None,
        log_ptr: std::env::var_os("KIT_LOG_POINTER").is_some(),
        idle_limit: match std::env::var("KIT_IDLE_LOCK_SECS").ok().and_then(|v| v.parse().ok()) {
            Some(0) => None,
            secs => Some(Duration::from_secs(secs.unwrap_or(300))),
        },
        last_input: Instant::now(),
        inhibitors: vec![],
        locker: None,
        locker_started: Instant::now(),
        drm: None,
        dmabuf: DmabufState::new(),
    };
    let _ = (&state.deco_state, &state.socket, PopupKind::Xdg as fn(_) -> _);

    IdleInhibitManagerState::new::<Demo>(&dh);
    smithay::wayland::cursor_shape::CursorShapeManagerState::new::<Demo>(&dh);
    smithay::wayland::viewporter::ViewporterState::new::<Demo>(&dh);
    smithay::wayland::fractional_scale::FractionalScaleManagerState::new::<Demo>(&dh);
    let handle = event_loop.handle();
    // `kit lock` talks to us here. The folder is private to the user.
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        let path = std::path::Path::new(&dir).join(format!("kit-{}.sock", socket.to_string_lossy()));
        let _ = std::fs::remove_file(&path);
        let control = std::os::unix::net::UnixListener::bind(&path)?;
        control.set_nonblocking(true)?;
        handle.insert_source(Generic::new(control, Interest::READ, Mode::Level), |_, control, s| {
            while let Ok((stream, _)) = control.accept() {
                s.command(stream);
            }
            Ok(PostAction::Continue)
        })?;
    }
    handle.insert_source(Timer::immediate(), |_, _, s| {
        s.tick();
        TimeoutAction::ToDuration(Duration::from_millis(500))
    })?;
    handle.insert_source(source, |stream, _, s| {
        s.dh.insert_client(stream, Arc::new(ClientState::default())).unwrap();
    })?;
    handle.insert_source(Generic::new(display, Interest::READ, Mode::Level), |_, d, s| {
        // Safety: the display is never dropped while the loop runs.
        unsafe { d.get_mut().dispatch_clients(s).unwrap() };
        Ok(PostAction::Continue)
    })?;

    // With no desktop to open a window on, drive the screen directly.
    if std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_none() {
        drm::start(&mut event_loop, &mut state)?;
    } else {
        let (mut backend, winit_source) = winit::init::<GlesRenderer>()?;
        let mode = OutMode { size: backend.window_size(), refresh: 60_000 };
        output.change_current_state(Some(mode), Some(Transform::Flipped180), None, Some((0, 0).into()));
        output.set_preferred(mode);
        state.restore_scale(1.0);
        let mut tracker = OutputDamageTracker::from_output(&output);
        handle.insert_source(winit_source, move |event, _, s| match event {
            WinitEvent::Resized { size, .. } => {
                s.output.change_current_state(Some(OutMode { size, refresh: 60_000 }), None, None, None);
                s.layout();
            }
            WinitEvent::Input(InputEvent::PointerMotionAbsolute { event }) => {
                let sz = s.screen();
                s.pointer_motion((event.x_transformed(sz.w), event.y_transformed(sz.h)).into(), Event::time(&event));
            }
            WinitEvent::Input(InputEvent::PointerAxis { event }) => s.pointer_axis::<WinitInput>(event),
            WinitEvent::Input(InputEvent::PointerButton { event }) => {
                s.pointer_button(event.button_code(), event.state(), Event::time(&event));
            }
            WinitEvent::Input(InputEvent::Keyboard { event }) => {
                s.key(event.key_code(), event.state(), Event::time(&event));
            }
            WinitEvent::Redraw => {
                let size = backend.window_size();
                {
                    let (renderer, mut fb) = backend.bind().unwrap();
                    let els = s.elements(renderer);
                    // Age 0 repaints everything. Reusing old buffers can leave a frame with nothing to
                    // draw, and swapping it killed the compositor on lock under software EGL.
                    tracker.render_output(renderer, &mut fb, 0, &els, col(BACKGROUND)).unwrap();
                }
                backend.submit(Some(&[Rectangle::from_size(size)])).unwrap();
                if !s.captures.is_empty() {
                    // Re-render the scene into the bound back buffer (no swap) and read it back, so
                    // the read-back never interferes with the presented frame.
                    let (renderer, mut fb) = backend.bind().unwrap();
                    let els = s.elements(renderer);
                    let mut full = OutputDamageTracker::from_output(&s.output);
                    full.render_output(renderer, &mut fb, 0, &els, col(BACKGROUND)).unwrap();
                    for frame in std::mem::take(&mut s.captures) {
                        let region = Rectangle::<i32, smithay::utils::Buffer>::from_size((size.w, size.h).into());
                        let mapping = renderer.copy_framebuffer(&fb, region, Fourcc::Argb8888).ok();
                        let flipped = mapping.as_ref().is_some_and(|m| smithay::backend::renderer::TextureMapping::flipped(m));
                        let data = mapping.as_ref().and_then(|m| renderer.map_texture(m).ok());
                        let done = data.is_some_and(|d| {
                            smithay::wayland::shm::with_buffer_contents_mut(&frame.buffer(), |ptr, len, bd| {
                                let (w, h) = (bd.width.min(size.w), bd.height.min(size.h));
                                for y in 0..h {
                                    let sy = if flipped { size.h - 1 - y } else { y };
                                    let (src, dst) = ((sy * size.w * 4) as usize, (bd.offset + y * bd.stride) as usize);
                                    let n = (w * 4) as usize;
                                    if dst + n > len || src + n > d.len() { return false; }
                                    unsafe { std::ptr::copy_nonoverlapping(d.as_ptr().add(src), ptr.add(dst), n) };
                                }
                                true
                            }).unwrap_or(false)
                        });
                        if done {
                            eprintln!("kit-compositor: screencopy frame done");
                            frame.success(Transform::Normal, None, s.start.elapsed());
                        } else {
                            frame.fail(CaptureFailureReason::BufferConstraints);
                        }
                    }
                }
                s.popups.cleanup();
                s.send_frames();
                let _ = s.dh.flush_clients();
                backend.window().request_redraw();
            }
            WinitEvent::CloseRequested => s.signal.stop(),
            _ => {}
        })?;
    }

    unsafe { std::env::set_var("WAYLAND_DISPLAY", &socket) };
    eprintln!("kit-compositor: listening on {}", socket.to_string_lossy());
    // scripts/try hands us the shell to start now that the socket is live. Spawn, don't wait: it
    // must run beside the event loop, and it dies with the socket when the compositor stops.
    if let Some(shell) = std::env::var_os("KIT_SHELL") {
        if let Err(err) = Command::new(shell).spawn() {
            eprintln!("kit-compositor: failed to start shell: {err}");
        }
    }
    event_loop.run(None, &mut state, |_| {})?;
    Ok(())
}
