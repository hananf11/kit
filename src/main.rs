mod agent;
mod parts;
mod preview;
mod run;
mod scan;
mod store;
mod update;
mod wallpaper;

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
    /// List and choose wallpapers
    #[command(subcommand)]
    Wallpaper(Wallpaper),
    /// Switch to the built-in parts only
    Safe,
    /// Leave safe mode and return to your own parts
    Resume,
    /// Ask Pi to edit a draft inside a sandbox
    Agent { part: String, request: String },
}

#[derive(Subcommand)]
enum Wallpaper {
    /// Show the built-in picture and those installed on this system
    List {
        #[arg(long)]
        json: bool,
    },
    /// Use a name from `list`, or a path to a picture
    Set { name: String },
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
    let store = Store::from_env()?;
    if matches!(command, Command::Run) {
        return run::run(&store); // long lived, so it takes the lock only while changing state
    }
    let _lock = store.lock()?;
    match command {
        Command::Run => {}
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
        Command::Wallpaper(Wallpaper::List { json }) => wallpaper::list(&store, json)?,
        Command::Wallpaper(Wallpaper::Set { name }) => wallpaper::set(&store, &name)?,
        Command::Safe => {
            store.safe()?;
            println!("built-in parts active; your forks are untouched");
        }
        Command::Resume => store.resume()?,
        Command::Agent { part, request } => agent::run(&store, &part, &request)?,
    }
    Ok(())
}
