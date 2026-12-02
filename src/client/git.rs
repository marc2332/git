use crate::client::util::{Result, path_str};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn live(args: &[&str], cwd: Option<&Path>) -> Result<()> {
    let mut cmd = Command::new("git");
    cmd.args(args);
    if let Some(c) = cwd {
        cmd.current_dir(c);
    }
    let output = cmd.output()?;
    if !output.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    Ok(())
}

pub fn capture(args: &[&str], cwd: Option<&Path>) -> Result<String> {
    let mut cmd = Command::new("git");
    cmd.args(args);
    if let Some(c) = cwd {
        cmd.current_dir(c);
    }
    let out = cmd.output()?;
    if !out.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        )
        .into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn ok(args: &[&str], cwd: Option<&Path>) -> bool {
    let mut cmd = Command::new("git");
    cmd.args(args);
    if let Some(c) = cwd {
        cmd.current_dir(c);
    }
    cmd.stdout(Stdio::null()).stderr(Stdio::null());
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

/// A main or linked worktree discovered in a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    pub path: PathBuf,
    pub branch: Option<String>,
    pub head: Option<String>,
    pub bare: bool,
    pub locked: bool,
    pub prunable: bool,
}

impl Worktree {
    pub fn label(&self) -> &str {
        self.branch
            .as_deref()
            .or_else(|| self.path.file_name().and_then(|name| name.to_str()))
            .unwrap_or("?")
    }
}

pub fn list_worktrees(directory: &Path) -> Result<Vec<Worktree>> {
    let repository = gix::discover(directory)?;
    let mut worktrees = Vec::new();
    for repository in repository.worktrees_including_main()? {
        let repository = repository?;
        let head = repository.head().ok();
        let branch = head
            .as_ref()
            .and_then(|head| head.referent_name())
            .map(|name| name.shorten().to_string());
        let head = head
            .as_ref()
            .and_then(|head| head.id())
            .map(|id| id.to_string());
        let worktree = repository.worktree();
        let locked = worktree
            .as_ref()
            .is_some_and(|worktree| worktree.is_locked());
        let prunable = worktree
            .as_ref()
            .is_some_and(|worktree| !worktree.is_main() && !locked && !worktree.dot_git_exists());
        worktrees.push(Worktree {
            path: repository
                .workdir()
                .unwrap_or(repository.path())
                .to_path_buf(),
            branch,
            head,
            bare: repository.is_bare(),
            locked,
            prunable,
        });
    }
    Ok(worktrees)
}

pub fn branch_exists(directory: &Path, branch: &str) -> Result<bool> {
    let repository = gix::discover(directory)?;
    Ok(repository
        .try_find_reference(format!("refs/heads/{branch}").as_str())?
        .is_some())
}

pub fn last_commit_seconds(directory: &Path) -> Result<i64> {
    let repository = gix::discover(directory)?;
    Ok(repository.head_commit()?.time()?.seconds)
}

pub fn find_trunk(directory: &Path) -> Result<PathBuf> {
    list_worktrees(directory)?
        .into_iter()
        .find(|worktree| {
            worktree
                .path
                .file_name()
                .is_some_and(|name| name == "trunk")
        })
        .map(|worktree| worktree.path)
        .ok_or_else(|| {
            "no `trunk` worktree found, run this inside a project made with `mg new`".into()
        })
}

pub fn project_parent(directory: &Path) -> Result<(PathBuf, PathBuf)> {
    let trunk = find_trunk(directory)?;
    let parent = trunk
        .parent()
        .ok_or("`trunk` worktree has no parent directory")?
        .to_path_buf();
    Ok((trunk, parent))
}

pub fn is_dirty(dir: &Path) -> Result<bool> {
    let status = capture(
        &[
            "status",
            "--porcelain",
            "--untracked-files=all",
            "--ignore-submodules=none",
        ],
        Some(dir),
    )?;
    if !status.trim().is_empty() {
        return Ok(true);
    }

    let submodule_status = capture(
        &[
            "submodule",
            "foreach",
            "--quiet",
            "--recursive",
            "git status --porcelain --untracked-files=all --ignore-submodules=none",
        ],
        Some(dir),
    )?;
    Ok(!submodule_status.trim().is_empty())
}

pub fn remove_worktree(dir: &Path, trunk: &Path, force: bool) -> Result<bool> {
    if !force && is_dirty(dir)? {
        return Ok(false);
    }
    let path = path_str(dir);
    let mut arguments = vec!["worktree", "remove"];
    if force || has_submodules(dir) {
        arguments.push("--force");
    }
    arguments.extend(["--", &path]);
    live(&arguments, Some(trunk))?;
    Ok(true)
}

pub fn has_submodules(dir: &Path) -> bool {
    dir.join(".gitmodules").exists()
}

pub fn init_submodules(client: &crate::Marcgit, dir: &Path) {
    if has_submodules(dir)
        && let Err(error) = live(&["submodule", "update", "--init", "--recursive"], Some(dir))
    {
        client.info(format!("mg: submodule setup failed: {error}"));
    }
}
