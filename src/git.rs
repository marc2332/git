use crate::util::Result;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn live(args: &[&str], cwd: Option<&Path>) -> Result<()> {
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

pub fn capture(args: &[&str], cwd: Option<&Path>) -> Result<String> {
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

pub fn ok(args: &[&str], cwd: Option<&Path>) -> bool {
    let mut cmd = Command::new("git");
    cmd.args(args);
    if let Some(c) = cwd {
        cmd.current_dir(c);
    }
    cmd.stdout(Stdio::null()).stderr(Stdio::null());
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

pub fn find_trunk() -> Result<PathBuf> {
    let out = capture(&["worktree", "list", "--porcelain"], None)?;
    for line in out.lines() {
        if let Some(path) = line.strip_prefix("worktree ") {
            let p = PathBuf::from(path);
            if p.file_name().is_some_and(|n| n == "trunk") {
                return Ok(p);
            }
        }
    }
    Err("no `trunk` worktree found — run this inside a project made with `mg new`".into())
}

pub fn project_parent() -> Result<(PathBuf, PathBuf)> {
    let trunk = find_trunk()?;
    let parent = trunk
        .parent()
        .ok_or("`trunk` worktree has no parent directory")?
        .to_path_buf();
    Ok((trunk, parent))
}

pub fn has_submodules(dir: &Path) -> bool {
    dir.join(".gitmodules").exists()
}

pub fn init_submodules(dir: &Path) {
    if has_submodules(dir) {
        let _ = live(&["submodule", "update", "--init", "--recursive"], Some(dir));
    }
}
