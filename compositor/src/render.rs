//! What goes on screen, back to front, and the window title bars.

use crate::*;

impl Demo {
    /// The window and title-bar button under the pointer.
    pub(crate) fn button_at(&self, p: Point<f64, Logical>) -> Option<(usize, usize)> {
        if self.locked || self.layer_focus(p).is_some() {
            return None;
        }
        let i = self.hit(p)?;
        let f = self.windows[i].frame;
        let (x, y) = ((p.x - f.loc.x as f64) as f32, (p.y - f.loc.y as f64) as f32);
        if y >= TITLE as f32 {
            return None;
        }
        (0..3)
            .find(|&n| (x - button_centre(f.size.w, n)).abs() <= 13.0)
            .map(|n| (i, n))
    }

    pub(crate) fn press_button(&mut self, i: usize, button: usize) {
        let mut window = self.windows.remove(i);
        match button {
            0 => {
                if let Some(t) = window.window.toplevel() {
                    t.send_close();
                }
                self.windows.push(window);
            }
            1 => {
                // Taken first: restoring sets the frame itself, so `layout` would see no change.
                let shown = window.drawn().0;
                match window.restore.take() {
                    Some((place, frame)) if window.place == Place::Max => {
                        (window.place, window.frame) = (place, frame)
                    }
                    _ => {
                        window.restore = Some((window.place, window.frame));
                        window.place = Place::Max;
                    }
                }
                Self::glide(&mut window, shown, self.animate);
                self.windows.push(window);
            }
            // Lowest in the stack, so Alt+Tab brings it straight back.
            _ => {
                window.minimised = true;
                self.windows.insert(0, window);
            }
        }
        eprintln!("kit-compositor: title button {button}");
        self.layout();
    }

    pub(crate) fn title_bar(&mut self, i: usize, factor: f64) -> MemoryRenderBuffer {
        let focused = Some(i) == self.top();
        let hovered = self.button_at(self.pos).filter(|h| h.0 == i).map(|h| h.1);
        let palette = self.palette;
        let w = &mut self.windows[i];
        let key = (w.frame.size.w, focused, hovered, factor.to_bits());
        if let Some((b, _)) = w.bar.iter().find(|(_, k)| *k == key) {
            return b.clone();
        }
        let width = key.0;
        let k_ = factor as f32;
        let (px_w, px_h) = (
            (width as f64 * factor).round() as i32,
            (TITLE as f64 * factor).round() as i32,
        );
        let border = col(if focused {
            palette.accent
        } else {
            palette.surface
        });
        let fill = col(palette.surface);
        let dot = col(palette.muted);
        let mut px = vec![0u8; (px_w * px_h * 4) as usize];
        // Coverage of a rounded-top rectangle inset by `inset`, with a 1px soft edge.
        let cover = |x: f32, y: f32, inset: f32| -> f32 {
            let r = (RADIUS as f32 - inset).max(0.0);
            let (x0, x1, y0) = (inset, width as f32 - inset, inset);
            let (cx, cy) = (x.clamp(x0 + r, x1 - r), y.max(y0 + r));
            let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
            let edge = (x - x0).min(x1 - x).min(y - y0);
            if y > y0 + r {
                return ((edge + 0.5).clamp(0.0, 1.0)).min(1.0);
            }
            (r - d + 0.5)
                .clamp(0.0, 1.0)
                .min((edge + 0.5).clamp(0.0, 1.0))
        };
        for y in 0..px_h {
            for x in 0..px_w {
                let (fx, fy) = ((x as f32 + 0.5) / k_, (y as f32 + 0.5) / k_);
                let outer = cover(fx, fy, 0.0);
                let inner = cover(fx, fy, BORDER as f32);
                let mut c = [0.0f32; 3];
                for k in 0..3 {
                    c[k] = border[k] * (outer - inner) + fill[k] * inner;
                }
                // Close, maximise, minimise, from the right.
                for n in 0..3 {
                    let (dx, dy) = (fx - button_centre(width, n), fy - TITLE as f32 / 2.0);
                    if hovered == Some(n) {
                        let disc = (11.5 - dx.hypot(dy)).clamp(0.0, 1.0) * inner;
                        let under = if n == 0 { col(palette.danger) } else { dot };
                        let strength = if n == 0 { 1.0 } else { 0.3 };
                        for k in 0..3 {
                            c[k] = c[k] * (1.0 - disc * strength) + under[k] * disc * strength;
                        }
                    }
                    let distance = match n {
                        // A cross: distance to either diagonal.
                        0 => {
                            if dx.abs().max(dy.abs()) <= 4.5 {
                                (dx - dy).abs().min((dx + dy).abs()) / 1.414
                            } else {
                                9.0
                            }
                        }
                        // A square outline.
                        1 => (dx.abs().max(dy.abs()) - 4.0).abs(),
                        // A line low down.
                        _ => {
                            if dx.abs() <= 4.5 {
                                (dy - 3.0).abs()
                            } else {
                                9.0
                            }
                        }
                    };
                    let mark = (1.4 - distance).clamp(0.0, 1.0) * inner;
                    let ink = if hovered == Some(n) && n == 0 {
                        fill
                    } else {
                        dot
                    };
                    for k in 0..3 {
                        c[k] = c[k] * (1.0 - mark) + ink[k] * mark;
                    }
                }
                let a = outer;
                let o = ((y * px_w + x) * 4) as usize;
                // Argb8888 little-endian, premultiplied: B G R A.
                px[o] = (c[2] * 255.0) as u8;
                px[o + 1] = (c[1] * 255.0) as u8;
                px[o + 2] = (c[0] * 255.0) as u8;
                px[o + 3] = (a * 255.0) as u8;
            }
        }
        let buf = MemoryRenderBuffer::from_slice(
            &px,
            smithay::backend::allocator::Fourcc::Argb8888,
            (px_w, px_h),
            1,
            Transform::Normal,
            None,
        );
        w.bar.retain(|(_, k)| k.3 != key.3);
        w.bar.push((buf.clone(), key));
        buf
    }

    /// The picture of one screen, in its own pixels.
    pub(crate) fn elements(
        &mut self,
        r: &mut GlesRenderer,
        screen: usize,
    ) -> Vec<Elem<GlesRenderer>> {
        let view = self.geometry(screen).loc;
        let mut out: Vec<Elem<GlesRenderer>> = Vec::new();
        let factor = self.scale_of(screen);
        let scale = Scale::from(factor);
        self.cursor_elements(r, &mut out, view, factor);
        // Only the main screen says that something is recording.
        if screen == self.main_index() {
            self.privacy_elements(r, &mut out, view);
        }
        if self.locked {
            for (l, output) in &self.lock_surfaces {
                let at = (output.current_location() - view)
                    .to_f64()
                    .to_physical(factor)
                    .to_i32_round::<i32>();
                out.extend(render_elements_from_surface_tree(
                    r,
                    l.wl_surface(),
                    at,
                    factor,
                    1.0,
                    Kind::Unspecified,
                ));
            }
            return out;
        }
        let layers = |out: &mut Vec<Elem<GlesRenderer>>,
                      r: &mut GlesRenderer,
                      wanted: &[Layer],
                      output: &Output,
                      shift: Point<f64, Logical>| {
            let map = layer_map_for_output(output);
            for &layer in wanted {
                for l in map.layers_on(layer).rev() {
                    let Some(loc) = map.layer_geometry(l).map(|g| g.loc) else {
                        continue;
                    };
                    let loc = (loc.to_f64() + shift).to_physical(factor).to_i32_round();
                    out.extend(l.render_elements::<Elem<GlesRenderer>>(r, loc, scale, 1.0));
                }
            }
        };
        let outputs = self.outputs();
        for output in &outputs {
            let shift = (output.current_location() - view).to_f64();
            layers(&mut out, r, &[Layer::Overlay, Layer::Top], output, shift);
        }
        if let Some((place, buffer)) = &self.snap {
            let at = (self.area(*place).loc - view)
                .to_f64()
                .to_physical(factor)
                .to_i32_round();
            out.push(Elem::Solid(SolidColorRenderElement::from_buffer(
                buffer,
                at,
                scale,
                1.0,
                Kind::Unspecified,
            )));
        }
        let top = self.top();
        for i in (0..self.windows.len()).rev() {
            let leaving = self.leaving_offset(&self.windows[i]);
            if leaving.is_none() && (!self.visible(&self.windows[i]) || !self.windows[i].mapped) {
                continue;
            }
            let bar = self.title_bar(i, factor);
            let focused = Some(i) == top;
            let w = &mut self.windows[i];
            let f = w.frame;
            let (drawn, alpha) = match leaving {
                Some(offset) => (
                    Rectangle::new(f.loc.to_f64() + offset, f.size.to_f64()),
                    1.0,
                ),
                None => w.drawn(),
            };
            let drawn = Rectangle::new(drawn.loc - view.to_f64(), drawn.size);
            // While the size changes, the client still shows its old picture: stretch it to fill
            // the drawn frame. Once the motion has ended, it is drawn at its own size.
            let geometry = w.window.geometry();
            let fit: Scale<f64> =
                if drawn.size == f.size.to_f64() || geometry.size.w <= 0 || geometry.size.h <= 0 {
                    Scale::from(1.0)
                } else {
                    // Never zero or negative: smithay panics on a negative size.
                    let content_w = (drawn.size.w - f64::from(2 * BORDER)).max(1.0);
                    let content_h = (drawn.size.h - f64::from(TITLE + BORDER)).max(1.0);
                    Scale {
                        x: content_w / f64::from(geometry.size.w),
                        y: content_h / f64::from(geometry.size.h),
                    }
                };
            // Where the app's own area starts in the drawn frame. The stretch is around this point.
            let corner: Point<f64, Logical> = (
                drawn.loc.x + f64::from(BORDER),
                drawn.loc.y + f64::from(TITLE),
            )
                .into();
            let origin: Point<i32, Physical> = corner.to_physical(factor).to_i32_round();
            let at = origin - geometry.loc.to_physical_precise_round(factor);
            out.extend(
                w.window
                    .render_elements::<WaylandSurfaceRenderElement<GlesRenderer>>(
                        r, at, scale, alpha,
                    )
                    .into_iter()
                    .map(|e| Elem::Scaled(RescaleRenderElement::from_element(e, origin, fit))),
            );
            // The frame, title bar and borders follow the same drawn rectangle.
            let d: Rectangle<i32, Logical> = Rectangle::new(
                (drawn.loc.x.round() as i32, drawn.loc.y.round() as i32).into(),
                (drawn.size.w.round() as i32, drawn.size.h.round() as i32).into(),
            );
            let bc = if focused {
                self.palette.accent
            } else {
                self.palette.surface
            };
            let (ch, cw) = (d.size.h - TITLE, d.size.w);
            let sides = [
                ((BORDER, ch), (d.loc.x, d.loc.y + TITLE)),
                ((BORDER, ch), (d.loc.x + cw - BORDER, d.loc.y + TITLE)),
                ((cw, BORDER), (d.loc.x, d.loc.y + d.size.h - BORDER)),
            ];
            for (k, (size, pos)) in sides.into_iter().enumerate() {
                w.sides[k].update(size, col(bc));
                let p: Point<i32, Physical> = Point::<i32, Logical>::from(pos)
                    .to_f64()
                    .to_physical(factor)
                    .to_i32_round();
                out.push(Elem::Solid(SolidColorRenderElement::from_buffer(
                    &w.sides[k],
                    p,
                    scale,
                    alpha,
                    Kind::Unspecified,
                )));
            }
            let p: Point<f64, Physical> = drawn.loc.to_physical(factor);
            // Drawn in screen pixels, shown at its logical size.
            let shown = Some((d.size.w, TITLE).into());
            let pixels = (
                (f.size.w as f64 * factor).round(),
                (TITLE as f64 * factor).round(),
            );
            let whole = Some(Rectangle::from_size(pixels.into()));
            if let Ok(e) = MemoryRenderBufferRenderElement::from_buffer(
                r,
                p,
                &bar,
                Some(alpha),
                whole,
                shown,
                Kind::Unspecified,
            ) {
                out.push(Elem::Mem(e));
            }
        }
        for shift in self.background_offsets() {
            for output in &outputs {
                let shift = shift + (output.current_location() - view).to_f64();
                layers(
                    &mut out,
                    r,
                    &[Layer::Bottom, Layer::Background],
                    output,
                    shift,
                );
            }
        }
        out
    }

    pub(crate) fn send_frames(&self) {
        let t = self.start.elapsed();
        let now = Some(std::time::Duration::ZERO);
        for w in &self.windows {
            let o = &self.screens[w.screen.min(self.screens.len() - 1)].output;
            w.window.send_frame(o, t, now, |_, _| Some(o.clone()));
        }
        for (l, o) in &self.lock_surfaces {
            send_frames_surface_tree(l.wl_surface(), o, t, now, |_, _| Some(o.clone()));
        }
        for o in self.outputs() {
            let map = layer_map_for_output(&o);
            for l in map.layers() {
                l.send_frame(&o, t, now, |_, _| Some(o.clone()));
            }
        }
    }
}
