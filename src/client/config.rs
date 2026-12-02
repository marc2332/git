use crate::client::git;
use crate::{Marcgit, Result};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const FILE_NAME: &str = "marcgit.toml";

pub const DEFAULT_CONTENTS: &str = "\
# marcgit config

init-submodules = true
cache-submodules = true
# create-hook = \"npm install\"
";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    #[serde(rename = "init-submodules")]
    pub init_submodules: bool,
    #[serde(rename = "cache-submodules")]
    pub cache_submodules: bool,
    #[serde(rename = "create-hook")]
    pub create_hook: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            init_submodules: true,
            cache_submodules: true,
            create_hook: None,
        }
    }
}

impl Marcgit {
    /// Write a default project config, failing if the file already exists.
    pub fn config_init(&self) -> Result<PathBuf> {
        let (_trunk, parent) = git::project_parent(self.directory())?;
        let target = parent.join(FILE_NAME);
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)?;
        file.write_all(DEFAULT_CONTENTS.as_bytes())?;
        Ok(target)
    }

    /// Find the nearest config above this client's directory, failing if absent.
    pub fn config_path(&self) -> Result<PathBuf> {
        find(self.directory())
            .ok_or_else(|| format!("no {FILE_NAME} found in this or any parent directory").into())
    }

    /// Read the nearest config, returning defaults if absent.
    pub fn config(&self) -> Result<Config> {
        load(self.directory())
    }
}

/// Walk up from `start` looking for `marcgit.toml`, return its path.
pub fn find(start: &Path) -> Option<PathBuf> {
    let mut current = start;
    loop {
        let candidate = current.join(FILE_NAME);
        if candidate.is_file() {
            return Some(candidate);
        }
        current = current.parent()?;
    }
}

/// Load the nearest config above `directory`, or return the defaults.
pub fn load(directory: &Path) -> Result<Config> {
    let Some(path) = find(directory) else {
        return Ok(Config::default());
    };
    let raw = std::fs::read_to_string(&path)?;
    toml::from_str(&raw).map_err(|e| format!("failed to parse {}: {e}", path.display()).into())
}
