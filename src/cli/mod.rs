use clap::{Parser, Subcommand, ValueEnum};
use marcgit::{Marcgit, Navigation, PruneReport, RemovalOutcome, Result, Worktree};
use std::io::{BufRead, Write};

#[derive(Copy, Clone, ValueEnum)]
enum Shell {
    Bash,
    Zsh,
    Fish,
    Nushell,
}

impl From<Shell> for marcgit::Shell {
    fn from(shell: Shell) -> Self {
        match shell {
            Shell::Bash => Self::Bash,
            Shell::Zsh => Self::Zsh,
            Shell::Fish => Self::Fish,
            Shell::Nushell => Self::Nushell,
        }
    }
}

#[derive(Subcommand)]
enum ConfigCmd {
    /// Write a default marcgit.toml at the project root and print its path
    Init,
    /// Print the path of the nearest marcgit.toml
    Path,
}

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
    /// Remove a worktree, keeping its branch by default
    #[command(visible_alias = "a")]
    Archive {
        name: String,
        /// Discard uncommitted changes and untracked files, including inside submodules
        #[arg(long)]
        force: bool,
        /// Also delete the branch, even if it is not merged
        #[arg(long)]
        remove: bool,
    },
    /// Prune worktrees whose branches have no commits in the last N days
    Prune {
        /// Age threshold in days
        days: u32,
        /// Discard uncommitted changes and untracked files, including inside submodules
        #[arg(long)]
        force: bool,
        /// Print what would be pruned without removing anything
        #[arg(long, short = 'n')]
        dry_run: bool,
        /// Also delete branches, even if they are not merged
        #[arg(long)]
        remove: bool,
    },
    /// Print shell init code (add `eval "$(marcgit init <shell>)"` to your rc)
    Init { shell: Shell },
    /// Manage the project's marcgit.toml config
    Config {
        #[command(subcommand)]
        action: ConfigCmd,
    },
}

pub(crate) fn main() {
    if let Err(e) = run() {
        eprintln!("mg: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let client = Marcgit::open(std::env::current_dir()?)?
        .with_message_handler(|message| eprintln!("{message}"));
    match cli.command {
        Cmd::Fetch { branch, still } => emit_navigation(client.fetch(&branch, still)?),
        Cmd::Pr { number, still } => emit_navigation(client.pr(number, still)?),
        Cmd::Work { name, still } => emit_navigation(client.work(&name, still)?),
        Cmd::List => {
            let worktrees = client.list()?;
            let width = worktrees
                .iter()
                .map(|worktree| worktree.path.display().to_string().len())
                .max()
                .unwrap_or(0);
            for worktree in worktrees {
                let path = worktree.path.display().to_string();
                if worktree.bare {
                    println!("{path:width$}  (bare)");
                } else {
                    let head = worktree.head.as_deref().unwrap_or("0000000");
                    let branch = worktree
                        .branch
                        .as_ref()
                        .map(|branch| format!("[{branch}]"))
                        .unwrap_or_else(|| "(detached HEAD)".into());
                    let annotation = if worktree.locked {
                        " locked"
                    } else if worktree.prunable {
                        " prunable"
                    } else {
                        ""
                    };
                    println!("{path:width$}  {:.7} {branch}{annotation}", head);
                }
            }
        }
        Cmd::New { project } => emit_navigation(client.new_project(&project)?),
        Cmd::Clone { url, project } => emit_navigation(client.clone(&url, &project)?),
        Cmd::Trunk => emit_navigation(client.trunk()?),
        Cmd::Archive {
            name,
            remove,
            force,
        } => match client.archive(&name, remove, force)? {
            RemovalOutcome::Completed(navigation) => emit_navigation(navigation),
            RemovalOutcome::NeedsConfirmation(worktrees) => {
                return needs_confirmation(&worktrees);
            }
        },
        Cmd::Prune {
            days,
            dry_run,
            remove,
            force,
        } => prune(&client, days, dry_run, remove, force)?,
        Cmd::Init { shell } => print!("{}", client.init(shell.into())),
        Cmd::Config { action } => {
            let path = match action {
                ConfigCmd::Init => client.config_init()?,
                ConfigCmd::Path => client.config_path()?,
            };
            println!("{}", path.display());
        }
    }
    Ok(())
}

fn emit_navigation(navigation: Navigation) {
    if navigation.still {
        eprintln!("📍 {}", navigation.path.display());
    } else {
        println!("{}", navigation.path.display());
    }
}

fn needs_confirmation(worktrees: &[Worktree]) -> Result<()> {
    for worktree in worktrees {
        eprintln!("  {} has uncommitted changes", worktree.path.display());
    }
    Err("confirmation required: use --force to discard changes, including inside submodules".into())
}

fn prune(client: &Marcgit, days: u32, dry_run: bool, remove: bool, force: bool) -> Result<()> {
    let preview = match client.prune(days, true, remove, force)? {
        RemovalOutcome::Completed(report) => report,
        RemovalOutcome::NeedsConfirmation(worktrees) => return needs_confirmation(&worktrees),
    };
    print_prune_preview(&preview);
    if preview.candidates.is_empty() {
        eprintln!("nothing to prune older than {days}d");
        return Ok(());
    }
    let branch_action = if remove {
        "deleting their branches"
    } else {
        "keeping their branches"
    };
    if dry_run {
        eprintln!(
            "{} worktree(s) would be pruned, {branch_action}",
            preview.candidates.len()
        );
        return Ok(());
    }
    let dirty: Vec<_> = preview
        .candidates
        .iter()
        .filter(|candidate| candidate.dirty)
        .map(|candidate| candidate.worktree.clone())
        .collect();
    if !dirty.is_empty() {
        if !force {
            return needs_confirmation(&dirty);
        }
        eprintln!("WARNING: discarding uncommitted changes, including inside submodules");
    }

    let mut stderr = std::io::stderr();
    write!(
        stderr,
        "prune {} worktree(s), {branch_action}? [y/N] ",
        preview.candidates.len()
    )?;
    stderr.flush()?;
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    if !matches!(line.trim(), "y" | "Y" | "yes" | "YES") {
        eprintln!("aborted");
        return Ok(());
    }
    let report = match client.prune(days, false, remove, force)? {
        RemovalOutcome::Completed(report) => report,
        RemovalOutcome::NeedsConfirmation(worktrees) => return needs_confirmation(&worktrees),
    };
    for candidate in report.candidates {
        eprintln!(
            "🧹 pruned {} ({}d old)",
            candidate.worktree.label(),
            candidate.age_days
        );
    }
    Ok(())
}

fn print_prune_preview(report: &PruneReport) {
    for skipped in &report.skipped {
        eprintln!(
            "  skipping {} ({})",
            skipped.worktree.label(),
            skipped.reason
        );
    }
    for candidate in &report.candidates {
        eprintln!(
            "  {} ({}d old){}",
            candidate.worktree.label(),
            candidate.age_days,
            if candidate.dirty {
                " (uncommitted changes)"
            } else {
                ""
            }
        );
    }
}
