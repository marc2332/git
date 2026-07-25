use crate::util::Result;
use serde::{Deserialize, Serialize};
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

pub fn find_from_cwd() -> Result<PathBuf> {
    let cwd = std::env::current_dir()?;
    find(&cwd).ok_or_else(|| format!("no {FILE_NAME} found in this or any parent directory").into())
}

/// Load the config by walking up from cwd; returns default if none exists.
pub fn load() -> Result<Config> {
    let cwd = std::env::current_dir()?;
    let Some(path) = find(&cwd) else {
        return Ok(Config::default());
    };
    let raw = std::fs::read_to_string(&path)?;
    toml::from_str(&raw).map_err(|e| format!("failed to parse {}: {e}", path.display()).into())
}
