//! On-disk state. `repo` holds the user's parts, `upstream` the built-ins as shipped, and each
//! generation is an immutable build of the shell that `current` points at.

use crate::files::{copy_dir, write_atomic};
use crate::parts::{BUILTINS, assemble, check_name, live, write_builtins};
use crate::settings::Values;
use crate::theme::{self, Choice, Theme};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

const KEPT_GENERATIONS: u64 = 10;

#[derive(Default, Serialize, Deserialize)]
pub struct State {
    /// Upstream changes already in the user's parts.
    pub taken: BTreeSet<String>,
    pub skipped: BTreeSet<String>,
    /// Per part, what `undo` returns to, newest last.
    pub history: BTreeMap<String, Vec<Previous>>,
}

#[derive(Serialize, Deserialize)]
pub struct Previous {
    pub rev: String,
    pub change: Option<String>,
}

/// Where a draft came from, so apply never overwrites newer work.
#[derive(Serialize, Deserialize)]
pub struct DraftInfo {
    pub base: String,
    pub change: Option<String>,
}

pub struct Store {
    pub data: PathBuf,
    pub config: PathBuf,
}

/// Every plain file under `dir`, recursively. Symlinks are skipped: `copy_dir` refuses them
/// anyway, and following one could loop.
fn files_under(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            out.extend(files_under(&entry.path())?);
        } else if kind.is_file() {
            out.push(entry.path());
        }
    }
    Ok(out)
}

fn xdg(var: &str, fallback: &str) -> Result<PathBuf> {
    if let Some(dir) = env::var_os(var).filter(|v| !v.is_empty()) {
        return Ok(dir.into());
    }
    let home = env::var_os("HOME").context("HOME is not set")?;
    Ok(PathBuf::from(home).join(fallback))
}

pub fn git(dir: &Path, args: &[&str]) -> Result<String> {
    Ok(String::from_utf8_lossy(&git_bytes(dir, args)?).into_owned())
}

/// For file contents, which need not be text.
pub fn git_bytes(dir: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=kit",
            "-c",
            "user.email=kit@localhost",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .context("could not run git; is it installed?")?;
    if !out.status.success() {
        bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(out.stdout)
}

impl Store {
    pub fn from_env() -> Result<Self> {
        Ok(Self {
            data: xdg("XDG_DATA_HOME", ".local/share")?.join("kit"),
            config: xdg("XDG_CONFIG_HOME", ".config")?.join("kit"),
        })
    }

    pub fn repo(&self) -> PathBuf {
        self.data.join("repo")
    }

    pub fn upstream(&self) -> PathBuf {
        self.data.join("upstream")
    }

    pub fn draft(&self, part: &str) -> PathBuf {
        self.data.join("drafts").join(part)
    }

    pub fn current(&self) -> PathBuf {
        self.data.join("current")
    }

    pub fn lock(&self) -> Result<fs::File> {
        fs::create_dir_all(&self.data)?;
        let file = fs::File::create(self.data.join("lock"))?;
        file.lock().context("locking kit's data directory")?;
        Ok(file)
    }

    fn ensure_init(&self) -> Result<()> {
        if !self.data.join("state.json").exists() {
            bail!("not set up yet; run `kit init`");
        }
        Ok(())
    }

    pub fn state(&self) -> Result<State> {
        self.ensure_init()?;
        let text = fs::read_to_string(self.data.join("state.json"))?;
        serde_json::from_str(&text).context("state.json is damaged")
    }

    pub fn save(&self, state: &State) -> Result<()> {
        write_atomic(
            &self.data.join("state.json"),
            &serde_json::to_string_pretty(state)?,
        )
    }

    pub fn init(&self) -> Result<()> {
        if self.data.join("state.json").exists() {
            self.sync_upstream()?;
            self.add_new_parts()?;
            return self.rebuild();
        }
        // state.json is written last, so anything left by an interrupted init is rebuilt.
        for dir in [self.repo(), self.upstream()] {
            if dir.exists() {
                fs::remove_dir_all(&dir)?;
            }
            write_builtins(&dir.join("parts"))?;
            git(&dir, &["init", "-q", "-b", "main"])?;
            git(&dir, &["add", "-A"])?;
            git(&dir, &["commit", "-qm", "built-in parts"])?;
        }
        self.rebuild()?;
        self.save(&State::default())
    }

    /// A part this release ships for the first time has nothing of the user's to overwrite, so it
    /// is added directly instead of being offered as an update.
    fn add_new_parts(&self) -> Result<()> {
        let mut state = self.state()?;
        let mut added = false;
        for (name, _) in BUILTINS {
            let path = format!("parts/{name}");
            let repo = self.repo();
            if repo.join(&path).exists() {
                continue;
            }
            copy_dir(&self.upstream().join(&path), &repo.join(&path))?;
            git(&repo, &["add", "-A", &path])?;
            git(
                &repo,
                &[
                    "commit",
                    "-qm",
                    &format!("{name}: new in this release"),
                    "--",
                    &path,
                ],
            )?;
            let change = git(&self.upstream(), &["log", "-1", "--format=%h", "--", &path])?;
            state.taken.insert(change.trim().to_owned());
            added = true;
        }
        if added {
            self.save(&state)?;
            self.rebuild()?;
        }
        Ok(())
    }

    /// Records each part that differs in this release as one upstream change.
    pub fn sync_upstream(&self) -> Result<()> {
        let upstream = self.upstream();
        write_builtins(&upstream.join("parts"))?;
        for (name, _) in BUILTINS {
            let path = format!("parts/{name}");
            git(&upstream, &["add", "-A", &path])?;
            if !git(&upstream, &["status", "--porcelain", &path])?.is_empty() {
                let message = format!("{name}: update from kit {}", env!("CARGO_PKG_VERSION"));
                git(&upstream, &["commit", "-qm", &message, "--", &path])?;
            }
        }
        Ok(())
    }

    fn generations(&self) -> PathBuf {
        self.data.join("generations")
    }

    pub fn values(&self) -> Result<Values> {
        match fs::read_to_string(self.data.join("settings.json")) {
            Ok(text) => serde_json::from_str(&text).context("settings.json is damaged"),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Values::new()),
            Err(err) => Err(err).context("reading settings.json"),
        }
    }

    pub fn set_values(&self, values: &Values) -> Result<()> {
        write_atomic(
            &self.data.join("settings.json"),
            &serde_json::to_string_pretty(values)?,
        )?;
        self.changed()
    }

    /// The running shell picks up values and themes from this.
    pub fn changed(&self) -> Result<()> {
        let (values, theme) = (self.values()?, theme::active(self)?);
        live(&self.repo().join("parts"), &values, &theme, &self.data)
    }

    /// Makes the user's parts and settings live.
    pub fn rebuild(&self) -> Result<()> {
        let parts = self.repo().join("parts");
        self.changed()?;
        self.activate(&self.build(&parts, &self.values()?, &theme::active(self)?)?)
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

    pub fn safe(&self) -> Result<()> {
        fs::create_dir_all(&self.data)?;
        let parts = self.data.join("safe-parts");
        if parts.exists() {
            fs::remove_dir_all(&parts)?;
        }
        write_builtins(&parts)?;
        let theme = Choice::Fixed(Theme::default_theme()?);
        live(&parts, &Values::new(), &theme, &self.data)?;
        self.activate(&self.build(&parts, &Values::new(), &theme)?)
    }

    pub fn resume(&self) -> Result<()> {
        self.ensure_init()?;
        self.rebuild()
    }

    pub fn parts(&self) -> Result<Vec<String>> {
        self.ensure_init()?;
        let mut names = Vec::new();
        for entry in fs::read_dir(self.repo().join("parts"))? {
            names.push(entry?.file_name().to_string_lossy().into_owned());
        }
        names.sort();
        Ok(names)
    }

    pub fn part_dir(&self, part: &str) -> Result<PathBuf> {
        self.ensure_init()?;
        check_name(part)?;
        let dir = self.repo().join("parts").join(part);
        if !dir.is_dir() {
            bail!("no part called \"{part}\"; see `kit status`");
        }
        Ok(dir)
    }

    fn head(&self) -> Result<String> {
        Ok(git(&self.repo(), &["rev-parse", "HEAD"])?.trim().to_owned())
    }

    pub fn fork(&self, part: &str) -> Result<PathBuf> {
        let source = self.part_dir(part)?;
        let draft = self.draft(part);
        if draft.exists() {
            bail!(
                "a draft already exists at {}; apply or discard it",
                draft.display()
            );
        }
        copy_dir(&source, &draft)?;
        self.set_draft_info(
            part,
            &DraftInfo {
                base: self.head()?,
                change: None,
            },
        )?;
        Ok(draft)
    }

    fn draft_info_path(&self, part: &str) -> PathBuf {
        // Beside the draft, not inside it, so whatever edits the draft cannot change it.
        self.data.join("drafts").join(format!("{part}.json"))
    }

    pub fn draft_info(&self, part: &str) -> Result<DraftInfo> {
        self.part_dir(part)?;
        let text = fs::read_to_string(self.draft_info_path(part))
            .with_context(|| format!("no draft of {part}; run `kit fork {part}`"))?;
        serde_json::from_str(&text).context("draft record is damaged; discard the draft")
    }

    pub fn set_draft_info(&self, part: &str, info: &DraftInfo) -> Result<()> {
        write_atomic(&self.draft_info_path(part), &serde_json::to_string(info)?)
    }

    pub fn discard(&self, part: &str) -> Result<()> {
        self.draft_info(part)?;
        fs::remove_dir_all(self.draft(part))?;
        fs::remove_file(self.draft_info_path(part))?;
        Ok(())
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
    fn candidate_generation(&self, part: &str) -> Result<PathBuf> {
        let parts = self.staged(part)?;
        let (dir, next) = self.next_generation()?;
        assemble(&parts, &self.values()?, &theme::active(self)?, &dir)?;
        self.prune_generations(next)?;
        Ok(dir)
    }

    /// Builds a generation with one part taken from a revision, without touching the repo. A
    /// revision without the part leaves it out, which is how undoing a first apply removes it.
    fn generation_from_rev(&self, part: &str, rev: &str) -> Result<PathBuf> {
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

    pub fn diff(&self, part: &str) -> Result<String> {
        let live = self.part_dir(part)?;
        let out = Command::new("git")
            .args(["diff", "--no-index", "--no-ext-diff"])
            .arg(live)
            .arg(self.draft(part))
            .output()?;
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    pub fn apply(&self, part: &str) -> Result<()> {
        let info = self.draft_info(part)?;
        let repo = self.repo();
        let path = format!("parts/{part}");
        if !git(
            &repo,
            &["diff", "--name-only", &info.base, "HEAD", "--", &path],
        )?
        .is_empty()
        {
            bail!("{part} changed since this draft was made; discard it and fork again");
        }
        let draft = self.draft(part);
        // Every file, at any depth: a conflict in a subdirectory is still a conflict.
        for file in files_under(&draft)? {
            if fs::read(&file)?
                .split(|b| *b == b'\n')
                .any(|l| l.starts_with(b"<<<<<<< "))
            {
                bail!("{} still has merge conflicts", file.display());
            }
        }
        let previous = self.head()?;
        // Build the new version before the repo holds it, so a build that fails leaves the repo,
        // the draft and the history exactly as they were (invariant 2).
        let generation = self.candidate_generation(part)?;
        let live = repo.join(&path);
        fs::remove_dir_all(&live)?;
        copy_dir(&draft, &live)?;
        git(&repo, &["add", "-A", &path])?;
        git(
            &repo,
            &[
                "commit",
                "--allow-empty",
                "-qm",
                &format!("{part}: apply draft"),
            ],
        )?;
        self.changed()?;
        self.activate(&generation)?;
        let mut state = self.state()?;
        if let Some(change) = &info.change {
            state.taken.insert(change.clone());
        }
        state
            .history
            .entry(part.to_owned())
            .or_default()
            .push(Previous {
                rev: previous,
                change: info.change,
            });
        self.save(&state)?;
        self.discard(part)
    }

    pub fn undo(&self, part: &str) -> Result<()> {
        self.part_dir(part)?;
        let mut state = self.state()?;
        let Some(previous) = state.history.get_mut(part).and_then(Vec::pop) else {
            bail!("{part} has nothing to undo");
        };
        let repo = self.repo();
        let path = format!("parts/{part}");
        // Build the version being returned to before the repo holds it, so a build that fails
        // changes nothing and the history entry stays for a retry (invariant 2).
        let existed = !git(
            &repo,
            &["ls-tree", "-r", "--name-only", &previous.rev, "--", &path],
        )?
        .is_empty();
        let generation = self.generation_from_rev(part, &previous.rev)?;
        git(&repo, &["rm", "-rqf", &path])?;
        if existed {
            git(&repo, &["checkout", &previous.rev, "--", &path])?;
        }
        git(
            &repo,
            &["commit", "--allow-empty", "-qm", &format!("{part}: undo")],
        )?;
        self.changed()?;
        self.activate(&generation)?;
        if let Some(change) = &previous.change {
            state.taken.remove(change);
        }
        self.save(&state)
    }

    pub fn status(&self, json: bool) -> Result<()> {
        self.ensure_init()?;
        let parts: Vec<&str> = BUILTINS.iter().map(|(name, _)| *name).collect();
        let drafts: Vec<&str> = parts
            .iter()
            .copied()
            .filter(|p| self.draft(p).is_dir())
            .collect();
        let generation = fs::read_link(self.current())?;
        if json {
            println!(
                "{}",
                serde_json::json!({ "parts": parts, "drafts": drafts, "generation": generation })
            );
        } else {
            println!("parts:      {}", parts.join(", "));
            println!("drafts:     {}", drafts.join(", "));
            println!("generation: {}", generation.display());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
