//! Display scaling. Everything is placed in logical pixels; only drawing uses the screen's own.

use std::path::PathBuf;

use smithay::{
    desktop::layer_map_for_output,
    output::Scale,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Size},
    wayland::{
        compositor::with_states,
        fractional_scale::{FractionalScaleHandler, with_fractional_scale},
    },
};

use crate::Demo;

/// Where the chosen factor is kept between sessions.
fn saved() -> Option<PathBuf> {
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
        self.output.current_scale().fractional_scale()
    }

    /// The screen's size in the pixels windows and the pointer are placed in.
    pub(crate) fn screen(&self) -> Size<i32, Logical> {
        let mode = self
            .output
            .current_mode()
            .map(|m| m.size)
            .unwrap_or_default();
        mode.to_f64().to_logical(self.scale()).to_i32_round()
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
        self.output
            .change_current_state(None, None, Some(Scale::Fractional(factor)), None);
        eprintln!("kit-compositor: scale {factor:.3}");
        let surfaces: Vec<WlSurface> = self
            .windows
            .iter()
            .filter_map(|w| w.window.toplevel().map(|t| t.wl_surface().clone()))
            .chain(
                layer_map_for_output(&self.output)
                    .layers()
                    .map(|l| l.wl_surface().clone()),
            )
            .chain(self.lock_surfaces.iter().map(|l| l.wl_surface().clone()))
            .collect();
        for surface in &surfaces {
            self.prefer_scale(surface);
        }
        let screen = self.screen();
        for lock in &self.lock_surfaces {
            lock.with_pending_state(|s| s.size = Some((screen.w as u32, screen.h as u32).into()));
            lock.send_configure();
        }
        layer_map_for_output(&self.output).arrange();
        self.layout();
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
