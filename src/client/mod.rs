mod archive;
mod clone;
pub mod config;
mod fetch;
pub(crate) mod git;
mod init;
mod new;
mod pr;
mod prune;
mod submodule_cache;
pub(crate) mod util;
mod work;
mod worktree;

pub use init::Shell;
pub use prune::{PruneCandidate, PruneReport, SkippedWorktree};

use crate::Result;
use std::path::{Path, PathBuf};

type MessageHandler = Box<dyn Fn(&str) + Send + Sync>;

/// A destination returned by a command, including the CLI's navigation preference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Navigation {
    pub path: PathBuf,
    pub still: bool,
}

/// A client rooted at a fixed directory, independent of the process working directory.
///
/// Output is silent unless a message handler is installed. Git failures include
/// captured stderr in the returned error. Hooks and submodule setup remain best effort.
pub struct Marcgit {
    directory: PathBuf,
    message_handler: Option<MessageHandler>,
}

impl Marcgit {
    /// Resolve the working directory once, without changing the process directory.
    pub fn open(directory: impl AsRef<Path>) -> Result<Self> {
        let directory = std::fs::canonicalize(directory)?;
        if !directory.is_dir() {
            return Err(format!("{} is not a directory", directory.display()).into());
        }
        Ok(Self {
            directory,
            message_handler: None,
        })
    }

    /// Receive informational messages and best-effort operation warnings.
    pub fn with_message_handler(mut self, handler: impl Fn(&str) + Send + Sync + 'static) -> Self {
        self.message_handler = Some(Box::new(handler));
        self
    }

    /// The absolute directory used for repository discovery and relative project paths.
    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub(crate) fn info(&self, message: impl AsRef<str>) {
        if let Some(handler) = &self.message_handler {
            handler(message.as_ref());
        }
    }
}
