use super::{Store, git};
use crate::files::write_atomic;
use anyhow::{Context, Result};
use std::fs;

fn setup() -> Result<(tempfile::TempDir, Store)> {
    let dir = tempfile::tempdir().context("a temporary directory")?;
    let store = Store {
        data: dir.path().join("kit"),
        config: dir.path().join("config"),
    };
    store.init().context("init")?;
    Ok((dir, store))
}

#[test]
fn a_draft_that_cannot_build_is_refused_before_the_repo_changes() -> Result<()> {
    let (_dir, store) = setup()?;
    store.fork("calendar")?;
    write_atomic(&store.draft("calendar").join("part.toml"), "provides = [")?;
    let before = store.head()?;
    assert!(
        store.apply("calendar").is_err(),
        "a draft that cannot build must be refused"
    );
    assert_eq!(store.head()?, before, "the repo must not gain a commit");
    assert!(store.draft("calendar").is_dir(), "the draft must stay");
    assert!(
        store
            .state()?
            .history
            .get("calendar")
            .is_none_or(Vec::is_empty),
        "no history entry may be recorded"
    );
    Ok(())
}

#[test]
fn a_failed_undo_keeps_its_history_entry() -> Result<()> {
    let (_dir, store) = setup()?;
    store.fork("calendar")?;
    write_atomic(
        &store.draft("calendar").join("main.qml"),
        "import Quickshell\n\nShellRoot {}\n",
    )?;
    store.apply("calendar")?;
    let applied = store.head()?;
    assert_eq!(
        store.state()?.history.get("calendar").map_or(0, Vec::len),
        1
    );
    // Break another part, so the undo's build cannot assemble.
    write_atomic(&store.repo().join("parts/font/part.toml"), "provides = [")?;
    assert!(store.undo("calendar").is_err(), "the undo must fail");
    assert_eq!(store.head()?, applied, "the repo must not be reverted");
    assert_eq!(
        store.state()?.history.get("calendar").map_or(0, Vec::len),
        1,
        "the entry must stay for a retry"
    );
    // Repair the part, and the undo works.
    git(&store.repo(), &["checkout", "--", "parts/font"])
        .with_context(|| "repairing the font part")?;
    store.undo("calendar").with_context(|| "the second undo")?;
    assert!(
        store
            .state()?
            .history
            .get("calendar")
            .is_none_or(Vec::is_empty)
    );
    Ok(())
}

#[test]
fn a_conflict_in_a_subdirectory_is_refused() -> Result<()> {
    let (_dir, store) = setup()?;
    store.fork("calendar")?;
    let nested = store.draft("calendar").join("sub/notes.txt");
    fs::create_dir_all(nested.parent().context("the file has a parent folder")?)?;
    fs::write(&nested, "<<<<<<< yours\nmiddle\n>>>>>>> theirs\n")?;
    let before = store.head()?;
    assert!(
        store.apply("calendar").is_err(),
        "the conflict must be refused"
    );
    assert_eq!(store.head()?, before, "the repo must not gain a commit");
    assert!(store.draft("calendar").is_dir(), "the draft must stay");
    Ok(())
}
