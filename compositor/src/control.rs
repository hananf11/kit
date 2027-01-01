//! Workspaces, and the socket the shell and `kit` talk to.
//!
//! One request per connection, ending in a newline; words are separated by NUL:
//! `lock`, `logout`, `menu [close]`, `volume up|down|mute|mic-mute`, `watch`, `scale FACTOR [SCREEN]`, `input KEY VALUE`, `status-width PIXELS`, `monitor plug|unplug [WIDTH]` (nested only, pixels), `main-screen NAME`, `screen-place NAME X Y`, `identify`, `workspace N`, `move N`, `focus ID`, `present APP`, `close ID`, `spawn PROGRAM ARGS..`.
//! `watch` keeps the connection open and sends a line of JSON whenever something changes.

use std::{
    io::{BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    process::Command,
    time::Duration,
};

use crate::Demo;

pub const WORKSPACES: usize = 9;

impl Demo {
    /// The focused window: the highest one on the current workspace.
    pub(crate) fn top(&self) -> Option<usize> {
        self.windows.iter().rposition(|w| self.visible(w))
    }

    pub(crate) fn visible(&self, window: &crate::Win) -> bool {
        window.workspace == self.workspace && !window.minimised
    }

    pub(crate) fn switch_workspace(&mut self, to: usize) {
        if to >= WORKSPACES || to == self.workspace {
            return;
        }
        let (from, forward) = (self.workspace, to > self.workspace);
        self.workspace = to;
        eprintln!("kit-compositor: workspace {}", to + 1);
        self.layout();
        self.slide(from, forward);
    }

    /// Sends the focused window to another workspace, staying on this one.
    pub(crate) fn move_to_workspace(&mut self, to: usize) {
        let Some(i) = self.top() else { return };
        if to < WORKSPACES {
            self.windows[i].workspace = to;
            eprintln!("kit-compositor: window moved to workspace {}", to + 1);
            self.layout();
        }
    }

    /// Shows a window wherever it is.
    fn focus_window(&mut self, id: u32) {
        if let Some(i) = self.windows.iter().position(|w| w.id == id) {
            let mut window = self.windows.remove(i);
            window.minimised = false;
            self.workspace = window.workspace;
            self.windows.push(window);
            self.layout();
        }
    }

    /// Brings the lowest window of this workspace to the front.
    pub(crate) fn cycle(&mut self) {
        if let Some(i) = self
            .windows
            .iter()
            .position(|w| w.workspace == self.workspace)
        {
            let id = self.windows[i].id;
            self.focus_window(id);
        }
    }

    fn state(&self) -> String {
        let top = self.top();
        let windows: Vec<String> = self
            .windows
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let (title, app) = w.window.toplevel().map(Demo::title_of).unwrap_or_default();
                let [x, y, width, height] = share(w.frame, self.geometry(w.screen));
                format!(
                    r#"{{"id":{},"app":{},"title":{},"workspace":{},"focused":{},"x":{x:.3},"y":{y:.3},"w":{width:.3},"h":{height:.3}}}"#,
                    w.id,
                    quote(&app),
                    quote(&title),
                    w.workspace + 1,
                    Some(i) == top
                )
            })
            .collect();
        // Left to right, then top to bottom, as they are numbered for the user.
        let main = self.main_index();
        let screens: Vec<String> = self
            .in_order()
            .iter()
            .map(|&i| {
                let s = &self.screens[i];
                let size = s.output.current_mode().map(|m| m.size).unwrap_or_default();
                let at = self.geometry(i);
                format!(
                    r#"{{"name":{},"width":{},"height":{},"x":{},"y":{},"logicalWidth":{},"logicalHeight":{},"scale":{},"main":{}}}"#,
                    quote(&s.output.name()),
                    size.w,
                    size.h,
                    at.loc.x,
                    at.loc.y,
                    at.size.w,
                    at.size.h,
                    self.scale_of(i),
                    i == main
                )
            })
            .collect();
        // The dock lists windows in the order they were opened, not stacking order.
        format!(
            r#"{{"workspace":{},"scale":{},"input":{},"screens":[{}],"windows":[{}]}}"#,
            self.workspace + 1,
            self.scale(),
            self.input.json(self.idle_limit),
            screens.join(","),
            windows.join(",")
        )
    }

    fn send(&mut self, line: &str) {
        self.watchers.retain_mut(|w| writeln!(w, "{line}").is_ok());
    }

    /// Tells watchers about windows and workspaces, if anything changed.
    pub(crate) fn publish(&mut self) {
        let state = self.state();
        if state != self.published {
            self.send(&state);
            self.published = state;
        }
    }

    /// Opens or closes the menu and the overview that shows with it. The state is kept here, so
    /// the two parts cannot disagree about which it is.
    pub(crate) fn toggle_menu(&mut self) {
        self.set_menu(!self.menu_open);
    }

    pub(crate) fn set_menu(&mut self, open: bool) {
        self.menu_open = open;
        self.send(&format!(r#"{{"event":"menu","open":{open}}}"#));
    }

    pub(crate) fn volume(&mut self, change: &str) {
        eprintln!("kit-compositor: volume {change}");
        self.send(&format!(
            r#"{{"event":"volume","change":{}}}"#,
            quote(change)
        ));
    }

    pub(crate) fn command(&mut self, stream: UnixStream) {
        let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
        let mut line = String::new();
        let mut reader = BufReader::new(&stream).take(64 * 1024);
        if reader.read_line(&mut line).is_err() {
            return;
        }
        let words: Vec<&str> = line.trim_end_matches('\n').split('\0').collect();
        let number = words.get(1).and_then(|w| w.parse::<usize>().ok());
        let mut stream = stream;
        match (words[0], number) {
            ("watch", _) => {
                // A watcher that stops reading is dropped rather than allowed to block the screen.
                if stream.set_nonblocking(true).is_ok()
                    && writeln!(stream, "{}", self.state()).is_ok()
                {
                    self.watchers.push(stream);
                }
                return;
            }
            ("lock", _) => {
                eprintln!("kit-compositor: lock requested by command");
                if !self.locked {
                    self.start_locker();
                }
            }
            ("lid", _) => self.lid_closed(),
            ("volume", _) => {
                let change = words.get(1).copied().unwrap_or_default();
                if !["up", "down", "mute", "mic-mute"].contains(&change) {
                    return;
                }
                self.volume(change);
            }
            // Nothing but locking and volume works while locked.
            _ if self.locked => return,
            ("menu", _) if words.get(1) == Some(&"close") => self.set_menu(false),
            ("menu", _) => self.toggle_menu(),
            ("status-width", Some(width)) => {
                self.privacy.beside = width.min(10_000) as i32;
            }
            ("scale", _) => {
                let factor = words.get(1).and_then(|w| w.parse().ok());
                let screen = words.get(2).copied();
                if !factor.is_some_and(|f| self.choose_scale(screen, f)) {
                    return;
                }
            }
            ("input", _) => {
                let done = match words.get(1..3) {
                    Some([key, value]) => self.choose_input(key, value),
                    _ => false,
                };
                if !done {
                    return;
                }
                // The settings page shows the state from the watch stream, so it must hear of the change.
                self.publish();
            }
            ("monitor", _) => {
                let plugged = words.get(1) == Some(&"plug");
                let width = words.get(2).and_then(|w| w.parse().ok());
                if !self.pretend_screen(plugged, width) {
                    return;
                }
            }
            ("main-screen", _) => {
                if !words.get(1).is_some_and(|name| self.choose_main(name)) {
                    return;
                }
                self.publish();
            }
            ("screen-place", _) => {
                // NAME X Y
                let [_, name, x, y] = words[..] else { return };
                let (Ok(x), Ok(y)) = (x.parse::<i32>(), y.parse::<i32>()) else {
                    return;
                };
                if !self.choose_place(name, (x, y).into()) {
                    return;
                }
            }
            ("identify", _) => self.send(r#"{"event":"identify"}"#),
            ("logout", _) => self.signal.stop(),
            ("workspace", Some(n)) if n >= 1 => self.switch_workspace(n - 1),
            ("move", Some(n)) if n >= 1 => self.move_to_workspace(n - 1),
            ("focus", Some(id)) => self.focus_window(id as u32),
            // A window of Kit's own, by the title it gives itself.
            ("present", _) => {
                let wanted = format!("Kit {}", words.get(1).copied().unwrap_or_default());
                let found = self.windows.iter().find(|w| {
                    w.window
                        .toplevel()
                        .is_some_and(|t| Demo::title_of(t).0.eq_ignore_ascii_case(&wanted))
                });
                if let Some(id) = found.map(|w| w.id) {
                    self.focus_window(id);
                    eprintln!("kit-compositor: presented");
                }
            }
            ("close", Some(id)) => {
                if let Some(t) = self
                    .windows
                    .iter()
                    .find(|w| w.id == id as u32)
                    .and_then(|w| w.window.toplevel())
                {
                    t.send_close();
                }
            }
            ("spawn", _) if words.len() > 1 => {
                if let Err(err) = Command::new(words[1])
                    .args(&words[2..])
                    .env_remove("DISPLAY")
                    .spawn()
                {
                    eprintln!("kit-compositor: failed to start {}: {err}", words[1]);
                    return;
                }
            }
            _ => return,
        }
        let _ = stream.write_all(b"ok\n");
    }
}

/// A JSON string. Titles come from apps, so they may hold anything.
/// x, y, width and height, each a share of the screen from 0 to 1.
const SHARE_FIELDS: usize = 4;
type Share = [f64; SHARE_FIELDS];

/// A window's place on its screen as shares of the screen's width and height, so the overview can
/// draw it at any size without knowing the screen's.
fn share(
    frame: smithay::utils::Rectangle<i32, smithay::utils::Logical>,
    screen: smithay::utils::Rectangle<i32, smithay::utils::Logical>,
) -> Share {
    let (w, h) = (
        f64::from(screen.size.w.max(1)),
        f64::from(screen.size.h.max(1)),
    );
    let clamp = |v: f64| v.clamp(0.0, 1.0);
    [
        clamp(f64::from(frame.loc.x - screen.loc.x) / w),
        clamp(f64::from(frame.loc.y - screen.loc.y) / h),
        clamp(f64::from(frame.size.w) / w),
        clamp(f64::from(frame.size.h) / h),
    ]
}

fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use smithay::utils::Rectangle;

    #[test]
    fn a_window_is_a_share_of_its_own_screen() {
        let screen = Rectangle::new((1280, 0).into(), (1280, 800).into());
        let frame = Rectangle::new((1920, 400).into(), (640, 400).into());
        assert_eq!(share(frame, screen), [0.5, 0.5, 0.5, 0.5]);
    }

    #[test]
    fn a_window_partly_off_screen_stays_within_it() {
        let screen = Rectangle::new((0, 0).into(), (1000, 500).into());
        let frame = Rectangle::new((-100, 0).into(), (400, 800).into());
        assert_eq!(share(frame, screen), [0.0, 0.0, 0.4, 1.0]);
    }
}
