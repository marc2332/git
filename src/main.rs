mod commands;
mod config;
mod git;
mod submodule_cache;
mod util;

use clap::{Parser, Subcommand};
use commands::config::ConfigCmd;
use commands::init::Shell;
use util::Result;

#[derive(Parser)]
#[command(
    name = "marcgit",
    version,
    about = "Fancy git worktree manager",
    long_about = "Manage projects laid out as <project>/trunk plus sibling worktrees.\n\n\
        Commands that navigate print the target path on stdout so a shell\n\
        wrapper can `cd` into it. Everything else goes to stderr.\n\n\
        Install the `mg` shell wrapper with:\n    \
        eval \"$(marcgit init bash)\"    # or zsh / fish / nushell"
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Fetch a branch from origin as a worktree and jump to it
    Fetch {
        branch: String,
        /// Stay where you are without navigating to the worktree
        #[arg(short, long)]
        still: bool,
    },
    /// Fetch a PR as a worktree and jump to it
    #[command(visible_alias = "p")]
    Pr {
        number: u32,
        /// Stay where you are: don't print the worktree path, so no `cd` happens
        #[arg(short, long)]
        still: bool,
    },
    /// Create or switch to a named worktree
    #[command(visible_alias = "w")]
    Work {
        name: String,
        /// Stay where you are: don't print the worktree path, so no `cd` happens
        #[arg(short, long)]
        still: bool,
    },
    /// List all worktrees for the current project
    #[command(visible_alias = "l")]
    List,
    /// Create a new project with a `trunk` worktree inside
    #[command(visible_alias = "n")]
    New { project: String },
    /// Clone a repo into a new project's `trunk`
    #[command(visible_alias = "c")]
    Clone { url: String, project: String },
    /// Jump to the project's `trunk` worktree
    #[command(visible_alias = "t")]
    Trunk,
    /// Remove a worktree by name
    #[command(visible_alias = "r")]
    Remove { name: String },
    /// Prune worktrees whose branches have no commits in the last N days
    Prune {
        /// Age threshold in days
        days: u32,
        /// Print what would be pruned without removing anything
        #[arg(long, short = 'n')]
        dry_run: bool,
    },
    /// Print shell init code (add `eval "$(marcgit init <shell>)"` to your rc)
    Init { shell: Shell },
    /// Manage the project's marcgit.toml config
    Config {
        #[command(subcommand)]
        action: ConfigCmd,
    },
}

fn main() {
    if let Err(e) = run() {
        eprintln!("mg: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Cmd::Fetch { branch, still } => commands::fetch::run(&branch, still),
        Cmd::Pr { number, still } => commands::pr::run(number, still),
        Cmd::Work { name, still } => commands::work::run(&name, still),
        Cmd::List => commands::list::run(),
        Cmd::New { project } => commands::new::run(&project),
        Cmd::Clone { url, project } => commands::clone::run(&url, &project),
        Cmd::Trunk => commands::trunk::run(),
        Cmd::Remove { name } => commands::remove::run(&name),
        Cmd::Prune { days, dry_run } => commands::prune::run(days, dry_run),
        Cmd::Init { shell } => commands::init::run(shell),
        Cmd::Config { action } => commands::config::run(action),
    }
}
