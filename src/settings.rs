//! Typed settings. A part declares them in `part.toml`; the core stores, checks and passes them on,
//! and describes them well enough for a UI to draw without knowing the part.

use crate::{
    parts::{Manifest, check_name, read_manifest},
    preview,
    store::Store,
};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, hash_map::DefaultHasher},
    env, fs,
    hash::{Hash, Hasher},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
};

/// Values the user has changed, by part then key. Everything else uses the manifest's default.
pub type Values = BTreeMap<String, BTreeMap<String, Value>>;

#[derive(Deserialize, Serialize)]
pub struct Setting {
    label: String,
    #[serde(default)]
    help: String,
    #[serde(flatten)]
    kind: Kind,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Kind {
    Bool {
        default: bool,
    },
    Int {
        default: i64,
        min: i64,
        max: i64,
    },
    Text {
        default: String,
    },
    Choice {
        default: String,
        options: Vec<String>,
    },
    /// `default` is a file inside the part. `search` names a folder in the XDG data directories.
    File {
        default: String,
        formats: Vec<String>,
        search: Option<String>,
    },
}

fn extension(path: &Path) -> Option<String> {
    Some(path.extension()?.to_str()?.to_ascii_lowercase())
}

impl Setting {
    fn default(&self) -> Value {
        match &self.kind {
            Kind::Bool { default } => json!(default),
            Kind::Int { default, .. } => json!(default),
            Kind::Text { default } | Kind::Choice { default, .. } | Kind::File { default, .. } => {
                json!(default)
            }
        }
    }

    fn accepts(&self, value: &Value) -> bool {
        match &self.kind {
            Kind::Bool { .. } => value.is_boolean(),
            Kind::Int { min, max, .. } => {
                value.as_i64().is_some_and(|v| (*min..=*max).contains(&v))
            }
            Kind::Text { .. } => value.is_string(),
            Kind::Choice { options, .. } => value
                .as_str()
                .is_some_and(|v| options.iter().any(|o| o == v)),
            Kind::File { formats, .. } => value.as_str().is_some_and(|v| {
                let path = Path::new(v);
                path.is_file() && extension(path).is_some_and(|e| formats.contains(&e))
            }),
        }
    }

    fn expected(&self) -> String {
        match &self.kind {
            Kind::Bool { .. } => "true or false".to_owned(),
            Kind::Int { min, max, .. } => format!("a number from {min} to {max}"),
            Kind::Text { .. } => "text".to_owned(),
            Kind::Choice { options, .. } => format!("one of: {}", options.join(", ")),
            Kind::File { formats, .. } => format!("a file of type: {}", formats.join(", ")),
        }
    }
}

/// Rejects a manifest whose settings cannot be shown or passed to QML.
pub fn validate(part: &str, dir: &Path, manifest: &Manifest) -> Result<()> {
    for (key, setting) in &manifest.settings {
        check_name(key)?;
        let ok = match &setting.kind {
            // Plain names only, so neither can reach outside its folder.
            Kind::File {
                default, search, ..
            } => {
                Path::new(default).file_name() == Some(default.as_ref())
                    && dir.join(default).is_file()
                    && search.as_ref().is_none_or(|s| check_name(s).is_ok())
            }
            _ => setting.accepts(&setting.default()),
        };
        if !ok {
            bail!("{part}: setting \"{key}\" has an invalid default or search folder");
        }
    }
    Ok(())
}

/// The part's `settings` object as QML. Chosen files are copied into `out`, so a generation stays
/// the same if the original moves, and previews can see it. A value that no longer fits is ignored.
pub fn qml(part: &str, manifest: &Manifest, values: &Values, out: &Path) -> Result<String> {
    let mut fields = Vec::new();
    for (key, setting) in &manifest.settings {
        let chosen = values
            .get(part)
            .and_then(|v| v.get(key))
            .filter(|v| setting.accepts(v));
        let value = match &setting.kind {
            Kind::File { default, .. } => {
                let relative = match chosen.and_then(Value::as_str) {
                    Some(path) => {
                        let extension = extension(Path::new(path)).unwrap_or_default();
                        let name = format!("settings/{part}-{key}.{extension}");
                        fs::create_dir_all(out.join("settings"))?;
                        fs::copy(path, out.join(&name))
                            .with_context(|| format!("copying {path}"))?;
                        name
                    }
                    None => format!("parts/{part}/{default}"),
                };
                format!("Qt.resolvedUrl({})", json!(relative))
            }
            _ => chosen
                .cloned()
                .unwrap_or_else(|| setting.default())
                .to_string(),
        };
        fields.push(format!("{}: {value}", json!(key)));
    }
    Ok(format!("{{ {} }}", fields.join(", ")))
}

/// What the user has chosen for a part, for `live.json`. Chosen files are copied beside it, so the
/// shell keeps working if the original moves, and named after their source so a new choice is seen.
pub fn chosen(
    part: &str,
    manifest: &Manifest,
    values: &Values,
    folder: &Path,
) -> Result<BTreeMap<String, Value>> {
    let mut out = BTreeMap::new();
    for (key, setting) in &manifest.settings {
        let Some(value) = values
            .get(part)
            .and_then(|v| v.get(key))
            .filter(|v| setting.accepts(v))
        else {
            continue;
        };
        let value = match (&setting.kind, value.as_str()) {
            (Kind::File { .. }, Some(path)) => {
                let mut hash = DefaultHasher::new();
                path.hash(&mut hash);
                fs::metadata(path)
                    .and_then(|m| m.modified())
                    .ok()
                    .hash(&mut hash);
                let extension = extension(Path::new(path)).unwrap_or_default();
                let name = format!("files/{part}-{key}-{:016x}.{extension}", hash.finish());
                let copy = folder.join(&name);
                if !copy.is_file() {
                    fs::create_dir_all(folder.join("files"))?;
                    fs::copy(path, &copy).with_context(|| format!("copying {path}"))?;
                }
                json!({ "file": name })
            }
            _ => value.clone(),
        };
        out.insert(key.clone(), value);
    }
    Ok(out)
}

/// The file a part's file setting currently points at: the user's choice, or the part's own.
pub fn file(
    part: &str,
    manifest: &Manifest,
    values: &Values,
    dir: &Path,
    key: &str,
) -> Option<PathBuf> {
    let setting = manifest.settings.get(key)?;
    let Kind::File { default, .. } = &setting.kind else {
        return None;
    };
    let chosen = values
        .get(part)
        .and_then(|v| v.get(key))
        .filter(|v| setting.accepts(v))
        .and_then(Value::as_str);
    Some(chosen.map_or_else(|| dir.join(default), PathBuf::from))
}

fn manifest(store: &Store, part: &str) -> Result<Manifest> {
    read_manifest(&store.part_dir(part)?)
}

fn find<'a>(manifest: &'a Manifest, part: &str, key: &str) -> Result<&'a Setting> {
    manifest
        .settings
        .get(key)
        .with_context(|| format!("{part} has no setting \"{key}\"; see `kit settings {part}`"))
}

/// Files offered for a file setting: the user's data directory first, then the system's.
fn library(folder: &str, formats: &[String]) -> Result<BTreeMap<String, PathBuf>> {
    let user = match env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(env::var_os("HOME").context("HOME is not set")?).join(".local/share"),
    };
    let system = env::var_os("XDG_DATA_DIRS")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut found = BTreeMap::new();
    for dir in std::iter::once(user).chain(env::split_paths(&system)) {
        let root = dir.join(folder);
        search(&root, &root, formats, &mut found)?;
    }
    Ok(found)
}

/// Symlinked folders are not followed, so a loop cannot hang the search.
fn search(
    root: &Path,
    dir: &Path,
    formats: &[String],
    found: &mut BTreeMap<String, PathBuf>,
) -> Result<()> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(()); // missing or unreadable folders are normal
    };
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            search(root, &path, formats, found)?;
        } else if extension(&path).is_some_and(|e| formats.contains(&e)) && path.is_file() {
            let name = path.strip_prefix(root)?.with_extension("");
            found
                .entry(name.to_string_lossy().into_owned())
                .or_insert(path);
        }
    }
    Ok(())
}

/// Lists settings with their schema and current value.
pub fn list(store: &Store, only: Option<&str>, as_json: bool) -> Result<()> {
    let values = store.values()?;
    let mut parts = Vec::new();
    for name in store.parts()? {
        if only.is_none_or(|o| o == name) {
            parts.push((manifest(store, &name)?, name));
        }
    }
    if parts.is_empty() {
        bail!("no such part; see `kit status`");
    }
    // writeln, not println: piping into `head` must not panic.
    let mut out = std::io::stdout().lock();
    let mut items = Vec::new();
    for (manifest, part) in &parts {
        for (key, setting) in &manifest.settings {
            let value = values
                .get(part)
                .and_then(|v| v.get(key))
                .filter(|v| setting.accepts(v))
                .cloned()
                .unwrap_or_else(|| setting.default());
            if as_json {
                let mut item = serde_json::to_value(setting)?;
                item["part"] = json!(part);
                item["key"] = json!(key);
                item["value"] = value;
                if let Kind::File { default, .. } = &setting.kind {
                    item["default-path"] = json!(store.part_dir(part)?.join(default));
                }
                items.push(item);
            } else {
                let expected = setting.expected();
                writeln!(
                    out,
                    "{part} {key} = {value}  ({}; {expected})",
                    setting.label
                )?;
            }
        }
    }
    if as_json {
        writeln!(out, "{}", Value::from(items))?;
    }
    Ok(())
}

/// A small copy of each picture, made once and kept in the cache. Without ImageMagick, or for a
/// file it cannot read, the picture itself is used.
fn thumbnails<'a>(pictures: impl Iterator<Item = &'a PathBuf>) -> Vec<PathBuf> {
    let pictures: Vec<&PathBuf> = pictures.collect();
    let cache = env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .map(|c| c.join("kit/thumbnails"));
    let Some(cache) = cache.filter(|c| fs::create_dir_all(c).is_ok()) else {
        return pictures.into_iter().cloned().collect();
    };
    let small = |picture: &Path| -> PathBuf {
        let mut hash = DefaultHasher::new();
        picture.hash(&mut hash);
        fs::metadata(picture)
            .and_then(|m| m.modified())
            .ok()
            .hash(&mut hash);
        let out = cache.join(format!("{:016x}.jpg", hash.finish()));
        if out.is_file() {
            return out;
        }
        let made = Command::new("magick")
            .arg(picture)
            .args(["-thumbnail", "320x200^", "-quality", "80"])
            .arg(&out)
            .env("MAGICK_THREAD_LIMIT", "1")
            .stderr(Stdio::null())
            .status();
        if made.is_ok_and(|s| s.success()) && out.is_file() {
            out
        } else {
            picture.to_path_buf()
        }
    };
    let workers = thread::available_parallelism().map_or(4, std::num::NonZero::get);
    let chunk = pictures.len().div_ceil(workers).max(1);
    thread::scope(|scope| {
        let running: Vec<_> = pictures
            .chunks(chunk)
            .map(|some| {
                (
                    some,
                    scope.spawn(|| some.iter().map(|p| small(p)).collect::<Vec<_>>()),
                )
            })
            .collect();
        running
            .into_iter()
            .flat_map(|(some, worker)| {
                worker
                    .join()
                    .unwrap_or_else(|_| some.iter().map(|p| (*p).clone()).collect())
            })
            .collect()
    })
}

/// Lists what a file, choice or bool setting can be set to.
pub fn options(store: &Store, part: &str, key: &str, as_json: bool) -> Result<()> {
    let manifest = manifest(store, part)?;
    let names = match &find(&manifest, part, key)?.kind {
        Kind::Choice { options, .. } => options.clone(),
        Kind::Bool { .. } => vec!["true".to_owned(), "false".to_owned()],
        Kind::File {
            search: Some(folder),
            formats,
            ..
        } => {
            let files = library(folder, formats)?;
            if as_json {
                let items: Vec<Value> = files
                    .iter()
                    .zip(thumbnails(files.values()))
                    .map(|((name, path), small)| json!({ "name": name, "path": path, "thumbnail": small }))
                    .collect();
                writeln!(std::io::stdout().lock(), "{}", Value::from(items))?;
                return Ok(());
            }
            files.into_keys().collect()
        }
        _ => bail!("{part} {key} has no list of options"),
    };
    let mut out = std::io::stdout().lock();
    if as_json {
        writeln!(out, "{}", json!(names))?;
        return Ok(());
    }
    for name in names {
        writeln!(out, "{name}")?;
    }
    Ok(())
}

fn parse(setting: &Setting, text: &str) -> Result<Value> {
    let value = match &setting.kind {
        Kind::Bool { .. } => text.parse::<bool>().ok().map(Value::from),
        Kind::Int { .. } => text.parse::<i64>().ok().map(Value::from),
        Kind::Text { .. } | Kind::Choice { .. } => Some(json!(text)),
        Kind::File {
            search, formats, ..
        } => {
            let listed = match search {
                Some(folder) => library(folder, formats)?.remove(text),
                None => None,
            };
            let path = listed.map_or_else(|| fs::canonicalize(text), Ok).ok();
            path.and_then(|p| p.to_str().map(Value::from))
        }
    };
    value
        .filter(|v| setting.accepts(v))
        .with_context(|| format!("\"{text}\" is not {}", setting.expected()))
}

/// Changes a setting, only if the shell still loads with it.
pub fn set(store: &Store, part: &str, key: &str, text: &str) -> Result<()> {
    let manifest = manifest(store, part)?;
    let setting = find(&manifest, part, key)?;
    let value = parse(setting, text)?;
    // A picture that can be shrunk to a thumbnail is one that can be shown.
    let readable = matches!(setting.kind, Kind::File { .. })
        && value.as_str().is_some_and(|path| {
            let path = PathBuf::from(path);
            thumbnails(std::iter::once(&path)).first() != Some(&path)
        });
    let mut values = store.values()?;
    values
        .entry(part.to_owned())
        .or_default()
        .insert(key.to_owned(), value);
    // Values are checked above and change no code, so they apply at once. A file that cannot be
    // read as a picture is test-run, to find out whether the part can show it.
    if matches!(setting.kind, Kind::File { .. }) && !readable {
        preview::settings(store, &values)?.ensure_ok()?;
    }
    store.set_values(&values)?;
    println!("{part} {key} set to {text}");
    Ok(())
}

pub fn reset(store: &Store, part: &str, key: &str) -> Result<()> {
    find(&manifest(store, part)?, part, key)?;
    let mut values = store.values()?;
    if let Some(keys) = values.get_mut(part) {
        keys.remove(key);
    }
    store.set_values(&values)?;
    println!("{part} {key} reset to its default");
    Ok(())
}
