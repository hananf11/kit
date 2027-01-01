//! Locking before the machine sleeps, and when the lid closes. logind gives a program that asks a
//! few seconds between "about to sleep" and sleeping. The compositor holds that delay (an
//! inhibitor), locks when the warning comes, and lets go once the lock screen is up, so the screen
//! is never on show while the machine is waking.

use std::{
    io::{BufRead, BufReader},
    process::{Child, ChildStdin, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use smithay::reexports::calloop::{
    LoopHandle,
    channel::{Event, channel},
};

use crate::*;

/// logind waits at most five seconds for a delay inhibitor, then sleeps anyway. Give up a little
/// before that, so the machine is never held by a lock screen that is slow to come.
const GRACE: Duration = Duration::from_secs(4);
/// Before trying again to watch logind, if the watcher ended (logind restarted, say).
const RETRY: Duration = Duration::from_secs(5);
/// What logind is watched with. A test points `KIT_SLEEP_WATCH` at a stand-in.
const WATCH: &[&str] = &[
    "gdbus",
    "monitor",
    "--system",
    "--dest",
    "org.freedesktop.login1",
    "--object-path",
    "/org/freedesktop/login1",
];

/// Whether a line of `gdbus monitor` says the machine is about to sleep (`true`) or has woken.
pub(crate) fn parse(line: &str) -> Option<bool> {
    let rest = line.split_once("PrepareForSleep")?.1;
    let rest = rest.trim_start().strip_prefix('(')?;
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

#[derive(Default)]
pub struct Sleep {
    /// Holds the inhibitor for as long as its input stays open.
    holder: Option<(Child, ChildStdin)>,
    /// When to stop waiting for the lock and let the machine sleep.
    give_up_at: Option<Instant>,
    /// logind has said the machine is going to sleep and not yet that it woke: nothing is held.
    preparing: bool,
    /// Not before this, so an inhibitor that will not start is not started in a loop.
    not_before: Option<Instant>,
    /// Whether the failure to hold sleep has been said, so the log is not filled with it.
    said: bool,
}

/// The words of a command from the environment, or `fallback`.
fn command_of(variable: &str, fallback: &[&str]) -> Vec<String> {
    std::env::var(variable)
        .ok()
        .map(|c| c.split_whitespace().map(String::from).collect::<Vec<_>>())
        .filter(|words| !words.is_empty())
        .unwrap_or_else(|| fallback.iter().map(|w| (*w).to_string()).collect())
}

/// Starts listening to logind. Messages are `true` for "about to sleep", `false` for "woke".
pub(crate) fn watch(handle: &LoopHandle<'static, Demo>) {
    let (send, receive) = channel::<bool>();
    let words = command_of("KIT_SLEEP_WATCH", WATCH);
    thread::spawn(move || {
        let Some((program, args)) = words.split_first() else {
            return;
        };
        loop {
            let child = Command::new(program)
                .args(args)
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn();
            match child {
                Ok(mut child) => {
                    if let Some(out) = child.stdout.take() {
                        for line in BufReader::new(out).lines().map_while(Result::ok) {
                            if let Some(asleep) = parse(&line)
                                && send.send(asleep).is_err()
                            {
                                return;
                            }
                        }
                    }
                    let _ = child.wait();
                }
                Err(err) => {
                    eprintln!(
                        "kit-compositor: cannot watch for sleep ({program}: {err}); the screen will not lock before sleeping"
                    );
                    return;
                }
            }
            thread::sleep(RETRY);
        }
    });
    let added = handle.insert_source(receive, |event, _, s| {
        if let Event::Msg(asleep) = event {
            if asleep {
                s.about_to_sleep();
            } else {
                s.woke();
            }
        }
    });
    if added.is_err() {
        eprintln!("kit-compositor: cannot listen for sleep");
    }
}

impl Demo {
    /// Asks logind to wait for us before sleeping.
    fn hold_sleep(&mut self) {
        if self.sleep.holder.is_some() || self.sleep.preparing {
            return;
        }
        if self.sleep.not_before.is_some_and(|at| Instant::now() < at) {
            return;
        }
        self.sleep.not_before = Some(Instant::now() + RETRY);
        let words = command_of(
            "KIT_SLEEP_INHIBIT",
            &[
                "systemd-inhibit",
                "--what=sleep",
                "--mode=delay",
                "--who=Kit",
                "--why=Locking the screen",
                "cat",
            ],
        );
        let Some((program, args)) = words.split_first() else {
            return;
        };
        let started = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        match started {
            Ok(mut child) => match child.stdin.take() {
                Some(input) => {
                    eprintln!("kit-compositor: holding sleep until the screen is locked");
                    self.sleep.said = false;
                    self.sleep.holder = Some((child, input));
                }
                None => {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            },
            Err(err) => self.cannot_hold(&format!("{program}: {err}")),
        }
    }

    fn cannot_hold(&mut self, why: &str) {
        if !self.sleep.said {
            eprintln!(
                "kit-compositor: cannot hold sleep ({why}); the screen may show for a moment as the machine wakes"
            );
            self.sleep.said = true;
        }
    }

    /// Lets the machine sleep: closing the inhibitor's input ends it.
    fn let_sleep(&mut self) {
        self.sleep.give_up_at = None;
        if let Some((mut child, input)) = self.sleep.holder.take() {
            drop(input);
            // Reaped away from the loop, so a slow exit cannot stall the screen.
            thread::spawn(move || {
                let _ = child.wait();
            });
            eprintln!("kit-compositor: letting the machine sleep");
        }
    }

    /// The machine is about to sleep: lock first, then let it.
    pub(crate) fn about_to_sleep(&mut self) {
        eprintln!("kit-compositor: about to sleep, locking first");
        self.sleep.preparing = true;
        if self.locked {
            self.let_sleep();
            return;
        }
        self.start_locker();
        self.sleep.give_up_at = Some(Instant::now() + GRACE);
    }

    pub(crate) fn woke(&mut self) {
        eprintln!("kit-compositor: woke up");
        self.sleep.give_up_at = None;
        self.sleep.preparing = false;
        self.sleep.not_before = None;
        self.hold_sleep();
    }

    /// The lid closed. Whatever the machine then does, the screen is locked.
    pub(crate) fn lid_closed(&mut self) {
        eprintln!("kit-compositor: lid closed, locking");
        if !self.locked {
            self.start_locker();
        }
    }

    /// Called often: lets the machine sleep once the lock is up, or when waiting is no use.
    pub(crate) fn sleep_tick(&mut self) {
        // An inhibitor that ended on its own (it was refused, or logind went away) holds nothing.
        if let Some((child, _)) = &mut self.sleep.holder
            && !matches!(child.try_wait(), Ok(None))
        {
            self.sleep.holder = None;
            self.cannot_hold("the inhibitor ended");
        }
        if self.sleep.holder.is_none() && self.sleep.give_up_at.is_none() {
            self.hold_sleep();
        }
        if let Some(deadline) = self.sleep.give_up_at
            && (self.locked || Instant::now() >= deadline)
        {
            if !self.locked {
                eprintln!("kit-compositor: the lock screen is not up yet, letting it sleep anyway");
            }
            self.let_sleep();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_the_warning_gdbus_prints() {
        let line =
            "/org/freedesktop/login1: org.freedesktop.login1.Manager.PrepareForSleep (true,)";
        assert_eq!(parse(line), Some(true));
    }

    #[test]
    fn it_reads_the_wake() {
        let line =
            "/org/freedesktop/login1: org.freedesktop.login1.Manager.PrepareForSleep (false,)";
        assert_eq!(parse(line), Some(false));
    }

    #[test]
    fn other_lines_are_not_a_sleep() {
        for line in [
            "Monitoring signals on object /org/freedesktop/login1 owned by org.freedesktop.login1",
            "/org/freedesktop/login1: org.freedesktop.DBus.Properties.PropertiesChanged ('org.freedesktop.login1.Manager', {}, @as [])",
            "PrepareForSleep",
            "PrepareForSleep (maybe,)",
            "",
        ] {
            assert_eq!(parse(line), None, "{line}");
        }
    }
}
