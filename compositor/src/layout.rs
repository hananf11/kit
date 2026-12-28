//! Where windows go, which has the keyboard, and what the shortcuts do.

use crate::*;

impl Demo {
    /// Computes every window's frame from its placement, tells clients their size and focus.
    pub(crate) fn layout(&mut self) {
        let zones: Vec<_> = (0..self.screens.len()).map(|i| self.zone(i)).collect();
        let top = self.top();
        let dragging = self.grab.is_some();
        let animate = self.animate;
        for (i, w) in self.windows.iter_mut().enumerate() {
            let z = zones[w.screen.min(zones.len() - 1)];
            let (fx, fy, fw, fh) = match w.place {
                Place::Center => {
                    let (fw, fh) = (z.size.w * 55 / 100, z.size.h * 65 / 100);
                    (
                        z.loc.x + (z.size.w - fw) / 2,
                        z.loc.y + (z.size.h - fh) / 2,
                        fw,
                        fh,
                    )
                }
                Place::Max => (z.loc.x, z.loc.y, z.size.w, z.size.h),
                Place::Left => (z.loc.x, z.loc.y, z.size.w / 2, z.size.h),
                Place::Right => (
                    z.loc.x + z.size.w / 2,
                    z.loc.y,
                    z.size.w - z.size.w / 2,
                    z.size.h,
                ),
                // Never under the bar, where the title bar could not be grabbed again.
                Place::Free => (
                    w.frame.loc.x,
                    w.frame.loc.y.max(z.loc.y),
                    w.frame.size.w,
                    w.frame.size.h,
                ),
            };
            let want = Rectangle::new((fx, fy).into(), (fw, fh).into());
            // Glide from where the window is drawn now, which may be mid-move, and not from where
            // it was last logged: a dragged window already follows the pointer, so dropping it must
            // not fly back.
            let shown = w.drawn().0;
            let was = std::mem::replace(&mut w.frame, want);
            if !dragging && was.size.w > 0 && was != want {
                Self::glide(w, shown, animate);
            }
            if !dragging && w.logged != want {
                w.logged = want;
                eprintln!("kit-compositor: window at {fx},{fy} size {fw}x{fh}");
            }
            let size = (fw - 2 * BORDER, fh - TITLE - BORDER);
            let Some(top_level) = w.window.toplevel() else {
                continue;
            };
            top_level.with_pending_state(|s| {
                s.size = Some(size.into());
                s.decoration_mode = Some(DecoMode::ServerSide);
            });
            w.window.set_activated(Some(i) == top);
            if top_level.is_initial_configure_sent() {
                top_level.send_pending_configure();
            }
        }
        for w in &self.windows {
            if let Some(t) = w.window.toplevel() {
                self.prefer_scale(t.wl_surface(), self.scale_of(w.screen));
            }
        }
        self.focus_top();
        self.publish();
    }

    /// A menu or prompt on top that asks for the whole keyboard.
    pub(crate) fn keyboard_layer(&self) -> Option<WlSurface> {
        self.screens.iter().find_map(|screen| {
            let map = layer_map_for_output(&screen.output);
            let found = [Layer::Overlay, Layer::Top]
                .into_iter()
                .flat_map(|layer| map.layers_on(layer))
                .find(|l| {
                    l.cached_state().keyboard_interactivity == KeyboardInteractivity::Exclusive
                });
            found.map(|l| l.wl_surface().clone())
        })
    }

    pub(crate) fn focus_top(&mut self) {
        let surface = if self.locked {
            self.lock_surface_at(self.pos)
        } else if let Some(layer) = self.keyboard_layer() {
            Some(layer)
        } else {
            self.top()
                .and_then(|i| self.windows[i].window.toplevel())
                .map(|t| t.wl_surface().clone())
        };
        let Some(kb) = self.seat.get_keyboard() else {
            return;
        };
        eprintln!(
            "kit-compositor: keyboard focus -> {}",
            if self.locked {
                "lock surface"
            } else if surface.is_some() {
                "window"
            } else {
                "none"
            }
        );
        kb.set_focus(self, surface, SERIAL_COUNTER.next_serial());
    }

    pub(crate) fn act(&mut self, a: Action) {
        if matches!(a, Action::Ignore) {
            return;
        }
        eprintln!(
            "kit-compositor: action {}",
            match a {
                Action::SnapLeft => "snap-left",
                Action::SnapRight => "snap-right",
                Action::Menu => "menu",
                Action::Ignore => "ignore",
                Action::Cycle => "next window",
                Action::Workspace(_) => "workspace",
                Action::Move(_) => "move to workspace",
                Action::Spawn => "spawn",
                Action::Close => "close",
                Action::Lock => "lock",
                Action::Settings => "settings",
                Action::Quit => "quit",
                Action::Vt(_) => "switch console",
                Action::Volume(_) => "volume",
            }
        );
        let top = self.top();
        match (a, top.map(|i| &mut self.windows[i])) {
            (Action::Spawn, _) => {
                if let Err(err) = Command::new("kitty").env_remove("DISPLAY").spawn() {
                    eprintln!("kit-compositor: failed to start the terminal (kitty): {err}");
                }
            }
            (Action::SnapLeft, Some(w)) => w.place = Place::Left,
            (Action::SnapRight, Some(w)) => w.place = Place::Right,
            (Action::Close, Some(w)) => {
                if let Some(t) = w.window.toplevel() {
                    t.send_close();
                }
            }
            (Action::Lock, _) => self.start_locker(),
            (Action::Menu, _) => self.toggle_menu(),
            (Action::Volume(change), _) => self.volume(change),
            (Action::Cycle, _) => self.cycle(),
            (Action::Workspace(n), _) => self.switch_workspace(n),
            (Action::Move(n), _) => self.move_to_workspace(n),
            (Action::Quit, _) => self.signal.stop(),
            (Action::Settings, _) => {
                let command =
                    std::env::var("KIT_SETTINGS").unwrap_or_else(|_| "kit open settings".into());
                let words: Vec<&str> = command.split_whitespace().collect();
                if let Err(err) = Command::new(words[0])
                    .args(&words[1..])
                    .env_remove("DISPLAY")
                    .spawn()
                {
                    eprintln!("kit-compositor: failed to open settings: {err}");
                }
            }
            _ => {}
        }
        self.layout();
    }
}
