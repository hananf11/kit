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

impl Demo {
    pub(crate) fn scale(&self) -> f64 {
        self.screens[0].output.current_scale().fractional_scale()
    }

    /// Takes the saved factor, or `default` on a first run.
    pub(crate) fn restore_scale(&mut self, default: f64) {
        let factor = saved()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| t.trim().parse().ok())
            .unwrap_or(default);
        self.set_scale(factor);
    }

    /// From 100% to 300%, in the steps the fractional-scale protocol can express.
    pub(crate) fn set_scale(&mut self, factor: f64) -> bool {
        if !(1.0..=3.0).contains(&factor) {
            return false;
        }
        let factor = (factor * 120.0).round() / 120.0;
        for output in self.outputs() {
            output.change_current_state(None, None, Some(Scale::Fractional(factor)), None);
        }
        eprintln!("kit-compositor: scale {factor:.3}");
        let mut surfaces: Vec<WlSurface> = self
            .windows
            .iter()
            .filter_map(|w| w.window.toplevel().map(|t| t.wl_surface().clone()))
            .chain(
                self.lock_surfaces
                    .iter()
                    .map(|(l, _)| l.wl_surface().clone()),
            )
            .collect();
        for output in self.outputs() {
            let map = layer_map_for_output(&output);
            surfaces.extend(map.layers().map(|l| l.wl_surface().clone()));
        }
        for surface in &surfaces {
            self.prefer_scale(surface);
        }
        self.screens_changed();
        true
    }

    /// Remembers a factor the user chose.
    pub(crate) fn choose_scale(&mut self, factor: f64) -> bool {
        if !self.set_scale(factor) {
            return false;
        }
        if let Some(path) = saved() {
            let written = path
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&path, factor.to_string()));
            if let Err(err) = written {
                eprintln!("kit-compositor: cannot remember the scale: {err}");
            }
        }
        true
    }

    fn prefer_scale(&self, surface: &WlSurface) {
        let factor = self.scale();
        with_states(surface, |states| {
            with_fractional_scale(states, |fractional| fractional.set_preferred_scale(factor));
        });
    }
}

impl FractionalScaleHandler for Demo {
    fn new_fractional_scale(&mut self, surface: WlSurface) {
        self.prefer_scale(&surface);
    }
}
