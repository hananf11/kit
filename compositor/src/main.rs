//! Proof-of-concept Kit compositor on Smithay (rev 8a27023), run nested via the winit backend.
//! Floats windows centred, Alt+Left/Right snap, Alt+Enter kitty, Alt+Q close, compositor-drawn dusk
//! title bars, wlr layer-shell, ext-foreign-toplevel-list and ext-session-lock.
mod control;
mod cursor;
mod devices;
mod drm;
mod handlers;
mod input;
mod layout;
mod lock;
mod motion;
mod palette;
mod privacy;
mod render;
mod scale;
mod snap;
mod window;

pub(crate) use handlers::ClientState;
pub(crate) use window::*;

use std::{
    ffi::OsString,
    process::{Child, Command},
    sync::Arc,
    time::{Duration, Instant},
};

use smithay::{
    backend::{
        allocator::Fourcc,
        input::{
            AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputEvent,
            KeyState, KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent,
        },
        renderer::{
            ExportMem, ImportAll, ImportMem,
            damage::OutputDamageTracker,
            element::{
                AsRenderElements, Kind,
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
                solid::{SolidColorBuffer, SolidColorRenderElement},
                surface::{WaylandSurfaceRenderElement, render_elements_from_surface_tree},
                utils::RescaleRenderElement,
            },
            gles::GlesRenderer,
            utils::on_commit_buffer_handler,
        },
        winit::{self, WinitEvent, WinitInput},
    },
    delegate_dispatch2,
    desktop::{
        LayerSurface, PopupKeyboardGrab, PopupKind, PopupManager, PopupPointerGrab,
        PopupUngrabStrategy, Window, WindowSurfaceType, find_popup_root_surface,
        get_popup_toplevel_coords, layer_map_for_output, utils::send_frames_surface_tree,
    },
    input::{
        Seat, SeatHandler, SeatState,
        dnd::{DnDGrab, DndGrabHandler, GrabType, Source},
        keyboard::{FilterResult, keysyms},
        pointer::{AxisFrame, ButtonEvent, CursorImageStatus, Focus, MotionEvent},
    },
    output::{Mode as OutMode, Output, PhysicalProperties, Subpixel},
    reexports::{
        calloop::{
            EventLoop, Interest, LoopSignal, Mode, PostAction,
            generic::Generic,
            timer::{TimeoutAction, Timer},
        },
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
        compositor::{
            CompositorClientState, CompositorHandler, CompositorState, get_parent,
            is_sync_subsurface, with_states,
        },
        dmabuf::{DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier},
        foreign_toplevel_list::{
            ForeignToplevelHandle, ForeignToplevelListHandler, ForeignToplevelListState,
        },
        idle_inhibit::{IdleInhibitHandler, IdleInhibitManagerState},
        image_capture_source::{
            ImageCaptureSource, ImageCaptureSourceHandler, ImageCaptureSourceState,
            OutputCaptureSourceHandler, OutputCaptureSourceState,
        },
        image_copy_capture::{
            BufferConstraints, CaptureFailureReason, Frame, ImageCopyCaptureHandler,
            ImageCopyCaptureState, Session, SessionRef,
        },
        output::OutputHandler,
        selection::{
            SelectionHandler,
            data_device::{
                DataDeviceHandler, DataDeviceState, WaylandDndGrabHandler, set_data_device_focus,
            },
        },
        session_lock::{LockSurface, SessionLockHandler, SessionLockManagerState, SessionLocker},
        shell::{
            wlr_layer::{
                KeyboardInteractivity, Layer, LayerSurface as WlrLayerSurface, LayerSurfaceData,
                WlrLayerShellHandler, WlrLayerShellState,
            },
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

pub(crate) struct Demo {
    pub(crate) start: Instant,
    pub(crate) socket: OsString,
    pub(crate) dh: DisplayHandle,
    pub(crate) signal: LoopSignal,
    pub(crate) output: Output,
    pub(crate) popups: PopupManager,
    pub(crate) windows: Vec<Win>, // bottom to top; the last one is focused
    pub(crate) workspace: usize,
    pub(crate) next_id: u32,
    pub(crate) watchers: Vec<std::os::unix::net::UnixStream>,
    published: String,
    pub(crate) palette: palette::Palette,
    pub(crate) animate: bool,
    /// The workspace sliding off screen: which, since when and how far.
    pub(crate) leaving: Option<(usize, Instant, f64)>,
    pub(crate) theme_read: Option<std::time::SystemTime>,
    pub(crate) locked: bool,
    pub(crate) lock_surfaces: Vec<LockSurface>,
    pub(crate) compositor_state: CompositorState,
    pub(crate) xdg_shell_state: XdgShellState,
    pub(crate) deco_state: XdgDecorationState,
    pub(crate) layer_state: WlrLayerShellState,
    pub(crate) shm_state: ShmState,
    pub(crate) _output_state: smithay::wayland::output::OutputManagerState,
    pub(crate) seat_state: SeatState<Demo>,
    pub(crate) data_device_state: DataDeviceState,
    pub(crate) foreign: ForeignToplevelListState,
    pub(crate) lock_state: SessionLockManagerState,
    pub(crate) seat: Seat<Demo>,
    pub(crate) _capture_source: ImageCaptureSourceState,
    pub(crate) _output_source: OutputCaptureSourceState,
    pub(crate) copy_state: ImageCopyCaptureState,
    pub(crate) sessions: Vec<Session>,
    pub(crate) captures: Vec<Frame>,
    pub(crate) pos: Point<f64, Logical>,
    pub(crate) cursor_seen: bool,
    pub(crate) cursors: cursor::Cursors,
    pub(crate) cursor: CursorImageStatus,
    /// The half of the screen a dragged window would take.
    pub(crate) snap: Option<(
        Place,
        smithay::backend::renderer::element::solid::SolidColorBuffer,
    )>,
    pub(crate) grab: Option<Grab>,
    pub(crate) log_ptr: bool,
    pub(crate) input: devices::Input,
    pub(crate) privacy: privacy::Privacy,
    /// Mice and touchpads of a real session, so a changed setting reaches them.
    pub(crate) pointers: Vec<smithay::reexports::input::Device>,
    /// Lock after this long without input; `None` turns auto-lock off.
    pub(crate) idle_limit: Option<Duration>,
    pub(crate) last_input: Instant,
    /// Surfaces asking to stay awake, such as a playing video.
    pub(crate) inhibitors: Vec<WlSurface>,
    pub(crate) locker: Option<Child>,
    pub(crate) locker_started: Instant,
    pub(crate) drm: Option<drm::Drm>,
    pub(crate) dmabuf: DmabufState,
}

impl Demo {}

// ---- protocol handlers ----

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let mut event_loop: EventLoop<'static, Demo> = EventLoop::try_new()?;
    let display: Display<Demo> = Display::new()?;
    let dh = display.handle();

    let output = Output::new(
        "winit".into(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "Kit".into(),
            model: "demo".into(),
            serial_number: "0".into(),
        },
    );
    output.create_global::<Demo>(&dh);

    let mut seat_state = SeatState::new();
    let mut seat = seat_state.new_wl_seat(&dh, "kit-demo");
    seat.add_keyboard(Default::default(), 200, 25)?;
    seat.add_pointer();

    let source = ListeningSocketSource::new_auto()?;
    let socket = source.socket_name().to_os_string();
    let mut state = Demo {
        start: Instant::now(),
        socket: socket.clone(),
        dh: dh.clone(),
        signal: event_loop.get_signal(),
        output: output.clone(),
        popups: PopupManager::default(),
        windows: vec![],
        locked: false,
        lock_surfaces: vec![],
        compositor_state: CompositorState::new::<Demo>(&dh),
        xdg_shell_state: XdgShellState::new::<Demo>(&dh),
        deco_state: XdgDecorationState::new::<Demo>(&dh),
        layer_state: WlrLayerShellState::new::<Demo>(&dh),
        shm_state: ShmState::new::<Demo>(&dh, vec![]),
        _output_state: smithay::wayland::output::OutputManagerState::new_with_xdg_output::<Demo>(
            &dh,
        ),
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
        input: Default::default(),
        privacy: privacy::Privacy::watch(),
        pointers: Vec::new(),
        idle_limit: match std::env::var("KIT_IDLE_LOCK_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
        {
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
    let _ = (
        &state.deco_state,
        &state.socket,
        PopupKind::Xdg as fn(_) -> _,
    );

    IdleInhibitManagerState::new::<Demo>(&dh);
    smithay::wayland::cursor_shape::CursorShapeManagerState::new::<Demo>(&dh);
    smithay::wayland::viewporter::ViewporterState::new::<Demo>(&dh);
    smithay::wayland::fractional_scale::FractionalScaleManagerState::new::<Demo>(&dh);
    let handle = event_loop.handle();
    // `kit lock` talks to us here. The folder is private to the user.
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        let path =
            std::path::Path::new(&dir).join(format!("kit-{}.sock", socket.to_string_lossy()));
        let _ = std::fs::remove_file(&path);
        let control = std::os::unix::net::UnixListener::bind(&path)?;
        control.set_nonblocking(true)?;
        handle.insert_source(
            Generic::new(control, Interest::READ, Mode::Level),
            |_, control, s| {
                while let Ok((stream, _)) = control.accept() {
                    s.command(stream);
                }
                Ok(PostAction::Continue)
            },
        )?;
    }
    handle.insert_source(Timer::immediate(), |_, _, s| {
        s.tick();
        TimeoutAction::ToDuration(Duration::from_millis(500))
    })?;
    handle.insert_source(source, |stream, _, s| {
        if let Err(err) = s.dh.insert_client(stream, Arc::new(ClientState::default())) {
            eprintln!("kit-compositor: could not accept a client: {err}");
        }
    })?;
    handle.insert_source(
        Generic::new(display, Interest::READ, Mode::Level),
        |_, d, s| {
            // Safety: the display is never dropped while the loop runs.
            if let Err(err) = unsafe { d.get_mut().dispatch_clients(s) } {
                eprintln!("kit-compositor: could not handle a client's requests: {err}");
            }
            Ok(PostAction::Continue)
        },
    )?;

    // With no desktop to open a window on, drive the screen directly.
    if std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_none() {
        drm::start(&mut event_loop, &mut state)?;
    } else {
        let (mut backend, winit_source) = winit::init::<GlesRenderer>()?;
        let mode = OutMode {
            size: backend.window_size(),
            refresh: 60_000,
        };
        output.change_current_state(
            Some(mode),
            Some(Transform::Flipped180),
            None,
            Some((0, 0).into()),
        );
        output.set_preferred(mode);
        state.restore_scale(1.0);
        state.restore_input();
        let mut tracker = OutputDamageTracker::from_output(&output);
        handle.insert_source(winit_source, move |event, _, s| match event {
            WinitEvent::Resized { size, .. } => {
                s.output.change_current_state(
                    Some(OutMode {
                        size,
                        refresh: 60_000,
                    }),
                    None,
                    None,
                    None,
                );
                s.layout();
            }
            WinitEvent::Input(InputEvent::PointerMotionAbsolute { event }) => {
                let sz = s.screen();
                s.pointer_motion(
                    (event.x_transformed(sz.w), event.y_transformed(sz.h)).into(),
                    Event::time(&event),
                );
            }
            WinitEvent::Input(InputEvent::PointerAxis { event }) => {
                s.pointer_axis::<WinitInput>(event)
            }
            WinitEvent::Input(InputEvent::PointerButton { event }) => {
                s.pointer_button(event.button_code(), event.state(), Event::time(&event));
            }
            WinitEvent::Input(InputEvent::Keyboard { event }) => {
                s.key(event.key_code(), event.state(), Event::time(&event));
            }
            WinitEvent::Redraw => {
                let size = backend.window_size();
                // A frame that fails is logged and skipped. The next redraw is still asked for.
                match backend.bind() {
                    Ok((renderer, mut fb)) => {
                        let els = s.elements(renderer);
                        // Age 0 repaints everything. Reusing old buffers can leave a frame with
                        // nothing to draw, and swapping it killed the compositor on lock under
                        // software EGL.
                        if let Err(err) =
                            tracker.render_output(renderer, &mut fb, 0, &els, col(BACKGROUND))
                        {
                            eprintln!("kit-compositor: drawing a frame: {err}");
                        }
                    }
                    Err(err) => eprintln!("kit-compositor: preparing a frame: {err}"),
                }
                if let Err(err) = backend.submit(Some(&[Rectangle::from_size(size)])) {
                    eprintln!("kit-compositor: showing a frame: {err}");
                }
                if !s.captures.is_empty() {
                    // Re-render the scene into the bound back buffer (no swap) and read it back, so
                    // the read-back never interferes with the presented frame.
                    match backend.bind() {
                        Ok((renderer, mut fb)) => {
                            let els = s.elements(renderer);
                            let mut full = OutputDamageTracker::from_output(&s.output);
                            if let Err(err) =
                                full.render_output(renderer, &mut fb, 0, &els, col(BACKGROUND))
                            {
                                eprintln!("kit-compositor: drawing a screenshot: {err}");
                            }
                            for frame in std::mem::take(&mut s.captures) {
                                let region = Rectangle::<i32, smithay::utils::Buffer>::from_size(
                                    (size.w, size.h).into(),
                                );
                                let mapping = renderer
                                    .copy_framebuffer(&fb, region, Fourcc::Argb8888)
                                    .ok();
                                let flipped = mapping.as_ref().is_some_and(|m| {
                                    smithay::backend::renderer::TextureMapping::flipped(m)
                                });
                                let data =
                                    mapping.as_ref().and_then(|m| renderer.map_texture(m).ok());
                                let done = data.is_some_and(|d| {
                                    smithay::wayland::shm::with_buffer_contents_mut(
                                        &frame.buffer(),
                                        |ptr, len, bd| {
                                            let (w, h) =
                                                (bd.width.min(size.w), bd.height.min(size.h));
                                            for y in 0..h {
                                                let sy = if flipped { size.h - 1 - y } else { y };
                                                let (src, dst) = (
                                                    (sy * size.w * 4) as usize,
                                                    (bd.offset + y * bd.stride) as usize,
                                                );
                                                let n = (w * 4) as usize;
                                                if dst + n > len || src + n > d.len() {
                                                    return false;
                                                }
                                                unsafe {
                                                    std::ptr::copy_nonoverlapping(
                                                        d.as_ptr().add(src),
                                                        ptr.add(dst),
                                                        n,
                                                    )
                                                };
                                            }
                                            true
                                        },
                                    )
                                    .unwrap_or(false)
                                });
                                if done {
                                    eprintln!("kit-compositor: screencopy frame done");
                                    frame.success(Transform::Normal, None, s.start.elapsed());
                                } else {
                                    frame.fail(CaptureFailureReason::BufferConstraints);
                                }
                            }
                        }
                        Err(err) => {
                            eprintln!("kit-compositor: preparing a screenshot: {err}");
                            for frame in std::mem::take(&mut s.captures) {
                                frame.fail(CaptureFailureReason::Unknown);
                            }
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
    if let Some(shell) = std::env::var_os("KIT_SHELL")
        && let Err(err) = Command::new(shell).spawn()
    {
        eprintln!("kit-compositor: failed to start shell: {err}");
    }
    event_loop.run(None, &mut state, |_| {})?;
    Ok(())
}
