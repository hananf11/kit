use super::prune_files;
use anyhow::{Context, Result};
use std::fs;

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
