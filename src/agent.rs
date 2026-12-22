//! Lets Pi edit one draft. It gets no shell, sees nothing of the home directory except Pi itself,
//! and its changes to Pi's own files are discarded. It cannot apply anything.

use crate::store::Store;
use anyhow::{Context, Result, bail};
use std::{env, path::PathBuf, process::Command};

pub fn run(store: &Store, part: &str, request: &str) -> Result<()> {
    if store.draft_info(part).is_err() {
        store.fork(part)?;
    }
    let draft = store.draft(part);
    let home = PathBuf::from(env::var_os("HOME").context("HOME is not set")?);
    let pi = env::split_paths(&env::var_os("PATH").context("PATH is not set")?)
        .map(|dir| dir.join("pi"))
        .find(|p| p.exists())
        .context("pi is not on PATH")?;
    let pi_config = home.join(".pi");

    let mut cmd = Command::new("bwrap");
    cmd.args(["--die-with-parent", "--unshare-pid", "--new-session"])
        .args(["--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc"])
        .args(["--tmpfs", "/tmp", "--tmpfs", "/run"])
        .args([
            "--ro-bind-try",
            "/run/systemd/resolve",
            "/run/systemd/resolve",
        ])
        .arg("--tmpfs")
        .arg(&home);
    // Pi is often installed under the home directory by a version manager.
    for dir in [".local/share/mise", ".local/bin", ".npm-global", ".nvm"] {
        let dir = home.join(dir);
        cmd.arg("--ro-bind-try").arg(&dir).arg(&dir);
    }
    cmd.arg("--overlay-src")
        .arg(&pi_config)
        .arg("--tmp-overlay")
        .arg(&pi_config)
        .arg("--bind")
        .arg(&draft)
        .arg(&draft)
        .arg("--chdir")
        .arg(&draft)
        .arg(pi)
        .args(["--print", "--tools", "read,edit,write", "--no-mcp"])
        .args(["--no-session", "--no-context-files", "--no-skills"])
        .arg(format!(
            "You are editing the Kit shell part \"{part}\" (Quickshell QML). Its files are in the \
             current directory: main.qml and part.toml. Request: {request}"
        ));
    let status = cmd.status().context("could not run bwrap")?;
    if !status.success() {
        bail!("the sandboxed agent failed; Kit does not run it unsandboxed");
    }
    println!("review with `kit try {part}`, then `kit apply {part}`");
    Ok(())
}
