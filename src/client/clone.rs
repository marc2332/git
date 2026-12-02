use crate::client::git;
use crate::client::util::{Result, path_str};
use crate::{Marcgit, Navigation};
use std::path::Path;

impl Marcgit {
    /// Clone into `<project>/trunk`, resolving relative paths from this client's directory.
    pub fn clone(&self, url: &str, project: impl AsRef<Path>) -> Result<Navigation> {
        let root = self.directory().join(project.as_ref());
        let trunk = root.join("trunk");
        if trunk.exists() {
            return Err(format!("{} already exists", trunk.display()).into());
        }
        std::fs::create_dir_all(&root)?;
        git::live(
            &["clone", "--", url, &path_str(&trunk)],
            Some(self.directory()),
        )?;
        self.info(format!("🌳 cloned into {}", trunk.display()));
        Ok(Navigation {
            path: trunk,
            still: false,
        })
    }
}
