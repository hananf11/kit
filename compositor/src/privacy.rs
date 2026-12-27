//! The recording indicator: the microphone or camera is in use. The compositor draws it, over
//! everything including the lock screen, so no part can hide or remove it.

use std::{
    fs,
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use crate::*;

const MIC: u8 = 1;
const CAMERA: u8 = 2;
const MUTED: u8 = 4;
/// Stays this long after use ends, so a brief recording cannot slip past.
const LINGER: Duration = Duration::from_secs(3);
/// Used for nothing else, and not themeable: a theme must not be able to hide it.
const COLOUR: [f32; 3] = [0.95, 0.45, 0.05];
const HEIGHT: i32 = 24;
/// Room for each icon in the pill.
const SLOT: i32 = 26;

#[derive(Default)]
pub struct Privacy {
    now: Arc<AtomicU8>,
    drawn: Option<((u8, u64), MemoryRenderBuffer)>,
}

fn pactl(args: &[&str]) -> String {
    Command::new("pactl")
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

/// Whether anything records from a source that is not just an output being listened back to.
fn microphone() -> bool {
    let streams = pactl(&["list", "short", "source-outputs"]);
    if streams.trim().is_empty() {
        return false;
    }
    let sources = pactl(&["list", "short", "sources"]);
    let monitors: Vec<&str> = sources
        .lines()
        .filter_map(|l| {
            let mut fields = l.split_whitespace();
            let id = fields.next()?;
            fields.next()?.ends_with(".monitor").then_some(id)
        })
        .collect();
    streams
        .lines()
        .filter_map(|l| l.split_whitespace().nth(1))
        .any(|source| !monitors.contains(&source))
}

/// Whether any process we may look at has a camera open.
fn camera(prefix: &str) -> bool {
    let Ok(processes) = fs::read_dir("/proc") else {
        return false;
    };
    processes.flatten().any(|process| {
        fs::read_dir(process.path().join("fd")).is_ok_and(|fds| {
            fds.flatten().any(|fd| {
                fs::read_link(fd.path()).is_ok_and(|to| to.to_string_lossy().starts_with(prefix))
            })
        })
    })
}

impl Privacy {
    /// Looks once a second, away from the thread that draws.
    pub(crate) fn watch() -> Self {
        let privacy = Self::default();
        let now = privacy.now.clone();
        let prefix = std::env::var("KIT_CAMERA_PREFIX").unwrap_or_else(|_| "/dev/video".into());
        thread::spawn(move || {
            let mut heard: Option<Instant> = None;
            let mut seen: Option<Instant> = None;
            loop {
                if microphone() {
                    heard = Some(Instant::now());
                }
                if camera(&prefix) {
                    seen = Some(Instant::now());
                }
                let recent = |at: Option<Instant>| at.is_some_and(|at| at.elapsed() < LINGER);
                let mut state = 0;
                if recent(heard) {
                    state |= MIC;
                    if pactl(&["get-source-mute", "@DEFAULT_SOURCE@"]).contains("yes") {
                        state |= MUTED;
                    }
                }
                if recent(seen) {
                    state |= CAMERA;
                }
                if now.swap(state, Ordering::Relaxed) != state {
                    eprintln!(
                        "kit-compositor: recording microphone={} camera={}",
                        state & MIC != 0,
                        state & CAMERA != 0
                    );
                }
                thread::sleep(Duration::from_secs(1));
            }
        });
        privacy
    }
}

/// How white the icon is at a point measured from the middle of its slot.
fn icon(which: u8, muted: bool, x: f32, y: f32) -> f32 {
    let stroke = |distance: f32| (1.3 - distance).clamp(0.0, 1.0);
    let fill = |distance: f32| (0.5 - distance).clamp(0.0, 1.0);
    if which == CAMERA {
        let body = (x + 2.0).abs().max(y.abs() * 1.4) - 6.0;
        let lens = (x - 6.0).abs().max(y.abs() - (x - 3.0) * 0.8) - 3.0;
        return fill(body).max(fill(lens));
    }
    // A capsule, the cradle under it and the stem.
    let capsule = x.hypot(y - y.clamp(-5.0, -1.0)) - 3.0;
    let cradle = if y >= -1.0 {
        stroke((x.hypot(y + 1.0) - 6.0).abs())
    } else {
        0.0
    };
    let stem = if (5.0..=8.0).contains(&y) {
        stroke(x.abs())
    } else {
        0.0
    };
    let slash = if muted && x.abs() <= 7.0 {
        stroke((x - y).abs() / 1.414)
    } else {
        0.0
    };
    fill(capsule).max(cradle).max(stem).max(slash)
}

fn pill(state: u8, factor: f64) -> (MemoryRenderBuffer, i32) {
    let icons: Vec<u8> = [MIC, CAMERA]
        .into_iter()
        .filter(|i| state & i != 0)
        .collect();
    let width = SLOT * icons.len() as i32 + 12;
    let k = factor as f32;
    let (w, h) = (
        (f64::from(width) * factor).round() as i32,
        (f64::from(HEIGHT) * factor).round() as i32,
    );
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let radius = HEIGHT as f32 / 2.0;
    for py in 0..h {
        for px in 0..w {
            let (x, y) = ((px as f32 + 0.5) / k, (py as f32 + 0.5) / k);
            let along = x.clamp(radius, width as f32 - radius);
            let inside = (radius - (x - along).hypot(y - radius) + 0.5).clamp(0.0, 1.0);
            let white = icons.iter().enumerate().fold(0.0f32, |most, (n, &which)| {
                let middle = 6.0 + SLOT as f32 * (n as f32 + 0.5);
                most.max(icon(which, state & MUTED != 0, x - middle, y - radius))
            });
            let at = ((py * w + px) * 4) as usize;
            // Argb8888, premultiplied: B G R A.
            for (byte, channel) in [2, 1, 0].into_iter().enumerate() {
                let colour = COLOUR[channel] * (1.0 - white) + white;
                pixels[at + byte] = (colour * inside * 255.0) as u8;
            }
            pixels[at + 3] = (inside * 255.0) as u8;
        }
    }
    let buffer = MemoryRenderBuffer::from_slice(
        &pixels,
        smithay::backend::allocator::Fourcc::Argb8888,
        (w, h),
        1,
        Transform::Normal,
        None,
    );
    (buffer, width)
}

impl Demo {
    pub(crate) fn privacy_elements(
        &mut self,
        r: &mut GlesRenderer,
        out: &mut Vec<Elem<GlesRenderer>>,
    ) {
        let state = self.privacy.now.load(Ordering::Relaxed);
        if state & (MIC | CAMERA) == 0 {
            return;
        }
        let factor = self.scale();
        let key = (state, factor.to_bits());
        if self.privacy.drawn.as_ref().is_none_or(|(k, _)| *k != key) {
            self.privacy.drawn = Some((key, pill(state, factor).0));
        }
        let Some((_, buffer)) = &self.privacy.drawn else {
            return;
        };
        // Right of the workspaces, clear of the status icons.
        let at: Point<f64, Logical> = (f64::from(self.screen().w) * 0.66, 6.0).into();
        let element = MemoryRenderBufferRenderElement::from_buffer(
            r,
            at.to_physical(factor),
            buffer,
            None,
            None,
            None,
            Kind::Unspecified,
        );
        match element {
            Ok(element) => out.push(Elem::Mem(element)),
            Err(err) => eprintln!("kit-compositor: cannot draw the recording indicator: {err}"),
        }
    }
}
