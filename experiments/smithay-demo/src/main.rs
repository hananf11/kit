//! Proof-of-concept Kit compositor on Smithay (rev 8a27023), run nested via the winit backend.
//! Floats windows centred, Alt+Left/Right snap, Alt+Enter kitty, Alt+Q close, compositor-drawn dusk
//! title bars, wlr layer-shell, ext-foreign-toplevel-list and ext-session-lock.
use std::{ffi::OsString, process::Command, sync::Arc, time::Instant};

use smithay::{
    backend::{
        input::{Event, InputEvent, KeyState, KeyboardKeyEvent},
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
        winit::{self, WinitEvent},
        allocator::Fourcc,
    },
    delegate_dispatch2,
    desktop::{
        LayerSurface, PopupKind, Window, layer_map_for_output,
        utils::send_frames_surface_tree,
    },
    input::{
        Seat, SeatHandler, SeatState,
        dnd::{DnDGrab, DndGrabHandler, GrabType, Source},
        keyboard::{FilterResult, keysyms},
        pointer::{CursorImageStatus, Focus},
    },
    output::{Mode as OutMode, Output, PhysicalProperties, Subpixel},
    reexports::{
        calloop::{EventLoop, Interest, LoopSignal, Mode, PostAction, generic::Generic},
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
        compositor::{CompositorClientState, CompositorHandler, CompositorState, get_parent, is_sync_subsurface, with_states},
        image_capture_source::{
            ImageCaptureSource, ImageCaptureSourceHandler, ImageCaptureSourceState,
            OutputCaptureSourceHandler, OutputCaptureSourceState,
        },
        image_copy_capture::{
            BufferConstraints, CaptureFailureReason, Frame, ImageCopyCaptureHandler, ImageCopyCaptureState, Session,
            SessionRef,
        },
        foreign_toplevel_list::{ForeignToplevelHandle, ForeignToplevelListHandler, ForeignToplevelListState},
        output::OutputHandler,
        selection::{
            SelectionHandler,
            data_device::{DataDeviceHandler, DataDeviceState, WaylandDndGrabHandler, set_data_device_focus},
        },
        session_lock::{LockSurface, SessionLockHandler, SessionLockManagerState, SessionLocker},
        shell::{
            wlr_layer::{Layer, LayerSurface as WlrLayerSurface, LayerSurfaceData, WlrLayerShellHandler, WlrLayerShellState},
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
const SURFACE: u32 = 0x35303f;
const MUTED: u32 = 0xb8aec2;
const ACCENT: u32 = 0xf6b76b;
const TITLE: i32 = 28;
const BORDER: i32 = 2;
const RADIUS: i32 = 12;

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
enum Place { Center, Left, Right }

#[derive(Clone, Copy)]
enum Action { SnapLeft, SnapRight, Spawn, Close }

struct Win {
    window: Window,
    place: Place,
    foreign: ForeignToplevelHandle,
    frame: Rectangle<i32, Logical>,
    bar: Option<(MemoryRenderBuffer, (i32, bool))>,
    sides: [SolidColorBuffer; 3],
}

struct Demo {
    start: Instant,
    socket: OsString,
    dh: DisplayHandle,
    signal: LoopSignal,
    output: Output,
    windows: Vec<Win>, // bottom to top; the last one is focused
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
}

impl Demo {
    fn zone(&self) -> Rectangle<i32, Logical> {
        let mut map = layer_map_for_output(&self.output);
        map.arrange();
        map.non_exclusive_zone()
    }

    /// Computes every window's frame from its placement, tells clients their size and focus.
    fn layout(&mut self) {
        let z = self.zone();
        let top = self.windows.len().wrapping_sub(1);
        for (i, w) in self.windows.iter_mut().enumerate() {
            let (fx, fy, fw, fh) = match w.place {
                Place::Center => {
                    let (fw, fh) = (z.size.w * 55 / 100, z.size.h * 65 / 100);
                    (z.loc.x + (z.size.w - fw) / 2, z.loc.y + (z.size.h - fh) / 2, fw, fh)
                }
                Place::Left => (z.loc.x, z.loc.y, z.size.w / 2, z.size.h),
                Place::Right => (z.loc.x + z.size.w / 2, z.loc.y, z.size.w - z.size.w / 2, z.size.h),
            };
            let moved = w.frame != Rectangle::new((fx, fy).into(), (fw, fh).into());
            w.frame = Rectangle::new((fx, fy).into(), (fw, fh).into());
            if moved { eprintln!("smithay-demo: window at {fx},{fy} size {fw}x{fh}"); }
            let size = (fw - 2 * BORDER, fh - TITLE - BORDER);
            let top_level = w.window.toplevel().unwrap();
            top_level.with_pending_state(|s| {
                s.size = Some(size.into());
                s.decoration_mode = Some(DecoMode::ServerSide);
            });
            w.window.set_activated(i == top);
            if top_level.is_initial_configure_sent() {
                top_level.send_pending_configure();
            }
        }
        self.focus_top();
    }

    fn focus_top(&mut self) {
        let surface = if self.locked {
            self.lock_surfaces.last().map(|l| l.wl_surface().clone())
        } else {
            self.windows.last().map(|w| w.window.toplevel().unwrap().wl_surface().clone())
        };
        let kb = self.seat.get_keyboard().unwrap();
        kb.set_focus(self, surface, SERIAL_COUNTER.next_serial());
    }

    fn act(&mut self, a: Action) {
        eprintln!("smithay-demo: action {}", match a {
            Action::SnapLeft => "snap-left", Action::SnapRight => "snap-right",
            Action::Spawn => "spawn", Action::Close => "close",
        });
        match (a, self.windows.last_mut()) {
            (Action::Spawn, _) => {
                Command::new("kitty").env_remove("DISPLAY").spawn().ok();
            }
            (Action::SnapLeft, Some(w)) => w.place = Place::Left,
            (Action::SnapRight, Some(w)) => w.place = Place::Right,
            (Action::Close, Some(w)) => w.window.toplevel().unwrap().send_close(),
            _ => {}
        }
        self.layout();
    }

    fn title_bar(&mut self, i: usize) -> MemoryRenderBuffer {
        let focused = i + 1 == self.windows.len();
        let w = &mut self.windows[i];
        let key = (w.frame.size.w, focused);
        if let Some((b, k)) = &w.bar {
            if *k == key { return b.clone(); }
        }
        let (width, height) = (key.0, TITLE);
        let border = col(if focused { ACCENT } else { SURFACE });
        let fill = col(SURFACE);
        let dot = col(MUTED);
        let mut px = vec![0u8; (width * height * 4) as usize];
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
        for y in 0..height {
            for x in 0..width {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let outer = cover(fx, fy, 0.0);
                let inner = cover(fx, fy, BORDER as f32);
                let mut c = [0.0f32; 3];
                for k in 0..3 { c[k] = border[k] * (outer - inner) + fill[k] * inner; }
                // Three muted dots as the window-control placeholder (no font rendering in the demo).
                let dd = (0..3)
                    .map(|n| ((fx - (width - 20 - 16 * n) as f32).powi(2) + (fy - TITLE as f32 / 2.0).powi(2)).sqrt())
                    .fold(f32::MAX, f32::min);
                let dm = (4.5 - dd).clamp(0.0, 1.0);
                for k in 0..3 { c[k] = c[k] * (1.0 - dm * inner) + dot[k] * dm * inner; }
                let a = outer;
                let o = ((y * width + x) * 4) as usize;
                // Argb8888 little-endian, premultiplied: B G R A.
                px[o] = (c[2] * 255.0) as u8;
                px[o + 1] = (c[1] * 255.0) as u8;
                px[o + 2] = (c[0] * 255.0) as u8;
                px[o + 3] = (a * 255.0) as u8;
            }
        }
        let buf = MemoryRenderBuffer::from_slice(
            &px, smithay::backend::allocator::Fourcc::Argb8888, (width, height), 1, Transform::Normal, None,
        );
        w.bar = Some((buf.clone(), key));
        buf
    }

    fn elements(&mut self, r: &mut GlesRenderer) -> Vec<Elem<GlesRenderer>> {
        let mut out: Vec<Elem<GlesRenderer>> = Vec::new();
        let one = Scale::from(1.0);
        if self.locked {
            for l in &self.lock_surfaces {
                out.extend(render_elements_from_surface_tree(r, l.wl_surface(), (0, 0), 1.0, 1.0, Kind::Unspecified));
            }
            return out;
        }
        let layers = |out: &mut Vec<Elem<GlesRenderer>>, r: &mut GlesRenderer, wanted: &[Layer], output: &Output| {
            let map = layer_map_for_output(output);
            for &layer in wanted {
                for l in map.layers_on(layer).rev() {
                    let loc = map.layer_geometry(l).unwrap().loc;
                    out.extend(l.render_elements::<Elem<GlesRenderer>>(r, loc.to_physical_precise_round(1.0), one, 1.0));
                }
            }
        };
        layers(&mut out, r, &[Layer::Overlay, Layer::Top], &self.output);
        for i in (0..self.windows.len()).rev() {
            let bar = self.title_bar(i);
            let focused = i + 1 == self.windows.len();
            let w = &mut self.windows[i];
            let f = w.frame;
            let cloc: Point<i32, Logical> = (f.loc.x + BORDER, f.loc.y + TITLE).into();
            let origin: Point<i32, Logical> = cloc - w.window.geometry().loc;
            out.extend(w.window.render_elements::<Elem<GlesRenderer>>(r, origin.to_physical_precise_round(1.0), one, 1.0));
            let bc = if focused { ACCENT } else { SURFACE };
            let (ch, cw) = (f.size.h - TITLE, f.size.w);
            let sides = [
                ((BORDER, ch), (f.loc.x, f.loc.y + TITLE)),
                ((BORDER, ch), (f.loc.x + cw - BORDER, f.loc.y + TITLE)),
                ((cw, BORDER), (f.loc.x, f.loc.y + f.size.h - BORDER)),
            ];
            for (k, (size, pos)) in sides.into_iter().enumerate() {
                w.sides[k].update(size, col(bc));
                let p: Point<i32, Physical> = Point::from(pos);
                out.push(Elem::Solid(SolidColorRenderElement::from_buffer(&w.sides[k], p, one, 1.0, Kind::Unspecified)));
            }
            let p: Point<f64, Physical> = (f.loc.x as f64, f.loc.y as f64).into();
            if let Ok(e) = MemoryRenderBufferRenderElement::from_buffer(r, p, &bar, None, None, None, Kind::Unspecified) {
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
        let kb = self.seat.get_keyboard().unwrap();
        let act = kb.input::<Action, _>(self, code, state, SERIAL_COUNTER.next_serial(), time, |_, mods, h| {
            if state != KeyState::Pressed || !mods.alt { return FilterResult::Forward; }
            match h.modified_sym().raw() {
                keysyms::KEY_Left => FilterResult::Intercept(Action::SnapLeft),
                keysyms::KEY_Right => FilterResult::Intercept(Action::SnapRight),
                keysyms::KEY_Return => FilterResult::Intercept(Action::Spawn),
                keysyms::KEY_q => FilterResult::Intercept(Action::Close),
                _ => FilterResult::Forward,
            }
        });
        if let (Some(a), false) = (act, self.locked) { self.act(a); }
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
        if !is_sync_subsurface(surface) {
            let mut root = surface.clone();
            while let Some(p) = get_parent(&root) { root = p; }
            if let Some(w) = self.windows.iter().find(|w| w.window.toplevel().unwrap().wl_surface() == &root) {
                w.window.on_commit();
                if !w.window.toplevel().unwrap().is_initial_configure_sent() {
                    w.window.toplevel().unwrap().send_configure();
                }
            }
        }
        if let Some(l) = self.lock_surfaces.iter().find(|l| l.wl_surface() == surface) { let _ = l; }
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
        self.windows.push(Win {
            window: Window::new_wayland_window(surface),
            place: Place::Center,
            foreign,
            frame: Rectangle::default(),
            bar: None,
            sides: Default::default(),
        });
        self.layout();
    }
    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        eprintln!("smithay-demo: toplevel destroyed");
        if let Some(i) = self.windows.iter().position(|w| w.window.toplevel() == Some(&surface)) {
            let w = self.windows.remove(i);
            self.foreign.remove_toplevel(&w.foreign);
        }
        self.layout();
    }
    fn title_changed(&mut self, s: ToplevelSurface) { self.sync_foreign(&s); }
    fn app_id_changed(&mut self, s: ToplevelSurface) { self.sync_foreign(&s); }
    fn new_popup(&mut self, _: PopupSurface, _: PositionerState) {} // popups unsupported in the demo
    fn grab(&mut self, _: PopupSurface, _: wl_seat::WlSeat, _: Serial) {}
    fn reposition_request(&mut self, _: PopupSurface, _: PositionerState, _: u32) {}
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
        eprintln!("smithay-demo: session locked");
        self.locked = true;
        confirmation.lock();
        self.focus_top();
    }
    fn unlock(&mut self) {
        eprintln!("smithay-demo: session unlocked");
        self.locked = false;
        self.lock_surfaces.clear();
        self.focus_top();
    }
    fn new_surface(&mut self, surface: LockSurface, _: WlOutput) {
        let size = self.output.current_mode().unwrap().size;
        surface.with_pending_state(|s| s.size = Some((size.w as u32, size.h as u32).into()));
        surface.send_configure();
        self.lock_surfaces.push(surface);
        self.focus_top();
    }
}

impl SeatHandler for Demo {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;
    fn seat_state(&mut self) -> &mut SeatState<Self> { &mut self.seat_state }
    fn cursor_image(&mut self, _: &Seat<Self>, _: CursorImageStatus) {}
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
            size: (size.w, size.h).into(),
            shm: vec![Format::Argb8888, Format::Xrgb8888],
        })
    }
    fn new_session(&mut self, session: Session) { self.sessions.push(session); }
    // Frames are filled from the next redraw, while the framebuffer is bound.
    fn frame(&mut self, _: &SessionRef, frame: Frame) { self.captures.push(frame); }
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
    let mut event_loop: EventLoop<Demo> = EventLoop::try_new()?;
    let display: Display<Demo> = Display::new()?;
    let dh = display.handle();

    let (mut backend, winit_source) = winit::init::<GlesRenderer>()?;
    let mode = OutMode { size: backend.window_size(), refresh: 60_000 };
    let output = Output::new("winit".into(), PhysicalProperties {
        size: (0, 0).into(), subpixel: Subpixel::Unknown, make: "Kit".into(), model: "demo".into(), serial_number: "0".into(),
    });
    output.create_global::<Demo>(&dh);
    output.change_current_state(Some(mode), Some(Transform::Flipped180), None, Some((0, 0).into()));
    output.set_preferred(mode);

    let mut seat_state = SeatState::new();
    let mut seat = seat_state.new_wl_seat(&dh, "kit-demo");
    seat.add_keyboard(Default::default(), 200, 25)?;

    let source = ListeningSocketSource::new_auto()?;
    let socket = source.socket_name().to_os_string();
    let mut state = Demo {
        start: Instant::now(), socket: socket.clone(), dh: dh.clone(), signal: event_loop.get_signal(),
        output: output.clone(), windows: vec![], locked: false, lock_surfaces: vec![],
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
    };
    let _ = (&state.deco_state, &state.socket, PopupKind::Xdg as fn(_) -> _);

    let handle = event_loop.handle();
    handle.insert_source(source, |stream, _, s| {
        s.dh.insert_client(stream, Arc::new(ClientState::default())).unwrap();
    })?;
    handle.insert_source(Generic::new(display, Interest::READ, Mode::Level), |_, d, s| {
        // Safety: the display is never dropped while the loop runs.
        unsafe { d.get_mut().dispatch_clients(s).unwrap() };
        Ok(PostAction::Continue)
    })?;

    let mut tracker = OutputDamageTracker::from_output(&output);
    handle.insert_source(winit_source, move |event, _, s| match event {
        WinitEvent::Resized { size, .. } => {
            s.output.change_current_state(Some(OutMode { size, refresh: 60_000 }), None, None, None);
            s.layout();
        }
        WinitEvent::Input(InputEvent::Keyboard { event }) => {
            s.key(event.key_code(), event.state(), Event::time(&event));
        }
        WinitEvent::Redraw => {
            let size = backend.window_size();
            let age = backend.buffer_age().unwrap_or(0);
            {
                let (renderer, mut fb) = backend.bind().unwrap();
                let els = s.elements(renderer);
                tracker.render_output(renderer, &mut fb, age, &els, col(BACKGROUND)).unwrap();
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
                        eprintln!("smithay-demo: screencopy frame done");
                        frame.success(Transform::Normal, None, s.start.elapsed());
                    } else {
                        frame.fail(CaptureFailureReason::BufferConstraints);
                    }
                }
            }
            s.send_frames();
            let _ = s.dh.flush_clients();
            backend.window().request_redraw();
        }
        WinitEvent::CloseRequested => s.signal.stop(),
        _ => {}
    })?;

    unsafe { std::env::set_var("WAYLAND_DISPLAY", &socket) };
    eprintln!("smithay-demo: listening on {}", socket.to_string_lossy());
    event_loop.run(None, &mut state, |_| {})?;
    Ok(())
}
