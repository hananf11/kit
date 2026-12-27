//! Display scaling. Everything is placed in logical pixels; only drawing uses the screen's own.

use std::path::PathBuf;

use smithay::{
    desktop::layer_map_for_output,
    output::Scale,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    wayland::{
        compositor::with_states,
        fractional_scale::{FractionalScaleHandler, with_fractional_scale},
    },
};

use crate::Demo;

/// Where the chosen factor is kept between sessions.
pub(crate) fn saved() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("KIT_SCALE_FILE") {
        return Some(path.into());
    }
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(config.join("kit/scale"))
}

/// The factors chosen for single screens, by name, beside the one for all of them.
fn chosen() -> Vec<(String, f64)> {
    let text = saved()
        .and_then(|p| std::fs::read_to_string(p.with_file_name("scales")).ok())
        .unwrap_or_default();
    text.lines()
        .filter_map(|line| {
            let (name, factor) = line.split_once(' ')?;
            Some((name.to_owned(), factor.parse().ok()?))
        })
        .collect()
}

fn write(path: &std::path::Path, text: &str) {
    let written = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(path, text));
    if let Err(err) = written {
        eprintln!("kit-compositor: cannot remember the scale: {err}");
    }
}

impl Demo {
    /// The main screen's factor.
    pub(crate) fn scale(&self) -> f64 {
        self.scale_of(self.main_index())
    }

    pub(crate) fn scale_of(&self, i: usize) -> f64 {
        let screen = &self.screens[i.min(self.screens.len() - 1)];
        screen.output.current_scale().fractional_scale()
    }

    /// Takes the screen's saved factor, the one for all screens, or `default` on a first run.
    pub(crate) fn restore_scale(&mut self, i: usize, default: f64) {
        let name = self.screens[i].output.name();
        let all = || {
            let text = std::fs::read_to_string(saved()?).ok()?;
            text.trim().parse().ok()
        };
        let factor = chosen()
            .into_iter()
            .find(|c| c.0 == name)
            .map(|c| c.1)
            .or_else(all)
            .unwrap_or(default);
        self.set_scale(Some(i), factor);
    }

    /// From 100% to 300%, in the steps the fractional-scale protocol can express. `None` is
    /// every screen.
    pub(crate) fn set_scale(&mut self, only: Option<usize>, factor: f64) -> bool {
        if !(1.0..=3.0).contains(&factor) {
            return false;
        }
        let factor = (factor * 120.0).round() / 120.0;
        for (i, output) in self.outputs().into_iter().enumerate() {
            if only.is_none_or(|only| only == i) {
                output.change_current_state(None, None, Some(Scale::Fractional(factor)), None);
                eprintln!("kit-compositor: scale {factor:.3} on {}", output.name());
            }
        }
        for (i, output) in self.outputs().into_iter().enumerate() {
            let map = layer_map_for_output(&output);
            for layer in map.layers() {
                self.prefer_scale(layer.wl_surface(), self.scale_of(i));
            }
            for (lock, on) in &self.lock_surfaces {
                if *on == output {
                    self.prefer_scale(lock.wl_surface(), self.scale_of(i));
                }
            }
        }
        self.screens_changed();
        true
    }

    /// Remembers a factor the user chose, for one screen by name or for all of them.
    pub(crate) fn choose_scale(&mut self, name: Option<&str>, factor: f64) -> bool {
        let only = match name {
            Some(name) => {
                let Some(i) = self.screens.iter().position(|s| s.output.name() == name) else {
                    return false;
                };
                Some(i)
            }
            None => None,
        };
        if !self.set_scale(only, factor) {
            return false;
        }
        let Some(path) = saved() else { return true };
        let mut each = chosen();
        match name {
            Some(name) => {
                each.retain(|c| c.0 != name);
                each.push((name.to_owned(), factor));
            }
            None => {
                each.clear();
                write(&path, &factor.to_string());
            }
        }
        let lines: String = each.iter().map(|c| format!("{} {}\n", c.0, c.1)).collect();
        write(&path.with_file_name("scales"), &lines);
        true
    }

    pub(crate) fn prefer_scale(&self, surface: &WlSurface, factor: f64) {
        with_states(surface, |states| {
            with_fractional_scale(states, |fractional| fractional.set_preferred_scale(factor));
        });
    }
}

impl FractionalScaleHandler for Demo {
    fn new_fractional_scale(&mut self, surface: WlSurface) {
        // The main screen's until it is known where the surface goes.
        self.prefer_scale(&surface, self.scale());
    }
}
