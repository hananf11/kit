mod agent;
mod palette;
mod parts;
mod preview;
mod run;
mod scan;
mod settings;
mod store;
mod theme;
mod update;

use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use std::io::{IsTerminal, Write};
use store::Store;

#[derive(Parser)]
#[command(version, about = "A desktop shell made of forkable parts")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Set up the built-in parts
    Init,
    /// Start the shell and roll back if it fails
    Run,
    /// Lock the screen
    Lock,
    /// Open an app part, such as `settings`
    Open { part: String },
    /// Show parts, the active generation and drafts
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Make an editable draft of a part
    Fork { part: String },
    /// Load a draft in an invisible sandbox
    Try {
        part: String,
        #[arg(long)]
        json: bool,
    },
    /// Make a draft live
    Apply {
        part: String,
        /// Skip the confirmation prompt
        #[arg(long)]
        yes: bool,
    },
    /// Delete a draft
    Discard { part: String },
    /// Go back to the previous version of a part
    Undo { part: String },
    /// List upstream changes not yet taken or skipped
    Updates {
        #[arg(long)]
        json: bool,
    },
    /// Check an upstream change for security problems
    Scan { change: String },
    /// Merge an upstream change into a draft
    Take { change: String },
    /// Never offer an upstream change again
    Skip { change: String },
    /// List, choose and import themes
    #[command(subcommand)]
    Theme(ThemeCommand),
    /// Show settings, their types and current values
    Settings {
        part: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// List what a setting can be set to
    Options {
        part: String,
        key: String,
        /// Names with the files behind them, for a UI
        #[arg(long)]
        json: bool,
    },
    /// Change a setting, if the shell still loads with it
    Set {
        part: String,
        key: String,
        value: String,
    },
    /// Return a setting to its default
    Reset { part: String, key: String },
    /// Switch to the built-in parts only
    Safe,
    /// Leave safe mode and return to your own parts
    Resume,
    /// Ask Pi to edit a draft inside a sandbox
    Agent { part: String, request: String },
}

#[derive(Subcommand)]
enum ThemeCommand {
    List {
        #[arg(long)]
        json: bool,
    },
    /// Switch theme, if the shell still loads with it
    Set { name: String },
    /// Check a theme file and add it to your themes
    Import { file: std::path::PathBuf },
}

fn confirm(question: &str) -> Result<bool> {
    if !std::io::stdin().is_terminal() {
        bail!("not a terminal; review the diff and pass --yes");
    }
    print!("{question} [y/N] ");
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    Ok(answer.trim().eq_ignore_ascii_case("y"))
}

fn main() -> Result<()> {
    let command = Cli::parse().command;
    if matches!(command, Command::Lock) {
        return run::lock();
    }
    let store = Store::from_env()?;
    if matches!(command, Command::Run) {
        return run::run(&store); // long lived, so it takes the lock only while changing state
    }
    if let Command::Open { part } = &command {
        return run::open(&store, part); // the app runs other kit commands, so hold no lock
    }
    let _lock = store.lock()?;
    match command {
        Command::Run | Command::Lock | Command::Open { .. } => {}
        Command::Init => {
            store.init()?;
            println!("ready; start the shell with `kit run`");
        }
        Command::Status { json } => store.status(json)?,
        Command::Fork { part } => {
            let draft = store.fork(&part)?;
            println!("edit {}, then `kit try {part}`", draft.display());
        }
        Command::Try { part, json } => {
            let report = preview::draft(&store, &part)?;
            report.print(json)?;
            report.ensure_ok()?;
        }
        Command::Apply { part, yes } => {
            let report = preview::draft(&store, &part)?;
            report.print(false)?;
            report.ensure_ok()?;
            print!("{}", store.diff(&part)?);
            if yes || confirm("Apply this change?")? {
                store.apply(&part)?;
                println!("applied; `kit undo {part}` reverts it");
            }
        }
        Command::Discard { part } => store.discard(&part)?,
        Command::Undo { part } => {
            store.undo(&part)?;
            println!("{part} restored to its previous version");
        }
        Command::Updates { json } => update::list(&store, json)?,
        Command::Scan { change } => scan::run(&store, &change)?.print(),
        Command::Take { change } => update::take(&store, &change)?,
        Command::Skip { change } => update::skip(&store, &change)?,
        Command::Theme(ThemeCommand::List { json }) => theme::list(&store, json)?,
        Command::Theme(ThemeCommand::Set { name }) => theme::set(&store, &name)?,
        Command::Theme(ThemeCommand::Import { file }) => theme::import(&store, &file)?,
        Command::Settings { part, json } => settings::list(&store, part.as_deref(), json)?,
        Command::Options { part, key, json } => settings::options(&store, &part, &key, json)?,
        Command::Set { part, key, value } => settings::set(&store, &part, &key, &value)?,
        Command::Reset { part, key } => settings::reset(&store, &part, &key)?,
        Command::Safe => {
            store.safe()?;
            println!("built-in parts active; your forks are untouched");
        }
        Command::Resume => store.resume()?,
        Command::Agent { part, request } => agent::run(&store, &part, &request)?,
    }
    Ok(())
}
