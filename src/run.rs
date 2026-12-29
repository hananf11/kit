//! Supervises Quickshell. A generation that fails is replaced by the last one that worked, then by
//! the built-ins. A shell that freezes without exiting is not detected.

use crate::{parts::check_name, store::Store};
use anyhow::{Context, Result, bail};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    process::{Child, Command},
    thread::sleep,
    time::{Duration, Instant},
};

const TICK: Duration = Duration::from_millis(250);
const FIRST_FRAME: Duration = Duration::from_millis(250);
/// A generation that stays up this long becomes the rollback target.
const PROVEN: Duration = Duration::from_secs(5);
const LOAD_LIMIT: Duration = Duration::from_secs(15);

/// App and tray icons come from the system's theme; Adwaita is the one most systems have.
fn icon_theme() -> std::ffi::OsString {
    std::env::var_os("QS_ICON_THEME").unwrap_or_else(|| "Adwaita".into())
}

fn start(generation: &Path, log: &Path, data: &Path) -> Result<Child> {
    let file = File::create(log)?;
    Command::new("quickshell")
        .args(["--no-color", "-p"])
        .arg(generation.join("shell.qml"))
        .env("KIT_BIN", std::env::current_exe()?)
        .env("KIT_LIVE", data.join("live.json"))
        .env("QS_ICON_THEME", icon_theme())
        .stdout(file.try_clone()?)
        .stderr(file)
        .spawn()
        .context("could not start quickshell; is it installed?")
}

/// Runs until the shell fails or `current` moves elsewhere. Returns whether it failed. `old` is the
/// shell being replaced: it stays on screen until this one has drawn, so there is no flash.
fn supervise(
    store: &Store,
    generation: &Path,
    good: &mut Option<PathBuf>,
    old: &mut Option<Child>,
) -> Result<bool> {
    let log = store.data.join("shell.log");
    let mut child = start(generation, &log, &store.data)?;
    let started = Instant::now();
    let mut shown = None;
    // This generation, not the rollback target: once it has run cleanly for PROVEN, a throw is
    // runtime noise, and rolling back on it could loop.
    let mut proven = false;
    let failed = loop {
        sleep(TICK);
        if fs::read_link(store.current())? != generation {
            break false;
        }
        if child.try_wait()?.is_some() {
            break true;
        }
        let text = String::from_utf8_lossy(&fs::read(&log)?).into_owned();
        let loaded = text.contains("Configuration Loaded");
        if log_failed(&text, proven) || (!loaded && started.elapsed() > LOAD_LIMIT) {
            break true;
        }
        // "Loaded" comes a moment before the first frame is on screen.
        if loaded && shown.get_or_insert_with(Instant::now).elapsed() >= FIRST_FRAME {
            stop(old)?;
        }
        if loaded && started.elapsed() > PROVEN {
            proven = true;
            *good = Some(generation.to_owned());
        }
    };
    stop(old)?;
    if failed {
        stop(&mut Some(child))?;
        fs::copy(&log, store.data.join("failed.log"))?;
    } else {
        *old = Some(child);
    }
    Ok(failed)
}

/// Whether the shell log shows a generation that failed. A part that threw counts only while the
/// generation is still proving itself: the preview gate refuses such a draft, and after the shell
/// has proven itself a throw is runtime noise that rolling back could loop on.
fn log_failed(text: &str, proven: bool) -> bool {
    const FAILED: &[&str] = &["Failed to load configuration", "KIT-PART-FAILED"];
    const THREW: &[&str] = &["TypeError", "ReferenceError"];
    FAILED.iter().any(|needle| text.contains(needle))
        || (!proven && THREW.iter().any(|needle| text.contains(needle)))
}

fn stop(shell: &mut Option<Child>) -> Result<()> {
    if let Some(mut child) = shell.take() {
        if child.try_wait()?.is_none() {
            child.kill()?;
        }
        child.wait()?;
    }
    Ok(())
}

fn compositor(words: &[&str]) -> Result<UnixStream> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR is not set")?;
    let display = std::env::var("WAYLAND_DISPLAY").context("not in a Wayland session")?;
    let path = Path::new(&dir).join(format!("kit-{display}.sock"));
    let mut socket = UnixStream::connect(&path).context("this session is not running Kit")?;
    socket.write_all(format!("{}\n", words.join("\0")).as_bytes())?;
    Ok(socket)
}

/// Asks the Kit compositor of this session to do something.
pub fn request(words: &[&str]) -> Result<()> {
    let mut socket = compositor(words)?;
    socket.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut reply = String::new();
    socket.read_to_string(&mut reply)?;
    if reply.trim() != "ok" {
        bail!("the compositor refused; is the screen locked?");
    }
    Ok(())
}

/// Prints a line of JSON for every change to windows and workspaces, until the session ends.
pub fn watch() -> Result<()> {
    let socket = compositor(&["watch"])?;
    let mut out = std::io::stdout().lock();
    for line in BufReader::new(socket).lines() {
        writeln!(out, "{}", line?)?;
        out.flush()?;
    }
    Ok(())
}

/// Opens an app part from the active generation and waits for it to close.
pub fn open(store: &Store, part: &str) -> Result<()> {
    check_name(part)?;
    store.state()?;
    let file = fs::read_link(store.current())
        .context("no active generation; run `kit init`")?
        .join(format!("{part}.qml"));
    if !file.is_file() {
        bail!("{part} is not an app; try `kit open settings`");
    }
    // The page asked for, which a window already open watches.
    let request = store.data.join(format!("{part}.page"));
    fs::write(&request, std::env::var("KIT_PAGE").unwrap_or_default())?;
    // Held while the app runs, and freed by the system even if it crashes.
    let running = File::create(store.data.join(format!("{part}.lock")))?;
    match running.try_lock() {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => {
            // Outside a Kit session there is no one to ask; the window is still the only one.
            if compositor(&["present", part]).is_err() {
                eprintln!("kit: {part} is already open");
            }
            return Ok(());
        }
        Err(fs::TryLockError::Error(error)) => return Err(error.into()),
    }
    let status = Command::new("quickshell")
        .arg("-p")
        .arg(file)
        .env("KIT_BIN", std::env::current_exe()?)
        .env("KIT_LIVE", store.data.join("live.json"))
        .env("KIT_REQUEST", &request)
        .env("QS_ICON_THEME", icon_theme())
        .status()
        .context("could not start quickshell; is it installed?")?;
    if !status.success() {
        bail!("{part} stopped with {status}");
    }
    Ok(())
}

pub fn run(store: &Store) -> Result<()> {
    store.state()?;
    let mut good: Option<PathBuf> = None;
    let mut tried_safe = false;
    let mut old = None;
    loop {
        let generation =
            fs::read_link(store.current()).context("no active generation; run `kit init`")?;
        if !supervise(store, &generation, &mut good, &mut old)? {
            continue;
        }
        eprintln!(
            "kit: shell failed, log in {}",
            store.data.join("failed.log").display()
        );
        let _lock = store.lock()?;
        match good.take() {
            Some(last) if last != generation => {
                eprintln!("kit: rolling back to the last working version");
                store.activate(&last)?;
            }
            _ if !tried_safe => {
                eprintln!("kit: starting safe mode");
                tried_safe = true;
                store.safe()?;
            }
            _ => bail!("safe mode failed too; check your quickshell installation"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::log_failed;

    #[test]
    fn a_throw_fails_only_before_the_generation_is_proven() {
        assert!(log_failed("qml: TypeError: x is not a function", false));
        assert!(!log_failed("qml: TypeError: x is not a function", true));
        assert!(log_failed("qml: ReferenceError: y is not defined", false));
        assert!(!log_failed("qml: ReferenceError: y is not defined", true));
    }

    #[test]
    fn a_load_failure_always_fails_and_a_clean_log_never_does() {
        assert!(log_failed("Failed to load configuration", true));
        assert!(log_failed("qml: KIT-PART-FAILED calendar", true));
        assert!(!log_failed(" INFO: Configuration Loaded", true));
        assert!(!log_failed("", false));
    }
}
