//! Keyboard and pointer: what is under them and what they do.

use crate::*;

impl Demo {
    pub(crate) fn hit(&self, p: Point<f64, Logical>) -> Option<usize> {
        (0..self.windows.len())
            .rev()
            .filter(|&i| self.visible(&self.windows[i]))
            .find(|&i| {
                let f = self.windows[i].frame;
                p.x >= f.loc.x as f64
                    && p.y >= f.loc.y as f64
                    && p.x < (f.loc.x + f.size.w) as f64
                    && p.y < (f.loc.y + f.size.h) as f64
            })
    }

    pub(crate) fn layer_focus(
        &self,
        p: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        let i = self.screen_at(p);
        let origin = self.geometry(i).loc.to_f64();
        let p = p - origin;
        let map = layer_map_for_output(&self.screens[i].output);
        for layer in [Layer::Overlay, Layer::Top] {
            if let Some(l) = map.layer_under(layer, p)
                && let Some(g) = map.layer_geometry(l)
                && let Some((s, loc)) = l.surface_under(p - g.loc.to_f64(), WindowSurfaceType::ALL)
            {
                return Some((s, (g.loc + loc).to_f64() + origin));
            }
        }
        None
    }

    /// The lock screen covering the screen `p` is on.
    pub(crate) fn lock_surface_at(&self, p: Point<f64, Logical>) -> Option<WlSurface> {
        let output = &self.screens[self.screen_at(p)].output;
        self.lock_surfaces
            .iter()
            .rev()
            .find(|(_, o)| o == output)
            .map(|(l, _)| l.wl_surface().clone())
    }

    pub(crate) fn focus_under(
        &self,
        p: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        if self.locked {
            let origin = self.geometry(self.screen_at(p)).loc.to_f64();
            return self.lock_surface_at(p).map(|s| (s, origin));
        }
        if let Some(f) = self.layer_focus(p) {
            return Some(f);
        }
        for w in self.windows.iter().rev().filter(|w| self.visible(w)) {
            let cloc: Point<i32, Logical> = (w.frame.loc.x + BORDER, w.frame.loc.y + TITLE).into();
            if let Some((s, loc)) = w
                .window
                .surface_under(p - cloc.to_f64(), WindowSurfaceType::POPUP)
            {
                return Some((s, (cloc + loc).to_f64()));
            }
        }
        let w = &self.windows[self.hit(p)?];
        if zone_at(&w.frame, p) != Zone::Client {
            return None;
        }
        let origin: Point<i32, Logical> = (w.frame.loc.x + BORDER, w.frame.loc.y + TITLE).into();
        let origin = origin - w.window.geometry().loc;
        let (s, loc) = w
            .window
            .surface_under(p - origin.to_f64(), WindowSurfaceType::ALL)?;
        Some((s, (origin + loc).to_f64()))
    }

    pub(crate) fn pointer_motion(
        &mut self,
        p: Point<f64, Logical>,
        time: smithay::backend::input::InputTime,
    ) {
        self.last_input = Instant::now();
        // Onto a neighbouring screen, but never into the space beside one.
        let inside = self.geometry(self.screen_at(p)).to_f64();
        let p: Point<f64, Logical> = (
            p.x.clamp(inside.loc.x, inside.loc.x + inside.size.w - 1.0),
            p.y.clamp(inside.loc.y, inside.loc.y + inside.size.h - 1.0),
        )
            .into();
        self.pos = p;
        self.cursor_seen = true;
        if self.log_ptr {
            eprintln!("kit-compositor: pointer at {:.0},{:.0}", p.x, p.y);
        }
        if let Some(g) = &self.grab {
            let (dx, dy) = (
                (p.x - g.start.x).round() as i32,
                (p.y - g.start.y).round() as i32,
            );
            let f = g.frame;
            let (mut x, mut y, mut w, mut h) = (f.loc.x, f.loc.y, f.size.w, f.size.h);
            match g.kind {
                GrabKind::Move => {
                    // The whole title bar stays on screen, so a window cannot be lost.
                    let screen = self.geometry(self.screen_at(p));
                    x = (x + dx).clamp(0, (self.extent().w - w).max(0));
                    y = (y + dy).clamp(screen.loc.y, screen.loc.y + (screen.size.h - TITLE).max(0));
                }
                GrabKind::Resize { l, r, b } => {
                    if r {
                        w = (f.size.w + dx).max(MIN_W);
                    }
                    if l {
                        w = (f.size.w - dx).max(MIN_W);
                        x = f.loc.x + f.size.w - w;
                    }
                    if b {
                        h = (f.size.h + dy).max(MIN_H);
                    }
                }
            }
            let moving = matches!(g.kind, GrabKind::Move);
            let screen = self.screen_at(p);
            if let Some(win) = self.windows.last_mut() {
                win.screen = screen;
                win.frame = Rectangle::new((x, y).into(), (w, h).into());
                win.place = Place::Free;
            }
            self.layout();
            let target = self.snap_at(p).filter(|_| moving);
            if target != self.snap.as_ref().map(|s| s.0) {
                self.snap = target.map(|place| {
                    if self.log_ptr {
                        eprintln!("kit-compositor: snap preview");
                    }
                    let area = self.area(place);
                    let mut colour = col(self.palette.accent);
                    // Premultiplied and faint, so what is under it shows.
                    for part in &mut colour {
                        *part *= 0.22;
                    }
                    (place, SolidColorBuffer::new(area.size, colour))
                });
            }
        }
        let focus = if self.grab.is_some() {
            None
        } else {
            self.focus_under(p)
        };
        let Some(ptr) = self.seat.get_pointer() else {
            return;
        };
        ptr.motion(
            self,
            focus,
            &MotionEvent {
                location: p,
                serial: SERIAL_COUNTER.next_serial(),
                time,
            },
        );
        ptr.frame(self);
    }

    /// Scrolling, from a wheel or a touchpad.
    pub(crate) fn pointer_axis<B: InputBackend>(&mut self, event: B::PointerAxisEvent) {
        self.last_input = Instant::now();
        let source = event.source();
        let mut frame = AxisFrame::new(Event::time(&event)).source(source);
        for axis in [Axis::Horizontal, Axis::Vertical] {
            // Wheels report clicks (120 each), touchpads a distance.
            let clicks = event.amount_v120(axis);
            let amount = event
                .amount(axis)
                .unwrap_or_else(|| clicks.unwrap_or(0.0) * 15.0 / 120.0);
            if amount != 0.0 {
                frame = frame.value(axis, amount);
                if let Some(clicks) = clicks {
                    frame = frame.v120(axis, clicks as i32);
                }
            } else if source == AxisSource::Finger {
                frame = frame.stop(axis);
            }
        }
        if self.log_ptr {
            eprintln!("kit-compositor: scroll {:?}", frame.axis);
        }
        let Some(ptr) = self.seat.get_pointer() else {
            return;
        };
        ptr.axis(self, frame);
        ptr.frame(self);
    }

    /// Tells whatever is now under the pointer that it is there, without the mouse moving.
    pub(crate) fn refocus_pointer(&mut self) {
        if !self.cursor_seen || self.grab.is_some() {
            return;
        }
        let under = self.focus_under(self.pos);
        let Some(ptr) = self.seat.get_pointer() else {
            return;
        };
        let time = smithay::backend::input::InputTime::from_millis(
            self.start.elapsed().as_millis() as u32,
        );
        ptr.motion(
            self,
            under,
            &MotionEvent {
                location: self.pos,
                serial: SERIAL_COUNTER.next_serial(),
                time,
            },
        );
        ptr.frame(self);
    }

    pub(crate) fn pointer_button(
        &mut self,
        button: u32,
        state: ButtonState,
        time: smithay::backend::input::InputTime,
    ) {
        self.last_input = Instant::now();
        // Super+click is a different shortcut, not a tap.
        self.super_tap = false;
        let p = self.pos;
        if state == ButtonState::Pressed && !self.locked {
            self.dismiss_popups_outside(p);
        }
        if state == ButtonState::Pressed
            && button == BTN_LEFT
            && !self.locked
            && self.grab.is_none()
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
                let Some(frame) = self.windows.last().map(|w| w.frame) else {
                    return;
                };
                let kind = match zone_at(&frame, p) {
                    Zone::Title => Some(GrabKind::Move),
                    Zone::Edge { l, r, b } => Some(GrabKind::Resize { l, r, b }),
                    Zone::Client => None,
                };
                if let Some(kind) = kind {
                    // Dragging a snapped or maximised window away gives it back its own size.
                    let frame = match (kind, self.windows.last_mut()) {
                        (GrabKind::Move, Some(w))
                            if matches!(w.place, Place::Left | Place::Right | Place::Max) =>
                        {
                            let size = w.restore.take().map_or_else(
                                || (frame.size.w * 2 / 3, frame.size.h * 2 / 3).into(),
                                |r| r.1.size,
                            );
                            // Keep the pointer the same way along the title bar.
                            let along = (p.x - f64::from(frame.loc.x)) / f64::from(frame.size.w);
                            let x = (p.x - along * f64::from(size.w)).round() as i32;
                            Rectangle::new((x, frame.loc.y).into(), size)
                        }
                        _ => frame,
                    };
                    eprintln!(
                        "kit-compositor: grab {}",
                        if matches!(kind, GrabKind::Move) {
                            "move"
                        } else {
                            "resize"
                        }
                    );
                    self.grab = Some(Grab {
                        kind,
                        start: p,
                        frame,
                    });
                    // The client loses pointer focus for the duration of the grab.
                    let Some(ptr) = self.seat.get_pointer() else {
                        return;
                    };
                    ptr.motion(
                        self,
                        None,
                        &MotionEvent {
                            location: p,
                            serial: SERIAL_COUNTER.next_serial(),
                            time,
                        },
                    );
                    ptr.frame(self);
                    return;
                }
            }
        }
        if state == ButtonState::Released && self.grab.is_some() {
            let grabbed = self.grab.take();
            if let (Some((place, _)), Some(start)) = (self.snap.take(), grabbed.map(|g| g.frame))
                && let Some(window) = self.windows.last_mut()
            {
                window.restore = Some((Place::Free, start));
                window.place = place;
                eprintln!("kit-compositor: snapped by dragging");
            }
            eprintln!("kit-compositor: grab end");
            self.layout(); // logs the committed geometry
            self.pointer_motion(p, time);
            return;
        }
        if self.log_ptr {
            eprintln!(
                "kit-compositor: button {button:#x} {}",
                if state == ButtonState::Pressed {
                    "down"
                } else {
                    "up"
                }
            );
        }
        let Some(ptr) = self.seat.get_pointer() else {
            return;
        };
        ptr.button(
            self,
            &ButtonEvent {
                serial: SERIAL_COUNTER.next_serial(),
                time,
                button,
                state,
            },
        );
        ptr.frame(self);
    }

    pub(crate) fn key(
        &mut self,
        code: smithay::input::keyboard::Keycode,
        state: KeyState,
        time: smithay::backend::input::InputTime,
    ) {
        self.last_input = Instant::now();
        let Some(kb) = self.seat.get_keyboard() else {
            return;
        };
        let real_screen = self.drm.is_some();
        let workspace = self.workspace;
        let act = kb.input::<Action, _>(
            self,
            code,
            state,
            SERIAL_COUNTER.next_serial(),
            time,
            |demo, mods, h| {
                let sym = h.modified_sym().raw();
                // Super on its own opens the menu when it is let go, so Super+key still works.
                // Both halves stay with the compositor: no app needs to see Super.
                if sym == keysyms::KEY_Super_L || sym == keysyms::KEY_Super_R {
                    if state == KeyState::Pressed {
                        demo.super_tap = true;
                        return FilterResult::Intercept(Action::Ignore);
                    }
                    return FilterResult::Intercept(if std::mem::take(&mut demo.super_tap) {
                        Action::Menu
                    } else {
                        Action::Ignore
                    });
                }
                if state != KeyState::Pressed {
                    return FilterResult::Forward;
                }
                demo.super_tap = false;
                // Ctrl+Esc: the same menu, for keyboards or hosts where Super does not reach us.
                if mods.ctrl && !mods.alt && sym == keysyms::KEY_Escape {
                    return FilterResult::Intercept(Action::Menu);
                }
                // Ctrl+Alt+F1..F12: always available, so there is a way out to a text console.
                if (keysyms::KEY_XF86Switch_VT_1..=keysyms::KEY_XF86Switch_VT_12).contains(&sym) {
                    return FilterResult::Intercept(Action::Vt(
                        (sym - keysyms::KEY_XF86Switch_VT_1) as i32 + 1,
                    ));
                }
                if mods.ctrl && mods.alt && sym == keysyms::KEY_BackSpace {
                    return FilterResult::Intercept(Action::Quit);
                }
                // The volume keys need no modifier.
                let change = match sym {
                    keysyms::KEY_XF86AudioRaiseVolume => Some("up"),
                    keysyms::KEY_XF86AudioLowerVolume => Some("down"),
                    keysyms::KEY_XF86AudioMute => Some("mute"),
                    keysyms::KEY_XF86AudioMicMute => Some("mic-mute"),
                    _ => None,
                };
                if let Some(change) = change {
                    return FilterResult::Intercept(Action::Volume(change));
                }
                if !(if real_screen { mods.logo } else { mods.alt }) {
                    return FilterResult::Forward;
                }
                // Unshifted, so Shift+1 is still "1".
                let key = h
                    .raw_latin_sym_or_raw_current_sym()
                    .map_or(sym, |k| k.raw());
                if (keysyms::KEY_1..=keysyms::KEY_9).contains(&key) {
                    let n = (key - keysyms::KEY_1) as usize;
                    return FilterResult::Intercept(if mods.shift {
                        Action::Move(n)
                    } else {
                        Action::Workspace(n)
                    });
                }
                match h.modified_sym().raw() {
                    keysyms::KEY_space | keysyms::KEY_d => FilterResult::Intercept(Action::Menu),
                    keysyms::KEY_Tab => FilterResult::Intercept(Action::Cycle),
                    keysyms::KEY_Prior => {
                        FilterResult::Intercept(Action::Workspace(workspace.saturating_sub(1)))
                    }
                    keysyms::KEY_Next => FilterResult::Intercept(Action::Workspace(workspace + 1)),
                    keysyms::KEY_Left => FilterResult::Intercept(Action::SnapLeft),
                    keysyms::KEY_Right => FilterResult::Intercept(Action::SnapRight),
                    keysyms::KEY_Return => FilterResult::Intercept(Action::Spawn),
                    keysyms::KEY_q => FilterResult::Intercept(Action::Close),
                    keysyms::KEY_l => FilterResult::Intercept(Action::Lock),
                    keysyms::KEY_s => FilterResult::Intercept(Action::Settings),
                    _ => FilterResult::Forward,
                }
            },
        );
        match act {
            // A text console asks for its own login, so switching is safe while locked.
            Some(Action::Vt(vt)) => {
                if let Some(d) = &mut self.drm {
                    d.switch_vt(vt);
                }
            }
            // Turning the sound down must work while locked.
            Some(Action::Volume(change)) => self.volume(change),
            Some(a) if !self.locked => self.act(a),
            _ => {}
        }
    }
}
