use crate::client::{git, submodule_cache};
use crate::{Marcgit, Navigation, Result, Worktree};
use std::path::Path;

impl Marcgit {
    /// List the main and linked worktrees, including unborn and detached heads.
    pub fn list(&self) -> Result<Vec<Worktree>> {
        git::list_worktrees(self.directory())
    }

    /// Find the project's worktree whose directory is named `trunk`.
    pub fn trunk(&self) -> Result<Navigation> {
        Ok(Navigation {
            path: git::find_trunk(self.directory())?,
            still: false,
        })
    }

    pub(crate) fn existing_worktree(
        &self,
        directory: &Path,
        branch: &str,
        still: bool,
    ) -> Result<Option<Navigation>> {
        if !directory.exists() {
            return Ok(None);
        }
        let canonical_directory = std::fs::canonicalize(directory)?;
        let matching_worktree = self.list()?.iter().any(|worktree| {
            std::fs::canonicalize(&worktree.path).ok().as_ref() == Some(&canonical_directory)
                && worktree.branch.as_deref() == Some(branch)
        });
        if !matching_worktree {
            return Err(format!("{} is not a worktree for {branch}", directory.display()).into());
        }
        Ok(Some(Navigation {
            path: directory.to_path_buf(),
            still,
        }))
    }

    pub(crate) fn finalize_worktree(&self, directory: &Path, still: bool) -> Result<Navigation> {
        let config = self.config()?;
        if config.init_submodules {
            if config.cache_submodules {
                submodule_cache::init_submodules(self, directory);
            } else {
                git::init_submodules(self, directory);
            }
        }
        if let Some(hook) = &config.create_hook {
            self.run_create_hook(hook, directory);
        }
        Ok(Navigation {
            path: directory.to_path_buf(),
            still,
        })
    }

    fn run_create_hook(&self, command: &str, directory: &Path) {
        self.info(format!("🪝 {command}"));
        match std::process::Command::new("sh")
            .args(["-c", command])
            .current_dir(directory)
            .output()
        {
            Ok(output) => {
                for text in [&output.stdout, &output.stderr] {
                    let text = String::from_utf8_lossy(text);
                    if !text.is_empty() {
                        self.info(text.trim_end());
                    }
                }
                if !output.status.success() {
                    self.info("mg: create-hook failed");
                }
            }
            Err(error) => self.info(format!("mg: create-hook failed: {error}")),
        }
    }
}
