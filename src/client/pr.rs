use crate::client::git;
use crate::client::util::{Result, path_str, sanitize};
use crate::{Marcgit, Navigation};
use std::path::Path;
use std::process::Command;

impl Marcgit {
    /// Look up a PR using `gh`, then fetch and create or reuse its worktree.
    pub fn pr(&self, num: u32, still: bool) -> Result<Navigation> {
        let (trunk, parent) = git::project_parent(self.directory())?;
        let branch = gh_pr_branch(num, &trunk)?;
        let dir = parent.join(sanitize(&branch));
        if let Some(navigation) = self.existing_worktree(&dir, &branch, still)? {
            self.info(format!("☄️  existing worktree for PR #{num} ({branch})"));
            return Ok(navigation);
        }
        self.info(format!("🌱 fetching PR #{num} ({branch})"));
        let refspec = format!("+pull/{num}/head:{branch}");
        git::live(&["fetch", "origin", &refspec], Some(&trunk))?;
        git::live(&["worktree", "add", &path_str(&dir), &branch], Some(&trunk))?;
        self.finalize_worktree(&dir, still)
    }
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
        .map_err(|e| format!("failed to run gh: {e}, is the GitHub CLI installed?"))?;
    if !out.status.success() {
        return Err(format!(
            "gh pr view {num} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )
        .into());
    }
    let branch = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if branch.is_empty() {
        return Err(format!("gh returned empty branch name for PR #{num}").into());
    }
    Ok(branch)
}
