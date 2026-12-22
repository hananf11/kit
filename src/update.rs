//! Upstream changes. Taking one only ever writes a draft, so a fork is never overwritten.

use crate::{
    scan,
    store::{DraftInfo, Store, git, git_bytes},
};
use anyhow::{Context, Result, bail};
use std::{collections::BTreeSet, fs, path::Path, process::Command};

pub struct Change {
    pub id: String,
    pub part: String,
    pub title: String,
}

pub fn pending(store: &Store) -> Result<Vec<Change>> {
    let state = store.state()?;
    store.sync_upstream()?;
    // The first commit is what `init` shipped, so everything after it is an update.
    let log = git(
        &store.upstream(),
        &["log", "--reverse", "--format=%h%x09%s"],
    )?;
    Ok(log
        .lines()
        .skip(1)
        .filter_map(|line| {
            let (id, title) = line.split_once('\t')?;
            let (part, _) = title.split_once(':')?;
            Some(Change {
                id: id.to_owned(),
                part: part.to_owned(),
                title: title.to_owned(),
            })
        })
        .filter(|c| !state.taken.contains(&c.id) && !state.skipped.contains(&c.id))
        .collect())
}

pub fn find(store: &Store, id: &str) -> Result<Change> {
    pending(store)?
        .into_iter()
        .find(|c| c.id == id)
        .with_context(|| format!("no pending change \"{id}\"; see `kit updates`"))
}

pub fn list(store: &Store, json: bool) -> Result<()> {
    let changes = pending(store)?;
    if json {
        let items: Vec<_> = changes
            .iter()
            .map(|c| serde_json::json!({ "id": c.id, "part": c.part, "title": c.title }))
            .collect();
        println!("{}", serde_json::Value::from(items));
    } else if changes.is_empty() {
        println!("no pending changes");
    } else {
        for change in changes {
            println!("{}  {}", change.id, change.title);
        }
    }
    Ok(())
}

pub fn skip(store: &Store, id: &str) -> Result<()> {
    let change = find(store, id)?;
    let mut state = store.state()?;
    state.skipped.insert(change.id);
    store.save(&state)
}

/// Three-way merges one change into a new draft, after the configured scan.
pub fn take(store: &Store, id: &str) -> Result<()> {
    let change = find(store, id)?;
    scan::gate(store, &change)?;
    let draft = store.fork(&change.part)?;
    let prefix = format!("parts/{}/", change.part);
    let upstream = store.upstream();
    let parent = format!("{}^", change.id);
    let range = [parent.as_str(), change.id.as_str()];
    let names = git(
        &upstream,
        &["diff", "--name-only", range[0], range[1], "--", &prefix],
    )?;
    let mut conflicts = BTreeSet::new();
    for path in names.lines() {
        let name = path
            .strip_prefix(&prefix)
            .context("unexpected path in update")?;
        let show = |rev: &str| git_bytes(&upstream, &["show", &format!("{rev}:{path}")]).ok();
        let versions = (show(&parent), show(&change.id));
        if !merge_file(store, &draft.join(name), versions)? {
            conflicts.insert(name.to_owned());
        }
    }
    let mut info: DraftInfo = store.draft_info(&change.part)?;
    info.change = Some(change.id);
    store.set_draft_info(&change.part, &info)?;
    if conflicts.is_empty() {
        println!("merged into {}", draft.display());
    } else {
        let files: Vec<_> = conflicts.into_iter().collect();
        println!("resolve {} in {}", files.join(", "), draft.display());
    }
    println!("then `kit try {0}` and `kit apply {0}`", change.part);
    Ok(())
}

/// Applies one upstream file to the draft. `false` means the user has to resolve it.
fn merge_file(
    store: &Store,
    target: &Path,
    (base, theirs): (Option<Vec<u8>>, Option<Vec<u8>>),
) -> Result<bool> {
    let yours = fs::read(target).ok();
    // Unedited by the user: follow upstream, whatever kind of file it is.
    if yours == base {
        match theirs {
            Some(new) => {
                if let Some(dir) = target.parent() {
                    fs::create_dir_all(dir)?;
                }
                fs::write(target, new)?;
            }
            None => fs::remove_file(target)?,
        }
        return Ok(true);
    }
    let (Some(yours), Some(theirs)) = (yours, theirs) else {
        return Ok(false);
    };
    let base = base.unwrap_or_default();
    // Binary files cannot be merged line by line; the user's copy stays.
    if [&base, &yours, &theirs].iter().any(|v| v.contains(&0)) {
        return Ok(yours == theirs);
    }
    let base_path = store.data.join("merge-base");
    let theirs_path = store.data.join("merge-theirs");
    fs::write(&base_path, base)?;
    fs::write(&theirs_path, theirs)?;
    let status = Command::new("git")
        .args(["merge-file", "-L", "yours", "-L", "base", "-L", "upstream"])
        .args([target, &base_path, &theirs_path])
        .status()?;
    match status.code() {
        Some(0) => Ok(true),
        Some(1..=127) => Ok(false),
        _ => bail!(
            "git could not merge {}; discard the draft",
            target.display()
        ),
    }
}
