use crate::client::git;
use crate::client::util::{Result, sanitize};
use crate::{Marcgit, Navigation, RemovalOutcome, Worktree};
use std::path::PathBuf;

impl Marcgit {
    /// Remove registered linked worktrees while retaining their branches.
    /// All targets are validated and checked for changes before any removal.
    /// Concurrent changes or operational failures can interrupt a partial batch.
    pub fn archive_worktrees(
        &self,
        paths: &[PathBuf],
        force: bool,
        dry_run: bool,
    ) -> Result<RemovalOutcome<Vec<Worktree>>> {
        let repository = gix::discover(self.directory())?;
        let main_repository = repository.main_repo()?;
        let main = main_repository
            .workdir()
            .ok_or("bare repositories have no worktree")?;
        let registered = self.list()?;
        let mut targets = Vec::new();
        for path in paths {
            let path = std::fs::canonicalize(path)?;
            if path == main {
                return Err("cannot archive the main worktree".into());
            }
            let worktree = registered
                .iter()
                .find(|worktree| worktree.path == path)
                .ok_or("worktree not found in this repository")?;
            if worktree.locked {
                return Err(format!("worktree is locked: {}", path.display()).into());
            }
            if !targets.contains(worktree) {
                targets.push(worktree.clone());
            }
        }

        if !force {
            let mut dirty = Vec::new();
            for worktree in &targets {
                if git::is_dirty(&worktree.path)? {
                    dirty.push(worktree.clone());
                }
            }
            if !dirty.is_empty() {
                return Ok(RemovalOutcome::NeedsConfirmation(dirty));
            }
        }

        if !dry_run {
            for worktree in &targets {
                if !git::remove_worktree(&worktree.path, main, force)? {
                    return Ok(RemovalOutcome::NeedsConfirmation(vec![worktree.clone()]));
                }
            }
        }
        Ok(RemovalOutcome::Completed(targets))
    }

    /// Remove a worktree, optionally deleting its branch with `remove`.
    ///
    /// `force` discards uncommitted changes, including changes inside submodules.
    /// Dirty worktrees return `NeedsConfirmation` without being removed.
    /// Branch deletion is forced, including unmerged commits. Failures can leave
    /// the worktree removed but its branch intact.
    pub fn archive(
        &self,
        name: &str,
        remove: bool,
        force: bool,
    ) -> Result<RemovalOutcome<Navigation>> {
        let (trunk, parent) = git::project_parent(self.directory())?;
        let directory = parent.join(sanitize(name));
        if matches!(sanitize(name).as_str(), "trunk" | "." | ".." | "") {
            return Err("cannot archive trunk or an invalid worktree name".into());
        }
        let worktree = self
            .list()?
            .into_iter()
            .find(|worktree| worktree.path == directory)
            .ok_or("worktree not found")?;
        if !git::remove_worktree(&directory, &trunk, force)? {
            return Ok(RemovalOutcome::NeedsConfirmation(vec![worktree]));
        }
        if remove {
            git::live(&["branch", "-D", "--", name], Some(&trunk))?;
        }
        self.info(format!("🧹 archived worktree {name}"));
        Ok(RemovalOutcome::Completed(Navigation {
            path: trunk,
            still: false,
        }))
    }
}
