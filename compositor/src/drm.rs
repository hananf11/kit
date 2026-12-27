//! Drives a real screen: DRM/KMS for output, libinput for input, libseat for access to both.
//! One screen on one GPU, at scale 1, with no hotplug.
use std::time::Duration;

use smithay::{
    backend::{
        allocator::{
            Fourcc,
            gbm::{GbmAllocator, GbmBufferFlags, GbmDevice},
        },
        drm::{
            DrmDevice, DrmDeviceFd, DrmEvent,
            compositor::{FrameFlags, PrimaryPlaneElement},
            exporter::gbm::GbmFramebufferExporter,
            output::{DrmOutput, DrmOutputManager, DrmOutputRenderElements},
        },
        egl::{EGLContext, EGLDisplay},
        input::{Event, InputEvent, KeyboardKeyEvent, PointerButtonEvent, PointerMotionEvent},
        libinput::{LibinputInputBackend, LibinputSessionInterface},
        renderer::gles::GlesRenderer,
        session::{Event as SessionEvent, Session, libseat::LibSeatSession},
        udev::primary_gpu,
    },
    output::Mode as OutMode,
    reexports::{
        calloop::{
            EventLoop,
            timer::{TimeoutAction, Timer},
        },
        drm::control::{Device as _, ModeTypeFlags, connector},
        input::Libinput,
        rustix::fs::OFlags,
    },
    utils::{DeviceFd, Transform},
    wayland::dmabuf::DmabufState,
};

use crate::{BACKGROUND, Demo, Elem, col};

type Screen =
    DrmOutput<GbmAllocator<DrmDeviceFd>, GbmFramebufferExporter<DrmDeviceFd>, (), DrmDeviceFd>;
type Manager = DrmOutputManager<
    GbmAllocator<DrmDeviceFd>,
    GbmFramebufferExporter<DrmDeviceFd>,
    (),
    DrmDeviceFd,
>;

pub struct Drm {
    pub renderer: GlesRenderer,
    session: LibSeatSession,
    manager: Manager,
    screen: Screen,
    /// A frame is queued and its page flip has not happened yet.
    flipping: bool,
    active: bool,
}

impl Drm {
    pub fn switch_vt(&mut self, vt: i32) {
        if let Err(err) = self.session.change_vt(vt) {
            eprintln!("kit: cannot switch to console {vt}: {err}");
        }
    }
}

pub fn start(
    event_loop: &mut EventLoop<'static, Demo>,
    state: &mut Demo,
) -> Result<(), Box<dyn std::error::Error>> {
    let handle = event_loop.handle();
    let (mut session, notifier) = LibSeatSession::new()?;
    let seat = session.seat();
    let path = match std::env::var_os("KIT_DRM_DEVICE") {
        Some(path) => path.into(),
        None => primary_gpu(&seat)?.ok_or("no graphics device")?,
    };
    eprintln!("kit: using {}", path.display());
    let fd = session.open(
        &path,
        OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK,
    )?;
    let fd = DrmDeviceFd::new(DeviceFd::from(fd));
    let (device, drm_events) = DrmDevice::new(fd.clone(), true)?;
    let gbm = GbmDevice::new(fd.clone())?;

    // Safety: the GBM device outlives the display, both live as long as the compositor.
    let egl = unsafe { EGLDisplay::new(gbm.clone())? };
    let mut renderer = unsafe { GlesRenderer::new(EGLContext::new(&egl)?)? };

    // The first connected screen, its preferred mode, and a CRTC that can drive it.
    let resources = device.resource_handles()?;
    let (connector, crtc) = resources
        .connectors()
        .iter()
        .filter_map(|&handle| device.get_connector(handle, true).ok())
        .filter(|c| c.state() == connector::State::Connected && !c.modes().is_empty())
        .find_map(|c| {
            let crtc = c
                .encoders()
                .iter()
                .filter_map(|&e| device.get_encoder(e).ok())
                .find_map(|e| resources.filter_crtcs(e.possible_crtcs()).first().copied())?;
            Some((c, crtc))
        })
        .ok_or("no connected screen")?;
    let mode = *connector
        .modes()
        .iter()
        .find(|m| m.mode_type().contains(ModeTypeFlags::PREFERRED))
        .unwrap_or(&connector.modes()[0]);

    let wl_mode = OutMode::from(mode);
    let output = state.primary().clone();
    output.change_current_state(
        Some(wl_mode),
        Some(Transform::Normal),
        None,
        Some((0, 0).into()),
    );
    output.set_preferred(wl_mode);
    // A first guess from how dense the screen is; Settings changes it.
    let dense = connector.size().filter(|mm| mm.0 > 0).map_or(1.0, |mm| {
        let dpi = f64::from(wl_mode.size.w) * 25.4 / f64::from(mm.0);
        ((dpi / 170.0 * 4.0).round() / 4.0).clamp(1.0, 3.0)
    });
    state.restore_scale(dense);
    state.restore_input();

    let render_formats = renderer.egl_context().dmabuf_render_formats().clone();
    let mut manager = Manager::new(
        device,
        GbmAllocator::new(
            gbm.clone(),
            GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT,
        ),
        GbmFramebufferExporter::new(gbm.clone(), None.into()),
        Some(gbm),
        [Fourcc::Argb8888, Fourcc::Xrgb8888],
        render_formats,
    );
    let screen = manager.lock().initialize_output::<_, Elem<GlesRenderer>>(
        crtc,
        mode,
        &[connector.handle()],
        &output,
        None,
        &mut renderer,
        &DrmOutputRenderElements::default(),
    )?;
    eprintln!("kit: screen {}x{}", wl_mode.size.w, wl_mode.size.h);

    // Without this, apps that draw with the GPU fall back to software rendering.
    let mut dmabuf = DmabufState::new();
    dmabuf.create_global::<Demo>(
        &state.dh,
        renderer.egl_context().dmabuf_texture_formats().clone(),
    );
    state.dmabuf = dmabuf;

    state.drm = Some(Drm {
        renderer,
        session: session.clone(),
        manager,
        screen,
        flipping: false,
        active: true,
    });

    handle.insert_source(drm_events, |event, _, s| match event {
        DrmEvent::VBlank(_) => {
            if let Some(d) = &mut s.drm {
                if let Err(err) = d.screen.frame_submitted() {
                    eprintln!("kit: page flip: {err}");
                }
                d.flipping = false;
            }
        }
        DrmEvent::Error(err) => eprintln!("kit: graphics error: {err}"),
    })?;

    let mut libinput =
        Libinput::new_with_udev::<LibinputSessionInterface<LibSeatSession>>(session.into());
    libinput
        .udev_assign_seat(&seat)
        .map_err(|()| "cannot open input devices")?;
    handle.insert_source(
        LibinputInputBackend::new(libinput.clone()),
        |event, _, s| match event {
            InputEvent::DeviceAdded { mut device } => {
                s.input.configure(&mut device);
                s.pointers.push(device);
            }
            InputEvent::DeviceRemoved { device } => s.pointers.retain(|d| *d != device),
            InputEvent::Keyboard { event } => {
                s.key(event.key_code(), event.state(), Event::time(&event))
            }
            InputEvent::PointerMotion { event } => {
                let to = s.pos + event.delta();
                s.pointer_motion(to, Event::time(&event));
            }
            InputEvent::PointerAxis { event } => s.pointer_axis::<LibinputInputBackend>(event),
            InputEvent::PointerButton { event } => {
                s.pointer_button(event.button_code(), event.state(), Event::time(&event))
            }
            _ => {}
        },
    )?;

    handle.insert_source(notifier, move |event, &mut (), s| {
        let Some(d) = &mut s.drm else { return };
        match event {
            SessionEvent::PauseSession => {
                libinput.suspend();
                d.manager.pause();
                d.active = false;
            }
            SessionEvent::ActivateSession => {
                if libinput.resume().is_err() {
                    eprintln!("kit: cannot reopen input devices");
                }
                if let Err(err) = d.manager.lock().activate(false) {
                    eprintln!("kit: cannot take the screen back: {err}");
                }
                d.active = true;
                d.flipping = false;
            }
        }
    })?;

    handle.insert_source(Timer::immediate(), |_, _, s| {
        render(s);
        TimeoutAction::ToDuration(Duration::from_millis(16))
    })?;
    Ok(())
}

fn render(s: &mut Demo) {
    let Some(mut d) = s.drm.take() else { return };
    if d.active && !d.flipping {
        let elements = s.elements(&mut d.renderer, (0, 0).into());
        match d.screen.render_frame(
            &mut d.renderer,
            &elements,
            col(BACKGROUND),
            FrameFlags::empty(),
        ) {
            Ok(frame) if !frame.is_empty => {
                if frame.needs_sync()
                    && let PrimaryPlaneElement::Swapchain(element) = &frame.primary_element
                    && let Err(err) = element.sync.wait()
                {
                    eprintln!("kit: waiting for the GPU: {err}");
                }
                drop(frame);
                match d.screen.queue_frame(()) {
                    Ok(()) => d.flipping = true,
                    Err(err) => eprintln!("kit: showing a frame: {err}"),
                }
            }
            Ok(_) => {}
            Err(err) => eprintln!("kit: drawing: {err}"),
        }
        // Screenshot requests are not served on a real screen yet.
        for frame in std::mem::take(&mut s.captures) {
            frame.fail(smithay::wayland::image_copy_capture::CaptureFailureReason::Unknown);
        }
        s.popups.cleanup();
        s.send_frames();
        let _ = s.dh.flush_clients();
    }
    s.drm = Some(d);
}
