//! The enforceable part of DESIGN.md. Theme readability is checked in `src/theme.rs`.

use std::{fs, path::Path};

#[test]
fn parts_take_colours_and_font_sizes_from_the_theme() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let parts = fs::read_dir(root.join("parts")).unwrap_or_else(|err| panic!("{err}"));
    for part in parts.flatten() {
        let file = part.path().join("main.qml");
        if !file.exists() {
            continue;
        }
        let text =
            fs::read_to_string(&file).unwrap_or_else(|err| panic!("{}: {err}", file.display()));
        for (number, line) in text.lines().enumerate() {
            let literal_colour = line.contains("\"#")
                || line.contains("Qt.rgba")
                || line.contains("font.family: \"");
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
