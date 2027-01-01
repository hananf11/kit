//! Drives a real screen: DRM/KMS for output, libinput for input, libseat for access to both.
//! Every connected screen of one GPU, plugged in or out while running. They share one scale.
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
        input::{
            Event, InputEvent, KeyboardKeyEvent, PointerButtonEvent, PointerMotionEvent, Switch,
            SwitchState, SwitchToggleEvent,
        },
        libinput::{LibinputInputBackend, LibinputSessionInterface},
        renderer::gles::GlesRenderer,
        session::{Event as SessionEvent, Session, libseat::LibSeatSession},
        udev::{UdevBackend, UdevEvent, primary_gpu},
    },
    output::{Mode as OutMode, Output},
    reexports::{
        calloop::{
            EventLoop,
            timer::{TimeoutAction, Timer},
        },
        drm::control::{Device as _, ModeTypeFlags, connector, crtc},
        input::Libinput,
        rustix::fs::OFlags,
    },
    utils::{DeviceFd, Transform},
    wayland::dmabuf::DmabufState,
};

use crate::{BACKGROUND, Demo, Elem, col};

type Surface =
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
    panels: Vec<Panel>,
    active: bool,
}

/// One connected screen and what drives it.
struct Panel {
    connector: connector::Handle,
    crtc: crtc::Handle,
    output: Output,
    surface: Surface,
    /// A frame is queued and its page flip has not happened yet.
    flipping: bool,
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
    let renderer = unsafe { GlesRenderer::new(EGLContext::new(&egl)?)? };

    let render_formats = renderer.egl_context().dmabuf_render_formats().clone();
    let manager = Manager::new(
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
        panels: Vec::new(),
        active: true,
    });
    scan(state);
    if state.screens.is_empty() {
        return Err("no connected screen".into());
    }
    state.restore_input();

    // Screens being plugged in and out.
    let udev = UdevBackend::new(&seat)?;
    handle.insert_source(udev, |event, _, s| {
        if let UdevEvent::Changed { .. } = event {
            scan(s);
        }
    })?;

    handle.insert_source(drm_events, |event, _, s| match event {
        DrmEvent::VBlank(crtc) => {
            let panel = s
                .drm
                .as_mut()
                .and_then(|d| d.panels.iter_mut().find(|p| p.crtc == crtc));
            if let Some(panel) = panel {
                if let Err(err) = panel.surface.frame_submitted() {
                    eprintln!("kit: page flip: {err}");
                }
                panel.flipping = false;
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
            InputEvent::SwitchToggle { event } => {
                // Both libinput and smithay name these methods; smithay's says which switch it was.
                if SwitchToggleEvent::<LibinputInputBackend>::switch(&event) == Some(Switch::Lid)
                    && SwitchToggleEvent::<LibinputInputBackend>::state(&event) == SwitchState::On
                {
                    s.lid_closed();
                }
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
                for panel in &mut d.panels {
                    panel.flipping = false;
                }
                // Screens may have changed while another session had them.
                scan(s);
            }
        }
    })?;

    handle.insert_source(Timer::immediate(), |_, _, s| {
        render(s);
        TimeoutAction::ToDuration(Duration::from_millis(16))
    })?;
    Ok(())
}

/// Matches the screens being driven to what is plugged in now.
fn scan(s: &mut Demo) {
    let Some(mut d) = s.drm.take() else { return };
    let connected = connected(&d);
    let mut changed = false;

    let mut i = 0;
    while i < d.panels.len() {
        if connected
            .iter()
            .any(|c| c.handle() == d.panels[i].connector)
        {
            i += 1;
            continue;
        }
        let panel = d.panels.remove(i);
        if let Some(at) = s.screens.iter().position(|x| x.output == panel.output) {
            // With nothing else to show them on, the windows wait for a screen to return.
            changed |= s.remove_screen(at);
        }
    }

    for info in connected {
        if d.panels.iter().any(|p| p.connector == info.handle()) {
            continue;
        }
        match add_panel(s, &mut d, &info) {
            Ok(panel) => {
                d.panels.push(panel);
                changed = true;
            }
            Err(err) => eprintln!("kit: cannot use a screen: {err}"),
        }
    }
    s.drm = Some(d);
    if changed {
        s.screens_changed();
    }
}

fn connected(d: &Drm) -> Vec<connector::Info> {
    let manager = d.manager.device();
    let Ok(resources) = manager.resource_handles() else {
        return Vec::new();
    };
    resources
        .connectors()
        .iter()
        .filter_map(|&handle| manager.get_connector(handle, true).ok())
        .filter(|c| c.state() == connector::State::Connected && !c.modes().is_empty())
        .collect()
}

/// Lights one screen with its preferred mode, on a CRTC no other screen uses.
fn add_panel(
    s: &mut Demo,
    d: &mut Drm,
    info: &connector::Info,
) -> Result<Panel, Box<dyn std::error::Error>> {
    let device = d.manager.device();
    let resources = device.resource_handles()?;
    let crtc = info
        .encoders()
        .iter()
        .filter_map(|&e| device.get_encoder(e).ok())
        .flat_map(|e| resources.filter_crtcs(e.possible_crtcs()))
        .find(|crtc| d.panels.iter().all(|p| p.crtc != *crtc))
        .ok_or("no free display controller")?;
    let mode = *info
        .modes()
        .iter()
        .find(|m| m.mode_type().contains(ModeTypeFlags::PREFERRED))
        .unwrap_or(&info.modes()[0]);
    let name = format!("{}-{}", info.interface().as_str(), info.interface_id());
    // A screen kept after it was unplugged gives way to the next one that arrives.
    let stale = s
        .screens
        .iter()
        .position(|x| d.panels.iter().all(|p| p.output != x.output));
    let output = s.add_screen(name.clone());
    let wl_mode = OutMode::from(mode);
    output.change_current_state(Some(wl_mode), Some(Transform::Normal), None, None);
    output.set_preferred(wl_mode);
    if let Some(stale) = stale {
        s.remove_screen(stale);
    }
    // A first guess from how dense the screen is; Settings changes it.
    let dense = info.size().filter(|mm| mm.0 > 0).map_or(1.0, |mm| {
        let dpi = f64::from(wl_mode.size.w) * 25.4 / f64::from(mm.0);
        ((dpi / 170.0 * 4.0).round() / 4.0).clamp(1.0, 3.0)
    });
    if let Some(at) = s.screens.iter().position(|x| x.output == output) {
        s.restore_scale(at, dense);
    }
    let surface = d.manager.lock().initialize_output::<_, Elem<GlesRenderer>>(
        crtc,
        mode,
        &[info.handle()],
        &output,
        None,
        &mut d.renderer,
        &DrmOutputRenderElements::default(),
    );
    let surface = match surface {
        Ok(surface) => surface,
        Err(err) => {
            if let Some(at) = s.screens.iter().position(|x| x.output == output) {
                s.remove_screen(at);
            }
            return Err(err.to_string().into());
        }
    };
    eprintln!("kit: screen {name} {}x{}", wl_mode.size.w, wl_mode.size.h);
    Ok(Panel {
        connector: info.handle(),
        crtc,
        output,
        surface,
        flipping: false,
    })
}

fn render(s: &mut Demo) {
    let Some(mut d) = s.drm.take() else { return };
    let mut drawn = false;
    if d.active {
        for panel in d.panels.iter_mut().filter(|p| !p.flipping) {
            drawn = true;
            let Some(at) = s.screens.iter().position(|x| x.output == panel.output) else {
                continue;
            };
            let elements = s.elements(&mut d.renderer, at);
            match panel.surface.render_frame(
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
                    match panel.surface.queue_frame(()) {
                        Ok(()) => panel.flipping = true,
                        Err(err) => eprintln!("kit: showing a frame: {err}"),
                    }
                }
                Ok(_) => {}
                Err(err) => eprintln!("kit: drawing: {err}"),
            }
        }
    }
    if drawn {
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
