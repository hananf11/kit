//! Keyboard, touchpad and auto-lock settings: kept between sessions and applied as they change.

use std::{path::PathBuf, time::Duration};

use smithay::{input::keyboard::XkbConfig, reexports::input::Device};

use crate::Demo;

#[derive(Clone)]
pub struct Input {
    layout: String,
    repeat_rate: i32,
    repeat_delay: i32,
    tap: bool,
    natural: bool,
    /// Pointer speed in percent of libinput's range, -100 to 100.
    speed: i32,
    /// Seconds without input before locking, 0 for never; unset keeps the session's own.
    lock_after: Option<u32>,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            layout: "us".into(),
            repeat_rate: 25,
            repeat_delay: 200,
            tap: true,
            natural: true,
            speed: 0,
            lock_after: None,
        }
    }
}

impl Input {
    pub(crate) fn json(&self, idle: Option<Duration>) -> String {
        format!(
            r#"{{"layout":"{}","repeat-rate":{},"repeat-delay":{},"tap":{},"natural":{},"speed":{},"lock-after":{}}}"#,
            self.layout,
            self.repeat_rate,
            self.repeat_delay,
            self.tap,
            self.natural,
            self.speed,
            idle.map_or(0, |d| d.as_secs())
        )
    }

    /// Takes one value, if it makes sense for that key.
    fn take(&mut self, key: &str, value: &str) -> bool {
        let number = |low: i32, high: i32| value.parse().ok().filter(|n| (low..=high).contains(n));
        let switch = match value {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        };
        match key {
            // A layout name is also written into the report to the shell, so keep it plain.
            "layout" if !value.is_empty() && value.chars().all(|c| c.is_ascii_lowercase()) => {
                self.layout = value.into();
                true
            }
            "repeat-rate" => number(1, 100).map(|n| self.repeat_rate = n).is_some(),
            "repeat-delay" => number(100, 2000).map(|n| self.repeat_delay = n).is_some(),
            "speed" => number(-100, 100).map(|n| self.speed = n).is_some(),
            "lock-after" => value
                .parse()
                .ok()
                .filter(|secs| *secs <= 86_400)
                .map(|secs| self.lock_after = Some(secs))
                .is_some(),
            "tap" => switch.map(|on| self.tap = on).is_some(),
            "natural" => switch.map(|on| self.natural = on).is_some(),
            _ => false,
        }
    }

    fn lines(&self) -> String {
        let switch = |on| if on { "on" } else { "off" };
        let lock = self
            .lock_after
            .map_or_else(String::new, |secs| format!("lock-after {secs}\n"));
        format!(
            "{lock}layout {}\nrepeat-rate {}\nrepeat-delay {}\ntap {}\nnatural {}\nspeed {}\n",
            self.layout,
            self.repeat_rate,
            self.repeat_delay,
            switch(self.tap),
            switch(self.natural),
            self.speed
        )
    }

    /// For each pointing device; a setting it lacks is skipped.
    pub(crate) fn configure(&self, device: &mut Device) {
        let mut refused = false;
        if device.config_tap_finger_count() > 0 {
            refused |= device.config_tap_set_enabled(self.tap).is_err();
        }
        if device.config_scroll_has_natural_scroll() {
            // A mouse wheel keeps its usual direction.
            let natural = self.natural && device.config_tap_finger_count() > 0;
            refused |= device
                .config_scroll_set_natural_scroll_enabled(natural)
                .is_err();
        }
        if device.config_accel_is_available() {
            let speed = f64::from(self.speed) / 100.0;
            refused |= device.config_accel_set_speed(speed).is_err();
        }
        if refused {
            eprintln!("kit-compositor: {} refused a setting", device.name());
        }
    }
}

fn saved() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(config.join("kit/input"))
}

impl Demo {
    pub(crate) fn restore_input(&mut self) {
        let text = saved().and_then(|p| std::fs::read_to_string(p).ok());
        for (key, value) in text
            .iter()
            .flat_map(|t| t.lines())
            .filter_map(|l| l.split_once(' '))
        {
            if !self.input.take(key, value) {
                eprintln!("kit-compositor: ignoring saved input setting {key} {value}");
            }
        }
        // A limit set on purpose for this session (KIT_IDLE_LOCK_SECS) wins over the saved one,
        // so `KIT_IDLE_LOCK_SECS=0` stays unlocked even after a lock time was chosen earlier.
        // The saved value is kept, so choosing another one still works.
        self.apply_input(!self.idle_from_env);
    }

    /// Applies the input settings. `lock` decides whether the saved lock time reaches the idle
    /// limit: a live choice always does, a restore does not when the session set its own.
    fn apply_input(&mut self, lock: bool) -> bool {
        let input = self.input.clone();
        if lock {
            if let Some(secs) = input.lock_after {
                self.idle_limit = (secs > 0).then(|| Duration::from_secs(secs.into()));
                // Counted from the choice, so shortening it never locks at once.
                self.last_input = std::time::Instant::now();
            }
        }
        for device in &mut self.pointers {
            input.configure(device);
        }
        let Some(keyboard) = self.seat.get_keyboard() else {
            return false;
        };
        keyboard.change_repeat_info(input.repeat_rate, input.repeat_delay);
        let layout = XkbConfig {
            layout: &input.layout,
            ..XkbConfig::default()
        };
        keyboard.set_xkb_config(self, layout).is_ok()
    }

    /// A setting the user changed. Refused, and nothing altered, if it cannot be applied.
    pub(crate) fn choose_input(&mut self, key: &str, value: &str) -> bool {
        let before = self.input.clone();
        if !self.input.take(key, value) {
            return false;
        }
        if !self.apply_input(true) {
            self.input = before;
            self.apply_input(true);
            return false;
        }
        eprintln!("kit-compositor: input {key} {value}");
        if let Some(path) = saved() {
            let written = path
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&path, self.input.lines()));
            if let Err(err) = written {
                eprintln!("kit-compositor: cannot remember input settings: {err}");
            }
        }
        true
    }
}
