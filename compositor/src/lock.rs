//! Locking, on request or after idling, and what other programs are told about windows.

use crate::*;

impl Demo {
    pub(crate) fn start_locker(&mut self) {
        if self.locker.is_some() {
            return;
        }
        // The lock command arrives as words in KIT_LOCK.
        let words = std::env::var_os("KIT_LOCK")
            .map(|c| {
                c.to_string_lossy()
                    .split_whitespace()
                    .map(String::from)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_else(|| vec!["swaylock".into(), "-c".into(), "221F2B".into()]);
        self.locker_started = Instant::now();
        let Some((program, args)) = words.split_first() else {
            eprintln!("kit-compositor: KIT_LOCK is empty; set it to a lock command or unset it");
            return;
        };
        match Command::new(program)
            .args(args)
            .env_remove("DISPLAY")
            .spawn()
        {
            Ok(child) => self.locker = Some(child),
            Err(err) => eprintln!("kit-compositor: failed to start the lock screen: {err}"),
        }
    }

    /// Runs twice a second: auto-lock, and a new lock screen if one dies while locked.
    pub(crate) fn tick(&mut self) {
        self.follow_theme();
        if let Some(child) = &mut self.locker
            && !matches!(child.try_wait(), Ok(None))
        {
            self.locker = None;
        }
        self.inhibitors.retain(|s| s.is_alive());
        if !self.inhibitors.is_empty() {
            self.last_input = Instant::now();
        }
        if self.locked {
            // The session stays locked and blank until a new lock screen takes over.
            if self.locker.is_none() && self.locker_started.elapsed() > Duration::from_secs(2) {
                eprintln!("kit-compositor: lock screen is gone, starting another");
                self.lock_surfaces.clear();
                self.start_locker();
            }
        } else if self
            .idle_limit
            .is_some_and(|limit| self.last_input.elapsed() >= limit)
        {
            eprintln!("kit-compositor: idle, locking");
            self.last_input = Instant::now();
            self.start_locker();
        }
    }

    pub(crate) fn title_of(surface: &ToplevelSurface) -> (String, String) {
        with_states(surface.wl_surface(), |s| {
            s.data_map
                .get::<XdgToplevelSurfaceData>()
                .map(|d| {
                    let a = d.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    (
                        a.title.clone().unwrap_or_default(),
                        a.app_id.clone().unwrap_or_default(),
                    )
                })
                .unwrap_or_default()
        })
    }

    pub(crate) fn sync_foreign(&mut self, surface: &ToplevelSurface) {
        let (title, app) = Self::title_of(surface);
        if let Some(w) = self
            .windows
            .iter()
            .find(|w| w.window.toplevel() == Some(surface))
        {
            w.foreign.send_title(&title);
            w.foreign.send_app_id(&app);
            w.foreign.send_done();
        }
    }
}
