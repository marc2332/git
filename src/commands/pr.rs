use crate::git;
use crate::util::{Result, emit_cd_unless_still, info, path_str, sanitize};
use std::io::Write;
use std::path::Path;
use std::process::Command;

pub fn run(num: u32, still: bool) -> Result<()> {
    let (trunk, parent) = git::project_parent()?;
    let branch = gh_pr_branch(num, &trunk)?;
    let dir = parent.join(sanitize(&branch));
    if dir.exists() {
        info(format!("☄️  existing worktree for PR #{num} ({branch})"));
        emit_cd_unless_still(&dir, still);
        return Ok(());
    }
    info(format!("🌱 fetching PR #{num} ({branch})"));
    let refspec = format!("+pull/{num}/head:{branch}");
    git::live(&["fetch", "origin", &refspec], Some(&trunk))?;
    git::live(&["worktree", "add", &path_str(&dir), &branch], Some(&trunk))?;
    super::finalize_worktree(&dir, still)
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
