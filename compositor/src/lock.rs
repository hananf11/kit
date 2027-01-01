//! Locking, on request or after idling, and what other programs are told about windows.

use crate::*;

/// Quickshell takes a few seconds to come up, more on a slow machine; past this it is stuck.
pub(crate) const LOCK_DEADLINE: Duration = Duration::from_secs(30);
/// Between tries when a lock screen would not start.
const RETRY: Duration = Duration::from_secs(2);

impl Demo {
    /// Input happened: the idle time starts again.
    pub(crate) fn touch(&mut self) {
        self.last_input = awake::now();
    }

    pub(crate) fn start_locker(&mut self) {
        self.lock_wanted = true;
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
            Ok(child) => {
                eprintln!("kit-compositor: lock screen started");
                self.locker = Some(child);
            }
            Err(err) => eprintln!("kit-compositor: failed to start the lock screen: {err}"),
        }
    }

    /// Runs twice a second: auto-lock, and a new lock screen if one dies while locked.
    pub(crate) fn tick(&mut self) {
        self.follow_theme();
        self.sleep_tick();
        if let Some(child) = &mut self.locker
            && !matches!(child.try_wait(), Ok(None))
        {
            self.locker = None;
        }
        self.inhibitors.retain(|s| s.is_alive());
        if !self.inhibitors.is_empty() {
            self.touch();
        }
        if self.locked {
            // The session stays locked and blank until a new lock screen takes over.
            if self.locker.is_none() && self.locker_started.elapsed() > RETRY {
                eprintln!("kit-compositor: lock screen is gone, starting another");
                self.lock_surfaces.clear();
                self.start_locker();
            }
            return;
        }
        // The idle time is not restarted here. It restarts on unlock, so a lock screen that never
        // came up is replaced at once instead of after another full wait.
        if !self.lock_wanted && awake::lock_due(self.idle_limit, self.idle()) {
            eprintln!("kit-compositor: idle, locking");
            self.start_locker();
        }
        self.keep_trying_to_lock();
    }

    pub(crate) fn idle(&self) -> Duration {
        awake::idle_for(awake::now(), self.last_input)
    }

    /// A lock that was asked for must happen: a lock screen that would not start is started again,
    /// and one that started but never locked is replaced.
    fn keep_trying_to_lock(&mut self) {
        if !self.lock_wanted {
            return;
        }
        if let Some(child) = &mut self.locker
            && self.locker_started.elapsed() > self.lock_deadline
        {
            eprintln!("kit-compositor: the lock screen did not lock in time, replacing it");
            let _ = child.kill();
            let _ = child.wait();
            self.locker = None;
        }
        if self.locker.is_none() && self.locker_started.elapsed() >= RETRY {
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
