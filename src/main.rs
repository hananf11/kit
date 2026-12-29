mod agent;
mod files;
mod generation;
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
    /// End the Kit session
    Logout,
    /// Set the display scale, from 1 to 3, such as 1.5
    Scale {
        factor: String,
        /// One screen by name, such as eDP-1; all of them without
        screen: Option<String>,
    },
    /// Make a screen the main one, by its name, such as eDP-1
    MainScreen { name: String },
    /// Move a screen, in logical pixels from the top left of the arrangement
    ScreenPlace {
        name: String,
        #[arg(allow_hyphen_values = true)]
        x: i32,
        #[arg(allow_hyphen_values = true)]
        y: i32,
    },
    /// Show each screen's number and name on it
    Identify,
    /// Set a keyboard or touchpad setting, such as layout gb or tap off
    Input {
        key: String,
        #[arg(allow_hyphen_values = true)]
        value: String,
    },
    /// Used by the bar: how wide its right-hand group is
    #[command(hide = true)]
    StatusWidth { pixels: u32 },
    /// Change the volume and show it: up, down, mute or mic-mute
    Volume { change: String },
    /// Open or close the menu and the overview of workspaces and windows
    Menu {
        /// Only close it, whether or not it is open
        #[arg(long)]
        close: bool,
    },
    /// Switch to a workspace, 1 to 9
    Workspace { number: u8 },
    /// Send the focused window to a workspace
    Move { number: u8 },
    /// Show a window, by the id `kit watch` reports
    Focus { id: u32 },
    /// Ask a window to close
    Close { id: u32 },
    /// Start a program in the session
    Spawn {
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        command: Vec<String>,
    },
    /// Follow windows and workspaces as JSON lines
    Watch,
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

/// Commands answered by the running session, which need none of Kit's files.
fn in_session(command: &Command) -> Option<Result<()>> {
    let number = |verb: &str, n: u32| run::request(&[verb, &n.to_string()]);
    Some(match command {
        Command::Lock => run::request(&["lock"]),
        Command::Logout => run::request(&["logout"]),
        Command::Scale { factor, screen } => match screen {
            Some(screen) => run::request(&["scale", factor, screen]),
            None => run::request(&["scale", factor]),
        },
        Command::MainScreen { name } => run::request(&["main-screen", name]),
        Command::Identify => run::request(&["identify"]),
        Command::ScreenPlace { name, x, y } => {
            run::request(&["screen-place", name, &x.to_string(), &y.to_string()])
        }
        Command::Menu { close: true } => run::request(&["menu", "close"]),
        Command::Menu { close: false } => run::request(&["menu"]),
        Command::StatusWidth { pixels } => number("status-width", *pixels),
        Command::Input { key, value } => run::request(&["input", key, value]),
        Command::Volume { change } => run::request(&["volume", change]),
        Command::Watch => run::watch(),
        Command::Workspace { number: n } => number("workspace", u32::from(*n)),
        Command::Move { number: n } => number("move", u32::from(*n)),
        Command::Focus { id } => number("focus", *id),
        Command::Close { id } => number("close", *id),
        Command::Spawn { command } => {
            let mut words = vec!["spawn"];
            words.extend(command.iter().map(String::as_str));
            run::request(&words)
        }
        _ => return None,
    })
}

fn main() -> Result<()> {
    let command = Cli::parse().command;
    if let Some(done) = in_session(&command) {
        return done;
    }
    let store = Store::from_env()?;
    if matches!(command, Command::Run) {
        return run::run(&store); // long lived, so it takes the lock only while changing state
    }
    if let Command::Open { part } = &command {
        return run::open(&store, part); // the app runs other kit commands, so hold no lock
    }
    if let Command::Options { part, key, json } = &command {
        return settings::options(&store, part, key, *json);
    }
    let _lock = store.lock()?;
    match command {
        // Handled above, without the store lock.
        Command::Run
        | Command::Open { .. }
        | Command::Volume { .. }
        | Command::StatusWidth { .. }
        | Command::Input { .. }
        | Command::Options { .. }
        | Command::Lock
        | Command::Logout
        | Command::Scale { .. }
        | Command::MainScreen { .. }
        | Command::Identify
        | Command::ScreenPlace { .. }
        | Command::Menu { .. }
        | Command::Watch
        | Command::Workspace { .. }
        | Command::Move { .. }
        | Command::Focus { .. }
        | Command::Close { .. }
        | Command::Spawn { .. } => {}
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
