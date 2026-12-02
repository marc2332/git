use crate::client::git;
use crate::client::util::{Result, path_str, sanitize};
use crate::{Marcgit, Navigation};

impl Marcgit {
    /// Fetch from origin and create or reuse a worktree. `still` is returned unchanged.
    pub fn fetch(&self, branch: &str, still: bool) -> Result<Navigation> {
        let (trunk, parent) = git::project_parent(self.directory())?;
        let branch_ref = format!("refs/heads/{branch}");
        if branch.starts_with('-') || !git::ok(&["check-ref-format", &branch_ref], Some(&trunk)) {
            return Err(format!("invalid branch name: {branch}").into());
        }
        let directory = parent.join(sanitize(branch));
        if let Some(navigation) = self.existing_worktree(&directory, branch, still)? {
            return Ok(navigation);
        }
        self.info(format!("🌱 fetching branch {branch} from origin"));
        let remote_ref = format!("refs/remotes/origin/{branch}");
        let refspec = format!("+{branch_ref}:{remote_ref}");
        git::live(&["fetch", "origin", &refspec], Some(&trunk))?;
        if git::branch_exists(&trunk, branch)? {
            git::live(
                &["worktree", "add", &path_str(&directory), branch],
                Some(&trunk),
            )?;
        } else {
            git::live(
                &[
                    "worktree",
                    "add",
                    "--track",
                    "-b",
                    branch,
                    &path_str(&directory),
                    &remote_ref,
                ],
                Some(&trunk),
            )?;
        }
        self.finalize_worktree(&directory, still)
    }
}
