//! Built-in parts and turning a directory of parts into a runnable shell.

use crate::{
    files::{copy_dir, write_atomic},
    palette,
    settings::{self, Setting, Values},
    theme::{Choice, Theme},
};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

const LIVE: &str = include_str!("live.qml");

/// Parts compiled into the binary. A new release is a new upstream; safe mode uses these.
/// (file name, contents)
type File = (&'static str, &'static [u8]);

pub const BUILTINS: &[(&str, &[File])] = &[
    (
        "wallpaper",
        &[
            ("part.toml", include_bytes!("../parts/wallpaper/part.toml")),
            ("main.qml", include_bytes!("../parts/wallpaper/main.qml")),
            (
                "CHANGES.md",
                include_bytes!("../parts/wallpaper/CHANGES.md"),
            ),
            ("LICENSE", include_bytes!("../parts/wallpaper/LICENSE")),
            (
                "wallpaper.jpg",
                include_bytes!("../parts/wallpaper/wallpaper.jpg"),
            ),
        ],
    ),
    (
        "font",
        &[
            ("part.toml", include_bytes!("../parts/font/part.toml")),
            ("Atkinson.ttf", include_bytes!("../parts/font/Atkinson.ttf")),
            ("CHANGES.md", include_bytes!("../parts/font/CHANGES.md")),
            ("LICENSE", include_bytes!("../parts/font/LICENSE")),
        ],
    ),
    (
        "motion",
        &[
            ("part.toml", include_bytes!("../parts/motion/part.toml")),
            ("qmldir", include_bytes!("../parts/motion/qmldir")),
            ("Motion.qml", include_bytes!("../parts/motion/Motion.qml")),
            ("Appear.qml", include_bytes!("../parts/motion/Appear.qml")),
            ("Glide.qml", include_bytes!("../parts/motion/Glide.qml")),
            ("Tint.qml", include_bytes!("../parts/motion/Tint.qml")),
            ("CHANGES.md", include_bytes!("../parts/motion/CHANGES.md")),
        ],
    ),
    (
        "icons",
        &[
            ("part.toml", include_bytes!("../parts/icons/part.toml")),
            ("icons.js", include_bytes!("../parts/icons/icons.js")),
            ("CHANGES.md", include_bytes!("../parts/icons/CHANGES.md")),
            ("LICENSE", include_bytes!("../parts/icons/LICENSE")),
        ],
    ),
    (
        "controls",
        &[
            ("part.toml", include_bytes!("../parts/controls/part.toml")),
            ("qmldir", include_bytes!("../parts/controls/qmldir")),
            ("Slider.qml", include_bytes!("../parts/controls/Slider.qml")),
            (
                "Brightness.qml",
                include_bytes!("../parts/controls/Brightness.qml"),
            ),
            ("Sound.qml", include_bytes!("../parts/controls/Sound.qml")),
            (
                "Network.qml",
                include_bytes!("../parts/controls/Network.qml"),
            ),
            (
                "NetworkInfo.qml",
                include_bytes!("../parts/controls/NetworkInfo.qml"),
            ),
            (
                "NetworkAction.qml",
                include_bytes!("../parts/controls/NetworkAction.qml"),
            ),
            (
                "NetworkEntry.qml",
                include_bytes!("../parts/controls/NetworkEntry.qml"),
            ),
            ("Toggle.qml", include_bytes!("../parts/controls/Toggle.qml")),
            ("CHANGES.md", include_bytes!("../parts/controls/CHANGES.md")),
        ],
    ),
    (
        "drives",
        &[
            ("part.toml", include_bytes!("../parts/drives/part.toml")),
            ("main.qml", include_bytes!("../parts/drives/main.qml")),
            ("CHANGES.md", include_bytes!("../parts/drives/CHANGES.md")),
        ],
    ),
    (
        "osd",
        &[
            ("part.toml", include_bytes!("../parts/osd/part.toml")),
            ("main.qml", include_bytes!("../parts/osd/main.qml")),
            ("CHANGES.md", include_bytes!("../parts/osd/CHANGES.md")),
        ],
    ),
    (
        "bar",
        &[
            ("part.toml", include_bytes!("../parts/bar/part.toml")),
            ("main.qml", include_bytes!("../parts/bar/main.qml")),
            ("CHANGES.md", include_bytes!("../parts/bar/CHANGES.md")),
        ],
    ),
    (
        "calendar",
        &[
            ("part.toml", include_bytes!("../parts/calendar/part.toml")),
            ("main.qml", include_bytes!("../parts/calendar/main.qml")),
            ("CHANGES.md", include_bytes!("../parts/calendar/CHANGES.md")),
        ],
    ),
    (
        "settings",
        &[
            ("part.toml", include_bytes!("../parts/settings/part.toml")),
            ("main.qml", include_bytes!("../parts/settings/main.qml")),
            ("qmldir", include_bytes!("../parts/settings/qmldir")),
            (
                "Options.qml",
                include_bytes!("../parts/settings/Options.qml"),
            ),
            (
                "KeyboardPage.qml",
                include_bytes!("../parts/settings/KeyboardPage.qml"),
            ),
            (
                "PowerPage.qml",
                include_bytes!("../parts/settings/PowerPage.qml"),
            ),
            (
                "TouchpadPage.qml",
                include_bytes!("../parts/settings/TouchpadPage.qml"),
            ),
            ("Label.qml", include_bytes!("../parts/settings/Label.qml")),
            (
                "ScreenLayout.qml",
                include_bytes!("../parts/settings/ScreenLayout.qml"),
            ),
            (
                "DisplayPage.qml",
                include_bytes!("../parts/settings/DisplayPage.qml"),
            ),
            (
                "SoundPage.qml",
                include_bytes!("../parts/settings/SoundPage.qml"),
            ),
            (
                "NetworkPage.qml",
                include_bytes!("../parts/settings/NetworkPage.qml"),
            ),
            (
                "Pictures.qml",
                include_bytes!("../parts/settings/Pictures.qml"),
            ),
            ("Choice.qml", include_bytes!("../parts/settings/Choice.qml")),
            (
                "Thumbnail.qml",
                include_bytes!("../parts/settings/Thumbnail.qml"),
            ),
            ("CHANGES.md", include_bytes!("../parts/settings/CHANGES.md")),
        ],
    ),
    (
        "workspaces",
        &[
            ("part.toml", include_bytes!("../parts/workspaces/part.toml")),
            ("main.qml", include_bytes!("../parts/workspaces/main.qml")),
            (
                "CHANGES.md",
                include_bytes!("../parts/workspaces/CHANGES.md"),
            ),
        ],
    ),
    (
        "menu",
        &[
            ("part.toml", include_bytes!("../parts/menu/part.toml")),
            ("main.qml", include_bytes!("../parts/menu/main.qml")),
            ("CHANGES.md", include_bytes!("../parts/menu/CHANGES.md")),
        ],
    ),
    (
        "overview",
        &[
            ("part.toml", include_bytes!("../parts/overview/part.toml")),
            ("main.qml", include_bytes!("../parts/overview/main.qml")),
            ("CHANGES.md", include_bytes!("../parts/overview/CHANGES.md")),
        ],
    ),
    (
        "notifications",
        &[
            (
                "part.toml",
                include_bytes!("../parts/notifications/part.toml"),
            ),
            (
                "main.qml",
                include_bytes!("../parts/notifications/main.qml"),
            ),
            (
                "CHANGES.md",
                include_bytes!("../parts/notifications/CHANGES.md"),
            ),
        ],
    ),
    (
        "status",
        &[
            ("part.toml", include_bytes!("../parts/status/part.toml")),
            ("main.qml", include_bytes!("../parts/status/main.qml")),
            ("Apps.qml", include_bytes!("../parts/status/Apps.qml")),
            ("qmldir", include_bytes!("../parts/status/qmldir")),
            ("CHANGES.md", include_bytes!("../parts/status/CHANGES.md")),
        ],
    ),
];

#[derive(Deserialize)]
pub struct Manifest {
    provides: String,
    /// Where a bar widget sits: "left", "center" (the default) or "right".
    #[serde(default)]
    slot: String,
    #[serde(default)]
    pub settings: BTreeMap<String, Setting>,
}

pub fn read_manifest(dir: &Path) -> Result<Manifest> {
    let path = dir.join("part.toml");
    let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}

pub fn write_builtins(parts: &Path) -> Result<()> {
    for (name, files) in BUILTINS {
        let dir = parts.join(name);
        fs::create_dir_all(&dir)?;
        for (file, contents) in *files {
            fs::write(dir.join(file), contents)?;
        }
    }
    Ok(())
}

/// QML that loads one part into the shell and reports it if it cannot.
fn loader(name: &str, settings: Option<String>) -> String {
    loader_with(name, settings, "")
}

/// `settings` is a QML expression, bound so that the part sees changes as they are made.
fn loader_with(name: &str, settings: Option<String>, initial: &str) -> String {
    let (first, bind) = match settings {
        Some(expression) => {
            let comma = if initial.is_empty() { "" } else { ", " };
            (
                format!("{initial}{comma}settings: {expression}"),
                format!("\n        onLoaded: item.settings = Qt.binding(() => {expression})"),
            )
        }
        None => (initial.to_owned(), String::new()),
    };
    format!(
        r#"
    Loader {{
        Component.onCompleted: setSource("parts/{name}/main.qml", {{ {first} }}){bind}
        onStatusChanged: if (status === Loader.Error)
            console.warn("KIT-PART-FAILED {name}")
    }}
"#
    )
}

/// Writes `folder/live.json`: the theme and every chosen value. The running shell watches it.
pub fn live(parts: &Path, values: &Values, theme: &Choice, folder: &Path) -> Result<()> {
    let mut chosen = serde_json::Map::new();
    let mut picture = None;
    for entry in fs::read_dir(parts)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        check_name(&name)?;
        let dir = parts.join(&name);
        let manifest = read_manifest(&dir)?;
        if manifest.provides == "background" {
            picture = settings::file(&name, &manifest, values, &dir, "picture");
        }
        let own = settings::chosen(&name, &manifest, values, folder)?;
        if !own.is_empty() {
            chosen.insert(name, serde_json::to_value(own)?);
        }
    }
    let theme = match theme {
        Choice::Fixed(theme) => theme.json(),
        Choice::Wallpaper => from_wallpaper(picture)?.json(),
    };
    let text = serde_json::json!({ "theme": theme, "settings": chosen });
    write_atomic(&folder.join("live.json"), &text.to_string())?;
    prune_files(folder, &text)?;
    Ok(())
}

/// Removes copies of pictures no longer chosen. A copy is kept only when `live.json` names it
/// exactly: a substring match would keep a copy whose name happens to sit inside another name,
/// and would delete a chosen copy whose name is escaped in the JSON text.
fn prune_files(folder: &Path, live: &serde_json::Value) -> Result<()> {
    let used = chosen_files(live);
    let Ok(files) = fs::read_dir(folder.join("files")) else {
        return Ok(()); // no copies were ever made
    };
    for file in files {
        let file = file?;
        if !used.contains(file.file_name().to_string_lossy().as_ref()) {
            fs::remove_file(file.path())?;
        }
    }
    Ok(())
}

/// The file names `live.json` names under `settings`, without their `files/` prefix.
fn chosen_files(live: &serde_json::Value) -> BTreeSet<String> {
    let mut used = BTreeSet::new();
    let Some(settings) = live.get("settings").and_then(serde_json::Value::as_object) else {
        return used;
    };
    for part in settings.values() {
        let Some(values) = part.as_object() else {
            continue;
        };
        for value in values.values() {
            let chosen = value
                .get("file")
                .and_then(serde_json::Value::as_str)
                .and_then(|name| name.strip_prefix("files/"));
            if let Some(bare) = chosen {
                used.insert(bare.to_owned());
            }
        }
    }
    used
}

fn from_wallpaper(picture: Option<PathBuf>) -> Result<Theme> {
    let picture = picture.context("the wallpaper theme needs a background picture")?;
    palette::from_picture(&std::path::absolute(picture)?)
}

/// Builds `out` as a runnable shell from a directory of parts.
pub fn assemble(parts: &Path, values: &Values, theme: &Choice, out: &Path) -> Result<()> {
    copy_dir(parts, &out.join("parts"))?;
    // The "background" interface's `picture` setting, for themes picked from the wallpaper.
    let mut picture = None;
    let mut bar = None;
    let mut widgets = Vec::new();
    let mut controls = Vec::new();
    let mut background = String::new();
    let mut panels = String::new();
    let mut names: Vec<_> = fs::read_dir(parts)?
        .map(|e| e.map(|e| e.file_name().to_string_lossy().into_owned()))
        .collect::<std::io::Result<_>>()?;
    names.sort();
    for name in names {
        check_name(&name)?;
        let dir = parts.join(&name);
        let manifest = read_manifest(&dir)?;
        settings::validate(&name, &dir, &manifest)?;
        // Parts without settings get no property, so they need not declare one. The code holds
        // the defaults; what the user chose comes from live.json while the shell runs.
        let live = if manifest.settings.is_empty() {
            None
        } else {
            let defaults = settings::qml(&name, &manifest, &Values::new(), out)?;
            Some(format!("Live.of(\"{name}\", ({defaults}))"))
        };
        match manifest.provides.as_str() {
            "bar" if bar.is_none() => bar = Some((name, live)),
            "background" if background.is_empty() => {
                picture = settings::file(&name, &manifest, values, &dir, "picture");
                background = loader(&name, live);
            }
            // Anything that draws its own windows: a dock, a menu, notifications.
            "panel" => panels.push_str(&loader(&name, live)),
            // Installs from before themes moved into the core still have this part.
            "theme" => {}
            // Files other parts import; nothing to load.
            "library" => {}
            // A quick control: the status menu shows every one installed.
            "control" => controls.push(format!("Qt.resolvedUrl(\"../{name}/main.qml\")")),
            // A window of its own, opened with `kit open`; the shell does not load it.
            "app" => {
                let load = loader(&name, live).replace(
                    &format!("console.warn(\"KIT-PART-FAILED {name}\")"),
                    "Qt.exit(1)",
                );
                fs::write(
                    out.join(format!("{name}.qml")),
                    format!(
                        "import Quickshell\nimport QtQuick\nimport \"parts/theme\"\n\nShellRoot {{{load}}}\n"
                    ),
                )?;
            }
            "bar-widget" => {
                let slot = match manifest.slot.as_str() {
                    "left" | "right" => manifest.slot.as_str(),
                    _ => "center",
                };
                // An object rather than a plain value, so the bar sees settings change.
                let id = format!("widget{}", widgets.len());
                let settings = live.unwrap_or_else(|| "null".to_owned());
                panels.push_str(&format!(
                    "\n    QtObject {{\n        id: {id}\n        readonly property string name: \"{name}\"\n        readonly property string slot: \"{slot}\"\n        readonly property url url: Qt.resolvedUrl(\"parts/{name}/main.qml\")\n        readonly property var settings: {settings}\n    }}\n"
                ));
                widgets.push(id);
            }
            other => bail!("{name}: unsupported or duplicate interface \"{other}\""),
        }
    }
    // Parts import this folder. theme.js is for parts forked before themes changed at run time;
    // they keep the colours they started with.
    let fixed = match theme {
        Choice::Fixed(theme) => theme,
        Choice::Wallpaper => &from_wallpaper(picture)?,
    };
    let theme_dir = out.join("parts/theme");
    fs::create_dir_all(&theme_dir)?;
    fs::write(theme_dir.join("theme.js"), fixed.javascript())?;
    fs::write(theme_dir.join("Theme.qml"), fixed.qml())?;
    fs::write(theme_dir.join("Live.qml"), LIVE)?;
    fs::write(
        theme_dir.join("Controls.qml"),
        format!(
            "pragma Singleton\nimport QtQuick\n\nQtObject {{\n    readonly property var list: [{}]\n}}\n",
            controls.join(", ")
        ),
    )?;
    fs::write(
        theme_dir.join("qmldir"),
        "singleton Theme 1.0 Theme.qml\nsingleton Live 1.0 Live.qml\nsingleton Controls 1.0 Controls.qml\n",
    )?;
    live(parts, values, theme, out)?;
    let (bar, settings) = bar.context("no part provides \"bar\"")?;
    let widgets = format!("widgets: [{}]", widgets.join(", "));
    let bar_loader = loader_with(&bar, settings, &widgets);
    let shell = format!(
        r#"import Quickshell
import QtQuick
import "parts/theme"

ShellRoot {{{background}{panels}{bar_loader}}}
"#
    );
    fs::write(out.join("shell.qml"), shell)?;
    Ok(())
}

/// Part names become paths and QML strings, so keep them plain.
pub fn check_name(name: &str) -> Result<()> {
    let ok = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !ok {
        bail!("invalid part name \"{name}\": use a-z, 0-9 and -");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_live_json_names_exactly_are_kept() -> Result<()> {
        let dir = tempfile::tempdir().context("a temporary directory")?;
        let files = dir.path().join("files");
        fs::create_dir_all(&files)?;
        fs::write(files.join("wallpaper-picture-aa.jpg"), "x")?;
        // A name that sits only inside the chosen name must not be kept.
        fs::write(files.join("aa.jpg"), "x")?;
        // A name escaped in the JSON text must still be found.
        fs::write(files.join(r#"weird.jpg"z"#), "x")?;
        fs::write(files.join("unrelated.jpg"), "x")?;
        let live = serde_json::json!({
            "theme": {},
            "settings": {
                "wallpaper": {
                    "picture": { "file": "files/wallpaper-picture-aa.jpg" },
                    "other": { "file": r#"files/weird.jpg"z"# }
                }
            }
        });
        prune_files(dir.path(), &live)?;
        assert!(
            files.join("wallpaper-picture-aa.jpg").is_file(),
            "the chosen copy stays"
        );
        assert!(
            files.join(r#"weird.jpg"z"#).is_file(),
            "a name escaped in JSON is still found"
        );
        assert!(
            !files.join("aa.jpg").exists(),
            "a substring of a chosen name is not kept"
        );
        assert!(
            !files.join("unrelated.jpg").exists(),
            "an unchosen copy is removed"
        );
        Ok(())
    }
}
