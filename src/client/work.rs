use crate::client::git;
use crate::client::util::{Result, path_str, sanitize};
use crate::{Marcgit, Navigation};

impl Marcgit {
    /// Create or reuse a named worktree and create its branch if needed.
    pub fn work(&self, name: &str, still: bool) -> Result<Navigation> {
        let repository = gix::discover(self.directory())?;
        let main_repository = repository.main_repo()?;
        let trunk = main_repository
            .workdir()
            .ok_or("bare repositories have no worktree")?;
        let parent = trunk
            .parent()
            .ok_or("main worktree has no parent directory")?;
        let branch_ref = format!("refs/heads/{name}");
        if name.starts_with('-') || !git::ok(&["check-ref-format", &branch_ref], Some(&trunk)) {
            return Err(format!("invalid branch name: {name}").into());
        }
        if let Some(worktree) = self
            .list()?
            .into_iter()
            .find(|worktree| worktree.branch.as_deref() == Some(name))
        {
            return Ok(Navigation {
                path: worktree.path,
                still,
            });
        }
        let directory = parent.join(sanitize(name));
        if let Some(navigation) = self.existing_worktree(&directory, name, still)? {
            return Ok(navigation);
        }
        if git::branch_exists(&trunk, name)? {
            git::live(
                &["worktree", "add", &path_str(&directory), name],
                Some(&trunk),
            )?;
        } else {
            git::live(
                &["worktree", "add", "-b", name, &path_str(&directory)],
                Some(&trunk),
            )?;
        }
        self.finalize_worktree(&directory, still)
    }
}
