//! Themes are data only, so sharing one cannot run anything. The core checks them and generates the
//! `theme.js` that every part imports.

use crate::{files::write_atomic, parts::check_name, preview, store::Store};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::{collections::BTreeMap, fs, io::Write, path::Path};

const DEFAULT: &str = "dusk";
/// Not a file: the colours are picked from the current wallpaper each time the shell is built.
const FROM_WALLPAPER: &str = "wallpaper";

/// What the user chose.
pub enum Choice {
    Fixed(Theme),
    Wallpaper,
}

const BUILTIN: &[(&str, &str)] = &[
    ("daylight", include_str!("../themes/daylight.toml")),
    ("dusk", include_str!("../themes/dusk.toml")),
    ("midnight", include_str!("../themes/midnight.toml")),
];

fn font() -> String {
    "Atkinson Hyperlegible Next".into()
}

fn font_size() -> u8 {
    14
}

/// The corner radius and bar height of a theme that names none.
const RADIUS: u8 = 8;
const BAR_HEIGHT: u8 = 30;
/// How much of a floating panel's colour covers what is under it, in percent. Below the minimum the
/// text on a panel cannot be read over a bright wallpaper.
const POPUP_OPACITY: u8 = 45;
const POPUP_OPACITY_MIN: u8 = 30;
const PERCENT: u8 = 100;

fn radius() -> u8 {
    RADIUS
}

fn bar_height() -> u8 {
    BAR_HEIGHT
}

fn popup_opacity() -> u8 {
    POPUP_OPACITY
}

fn danger_colour() -> String {
    "#e57373".into()
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Theme {
    background: String,
    surface: String,
    text: String,
    muted: String,
    accent: String,
    #[serde(default = "danger_colour")]
    danger: String,
    #[serde(default = "font")]
    font: String,
    #[serde(default = "font_size")]
    font_size: u8,
    #[serde(default = "radius")]
    radius: u8,
    #[serde(default = "bar_height")]
    bar_height: u8,
    #[serde(default = "popup_opacity")]
    popup_opacity: u8,
}

/// Relative luminance of `#rrggbb`, as defined by WCAG. Also the only colour syntax accepted, so
/// nothing else can reach the generated JavaScript.
fn luminance(colour: &str) -> Result<f64> {
    let rgb = colour
        .strip_prefix('#')
        .filter(|hex| hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()))
        .and_then(|hex| u32::from_str_radix(hex, 16).ok())
        .with_context(|| format!("\"{colour}\" is not a #rrggbb colour"))?;
    Ok([(16, 0.2126), (8, 0.7152), (0, 0.0722)]
        .iter()
        .map(|(shift, weight)| {
            let c = f64::from((rgb >> shift) & 255) / 255.0;
            let linear = if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            };
            weight * linear
        })
        .sum())
}

pub fn contrast(a: &str, b: &str) -> Result<f64> {
    let (a, b) = (luminance(a)?, luminance(b)?);
    Ok((a.max(b) + 0.05) / (a.min(b) + 0.05))
}

impl Theme {
    pub fn parse(text: &str) -> Result<Self> {
        let theme: Self = toml::from_str(text).context("not a valid theme")?;
        luminance(&theme.surface)?;
        for (name, colour, on) in [
            ("text", &theme.text, &theme.background),
            ("text", &theme.text, &theme.surface),
            ("muted", &theme.muted, &theme.background),
            ("accent", &theme.accent, &theme.background),
        ] {
            let ratio = contrast(colour, on)?;
            if ratio < 4.5 {
                bail!("{name} is hard to read: contrast {ratio:.1}, needs 4.5");
            }
        }
        let plain = |c: char| c.is_ascii_alphanumeric() || c == ' ' || c == '-';
        if theme.font.is_empty() || !theme.font.chars().all(plain) {
            bail!("font must be the name of a font, such as \"Inter\"");
        }
        for (name, value, range) in [
            ("font-size", theme.font_size, 10..=18),
            ("radius", theme.radius, 0..=24),
            ("bar-height", theme.bar_height, 28..=64),
            (
                "popup-opacity",
                theme.popup_opacity,
                POPUP_OPACITY_MIN..=PERCENT,
            ),
        ] {
            if !range.contains(&value) {
                bail!("{name} must be from {} to {}", range.start(), range.end());
            }
        }
        Ok(theme)
    }

    /// The built-in look, used for new installs and safe mode.
    pub fn default_theme() -> Result<Self> {
        let text = BUILTIN.iter().find(|(name, _)| *name == DEFAULT);
        Self::parse(text.context("the default theme is missing")?.1)
    }

    /// The values parts read, as they appear in `live.json`.
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "background": self.background, "surface": self.surface, "text": self.text,
            "muted": self.muted, "accent": self.accent, "danger": self.danger,
            "font": self.font, "fontSize": self.font_size, "smallFontSize": self.font_size.saturating_sub(2),
            "space": 8, "barHeight": self.bar_height, "radius": self.radius,
            "popupOpacity": self.popup_share(),
        })
    }

    /// `Theme.qml`: follows `live.json`, and starts from this theme if there is none.
    pub fn qml(&self) -> String {
        let mut out = String::from(
            "pragma Singleton\nimport Quickshell\nimport QtQuick\n\n\
             // Generated by Kit. Parts import this folder and read `Theme`.\nSingleton {\n",
        );
        // The lock screen's photo is always darkened, so text on it is light in every theme.
        out += "    readonly property color onPhoto: \"#f7f3ee\"\n";
        out += "    readonly property color onPhotoMuted: \"#d6cfdd\"\n";
        out += "    readonly property color onPhotoDanger: \"#ff9d96\"\n";
        if let serde_json::Value::Object(values) = self.json() {
            for (name, value) in values {
                let kind = if value.is_string() {
                    "string"
                } else if value.is_f64() {
                    "real"
                } else {
                    "int"
                };
                out +=
                    &format!("    readonly property {kind} {name}: Live.theme.{name} ?? {value}\n");
            }
        }
        out + "}\n"
    }

    /// The opacity as a fraction, which is what QML wants.
    fn popup_share(&self) -> f64 {
        f64::from(self.popup_opacity) / f64::from(PERCENT)
    }

    pub fn javascript(&self) -> String {
        format!(
            ".pragma library\n\n// Generated by Kit from the active theme.\n\
             var background = \"{}\";\nvar surface = \"{}\";\nvar text = \"{}\";\n\
             var muted = \"{}\";\nvar accent = \"{}\";\nvar danger = \"{}\";\nvar fontSize = {};\n\
             var smallFontSize = {};\nvar space = 8;\nvar barHeight = {};\nvar radius = {};\n",
            self.background,
            self.surface,
            self.text,
            self.muted,
            self.accent,
            self.danger,
            self.font_size,
            self.font_size.saturating_sub(2),
            self.bar_height,
            self.radius,
        ) + &format!("var popupOpacity = {};\n", self.popup_share())
    }
}

fn active_name(store: &Store) -> String {
    fs::read_to_string(store.data.join("theme-name")).unwrap_or_else(|_| DEFAULT.to_owned())
}

/// The active theme. A copy is kept, so editing or deleting the original changes nothing.
pub fn active(store: &Store) -> Result<Choice> {
    if active_name(store) == FROM_WALLPAPER {
        return Ok(Choice::Wallpaper);
    }
    let theme = match fs::read_to_string(store.data.join("theme.toml")) {
        Ok(text) => Theme::parse(&text).context("the active theme is damaged")?,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Theme::default_theme()?,
        Err(err) => return Err(err).context("reading the active theme"),
    };
    Ok(Choice::Fixed(theme))
}

/// Built-in themes plus the user's, by name. The user's replace built-ins of the same name.
fn library(store: &Store) -> Result<BTreeMap<String, String>> {
    let mut themes: BTreeMap<String, String> = BUILTIN
        .iter()
        .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
        .collect();
    let folder = store.config.join("themes");
    if folder.is_dir() {
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            let name = path.file_stem().and_then(|n| n.to_str());
            if let (Some(name), Some("toml")) = (name, path.extension().and_then(|e| e.to_str())) {
                themes.insert(name.to_owned(), fs::read_to_string(&path)?);
            }
        }
    }
    Ok(themes)
}

pub fn list(store: &Store, json: bool) -> Result<()> {
    let active = active_name(store);
    // writeln, not println: piping into `head` must not panic.
    let mut out = std::io::stdout().lock();
    let mut names: Vec<String> = library(store)?.into_keys().collect();
    names.push(FROM_WALLPAPER.to_owned());
    if json {
        let items: Vec<_> = names
            .iter()
            .map(|n| serde_json::json!({ "name": n, "active": *n == active }))
            .collect();
        writeln!(out, "{}", serde_json::Value::from(items))?;
        return Ok(());
    }
    for name in names {
        let mark = if name == active { '*' } else { ' ' };
        writeln!(out, "{mark} {name}")?;
    }
    Ok(())
}

pub fn set(store: &Store, name: &str) -> Result<()> {
    store.state()?;
    let (choice, text) = if name == FROM_WALLPAPER {
        (Choice::Wallpaper, None)
    } else {
        let text = library(store)?
            .remove(name)
            .with_context(|| format!("no theme \"{name}\"; see `kit theme list`"))?;
        let theme = Theme::parse(&text).with_context(|| format!("theme {name}"))?;
        (Choice::Fixed(theme), Some(text))
    };
    // A theme is checked data, not code, so it applies to the running shell at once. Choosing the
    // wallpaper's colours can still fail, if there is no picture to take them from.
    if matches!(choice, Choice::Wallpaper) {
        preview::theme(store, &choice)?.ensure_ok()?;
    }
    if let Some(text) = text {
        write_atomic(&store.data.join("theme.toml"), &text)?;
    }
    write_atomic(&store.data.join("theme-name"), name)?;
    store.changed()?;
    println!("theme set to {name}");
    Ok(())
}

/// Checks a theme file and adds it to the user's themes.
pub fn import(store: &Store, file: &Path) -> Result<()> {
    let name = file
        .file_stem()
        .and_then(|n| n.to_str())
        .context("the file needs a name")?;
    check_name(name)?;
    if name == FROM_WALLPAPER {
        bail!("\"{name}\" is reserved; rename the file");
    }
    let text = fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
    Theme::parse(&text)?;
    let folder = store.config.join("themes");
    fs::create_dir_all(&folder)?;
    let target = folder.join(format!("{name}.toml"));
    if target.exists() {
        bail!("{} already exists; remove it first", target.display());
    }
    fs::write(target, text)?;
    println!("imported; use it with `kit theme set {name}`");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{BUILTIN, Theme};

    #[test]
    fn built_in_themes_are_valid() {
        for (name, text) in BUILTIN {
            assert!(Theme::parse(text).is_ok(), "{name}");
        }
        assert!(Theme::default_theme().is_ok());
    }

    #[test]
    fn unreadable_or_injected_colours_are_rejected() {
        let dusk = BUILTIN[1].1;
        assert!(Theme::parse(&dusk.replace("#f2e9e1", "#2a2733")).is_err());
        assert!(Theme::parse(&dusk.replace("#f6b76b", "#f6b76b\\\"; evil(); //")).is_err());
        assert!(Theme::parse(&format!("{dusk}font-size = 99\n")).is_err());
    }
}
