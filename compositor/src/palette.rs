//! The colours of window frames, taken from the active theme as it changes.

use std::{path::PathBuf, time::SystemTime};

use crate::Demo;

#[derive(Clone, Copy, PartialEq)]
pub struct Palette {
    pub surface: u32,
    pub muted: u32,
    pub accent: u32,
    pub danger: u32,
}

impl Default for Palette {
    // Dusk, until a theme has been read.
    fn default() -> Self {
        Self {
            surface: 0x35303f,
            muted: 0xb8aec2,
            accent: 0xf6b76b,
            danger: 0xe57373,
        }
    }
}

/// `"name":"#rrggbb"` in the file Kit writes for the shell.
fn colour(text: &str, name: &str) -> Option<u32> {
    let start = text.find(&format!("\"{name}\":\"#"))? + name.len() + 5;
    u32::from_str_radix(text.get(start..start + 6)?, 16).ok()
}

fn live() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("KIT_LIVE") {
        return Some(path.into());
    }
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(data.join("kit/live.json"))
}

impl Demo {
    /// Cheap enough to run twice a second: the file is only read when it has changed.
    pub(crate) fn follow_theme(&mut self) {
        let Some(path) = live() else { return };
        let changed: Option<SystemTime> = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        if changed == self.theme_read {
            return;
        }
        self.theme_read = changed;
        let Ok(text) = std::fs::read_to_string(&path) else {
            return;
        };
        let animate = !text.contains("\"animations\":false");
        if animate != self.animate {
            eprintln!(
                "kit-compositor: animations {}",
                if animate { "on" } else { "off" }
            );
            self.animate = animate;
        }
        let old = self.palette;
        self.palette = Palette {
            surface: colour(&text, "surface").unwrap_or(old.surface),
            muted: colour(&text, "muted").unwrap_or(old.muted),
            accent: colour(&text, "accent").unwrap_or(old.accent),
            danger: colour(&text, "danger").unwrap_or(old.danger),
        };
        if self.palette != old {
            for window in &mut self.windows {
                window.bar.clear();
            }
        }
    }
}
