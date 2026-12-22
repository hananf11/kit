//! Built-in parts and turning a directory of parts into a runnable shell.

use crate::{store::copy_dir, wallpaper::format};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::{fs, path::Path};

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
        "theme",
        &[
            ("part.toml", include_bytes!("../parts/theme/part.toml")),
            ("theme.js", include_bytes!("../parts/theme/theme.js")),
            ("CHANGES.md", include_bytes!("../parts/theme/CHANGES.md")),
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
];

#[derive(Deserialize)]
struct Manifest {
    provides: String,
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

/// Builds `out` as a runnable shell from a directory of parts.
pub fn assemble(parts: &Path, picture: Option<&Path>, out: &Path) -> Result<()> {
    copy_dir(parts, &out.join("parts"))?;
    // Copied in, so a generation stays the same if the original moves, and previews can see it.
    let mut properties = String::new();
    if let Some(picture) = picture {
        let extension = format(picture).context("unsupported picture format")?;
        fs::copy(picture, out.join(format!("picture.{extension}")))
            .with_context(|| format!("copying {}", picture.display()))?;
        properties = format!("picture: Qt.resolvedUrl(\"picture.{extension}\")");
    }
    let mut bar = None;
    let mut widgets = Vec::new();
    let mut background = String::new();
    let mut names: Vec<_> = fs::read_dir(parts)?
        .map(|e| e.map(|e| e.file_name().to_string_lossy().into_owned()))
        .collect::<std::io::Result<_>>()?;
    names.sort();
    for name in names {
        check_name(&name)?;
        let path = parts.join(&name).join("part.toml");
        let text =
            fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        let manifest: Manifest =
            toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        match manifest.provides.as_str() {
            "bar" if bar.is_none() => bar = Some(name),
            "background" if background.is_empty() => {
                background = format!(
                    r#"
    Loader {{
        Component.onCompleted: setSource("parts/{name}/main.qml", {{ {properties} }})
        onStatusChanged: if (status === Loader.Error)
            console.warn("KIT-PART-FAILED {name}")
    }}
"#
                );
            }
            "theme" => {} // imported by path from other parts
            "bar-widget" => widgets.push(format!(
                "{{ name: \"{name}\", url: Qt.resolvedUrl(\"parts/{name}/main.qml\") }}"
            )),
            other => bail!("{name}: unsupported or duplicate interface \"{other}\""),
        }
    }
    let bar = bar.context("no part provides \"bar\"")?;
    let shell = format!(
        r#"import Quickshell
import QtQuick

ShellRoot {{{background}
    Loader {{
        Component.onCompleted: setSource("parts/{bar}/main.qml", {{ widgets: [{}] }})
        onStatusChanged: if (status === Loader.Error)
            console.warn("KIT-PART-FAILED {bar}")
    }}
}}
"#,
        widgets.join(", ")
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
