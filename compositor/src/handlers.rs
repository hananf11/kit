//! The Wayland protocols: what clients may ask of the compositor.

use std::sync::{LazyLock, PoisonError};

use crate::*;

impl CompositorHandler for Demo {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }
    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        // Every client is inserted with a ClientState; the spare is only there so that a mistake
        // in that cannot take the shell down.
        static SPARE: LazyLock<CompositorClientState> = LazyLock::new(Default::default);
        client
            .get_data::<ClientState>()
            .map_or(&SPARE, |c| &c.compositor)
    }
    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        self.popups.commit(surface);
        if let Some(PopupKind::Xdg(popup)) = self.popups.find_popup(surface)
            && !popup.is_initial_configure_sent()
        {
            let g = popup.with_pending_state(|s| s.geometry);
            eprintln!(
                "kit-compositor: popup mapped at {},{} size {}x{} (relative to parent)",
                g.loc.x, g.loc.y, g.size.w, g.size.h
            );
            popup.send_configure().ok();
        }
        let mut appeared = false;
        if !is_sync_subsurface(surface) {
            let mut root = surface.clone();
            while let Some(p) = get_parent(&root) {
                root = p;
            }
            appeared = self.appear(&root);
            if let Some(w) = self
                .windows
                .iter()
                .find(|w| w.window.toplevel().is_some_and(|t| t.wl_surface() == &root))
            {
                w.window.on_commit();
                if let Some(t) = w.window.toplevel()
                    && !t.is_initial_configure_sent()
                {
                    t.send_configure();
                }
            }
        }
        if appeared {
            self.refocus_pointer();
        }
        let on = self.outputs().into_iter().find(|o| {
            layer_map_for_output(o)
                .layer_for_surface(surface, smithay::desktop::WindowSurfaceType::TOPLEVEL)
                .is_some()
        });
        if let Some(output) = on {
            let sent = with_states(surface, |s| {
                // A poisoned lock still holds the flag. No data means nothing to configure.
                s.data_map.get::<LayerSurfaceData>().is_none_or(|d| {
                    d.lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .initial_configure_sent
                })
            });
            let mut map = layer_map_for_output(&output);
            map.arrange();
            if !sent
                && let Some(l) =
                    map.layer_for_surface(surface, smithay::desktop::WindowSurfaceType::TOPLEVEL)
            {
                l.layer_surface().send_configure();
            }
            drop(map);
            self.layout();
        }
    }
}
impl BufferHandler for Demo {
    fn buffer_destroyed(&mut self, _: &wl_buffer::WlBuffer) {}
}
impl ShmHandler for Demo {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl XdgShellHandler for Demo {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }
    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        let foreign = self.foreign.new_toplevel::<Self>("", "");
        self.next_id += 1;
        // Where the user is looking.
        let screen = self.current_screen();
        self.windows.push(Win {
            screen,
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
            bar: Vec::new(),
            sides: Default::default(),
        });
        self.layout();
    }
    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        eprintln!("kit-compositor: toplevel destroyed");
        if let Some(i) = self
            .windows
            .iter()
            .position(|w| w.window.toplevel() == Some(&surface))
        {
            let w = self.windows.remove(i);
            self.foreign.remove_toplevel(&w.foreign);
        }
        self.layout();
    }
    fn title_changed(&mut self, s: ToplevelSurface) {
        self.sync_foreign(&s);
        self.publish();
    }
    fn app_id_changed(&mut self, s: ToplevelSurface) {
        self.sync_foreign(&s);
        self.publish();
    }
    fn new_popup(&mut self, surface: PopupSurface, _: PositionerState) {
        self.unconstrain_popup(&surface);
        if let Err(e) = self.popups.track_popup(PopupKind::Xdg(surface)) {
            eprintln!("kit-compositor: failed to track popup: {e}");
        }
    }
    fn reposition_request(
        &mut self,
        surface: PopupSurface,
        positioner: PositionerState,
        token: u32,
    ) {
        surface.with_pending_state(|s| {
            s.geometry = positioner.get_geometry();
            s.positioner = positioner;
        });
        self.unconstrain_popup(&surface);
        surface.send_repositioned(token);
    }
    fn popup_destroyed(&mut self, _: PopupSurface) {
        eprintln!("kit-compositor: popup destroyed");
    }
    fn grab(&mut self, surface: PopupSurface, seat: wl_seat::WlSeat, serial: Serial) {
        let Some(seat) = Seat::<Demo>::from_resource(&seat) else {
            return;
        };
        let kind = PopupKind::Xdg(surface);
        let Ok(root) = find_popup_root_surface(&kind) else {
            return;
        };
        eprintln!("kit-compositor: popup grab requested");
        let Ok(mut grab) = self.popups.grab_popup::<Demo>(root, kind, &seat, serial) else {
            return;
        };
        if let Some(kb) = seat.get_keyboard() {
            if kb.is_grabbed()
                && !(kb.has_grab(serial) || kb.has_grab(grab.previous_serial().unwrap_or(serial)))
            {
                grab.ungrab(PopupUngrabStrategy::All);
                return;
            }
            kb.set_focus(self, grab.current_grab(), serial);
            kb.set_grab(self, PopupKeyboardGrab::new(&grab), serial);
        }
        if let Some(ptr) = seat.get_pointer() {
            if ptr.is_grabbed()
                && !(ptr.has_grab(serial)
                    || ptr.has_grab(grab.previous_serial().unwrap_or_else(|| grab.serial())))
            {
                grab.ungrab(PopupUngrabStrategy::All);
                return;
            }
            ptr.set_grab(self, PopupPointerGrab::new(&grab), serial, Focus::Keep);
        }
    }
    fn move_request(&mut self, _: ToplevelSurface, _: wl_seat::WlSeat, _: Serial) {}
    fn resize_request(
        &mut self,
        _: ToplevelSurface,
        _: wl_seat::WlSeat,
        _: Serial,
        _: xdg_toplevel::ResizeEdge,
    ) {
    }
}

impl XdgDecorationHandler for Demo {
    fn new_decoration(&mut self, t: ToplevelSurface) {
        t.with_pending_state(|s| s.decoration_mode = Some(DecoMode::ServerSide));
    }
    fn request_mode(&mut self, t: ToplevelSurface, _: DecoMode) {
        self.new_decoration(t);
    }
    fn unset_mode(&mut self, t: ToplevelSurface) {
        self.new_decoration(t);
    }
}

impl WlrLayerShellHandler for Demo {
    fn shell_state(&mut self) -> &mut WlrLayerShellState {
        &mut self.layer_state
    }
    fn new_layer_surface(
        &mut self,
        s: WlrLayerSurface,
        wanted: Option<WlOutput>,
        _: Layer,
        ns: String,
    ) {
        let output = wanted
            .as_ref()
            .and_then(Output::from_resource)
            .unwrap_or_else(|| self.primary().clone());
        eprintln!("kit-compositor: layer surface mapped ns={ns}");
        if let Err(err) = layer_map_for_output(&output).map_layer(&LayerSurface::new(s, ns)) {
            eprintln!("kit-compositor: could not show a layer surface: {err}");
        }
    }
    fn layer_destroyed(&mut self, s: WlrLayerSurface) {
        for output in self.outputs() {
            let mut map = layer_map_for_output(&output);
            let l = map.layers().find(|l| l.layer_surface() == &s).cloned();
            if let Some(l) = l {
                map.unmap_layer(&l);
            }
        }
        self.layout();
    }
}

impl ForeignToplevelListHandler for Demo {
    fn foreign_toplevel_list_state(&mut self) -> &mut ForeignToplevelListState {
        &mut self.foreign
    }
}

impl SessionLockHandler for Demo {
    fn lock_state(&mut self) -> &mut SessionLockManagerState {
        &mut self.lock_state
    }
    fn lock(&mut self, confirmation: SessionLocker) {
        eprintln!("kit-compositor: session locked");
        self.locked = true;
        self.lock_wanted = false;
        confirmation.lock();
        self.focus_top();
    }
    fn unlock(&mut self) {
        eprintln!("kit-compositor: session unlocked");
        self.locked = false;
        self.lock_wanted = false;
        self.lock_surfaces.clear();
        self.touch();
        self.focus_top();
    }
    fn new_surface(&mut self, surface: LockSurface, wanted: WlOutput) {
        let output = Output::from_resource(&wanted).unwrap_or_else(|| self.primary().clone());
        let i = self
            .outputs()
            .iter()
            .position(|o| *o == output)
            .unwrap_or(0);
        let size = self.geometry(i).size;
        eprintln!("kit-compositor: lock surface on screen {}", i + 1);
        surface.with_pending_state(|s| s.size = Some((size.w as u32, size.h as u32).into()));
        surface.send_configure();
        self.lock_surfaces.push((surface, output));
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
        self.touch();
    }
}

impl DmabufHandler for Demo {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf
    }
    fn dmabuf_imported(
        &mut self,
        _: &DmabufGlobal,
        buffer: smithay::backend::allocator::dmabuf::Dmabuf,
        notifier: ImportNotifier,
    ) {
        let imported = self.drm.as_mut().is_some_and(|d| {
            smithay::backend::renderer::ImportDma::import_dmabuf(&mut d.renderer, &buffer, None)
                .is_ok()
        });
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
    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }
    fn cursor_image(&mut self, _: &Seat<Self>, status: CursorImageStatus) {
        self.set_cursor(status);
    }
    fn focus_changed(&mut self, seat: &Seat<Self>, f: Option<&WlSurface>) {
        let client = f.and_then(|s| self.dh.get_client(s.id()).ok());
        set_data_device_focus(&self.dh, seat, client);
    }
}
impl SelectionHandler for Demo {
    type SelectionUserData = ();
}
impl DataDeviceHandler for Demo {
    fn data_device_state(&mut self) -> &mut DataDeviceState {
        &mut self.data_device_state
    }
}
impl DndGrabHandler for Demo {}
impl WaylandDndGrabHandler for Demo {
    fn dnd_requested<S: Source>(
        &mut self,
        source: S,
        _: Option<WlSurface>,
        seat: Seat<Self>,
        serial: Serial,
        t: GrabType,
    ) {
        match (t, seat.get_pointer()) {
            (GrabType::Pointer, Some(p)) => match p.grab_start_data() {
                Some(start) => {
                    let g = DnDGrab::new_pointer(&self.dh, start, source, seat);
                    p.set_grab(self, g, serial, Focus::Keep);
                }
                None => source.cancel(),
            },
            _ => source.cancel(),
        }
    }
}
impl OutputHandler for Demo {}
impl ImageCaptureSourceHandler for Demo {}
impl OutputCaptureSourceHandler for Demo {
    fn output_capture_source_state(&mut self) -> &mut OutputCaptureSourceState {
        &mut self._output_source
    }
    fn output_source_created(&mut self, source: ImageCaptureSource, output: &Output) {
        source.user_data().insert_if_missing(|| output.downgrade());
    }
}
impl ImageCopyCaptureHandler for Demo {
    fn image_copy_capture_state(&mut self) -> &mut ImageCopyCaptureState {
        &mut self.copy_state
    }
    fn capture_constraints(&mut self, _: &ImageCaptureSource) -> Option<BufferConstraints> {
        use smithay::reexports::wayland_server::protocol::wl_shm::Format;
        let size = self.primary().current_mode()?.size;
        Some(BufferConstraints {
            dma: None,
            size: (size.w, size.h).into(),
            shm: vec![Format::Argb8888, Format::Xrgb8888],
        })
    }
    fn new_session(&mut self, session: Session) {
        self.sessions.push(session);
    }
    // Frames are filled from the next redraw, while the framebuffer is bound.
    fn frame(&mut self, _: &SessionRef, frame: Frame) {
        self.captures.push(frame);
    }
}
impl smithay::wayland::pointer_constraints::PointerConstraintsHandler for Demo {}
delegate_dispatch2!(Demo);

#[derive(Default)]
pub(crate) struct ClientState {
    pub(crate) compositor: CompositorClientState,
}
impl ClientData for ClientState {
    fn initialized(&self, _: ClientId) {}
    fn disconnected(&self, _: ClientId, _: DisconnectReason) {}
}
