//! Built-in parts and turning a directory of parts into a runnable shell.

use crate::{
    palette,
    settings::{self, Setting, Values},
    store::copy_dir,
    theme::Choice,
};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::{collections::BTreeMap, fs, path::Path};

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
            ("CHANGES.md", include_bytes!("../parts/controls/CHANGES.md")),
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
fn loader(name: &str, property: Option<String>) -> String {
    format!(
        r#"
    Loader {{
        Component.onCompleted: setSource("parts/{name}/main.qml", {{ {} }})
        onStatusChanged: if (status === Loader.Error)
            console.warn("KIT-PART-FAILED {name}")
    }}
"#,
        property.unwrap_or_default()
    )
}

/// Builds `out` as a runnable shell from a directory of parts.
pub fn assemble(parts: &Path, values: &Values, theme: &Choice, out: &Path) -> Result<()> {
    copy_dir(parts, &out.join("parts"))?;
    // The "background" interface's `picture` setting, for themes picked from the wallpaper.
    let mut picture = None;
    let mut bar = None;
    let mut widgets = Vec::new();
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
        // Parts without settings get no property, so they need not declare one.
        let settings = if manifest.settings.is_empty() {
            None
        } else {
            Some(settings::qml(&name, &manifest, values, out)?)
        };
        let property = settings.as_ref().map(|s| format!("settings: {s}"));
        match manifest.provides.as_str() {
            "bar" if bar.is_none() => bar = Some((name, property)),
            "background" if background.is_empty() => {
                picture = settings::file(&name, &manifest, values, &dir, "picture");
                background = loader(&name, property);
            }
            // Anything that draws its own windows: a dock, a menu, notifications.
            "panel" => panels.push_str(&loader(&name, property)),
            // Installs from before themes moved into the core still have this part.
            "theme" => {}
            // Files other parts import; nothing to load.
            "library" => {}
            // A window of its own, opened with `kit open`; the shell does not load it.
            "app" => fs::write(
                out.join(format!("{name}.qml")),
                format!(
                    r#"import Quickshell
import QtQuick

ShellRoot {{
    Loader {{
        Component.onCompleted: setSource("parts/{name}/main.qml", {{ {} }})
        onStatusChanged: if (status === Loader.Error)
            Qt.exit(1)
    }}
}}
"#,
                    property.unwrap_or_default()
                ),
            )?,
            "bar-widget" => {
                let settings = settings.unwrap_or_else(|| "null".to_owned());
                let slot = match manifest.slot.as_str() {
                    "left" | "right" => manifest.slot.as_str(),
                    _ => "center",
                };
                widgets.push(format!(
                    "{{ name: \"{name}\", slot: \"{slot}\", url: Qt.resolvedUrl(\"parts/{name}/main.qml\"), settings: {settings} }}"
                ));
            }
            other => bail!("{name}: unsupported or duplicate interface \"{other}\""),
        }
    }
    // Parts import this by relative path.
    let javascript = match theme {
        Choice::Fixed(theme) => theme.javascript(),
        Choice::Wallpaper => {
            let picture = picture.context("the wallpaper theme needs a background picture")?;
            palette::from_picture(&std::path::absolute(picture)?)?.javascript()
        }
    };
    let theme_dir = out.join("parts/theme");
    fs::create_dir_all(&theme_dir)?;
    fs::write(theme_dir.join("theme.js"), javascript)?;
    let (bar, property) = bar.context("no part provides \"bar\"")?;
    let mut properties = vec![format!("widgets: [{}]", widgets.join(", "))];
    properties.extend(property);
    let shell = format!(
        r#"import Quickshell
import QtQuick

ShellRoot {{{background}{panels}
    Loader {{
        Component.onCompleted: setSource("parts/{bar}/main.qml", {{ {} }})
        onStatusChanged: if (status === Loader.Error)
            console.warn("KIT-PART-FAILED {bar}")
    }}
}}
"#,
        properties.join(", ")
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
