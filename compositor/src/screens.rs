//! The screens, where each sits in the one space windows and the pointer move in, and what
//! happens when one comes or goes. They stand side by side and share one scale.

use smithay::{
    desktop::layer_map_for_output,
    output::{Mode as OutMode, Output, PhysicalProperties, Subpixel},
    reexports::wayland_server::backend::GlobalId,
    utils::{Logical, Physical, Point, Rectangle, Size, Transform},
};

use crate::Demo;

fn main_file() -> Option<std::path::PathBuf> {
    Some(crate::scale::saved()?.with_file_name("main-screen"))
}

/// The main screen chosen in an earlier session.
pub(crate) fn saved_main() -> Option<String> {
    let name = std::fs::read_to_string(main_file()?).ok()?;
    Some(name.trim().to_owned())
}

/// How often a screen cut from a window is said to refresh, in thousandths of a hertz.
const NESTED_REFRESH: i32 = 60_000;

pub(crate) struct Screen {
    pub(crate) output: Output,
    global: GlobalId,
}

impl Demo {
    /// Adds a screen to the right of the others. It has no size until it is given a mode.
    pub(crate) fn add_screen(&mut self, name: String) -> Output {
        let output = Output::new(
            name,
            PhysicalProperties {
                size: (0, 0).into(),
                subpixel: Subpixel::Unknown,
                make: "Kit".into(),
                model: "demo".into(),
                serial_number: "0".into(),
            },
        );
        let global = output.create_global::<Demo>(&self.dh);
        self.screens.push(Screen {
            output: output.clone(),
            global,
        });
        output
    }

    /// The chosen main screen, or the first while that one is not plugged in.
    pub(crate) fn main_index(&self) -> usize {
        self.screens
            .iter()
            .position(|s| Some(s.output.name()) == self.main_screen)
            .unwrap_or(0)
    }

    /// The main screen: where panels go that do not ask for a screen of their own.
    pub(crate) fn primary(&self) -> &Output {
        &self.screens[self.main_index()].output
    }

    /// Makes a screen the main one and remembers it.
    pub(crate) fn choose_main(&mut self, name: &str) -> bool {
        if !self.screens.iter().any(|s| s.output.name() == name) {
            return false;
        }
        self.main_screen = Some(name.into());
        eprintln!("kit-compositor: main screen {name}");
        if let Some(path) = main_file() {
            let written = path
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&path, name));
            if let Err(err) = written {
                eprintln!("kit-compositor: cannot remember the main screen: {err}");
            }
        }
        true
    }

    /// Where new things go: where the pointer is, or the main screen before it has moved.
    pub(crate) fn current_screen(&self) -> usize {
        if self.cursor_seen {
            self.screen_at(self.pos)
        } else {
            self.main_index()
        }
    }

    pub(crate) fn outputs(&self) -> Vec<Output> {
        self.screens.iter().map(|s| s.output.clone()).collect()
    }

    /// Where screen `i` is, in logical pixels.
    pub(crate) fn geometry(&self, i: usize) -> Rectangle<i32, Logical> {
        let output = &self.screens[i.min(self.screens.len() - 1)].output;
        let mode = output.current_mode().map(|m| m.size).unwrap_or_default();
        let size: Size<i32, Logical> = mode.to_f64().to_logical(self.scale()).to_i32_round();
        Rectangle::new(output.current_location(), size)
    }

    /// The screen holding `p`, or the nearest one.
    pub(crate) fn screen_at(&self, p: Point<f64, Logical>) -> usize {
        let away = |i: usize| {
            let g = self.geometry(i).to_f64();
            let dx = (g.loc.x - p.x).max(p.x - (g.loc.x + g.size.w)).max(0.0);
            let dy = (g.loc.y - p.y).max(p.y - (g.loc.y + g.size.h)).max(0.0);
            dx * dx + dy * dy
        };
        (0..self.screens.len())
            .min_by(|&a, &b| away(a).total_cmp(&away(b)))
            .unwrap_or(0)
    }

    /// The part of screen `i` that panels leave free.
    pub(crate) fn zone(&self, i: usize) -> Rectangle<i32, Logical> {
        let i = i.min(self.screens.len() - 1);
        let mut zone = {
            let mut map = layer_map_for_output(&self.screens[i].output);
            map.arrange();
            map.non_exclusive_zone()
        };
        zone.loc += self.geometry(i).loc;
        zone
    }

    /// The width of all the screens together.
    pub(crate) fn span(&self) -> i32 {
        let last = self.geometry(self.screens.len() - 1);
        last.loc.x + last.size.w
    }

    /// Sets the screens side by side, in the order they came.
    pub(crate) fn place_screens(&mut self) {
        let mut x = 0;
        for i in 0..self.screens.len() {
            self.screens[i]
                .output
                .change_current_state(None, None, None, Some((x, 0).into()));
            x += self.geometry(i).size.w;
        }
    }

    /// Nested in another desktop, the screens are equal slices of the one window.
    pub(crate) fn share_window(&mut self, window: Size<i32, Physical>) {
        let count = self.screens.len() as i32;
        let mode = OutMode {
            size: (window.w / count, window.h).into(),
            refresh: NESTED_REFRESH,
        };
        for output in self.outputs() {
            output.change_current_state(Some(mode), Some(Transform::Flipped180), None, None);
            output.set_preferred(mode);
        }
        self.window_size = window;
        self.screens_changed();
    }

    /// Stands in for plugging a monitor in or out, when there is no real one to pull.
    pub(crate) fn pretend_screen(&mut self, plugged: bool) -> bool {
        if self.drm.is_some() {
            return false;
        }
        if plugged {
            if self.screens.len() > 1 {
                return false;
            }
            let output = self.add_screen("second".into());
            output.change_current_state(
                None,
                None,
                Some(self.screens[0].output.current_scale()),
                None,
            );
        } else if !self.remove_screen(1) {
            return false;
        }
        self.share_window(self.window_size);
        true
    }

    /// Takes a screen away. Its windows move to the first one left, its panels are closed.
    pub(crate) fn remove_screen(&mut self, i: usize) -> bool {
        if self.screens.len() < 2 || i >= self.screens.len() {
            return false;
        }
        let width = self.geometry(i).size.w;
        let gone = self.screens.remove(i);
        {
            let mut map = layer_map_for_output(&gone.output);
            let layers: Vec<_> = map.layers().cloned().collect();
            for layer in layers {
                layer.layer_surface().send_close();
                map.unmap_layer(&layer);
            }
        }
        self.lock_surfaces.retain(|(_, o)| *o != gone.output);
        for window in &mut self.windows {
            if window.screen == i {
                // A window placed by hand keeps its place on the screen it lands on.
                window.frame.loc.x -= gone.output.current_location().x;
                window.screen = 0;
            } else if window.screen > i {
                window.screen -= 1;
                window.frame.loc.x -= width;
            }
        }
        self.dh.disable_global::<Demo>(gone.global);
        eprintln!("kit-compositor: screen removed");
        true
    }

    /// Everything that depends on the size or place of a screen.
    pub(crate) fn screens_changed(&mut self) {
        self.place_screens();
        for i in 0..self.screens.len() {
            let size = self.geometry(i).size;
            layer_map_for_output(&self.screens[i].output).arrange();
            for (lock, output) in &self.lock_surfaces {
                if *output == self.screens[i].output {
                    lock.with_pending_state(|s| {
                        s.size = Some((size.w as u32, size.h as u32).into())
                    });
                    lock.send_configure();
                }
            }
        }
        eprintln!("kit-compositor: screens {}", self.screens.len());
        self.pos = {
            let g = self.geometry(self.screen_at(self.pos)).to_f64();
            (
                self.pos
                    .x
                    .clamp(g.loc.x, (g.loc.x + g.size.w - 1.0).max(g.loc.x)),
                self.pos
                    .y
                    .clamp(g.loc.y, (g.loc.y + g.size.h - 1.0).max(g.loc.y)),
            )
                .into()
        };
        self.layout();
    }
}
