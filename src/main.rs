use clap::{Parser, Subcommand, ValueEnum};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Parser)]
#[command(
    name = "marcgit",
    version,
    about = "Fancy git worktree manager",
    long_about = "Manage projects laid out as <project>/tree plus sibling worktrees.\n\n\
        Commands that navigate print the target path on stdout so a shell\n\
        wrapper can `cd` into it. Everything else goes to stderr.\n\n\
        Install the `mc` shell wrapper with:\n    \
        eval \"$(marcgit init bash)\"    # or zsh / fish / nushell"
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Fetch a PR as a worktree and jump to it
    #[command(visible_alias = "p")]
    Pr { number: u32 },
    /// Create or switch to a named worktree
    #[command(visible_alias = "w")]
    Work { name: String },
    /// List all worktrees for the current project
    #[command(visible_alias = "l")]
    List,
    /// Create a new project with a `tree` worktree inside
    #[command(visible_alias = "n")]
    New { project: String },
    /// Clone a repo into a new project's `tree`
    #[command(visible_alias = "c")]
    Clone { url: String, project: String },
    /// Jump to the project's `tree` worktree
    #[command(visible_alias = "t")]
    Tree,
    /// Remove a worktree by name
    #[command(visible_alias = "r")]
    Remove { name: String },
    /// Print shell init code (add `eval "$(marcgit init <shell>)"` to your rc)
    Init { shell: Shell },
}

#[derive(Copy, Clone, ValueEnum)]
enum Shell {
    Bash,
    Zsh,
    Fish,
    Nushell,
}

fn main() {
    if let Err(e) = run() {
        eprintln!("mc: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Cmd::Pr { number } => cmd_pr(number),
        Cmd::Work { name } => cmd_work(&name),
        Cmd::List => cmd_list(),
        Cmd::New { project } => cmd_new(&project),
        Cmd::Clone { url, project } => cmd_clone(&url, &project),
        Cmd::Tree => cmd_tree(),
        Cmd::Remove { name } => cmd_remove(&name),
        Cmd::Init { shell } => cmd_init(shell),
    }
}

fn cmd_init(shell: Shell) -> Result<()> {
    let src = match shell {
        Shell::Bash | Shell::Zsh => include_str!("shells/bash.sh"),
        Shell::Fish => include_str!("shells/fish.fish"),
        Shell::Nushell => include_str!("shells/nushell.nu"),
    };
    print!("{src}");
    Ok(())
}

fn emit_cd(p: &Path) {
    println!("{}", p.display());
}

fn info(msg: impl AsRef<str>) {
    eprintln!("{}", msg.as_ref());
}

fn sanitize(name: &str) -> String {
    name.replace('/', "-")
}

fn git_live(args: &[&str], cwd: Option<&Path>) -> Result<()> {
    let mut cmd = Command::new("git");
    cmd.args(args);
    if let Some(c) = cwd {
        cmd.current_dir(c);
    }
    cmd.stderr(Stdio::inherit());
    cmd.stdout(Stdio::null());
    let status = cmd.status()?;
    if !status.success() {
        return Err(format!("git {} failed", args.join(" ")).into());
    }
    Ok(())
}

fn git_capture(args: &[&str], cwd: Option<&Path>) -> Result<String> {
    let mut cmd = Command::new("git");
    cmd.args(args);
    if let Some(c) = cwd {
        cmd.current_dir(c);
    }
    let out = cmd.output()?;
    if !out.status.success() {
        std::io::stderr().write_all(&out.stderr)?;
        return Err(format!("git {} failed", args.join(" ")).into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn git_ok(args: &[&str], cwd: Option<&Path>) -> bool {
    let mut cmd = Command::new("git");
    cmd.args(args);
    if let Some(c) = cwd {
        cmd.current_dir(c);
    }
    cmd.stdout(Stdio::null()).stderr(Stdio::null());
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

fn find_tree() -> Result<PathBuf> {
    let out = git_capture(&["worktree", "list", "--porcelain"], None)?;
    for line in out.lines() {
        if let Some(path) = line.strip_prefix("worktree ") {
            let p = PathBuf::from(path);
            if p.file_name().is_some_and(|n| n == "tree") {
                return Ok(p);
            }
        }
    }
    Err("no `tree` worktree found — run this inside a project made with `mc new`".into())
}

fn project_parent() -> Result<(PathBuf, PathBuf)> {
    let tree = find_tree()?;
    let parent = tree
        .parent()
        .ok_or("`tree` worktree has no parent directory")?
        .to_path_buf();
    Ok((tree, parent))
}

fn cmd_pr(num: u32) -> Result<()> {
    let (tree, parent) = project_parent()?;
    let branch = gh_pr_branch(num, &tree)?;
    let dir = parent.join(sanitize(&branch));
    if dir.exists() {
        info(format!("☄️  existing worktree for PR #{num} ({branch})"));
        emit_cd(&dir);
        return Ok(());
    }
    info(format!("🌱 fetching PR #{num} ({branch})"));
    let refspec = format!("+pull/{num}/head:{branch}");
    git_live(&["fetch", "origin", &refspec], Some(&tree))?;
    git_live(&["worktree", "add", &path_str(&dir), &branch], Some(&tree))?;
    init_submodules(&dir);
    emit_cd(&dir);
    Ok(())
}

fn gh_pr_branch(num: u32, cwd: &Path) -> Result<String> {
    let out = Command::new("gh")
        .args([
            "pr",
            "view",
            &num.to_string(),
            "--json",
            "headRefName",
            "-q",
            ".headRefName",
        ])
        .current_dir(cwd)
        .output()
        .map_err(|e| format!("failed to run gh: {e} — is the GitHub CLI installed?"))?;
    if !out.status.success() {
        std::io::stderr().write_all(&out.stderr)?;
        return Err(format!("gh pr view {num} failed").into());
    }
    let branch = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if branch.is_empty() {
        return Err(format!("gh returned empty branch name for PR #{num}").into());
    }
    Ok(branch)
}

fn init_submodules(dir: &Path) {
    if dir.join(".gitmodules").exists() {
        let _ = git_live(&["submodule", "update", "--init", "--recursive"], Some(dir));
    }
}

fn cmd_work(name: &str) -> Result<()> {
    let (tree, parent) = project_parent()?;
    let dir = parent.join(sanitize(name));
    if dir.exists() {
        emit_cd(&dir);
        return Ok(());
    }
    let branch_exists = git_ok(
        &[
            "show-ref",
            "--verify",
            "--quiet",
            &format!("refs/heads/{name}"),
        ],
        Some(&tree),
    );
    if branch_exists {
        git_live(&["worktree", "add", &path_str(&dir), name], Some(&tree))?;
    } else {
        git_live(
            &["worktree", "add", "-b", name, &path_str(&dir)],
            Some(&tree),
        )?;
    }
    init_submodules(&dir);
    emit_cd(&dir);
    Ok(())
}

fn cmd_list() -> Result<()> {
    let out = git_capture(&["worktree", "list"], None)?;
    print!("{out}");
    Ok(())
}

fn cmd_new(project: &str) -> Result<()> {
    let root = PathBuf::from(project);
    let tree = root.join("tree");
    if tree.exists() {
        return Err(format!("{} already exists", tree.display()).into());
    }
    std::fs::create_dir_all(&tree)?;
    if git_live(&["init", "-b", "main"], Some(&tree)).is_err() {
        git_live(&["init"], Some(&tree))?;
    }
    info(format!("🌳 created project at {}", tree.display()));
    emit_cd(&tree);
    Ok(())
}

fn cmd_clone(url: &str, project: &str) -> Result<()> {
    let root = PathBuf::from(project);
    let tree = root.join("tree");
    if tree.exists() {
        return Err(format!("{} already exists", tree.display()).into());
    }
    std::fs::create_dir_all(&root)?;
    git_live(&["clone", url, &path_str(&tree)], None)?;
    info(format!("🌳 cloned into {}", tree.display()));
    emit_cd(&tree);
    Ok(())
}

fn cmd_tree() -> Result<()> {
    let tree = find_tree()?;
    emit_cd(&tree);
    Ok(())
}

fn cmd_remove(name: &str) -> Result<()> {
    let (tree, parent) = project_parent()?;
    let dir = parent.join(sanitize(name));
    git_live(&["worktree", "remove", "-f", &path_str(&dir)], Some(&tree))?;
    let _ = git_live(&["branch", "-D", name], Some(&tree));
    info(format!("🧹 removed worktree {name}"));
    emit_cd(&tree);
    Ok(())
}

fn path_str(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}
