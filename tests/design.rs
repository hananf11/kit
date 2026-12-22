//! The enforceable part of DESIGN.md.

use std::{fs, path::Path};

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn luminance(theme: &str, name: &str) -> f64 {
    let start = format!("var {name} = \"#");
    let hex = theme
        .lines()
        .find_map(|l| l.strip_prefix(&start))
        .and_then(|rest| u32::from_str_radix(rest.get(..6)?, 16).ok())
        .unwrap_or_else(|| panic!("theme.js needs `var {name} = \"#rrggbb\";`"));
    [(16, 0.2126), (8, 0.7152), (0, 0.0722)]
        .iter()
        .map(|(shift, weight)| {
            let c = f64::from((hex >> shift) & 255) / 255.0;
            let linear = if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            };
            weight * linear
        })
        .sum()
}

#[test]
fn theme_text_is_readable() {
    let theme = read(&root().join("parts/theme/theme.js"));
    let background = luminance(&theme, "background");
    for name in ["text", "muted", "accent"] {
        let other = luminance(&theme, name);
        let ratio = (other.max(background) + 0.05) / (other.min(background) + 0.05);
        assert!(ratio >= 4.5, "{name} has contrast {ratio:.1}, below 4.5");
    }
}

#[test]
fn parts_take_colours_and_font_sizes_from_the_theme() {
    let parts = fs::read_dir(root().join("parts")).unwrap_or_else(|err| panic!("{err}"));
    for part in parts.flatten() {
        let file = part.path().join("main.qml");
        if !file.exists() {
            continue;
        }
        for (number, line) in read(&file).lines().enumerate() {
            let literal_colour = line.contains("\"#") || line.contains("Qt.rgba");
            let literal_size = line
                .split_once("pixelSize:")
                .is_some_and(|(_, v)| v.trim().starts_with(|c: char| c.is_ascii_digit()));
            assert!(
                !literal_colour && !literal_size,
                "{}:{}: use a theme token (see DESIGN.md)",
                file.display(),
                number + 1
            );
        }
    }
}
