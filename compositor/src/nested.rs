//! Running inside another desktop, as one window. This is how Kit is tried and tested.

use crate::*;
use smithay::{
    backend::renderer::{
        Color32F, Frame as _, Renderer,
        element::utils::{CropRenderElement, Relocate, RelocateRenderElement},
        gles::{GlesError, GlesTarget},
        utils::draw_render_elements,
    },
    utils::Size,
};

/// Bytes in one pixel of a screenshot.
const PIXEL: i32 = 4;

pub(crate) fn start(
    event_loop: &mut EventLoop<'static, Demo>,
    state: &mut Demo,
) -> Result<(), Box<dyn std::error::Error>> {
    let handle = event_loop.handle();
    let (mut backend, winit_source) = winit::init::<GlesRenderer>()?;
    state.add_screen("winit".into());
    state.share_window(backend.window_size());
    state.restore_scale(0, 1.0);
    state.restore_input();
    handle.insert_source(winit_source, move |event, _, s| match event {
        WinitEvent::Resized { size, .. } => s.share_window(size),
        WinitEvent::Input(InputEvent::PointerMotionAbsolute { event }) => {
            let size = s.window_size;
            let (x, y) = (event.x_transformed(size.w), event.y_transformed(size.h));
            let slices = s.slices();
            let under = slices
                .iter()
                .rev()
                .find(|(_, slice)| x >= f64::from(slice.loc.x));
            let Some(&(i, slice)) = under.or(slices.first()) else {
                return;
            };
            let factor = s.scale_of(i);
            let within: Point<f64, Logical> =
                ((x - f64::from(slice.loc.x)) / factor, y / factor).into();
            let at = s.geometry(i).loc.to_f64() + within;
            s.pointer_motion(at, Event::time(&event));
        }
        WinitEvent::Input(InputEvent::PointerAxis { event }) => s.pointer_axis::<WinitInput>(event),
        WinitEvent::Input(InputEvent::PointerButton { event }) => {
            s.pointer_button(event.button_code(), event.state(), Event::time(&event));
        }
        WinitEvent::Input(InputEvent::Keyboard { event }) => {
            s.key(event.key_code(), event.state(), Event::time(&event));
        }
        WinitEvent::Redraw => {
            let size = backend.window_size();
            // A frame that fails is logged and skipped. The next redraw is still asked for.
            match backend.bind() {
                Ok((renderer, mut fb)) => {
                    if let Err(err) = s.draw_window(renderer, &mut fb, size) {
                        eprintln!("kit-compositor: drawing a frame: {err}");
                    }
                }
                Err(err) => eprintln!("kit-compositor: preparing a frame: {err}"),
            }
            if let Err(err) = backend.submit(Some(&[Rectangle::from_size(size)])) {
                eprintln!("kit-compositor: showing a frame: {err}");
            }
            if !s.captures.is_empty() {
                // Re-render the scene into the bound back buffer (no swap) and read it back, so
                // the read-back never interferes with the presented frame.
                match backend.bind() {
                    Ok((renderer, mut fb)) => {
                        if let Err(err) = s.draw_window(renderer, &mut fb, size) {
                            eprintln!("kit-compositor: drawing a screenshot: {err}");
                        }
                        for frame in std::mem::take(&mut s.captures) {
                            let region = Rectangle::<i32, smithay::utils::Buffer>::from_size(
                                (size.w, size.h).into(),
                            );
                            let mapping = renderer
                                .copy_framebuffer(&fb, region, Fourcc::Argb8888)
                                .ok();
                            let flipped = mapping.as_ref().is_some_and(|m| {
                                smithay::backend::renderer::TextureMapping::flipped(m)
                            });
                            let data = mapping.as_ref().and_then(|m| renderer.map_texture(m).ok());
                            let done = data.is_some_and(|d| {
                                smithay::wayland::shm::with_buffer_contents_mut(
                                    &frame.buffer(),
                                    |ptr, len, bd| {
                                        let (w, h) = (bd.width.min(size.w), bd.height.min(size.h));
                                        for y in 0..h {
                                            let sy = if flipped { size.h - 1 - y } else { y };
                                            let (src, dst) = (
                                                (sy * size.w * PIXEL) as usize,
                                                (bd.offset + y * bd.stride) as usize,
                                            );
                                            let n = (w * PIXEL) as usize;
                                            if dst + n > len || src + n > d.len() {
                                                return false;
                                            }
                                            unsafe {
                                                std::ptr::copy_nonoverlapping(
                                                    d.as_ptr().add(src),
                                                    ptr.add(dst),
                                                    n,
                                                )
                                            };
                                        }
                                        true
                                    },
                                )
                                .unwrap_or(false)
                            });
                            if done {
                                eprintln!("kit-compositor: screencopy frame done");
                                frame.success(Transform::Normal, None, s.start.elapsed());
                            } else {
                                frame.fail(CaptureFailureReason::BufferConstraints);
                            }
                        }
                    }
                    Err(err) => {
                        eprintln!("kit-compositor: preparing a screenshot: {err}");
                        for frame in std::mem::take(&mut s.captures) {
                            frame.fail(CaptureFailureReason::Unknown);
                        }
                    }
                }
            }
            s.popups.cleanup();
            s.send_frames();
            let _ = s.dh.flush_clients();
            backend.window().request_redraw();
        }
        WinitEvent::CloseRequested => s.signal.stop(),
        _ => {}
    })?;
    Ok(())
}

impl Demo {
    /// Draws every screen into its part of the window, all of it: reusing old buffers can leave a
    /// frame with nothing to draw, and swapping it killed the compositor on lock under software
    /// EGL.
    fn draw_window(
        &mut self,
        renderer: &mut GlesRenderer,
        fb: &mut GlesTarget<'_>,
        size: Size<i32, Physical>,
    ) -> Result<(), GlesError> {
        let screens: Vec<_> = self
            .slices()
            .into_iter()
            .map(|(i, slice)| (slice, self.scale_of(i), self.elements(renderer, i)))
            .collect();
        let whole = Rectangle::from_size(size);
        let mut frame = renderer.render(fb, size, Transform::Flipped180)?;
        frame.clear(Color32F::from(col(BACKGROUND)), &[whole])?;
        for (slice, factor, elements) in screens {
            let factor = Scale::from(factor);
            let placed: Vec<_> = elements
                .into_iter()
                .filter_map(|e| {
                    let moved =
                        RelocateRenderElement::from_element(e, slice.loc, Relocate::Relative);
                    CropRenderElement::from_element(moved, factor, slice)
                })
                .collect();
            draw_render_elements(&mut frame, factor, &placed, &[whole])?;
        }
        frame.finish().map(|_| ())
    }
}
