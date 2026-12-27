//! Menus and other popups: where they fit, and closing them.

use crate::*;

impl Demo {
    /// Quickshell's PopupWindow never takes an xdg_popup grab, so the compositor dismisses popups itself:
    /// a press that lands neither on a popup surface nor on its parent layer surface sends popup_done.
    pub(crate) fn dismiss_popups_outside(&mut self, p: Point<f64, Logical>) {
        let mut roots: Vec<WlSurface> = self
            .windows
            .iter()
            .filter_map(|w| w.window.toplevel().map(|t| t.wl_surface().clone()))
            .collect();
        for output in self.outputs() {
            let map = layer_map_for_output(&output);
            roots.extend(map.layers().map(|l| l.wl_surface().clone()));
        }
        let on_popup = self
            .focus_under(p)
            .is_some_and(|(s, _)| self.popups.find_popup(&s).is_some());
        let on_layer = self.layer_focus(p).is_some();
        if on_popup || on_layer {
            return;
        }
        for root in roots {
            for (popup, _) in PopupManager::popups_for_surface(&root) {
                eprintln!("kit-compositor: popup dismissed (outside click)");
                let _ = PopupManager::dismiss_popup(&root, &popup);
            }
        }
    }

    pub(crate) fn popup_under(&self, p: Point<f64, Logical>) -> bool {
        self.windows.iter().any(|w| {
            let cloc: Point<i32, Logical> = (w.frame.loc.x + BORDER, w.frame.loc.y + TITLE).into();
            w.window
                .surface_under(p - cloc.to_f64(), WindowSurfaceType::POPUP)
                .is_some()
        })
    }

    pub(crate) fn unconstrain_popup(&self, popup: &PopupSurface) {
        let kind = PopupKind::Xdg(popup.clone());
        let Ok(root) = find_popup_root_surface(&kind) else {
            return;
        };
        // A panel's place is told within its screen, a window's within them all.
        let layer = self
            .outputs()
            .into_iter()
            .enumerate()
            .find_map(|(i, output)| {
                let map = layer_map_for_output(&output);
                let l = map.layer_for_surface(&root, WindowSurfaceType::TOPLEVEL)?;
                Some((i, map.layer_geometry(l)?.loc))
            });
        let (mut target, origin) = match layer {
            Some((i, loc)) => (Rectangle::from_size(self.geometry(i).size), loc),
            None => match self
                .windows
                .iter()
                .find(|w| w.window.toplevel().is_some_and(|t| t.wl_surface() == &root))
            {
                Some(w) => (
                    self.geometry(w.screen),
                    (w.frame.loc.x + BORDER, w.frame.loc.y + TITLE).into(),
                ),
                None => return,
            },
        };
        target.loc -= get_popup_toplevel_coords(&kind);
        target.loc -= origin;
        popup.with_pending_state(|s| s.geometry = s.positioner.get_unconstrained_geometry(target));
    }
}
