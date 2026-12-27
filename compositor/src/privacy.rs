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
/// As the bar's own status icons: their size, the gap between them and from the top.
const SIZE: i32 = 18;
const GAP: i32 = 12;
const TOP: i32 = 9;
/// From the screen's edge to what the bar calls the group's width, plus the gap still to add.
const EDGE: i32 = 16;
/// Phosphor's icons as 72 by 72 coverage masks.
const MASK: usize = 72;
const MICROPHONE: &[u8] = include_bytes!("../icons/microphone.a8");
const MICROPHONE_OFF: &[u8] = include_bytes!("../icons/microphone-slash.a8");
const VIDEO: &[u8] = include_bytes!("../icons/video-camera.a8");

#[derive(Default)]
pub struct Privacy {
    now: Arc<AtomicU8>,
    /// How wide the bar says its right-hand group is, so the icons sit to its left.
    pub(crate) beside: i32,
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

fn icons(state: u8) -> Vec<&'static [u8]> {
    let mic = if state & MUTED != 0 {
        MICROPHONE_OFF
    } else {
        MICROPHONE
    };
    [(MIC, mic), (CAMERA, VIDEO)]
        .into_iter()
        .filter_map(|(bit, mask)| (state & bit != 0).then_some(mask))
        .collect()
}

fn draw(state: u8, factor: f64) -> MemoryRenderBuffer {
    let icons = icons(state);
    let size = (f64::from(SIZE) * factor).round() as usize;
    let step = (f64::from(SIZE + GAP) * factor).round() as usize;
    let wide = step * icons.len();
    let mut pixels = vec![0u8; wide * size * 4];
    for (n, mask) in icons.iter().enumerate() {
        for y in 0..size {
            for x in 0..size {
                // The average of the mask under this pixel.
                let span = |at: usize| {
                    (
                        at * MASK / size,
                        ((at + 1) * MASK / size).max(at * MASK / size + 1),
                    )
                };
                let ((x0, x1), (y0, y1)) = (span(x), span(y));
                let sum: u32 = (y0..y1)
                    .flat_map(|my| (x0..x1).map(move |mx| u32::from(mask[my * MASK + mx])))
                    .sum();
                let cover = sum as f32 / ((x1 - x0) * (y1 - y0)) as f32 / 255.0;
                let at = (y * wide + n * step + x) * 4;
                // Argb8888, premultiplied: B G R A.
                for (byte, channel) in [2, 1, 0].into_iter().enumerate() {
                    pixels[at + byte] = (COLOUR[channel] * cover * 255.0).round() as u8;
                }
                pixels[at + 3] = (cover * 255.0).round() as u8;
            }
        }
    }
    MemoryRenderBuffer::from_slice(
        &pixels,
        smithay::backend::allocator::Fourcc::Argb8888,
        (wide as i32, size as i32),
        1,
        Transform::Normal,
        None,
    )
}

impl Demo {
    pub(crate) fn privacy_elements(
        &mut self,
        r: &mut GlesRenderer,
        out: &mut Vec<Elem<GlesRenderer>>,
        view: Point<i32, Logical>,
    ) {
        let state = self.privacy.now.load(Ordering::Relaxed);
        if state & (MIC | CAMERA) == 0 {
            return;
        }
        let factor = self.scale();
        let key = (state, factor.to_bits());
        if self.privacy.drawn.as_ref().is_none_or(|(k, _)| *k != key) {
            self.privacy.drawn = Some((key, draw(state, factor)));
        }
        let Some((_, buffer)) = &self.privacy.drawn else {
            return;
        };
        // Whatever the bar reports, the icons stay on screen.
        let main = self.geometry(self.main_index());
        let screen = main.size.w;
        let beside = self.privacy.beside.clamp(0, screen / 3);
        let x = screen - EDGE - beside + GAP - icons(state).len() as i32 * (SIZE + GAP);
        let at: Point<f64, Logical> = (f64::from(x), f64::from(TOP)).into();
        // Drawn in the screen's own pixels: all of them, shown at the logical size.
        let count = icons(state).len() as i32;
        let pixels = |logical: i32| (f64::from(logical) * factor).round();
        let whole =
            Rectangle::from_size((f64::from(count) * pixels(SIZE + GAP), pixels(SIZE)).into());
        let shown = (count * (SIZE + GAP), SIZE).into();
        let element = MemoryRenderBufferRenderElement::from_buffer(
            r,
            (at + (main.loc - view).to_f64()).to_physical(factor),
            buffer,
            None,
            Some(whole),
            Some(shown),
            Kind::Unspecified,
        );
        match element {
            Ok(element) => out.push(Elem::Mem(element)),
            Err(err) => eprintln!("kit-compositor: cannot draw the recording indicator: {err}"),
        }
    }
}
