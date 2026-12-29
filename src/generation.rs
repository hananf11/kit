//! Building the immutable generations that `current` points at, and staging a draft or a past
//! revision into one without touching the repo. Split from `store` so each file stays readable.

use crate::files::copy_dir;
use crate::parts::assemble;
use crate::settings::Values;
use crate::store::{Store, git, git_bytes};
use crate::theme::{self, Choice};
use anyhow::{Context, Result};
use std::{
    fs,
    path::{Path, PathBuf},
};

const KEPT_GENERATIONS: u64 = 10;

impl Store {
    fn generations(&self) -> PathBuf {
        self.data.join("generations")
    }

    /// A fresh generation directory, with the number it will have.
    fn next_generation(&self) -> Result<(PathBuf, u64)> {
        fs::create_dir_all(self.generations())?;
        let mut next = 0;
        for entry in fs::read_dir(self.generations())? {
            if let Ok(n) = entry?.file_name().to_string_lossy().parse::<u64>() {
                next = next.max(n + 1);
            }
        }
        Ok((self.generations().join(next.to_string()), next))
    }

    /// Each generation holds copies of chosen files, so keep only enough to roll back to.
    fn prune_generations(&self, next: u64) -> Result<()> {
        for old in 0..next.saturating_sub(KEPT_GENERATIONS) {
            let old = self.generations().join(old.to_string());
            if old.exists() && fs::read_link(self.current()).is_ok_and(|c| c != old) {
                fs::remove_dir_all(old)?;
            }
        }
        Ok(())
    }

    /// Creates a new generation without activating it.
    pub fn build(&self, parts: &Path, values: &Values, theme: &Choice) -> Result<PathBuf> {
        let (dir, next) = self.next_generation()?;
        assemble(parts, values, theme, &dir)?;
        self.prune_generations(next)?;
        Ok(dir)
    }

    /// Atomically points `current` at a generation.
    pub fn activate(&self, generation: &Path) -> Result<()> {
        let tmp = self.data.join("current.tmp");
        if tmp.is_symlink() {
            fs::remove_file(&tmp)?;
        }
        std::os::unix::fs::symlink(generation, &tmp)?;
        fs::rename(tmp, self.current()).context("switching generation")
    }

    /// The live parts with one draft swapped in, staged in a scratch directory.
    fn staged(&self, part: &str) -> Result<PathBuf> {
        self.draft_info(part)?;
        let stage = self.data.join("candidate");
        if stage.exists() {
            fs::remove_dir_all(&stage)?;
        }
        let parts = stage.join("source");
        copy_dir(&self.repo().join("parts"), &parts)?;
        fs::remove_dir_all(parts.join(part))?;
        copy_dir(&self.draft(part), &parts.join(part))?;
        Ok(parts)
    }

    /// The staged parts assembled as a shell, for the preview gate.
    pub fn candidate(&self, part: &str) -> Result<PathBuf> {
        let parts = self.staged(part)?;
        let shell = self.data.join("candidate").join("shell");
        assemble(&parts, &self.values()?, &theme::active(self)?, &shell)?;
        Ok(shell)
    }

    /// The staged parts built as a generation that is not activated. The caller activates it only
    /// once the repo holds the same code, so a build that fails changes nothing.
    pub(crate) fn candidate_generation(&self, part: &str) -> Result<PathBuf> {
        let parts = self.staged(part)?;
        let (dir, next) = self.next_generation()?;
        assemble(&parts, &self.values()?, &theme::active(self)?, &dir)?;
        self.prune_generations(next)?;
        Ok(dir)
    }

    /// Builds a generation with one part taken from a revision, without touching the repo. A
    /// revision without the part leaves it out, which is how undoing a first apply removes it.
    pub(crate) fn generation_from_rev(&self, part: &str, rev: &str) -> Result<PathBuf> {
        let repo = self.repo();
        let path = format!("parts/{part}");
        let stage = self.data.join("candidate");
        if stage.exists() {
            fs::remove_dir_all(&stage)?;
        }
        let parts = stage.join("source");
        copy_dir(&repo.join("parts"), &parts).with_context(|| "staging the parts")?;
        fs::remove_dir_all(parts.join(part))?;
        let names = git(&repo, &["ls-tree", "-r", "--name-only", rev, "--", &path])?;
        for name in names.lines() {
            // Path::strip_prefix, not str::strip_prefix: the latter keeps the leading slash,
            // and joining an absolute path would replace the whole target.
            let relative = Path::new(name)
                .strip_prefix(Path::new(&path))
                .with_context(|| format!("{name} is not under {path}"))?;
            let target = parts.join(part).join(relative);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(
                &target,
                git_bytes(&repo, &["show", &format!("{rev}:{name}")])?,
            )
            .with_context(|| format!("writing {name}"))?;
        }
        let (dir, next) = self.next_generation()?;
        assemble(&parts, &self.values()?, &theme::active(self)?, &dir)?;
        self.prune_generations(next)?;
        Ok(dir)
    }
}
