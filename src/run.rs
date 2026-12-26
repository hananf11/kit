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
/// A generation that stays up this long becomes the rollback target.
const PROVEN: Duration = Duration::from_secs(5);
const LOAD_LIMIT: Duration = Duration::from_secs(15);

fn start(generation: &Path, log: &Path) -> Result<Child> {
    let file = File::create(log)?;
    Command::new("quickshell")
        .args(["--no-color", "-p"])
        .arg(generation.join("shell.qml"))
        .env("KIT_BIN", std::env::current_exe()?)
        .stdout(file.try_clone()?)
        .stderr(file)
        .spawn()
        .context("could not start quickshell; is it installed?")
}

/// Runs until the shell fails or `current` moves elsewhere. Returns whether it failed.
fn supervise(store: &Store, generation: &Path, good: &mut Option<PathBuf>) -> Result<bool> {
    let log = store.data.join("shell.log");
    let mut child = start(generation, &log)?;
    let started = Instant::now();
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
        if text.contains("Failed to load configuration")
            || text.contains("KIT-PART-FAILED")
            || (!loaded && started.elapsed() > LOAD_LIMIT)
        {
            break true;
        }
        if loaded && started.elapsed() > PROVEN {
            *good = Some(generation.to_owned());
        }
    };
    if child.try_wait()?.is_none() {
        child.kill()?;
    }
    child.wait()?;
    if failed {
        fs::copy(&log, store.data.join("failed.log"))?;
    }
    Ok(failed)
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
    let status = Command::new("quickshell")
        .arg("-p")
        .arg(file)
        .env("KIT_BIN", std::env::current_exe()?)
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
    loop {
        let generation =
            fs::read_link(store.current()).context("no active generation; run `kit init`")?;
        if !supervise(store, &generation, &mut good)? {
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
