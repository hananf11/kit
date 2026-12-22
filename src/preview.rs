//! Loads a shell in a headless compositor inside bubblewrap: no network, no view of the user's
//! home, runtime directory or session bus. Draft code runs here before anyone has approved it.

use crate::{
    parts::assemble,
    settings::Values,
    store::Store,
    theme::{self, Choice},
};
use anyhow::{Context, Result, bail};
use std::{env, fs, path::Path, process::Command};

const SCRIPT: &str = r#"
cd /tmp/kit
: > work/sway.conf
WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman sway -c work/sway.conf >work/sway.log 2>&1 &
for _ in $(seq 100); do ls run/wayland-? >/dev/null 2>&1 && break; sleep 0.1; done
socket=$(ls run | grep -m1 '^wayland-[0-9]$') || exit 3
export WAYLAND_DISPLAY=$socket QT_QUICK_BACKEND=software
quickshell --no-color -p /tmp/kit/shell/shell.qml >work/log 2>&1 &
for _ in $(seq 100); do grep -qE 'Configuration Loaded|Failed to load' work/log && break; sleep 0.1; done
sleep 1
grim work/screenshot.png
"#;

pub struct Report {
    pub errors: Vec<String>,
    pub screenshot: Option<String>,
    pub log: String,
}

impl Report {
    fn new(log: &str, screenshot: Option<String>) -> Self {
        let mut errors: Vec<String> = log
            .lines()
            .filter(|l| {
                [
                    "KIT-PART-FAILED",
                    "Failed to load",
                    "TypeError",
                    "ReferenceError",
                    " scene",
                ]
                .iter()
                .any(|needle| l.contains(needle))
            })
            .map(str::to_owned)
            .collect();
        if !log.contains("Configuration Loaded") {
            errors.push("the shell did not finish loading".to_owned());
        }
        Self {
            errors,
            screenshot,
            log: log.to_owned(),
        }
    }

    pub fn print(&self, json: bool) -> Result<()> {
        if json {
            println!(
                "{}",
                serde_json::json!({ "ok": self.errors.is_empty(), "errors": self.errors,
                    "screenshot": self.screenshot, "log": self.log })
            );
            return Ok(());
        }
        for error in &self.errors {
            println!("{error}");
        }
        if let Some(path) = &self.screenshot {
            println!("screenshot: {path}");
        }
        Ok(())
    }

    pub fn ensure_ok(&self) -> Result<()> {
        if !self.errors.is_empty() {
            bail!("preview failed; nothing was changed");
        }
        Ok(())
    }
}

pub fn draft(store: &Store, part: &str) -> Result<Report> {
    run(store, &store.candidate(part)?)
}

/// The live parts with different settings.
pub fn settings(store: &Store, values: &Values) -> Result<Report> {
    live(store, values, &theme::active(store)?)
}

/// The live parts in a different theme.
pub fn theme(store: &Store, theme: &Choice) -> Result<Report> {
    live(store, &store.values()?, theme)
}

fn live(store: &Store, values: &Values, theme: &Choice) -> Result<Report> {
    let shell = store.data.join("candidate");
    if shell.exists() {
        fs::remove_dir_all(&shell)?;
    }
    assemble(&store.repo().join("parts"), values, theme, &shell)?;
    run(store, &shell)
}

fn run(store: &Store, shell: &Path) -> Result<Report> {
    let work = store.data.join("preview");
    if work.exists() {
        fs::remove_dir_all(&work)?;
    }
    fs::create_dir_all(&work)?;
    load(shell, &work)
}

fn load(shell: &Path, work: &Path) -> Result<Report> {
    let mut cmd = Command::new("bwrap");
    cmd.args([
        "--die-with-parent",
        "--unshare-net",
        "--unshare-pid",
        "--clearenv",
    ])
    .args(["--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc"])
    .args(["--tmpfs", "/run", "--tmpfs", "/tmp"]);
    if let Some(home) = env::var_os("HOME") {
        cmd.arg("--tmpfs").arg(home);
    }
    // For tools installed somewhere the sandbox hides, such as under $HOME.
    if let Some(extra) = env::var_os("KIT_PREVIEW_BIND") {
        for dir in env::split_paths(&extra) {
            cmd.arg("--ro-bind").arg(&dir).arg(&dir);
        }
    }
    cmd.args(["--perms", "0700", "--dir", "/tmp/kit/run"])
        .args(["--dir", "/tmp/kit/home"])
        .arg("--ro-bind")
        .arg(shell)
        .arg("/tmp/kit/shell")
        .arg("--bind")
        .arg(work)
        .arg("/tmp/kit/work")
        .args(["--setenv", "HOME", "/tmp/kit/home"])
        .args(["--setenv", "XDG_RUNTIME_DIR", "/tmp/kit/run"]);
    for var in ["PATH", "LD_LIBRARY_PATH", "QML_IMPORT_PATH", "LANG"] {
        if let Some(value) = env::var_os(var) {
            cmd.arg("--setenv").arg(var).arg(value);
        }
    }
    let out = cmd
        .args(["timeout", "30", "bash", "-c", SCRIPT])
        .output()
        .context("could not run bwrap; install bubblewrap")?;
    let log = fs::read_to_string(work.join("log")).with_context(|| {
        format!(
            "preview did not start (are sway, quickshell and grim installed?): {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )
    })?;
    let shot = work.join("screenshot.png");
    Ok(Report::new(
        &log,
        shot.exists().then(|| shot.display().to_string()),
    ))
}

#[cfg(test)]
mod tests {
    use super::Report;

    #[test]
    fn clean_log_passes_and_failures_do_not() {
        assert!(
            Report::new(" INFO: Configuration Loaded", None)
                .errors
                .is_empty()
        );
        assert!(!Report::new("", None).errors.is_empty());
        let broken = "qml: KIT-PART-FAILED calendar\n INFO: Configuration Loaded";
        assert_eq!(Report::new(broken, None).errors.len(), 1);
    }
}
