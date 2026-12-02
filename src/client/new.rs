use crate::client::git;
use crate::{Marcgit, Navigation, Result};
use std::path::Path;

impl Marcgit {
    /// Initialize `<project>/trunk`, resolving relative paths from this client's directory.
    pub fn new_project(&self, project: impl AsRef<Path>) -> Result<Navigation> {
        let trunk = self.directory().join(project.as_ref()).join("trunk");
        if trunk.exists() {
            return Err(format!("{} already exists", trunk.display()).into());
        }
        std::fs::create_dir_all(&trunk)?;
        if git::live(&["init", "-b", "main"], Some(&trunk)).is_err() {
            git::live(&["init"], Some(&trunk))?;
        }
        self.info(format!("🌳 created project at {}", trunk.display()));
        Ok(Navigation {
            path: trunk,
            still: false,
        })
    }
}
