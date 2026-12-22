//! Upstream changes. Taking one only ever writes a draft, so a fork is never overwritten.

use crate::{
    scan,
    store::{DraftInfo, Store, git},
};
use anyhow::{Context, Result, bail};
use std::{collections::BTreeSet, fs, process::Command};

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
        let show = |rev: &str| git(&upstream, &["show", &format!("{rev}:{path}")]);
        let target = draft.join(name);
        let Ok(theirs) = show(&change.id) else {
            // Deleted upstream: follow only if the user never edited it.
            if fs::read_to_string(&target).ok() == show(&parent).ok() {
                fs::remove_file(&target)?;
            } else {
                conflicts.insert(name.to_owned());
            }
            continue;
        };
        if !target.exists() {
            if let Some(dir) = target.parent() {
                fs::create_dir_all(dir)?;
            }
            fs::write(&target, theirs)?;
            continue;
        }
        let base = store.data.join("merge-base");
        let new = store.data.join("merge-theirs");
        fs::write(&base, show(&parent).unwrap_or_default())?;
        fs::write(&new, theirs)?;
        let status = Command::new("git")
            .args(["merge-file", "-L", "yours", "-L", "base", "-L", "upstream"])
            .args([&target, &base, &new])
            .status()?;
        match status.code() {
            Some(0) => {}
            Some(1..=127) => {
                conflicts.insert(name.to_owned());
            }
            _ => bail!("git could not merge {name}; discard the draft"),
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
