//! Picks a dark theme from a picture: a quiet background in its overall hue and an accent in its
//! most vivid one. ImageMagick decodes, so every wallpaper format works.

use crate::theme::{Theme, contrast};
use anyhow::{Context, Result, bail};
use std::{path::Path, process::Command};

const BUCKETS: usize = 24;

pub fn from_picture(path: &Path) -> Result<Theme> {
    // The path is absolute, so ImageMagick cannot read it as a format prefix.
    let mut first_frame = path.as_os_str().to_owned();
    first_frame.push("[0]");
    let out = Command::new("magick")
        .arg(first_frame)
        .args(["-thumbnail", "64x64", "-alpha", "off"])
        .args(["-colorspace", "sRGB", "-depth", "8", "rgb:-"])
        .output()
        .context("the wallpaper theme needs ImageMagick (the `magick` command)")?;
    if !out.status.success() || out.stdout.is_empty() {
        bail!("ImageMagick could not read {}", path.display());
    }
    from_pixels(&out.stdout)
}

/// Hue in turns, and how vivid the pixel is from 0 to 1.
fn hue_and_chroma(rgb: [u8; 3]) -> (f64, f64) {
    let [r, g, b] = rgb.map(|c| f64::from(c) / 255.0);
    let max = r.max(g).max(b);
    let chroma = max - r.min(g).min(b);
    if chroma <= 0.0 {
        return (0.0, 0.0);
    }
    let sixth = if max <= r {
        ((g - b) / chroma).rem_euclid(6.0)
    } else if max <= g {
        (b - r) / chroma + 2.0
    } else {
        (r - g) / chroma + 4.0
    };
    (sixth / 6.0, chroma)
}

/// `#rrggbb` from hue (turns), saturation and lightness.
fn hsl(hue: f64, saturation: f64, lightness: f64) -> String {
    let amount = saturation * lightness.min(1.0 - lightness);
    let channel = |offset: f64| {
        let k = (offset + hue * 12.0).rem_euclid(12.0);
        let value = lightness - amount * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        (value.clamp(0.0, 1.0) * 255.0).round()
    };
    format!(
        "#{:02x}{:02x}{:02x}",
        channel(0.0) as u8,
        channel(8.0) as u8,
        channel(4.0) as u8
    )
}

/// The hue of the heaviest bucket, and whether the picture has any colour at all.
fn strongest(weights: &[f64; BUCKETS]) -> (f64, bool) {
    let best = weights.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1));
    best.map_or((0.0, false), |(index, weight)| {
        ((index as f64 + 0.5) / BUCKETS as f64, *weight > 1.0)
    })
}

fn from_pixels(rgb: &[u8]) -> Result<Theme> {
    let mut common = [0.0; BUCKETS];
    let mut vivid = [0.0; BUCKETS];
    for pixel in rgb.chunks_exact(3) {
        let (hue, chroma) = hue_and_chroma([pixel[0], pixel[1], pixel[2]]);
        let bucket = ((hue * BUCKETS as f64) as usize).min(BUCKETS - 1);
        common[bucket] += chroma;
        // Cubed, so a small bright detail such as a sunset beats a large dull area.
        vivid[bucket] += chroma.powi(3) * 8.0;
    }
    let (base, coloured) = strongest(&common);
    let (accent_hue, has_accent) = strongest(&vivid);
    let tint = if coloured { 1.0 } else { 0.0 };

    let background = hsl(base, 0.18 * tint, 0.13);
    let mut lightness = 0.68;
    let accent = loop {
        let accent = hsl(accent_hue, if has_accent { 0.85 } else { 0.0 }, lightness);
        // Some hues, such as blue, need lifting to stay readable.
        if contrast(&accent, &background)? >= 4.5 || lightness >= 0.95 {
            break accent;
        }
        lightness += 0.03;
    };
    Theme::parse(&format!(
        "background = \"{background}\"\nsurface = \"{}\"\ntext = \"{}\"\n\
         muted = \"{}\"\naccent = \"{accent}\"\n",
        hsl(base, 0.18 * tint, 0.22),
        hsl(base, 0.25 * tint, 0.93),
        hsl(base, 0.12 * tint, 0.72),
    ))
}

#[cfg(test)]
mod tests {
    use super::from_pixels;

    #[test]
    fn any_picture_gives_a_readable_theme() {
        let colours: [[u8; 3]; 8] = [
            [0, 0, 0],
            [255, 255, 255],
            [128, 128, 128],
            [255, 0, 0],
            [0, 255, 0],
            [0, 0, 255],
            [255, 140, 0],
            [20, 10, 60],
        ];
        for colour in colours {
            // `from_pixels` goes through `Theme::parse`, which enforces contrast.
            assert!(from_pixels(&colour.repeat(64)).is_ok(), "{colour:?}");
        }
    }

    #[test]
    fn different_pictures_give_different_themes() {
        let red = from_pixels(&[220, 30, 30].repeat(64)).map(|t| t.javascript());
        let blue = from_pixels(&[30, 30, 220].repeat(64)).map(|t| t.javascript());
        assert!(matches!((red, blue), (Ok(a), Ok(b)) if a != b));
    }
}
