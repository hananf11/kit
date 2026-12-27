//! The pointer's picture: the system's cursor theme, or whatever the app under it asks for.

use std::collections::HashMap;

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{
                Kind,
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
                surface::render_elements_from_surface_tree,
            },
            gles::GlesRenderer,
        },
    },
    input::{
        pointer::{CursorIcon, CursorImageStatus, CursorImageSurfaceData},
        tablet::TabletSeatHandler,
    },
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Physical, Point, Rectangle, Transform},
    wayland::compositor::with_states,
};

use crate::{Demo, Elem};

/// The size Adwaita is drawn at on a screen at 100%.
const SIZE: u32 = 24;

pub struct Image {
    buffer: MemoryRenderBuffer,
    hotspot: (i32, i32),
    pixels: (i32, i32),
}

#[derive(Default)]
pub struct Cursors {
    loaded: HashMap<(CursorIcon, u32), Option<std::rc::Rc<Image>>>,
}

fn theme() -> String {
    std::env::var("XCURSOR_THEME").unwrap_or_else(|_| "Adwaita".into())
}

/// The frame of `icon` closest to `size`, from the theme or the ones it falls back to.
fn load(icon: CursorIcon, size: u32) -> Option<Image> {
    let theme = xcursor::CursorTheme::load(&theme());
    let path = std::iter::once(icon.name())
        .chain(icon.alt_names().iter().copied())
        .find_map(|name| theme.load_icon(name))?;
    let images = xcursor::parser::parse_xcursor(&std::fs::read(path).ok()?)?;
    let image = images.into_iter().min_by_key(|i| i.size.abs_diff(size))?;
    let (w, h) = (image.width as i32, image.height as i32);
    // Premultiplied, blue first: what ARGB8888 is in memory.
    let buffer = MemoryRenderBuffer::from_slice(
        &image.pixels_rgba_to_bgra(),
        Fourcc::Argb8888,
        (w, h),
        1,
        Transform::Normal,
        None,
    );
    Some(Image {
        buffer,
        hotspot: (image.xhot as i32, image.yhot as i32),
        pixels: (w, h),
    })
}

trait Bgra {
    fn pixels_rgba_to_bgra(&self) -> Vec<u8>;
}

impl Bgra for xcursor::parser::Image {
    fn pixels_rgba_to_bgra(&self) -> Vec<u8> {
        // The remainder of a truncated image is dropped, as chunks_exact did.
        self.pixels_rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[2], p[1], p[0], p[3]])
            .collect()
    }
}

impl Demo {
    pub(crate) fn set_cursor(&mut self, status: CursorImageStatus) {
        if let CursorImageStatus::Named(icon) = status
            && self.log_ptr
        {
            eprintln!("kit-compositor: cursor {}", icon.name());
        }
        self.cursor = status;
    }

    pub(crate) fn cursor_elements(
        &mut self,
        r: &mut GlesRenderer,
        out: &mut Vec<Elem<GlesRenderer>>,
        view: Point<i32, smithay::utils::Logical>,
    ) {
        if !self.cursor_seen {
            return;
        }
        let factor = self.scale();
        let pos = self.pos - view.to_f64();
        let at = |hot: (i32, i32)| -> Point<f64, Physical> {
            (
                pos.x * factor - f64::from(hot.0),
                pos.y * factor - f64::from(hot.1),
            )
                .into()
        };
        // Kit's own shapes, for moving and resizing windows, win over what an app asked for.
        let status = self
            .window_cursor()
            .map_or_else(|| self.cursor.clone(), CursorImageStatus::Named);
        match status {
            CursorImageStatus::Hidden => {}
            CursorImageStatus::Surface(surface) => {
                let hot = hotspot(&surface);
                let hot = (
                    (f64::from(hot.0) * factor) as i32,
                    (f64::from(hot.1) * factor) as i32,
                );
                let at = at(hot).to_i32_round();
                out.extend(render_elements_from_surface_tree(
                    r,
                    &surface,
                    at,
                    factor,
                    1.0,
                    Kind::Cursor,
                ));
            }
            CursorImageStatus::Named(icon) => {
                let size = (f64::from(SIZE) * factor).round() as u32;
                let image = self
                    .cursors
                    .loaded
                    .entry((icon, size))
                    .or_insert_with(|| {
                        load(icon, size)
                            .or_else(|| load(CursorIcon::Default, size))
                            .map(std::rc::Rc::new)
                    })
                    .clone();
                let Some(image) = image else { return };
                let (w, h) = image.pixels;
                let whole = Some(Rectangle::from_size((f64::from(w), f64::from(h)).into()));
                // The picture is already in screen pixels, so it is shown at its logical size.
                let shown = Some(
                    (
                        (f64::from(w) / factor).round() as i32,
                        (f64::from(h) / factor).round() as i32,
                    )
                        .into(),
                );
                if let Ok(element) = MemoryRenderBufferRenderElement::from_buffer(
                    r,
                    at(image.hotspot),
                    &image.buffer,
                    None,
                    whole,
                    shown,
                    Kind::Cursor,
                ) {
                    out.push(Elem::Mem(element));
                }
            }
        }
    }
}

fn hotspot(surface: &WlSurface) -> (i32, i32) {
    with_states(surface, |states| {
        states
            .data_map
            .get::<CursorImageSurfaceData>()
            .and_then(|data| data.lock().ok())
            .map_or((0, 0), |attributes| {
                (attributes.hotspot.x, attributes.hotspot.y)
            })
    })
}

// Needed for apps to ask for a cursor by name; Kit has no tablets.
impl TabletSeatHandler for Demo {
    type ToolFocus = WlSurface;
}
