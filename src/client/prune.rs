use crate::client::git;
use crate::{Marcgit, RemovalOutcome, Result, Worktree};
use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SECS_PER_DAY: u64 = 86_400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PruneCandidate {
    pub worktree: Worktree,
    pub age_days: u64,
    pub dirty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedWorktree {
    pub worktree: Worktree,
    pub reason: String,
}

/// Eligible worktrees and protected worktrees found during a prune operation.
/// Candidates have been removed only when `dry_run` is false and the call succeeds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PruneReport {
    pub candidates: Vec<PruneCandidate>,
    pub skipped: Vec<SkippedWorktree>,
    pub dry_run: bool,
    pub remove: bool,
}

impl Marcgit {
    /// Inspect or remove eligible worktrees without prompting for confirmation.
    ///
    /// Use `dry_run` to preview candidates before authorizing removal. Execution
    /// checks eligibility again. `remove` also force-deletes branches, including
    /// unmerged commits. `force` permits discarding uncommitted submodule and file changes.
    /// Dry runs return a report including dirty candidates without requiring approval.
    /// Execution returns all initially dirty candidates before removing anything.
    /// Concurrent changes or operational failures can interrupt a partially completed prune.
    pub fn prune(
        &self,
        days: u32,
        dry_run: bool,
        remove: bool,
        force: bool,
    ) -> Result<RemovalOutcome<PruneReport>> {
        let (trunk, parent) = git::project_parent(self.directory())?;
        let threshold = Duration::from_secs(u64::from(days) * SECS_PER_DAY);
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?;
        let stashed = stashed_branches(&trunk)?;
        let mut report = PruneReport {
            candidates: Vec::new(),
            skipped: Vec::new(),
            dry_run,
            remove,
        };

        for worktree in self.list()? {
            if worktree.path == trunk || worktree.path.parent() != Some(parent.as_path()) {
                continue;
            }
            if worktree.locked {
                report.skipped.push(SkippedWorktree {
                    worktree,
                    reason: "is locked".into(),
                });
                continue;
            }
            let last = match git::last_commit_seconds(&worktree.path) {
                Ok(seconds) => Duration::from_secs(seconds.max(0) as u64),
                Err(error) => {
                    report.skipped.push(SkippedWorktree {
                        worktree,
                        reason: format!("cannot read last commit: {error}"),
                    });
                    continue;
                }
            };
            let age = now.saturating_sub(last);
            if age < threshold {
                continue;
            }
            if worktree
                .branch
                .as_deref()
                .is_some_and(|branch| stashed.contains(branch))
            {
                report.skipped.push(SkippedWorktree {
                    worktree,
                    reason: "has stashed changes".into(),
                });
                continue;
            }

            let dirty = git::is_dirty(&worktree.path)?;
            report.candidates.push(PruneCandidate {
                worktree,
                age_days: age.as_secs() / SECS_PER_DAY,
                dirty,
            });
        }

        if !dry_run {
            if !force {
                let dirty: Vec<_> = report
                    .candidates
                    .iter()
                    .filter(|candidate| candidate.dirty)
                    .map(|candidate| candidate.worktree.clone())
                    .collect();
                if !dirty.is_empty() {
                    return Ok(RemovalOutcome::NeedsConfirmation(dirty));
                }
            }

            for candidate in &report.candidates {
                if !git::remove_worktree(&candidate.worktree.path, &trunk, force)? {
                    return Ok(RemovalOutcome::NeedsConfirmation(vec![
                        candidate.worktree.clone(),
                    ]));
                }
                if remove && let Some(branch) = &candidate.worktree.branch {
                    git::live(&["branch", "-D", "--", branch], Some(&trunk))?;
                }
            }
        }
        Ok(RemovalOutcome::Completed(report))
    }
}

fn stashed_branches(trunk: &Path) -> Result<HashSet<String>> {
    let output = git::capture(&["stash", "list"], Some(trunk))?;
    Ok(output.lines().filter_map(parse_stash_branch).collect())
}

fn parse_stash_branch(line: &str) -> Option<String> {
    let (_, rest) = line.split_once("}: ")?;
    let rest = rest
        .strip_prefix("WIP on ")
        .or_else(|| rest.strip_prefix("On "))?;
    let (branch, _) = rest.split_once(':')?;
    Some(branch.to_string())
}
