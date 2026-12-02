//! Manage Git projects with a `trunk` worktree and sibling branch worktrees.
//!
//! Open a [`Marcgit`] client at a directory to create, fetch, list, archive, or
//! prune worktrees. Operations return data without changing the process directory
//! or prompting for input. Calls are synchronous and require Git, plus `gh` for PRs.

pub mod client;
mod removal;

pub use removal::RemovalOutcome;

pub use client::config;
pub use client::git::Worktree;
pub use client::util::Result;
pub use client::{Marcgit, Navigation, PruneCandidate, PruneReport, Shell, SkippedWorktree};
