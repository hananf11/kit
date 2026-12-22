//! The wallpaper library. The choice is a setting, not a fork, so the wallpaper part keeps
//! receiving updates.

use crate::{preview, store::Store};
use anyhow::{Context, Result, bail};
use std::{
    collections::BTreeMap,
    env, fs,
    io::Write,
    path::{Path, PathBuf},
};

/// The picture shipped inside the wallpaper part.
const BUILTIN: &str = "pier";
const FORMATS: &[&str] = &["jpg", "jpeg", "png", "webp", "jxl"];

/// The lower-case extension, if it is a format the library offers.
pub fn format(path: &Path) -> Option<String> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    FORMATS.contains(&extension.as_str()).then_some(extension)
}

/// The user's folder first, then the system's, per the XDG base directories.
fn folders() -> Result<Vec<PathBuf>> {
    let user = match env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(env::var_os("HOME").context("HOME is not set")?).join(".local/share"),
    };
    let system = env::var_os("XDG_DATA_DIRS")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    Ok(std::iter::once(user)
        .chain(env::split_paths(&system))
        .map(|dir| dir.join("backgrounds"))
        .collect())
}

/// Symlinked folders are not followed, so a loop cannot hang the search.
fn search(root: &Path, dir: &Path, found: &mut BTreeMap<String, PathBuf>) -> Result<()> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(()); // missing or unreadable folders are normal
    };
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            search(root, &path, found)?;
        } else if format(&path).is_some() && path.is_file() {
            let name = path.strip_prefix(root)?.with_extension("");
            found
                .entry(name.to_string_lossy().into_owned())
                .or_insert(path);
        }
    }
    Ok(())
}

fn library() -> Result<BTreeMap<String, PathBuf>> {
    let mut found = BTreeMap::new();
    for folder in folders()? {
        search(&folder, &folder, &mut found)?;
    }
    found.remove(BUILTIN);
    Ok(found)
}

pub fn list(store: &Store, json: bool) -> Result<()> {
    let chosen = store.picture();
    let library = library()?;
    if json {
        let mut items = vec![serde_json::json!({ "name": BUILTIN, "active": chosen.is_none() })];
        items.extend(library.iter().map(|(name, path)| {
            serde_json::json!({ "name": name, "path": path, "active": chosen.as_ref() == Some(path) })
        }));
        println!("{}", serde_json::Value::from(items));
        return Ok(());
    }
    let mark = |active: bool| if active { '*' } else { ' ' };
    // writeln, not println: piping into `head` must not panic.
    let mut out = std::io::stdout().lock();
    writeln!(out, "{} {BUILTIN}", mark(chosen.is_none()))?;
    for (name, path) in library {
        writeln!(out, "{} {name}", mark(chosen.as_ref() == Some(&path)))?;
    }
    Ok(())
}

/// Takes a name from `list` or a path to a picture, and only switches if it loads.
pub fn set(store: &Store, name: &str) -> Result<()> {
    store.state()?;
    let picture = if name == BUILTIN {
        None
    } else {
        let path = match library()?.remove(name) {
            Some(path) => path,
            None => fs::canonicalize(name)
                .with_context(|| format!("no wallpaper \"{name}\"; see `kit wallpaper list`"))?,
        };
        if format(&path).is_none() {
            bail!("{} is not one of: {}", path.display(), FORMATS.join(", "));
        }
        preview::picture(store, &path)?.ensure_ok()?;
        Some(path)
    };
    store.set_picture(picture.as_deref())?;
    println!("wallpaper set to {name}");
    Ok(())
}
