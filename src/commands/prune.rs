use crate::git;
use crate::util::{Result, info, path_str};
use std::collections::HashSet;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SECS_PER_DAY: u64 = 86_400;

pub fn run(days: u32, dry_run: bool) -> Result<()> {
    let (trunk, parent) = git::project_parent()?;
    let threshold = Duration::from_secs(u64::from(days) * SECS_PER_DAY);
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?;
    let stashed = stashed_branches(&trunk);

    let mut candidates: Vec<Candidate> = Vec::new();
    let mut skipped: Vec<(String, &str)> = Vec::new();

    for wt in list_worktrees(&trunk)? {
        if wt.path == trunk || wt.path.parent() != Some(parent.as_path()) {
            continue;
        }
        let Ok(last) = last_commit_ts(&wt.path) else {
            continue;
        };
        let age = now.saturating_sub(last);
        if age < threshold {
            continue;
        }
        if is_dirty(&wt.path) {
            skipped.push((wt.label().to_string(), "has modified files"));
            continue;
        }
        if wt.branch.as_deref().is_some_and(|b| stashed.contains(b)) {
            skipped.push((wt.label().to_string(), "has stashed changes"));
            continue;
        }
        candidates.push(Candidate {
            age_days: age.as_secs() / SECS_PER_DAY,
            wt,
        });
    }

    for (label, reason) in &skipped {
        info(format!("  skipping {label} ({reason})"));
    }

    if candidates.is_empty() {
        info(format!("nothing to prune older than {days}d"));
        return Ok(());
    }

    for c in &candidates {
        info(format!("  {} ({}d old)", c.wt.label(), c.age_days));
    }

    if dry_run {
        info(format!("{} worktree(s) would be pruned", candidates.len()));
        return Ok(());
    }

    if !confirm(&format!("prune {} worktree(s)?", candidates.len()))? {
        info("aborted");
        return Ok(());
    }

    for c in candidates {
        git::live(&["worktree", "remove", &path_str(&c.wt.path)], Some(&trunk))?;
        if let Some(branch) = &c.wt.branch {
            let _ = git::live(&["branch", "-D", branch], Some(&trunk));
        }
        info(format!("🧹 pruned {} ({}d old)", c.wt.label(), c.age_days));
    }
    Ok(())
}

struct Candidate {
    wt: Worktree,
    age_days: u64,
}

struct Worktree {
    path: PathBuf,
    branch: Option<String>,
}

impl Worktree {
    fn label(&self) -> &str {
        self.branch
            .as_deref()
            .or_else(|| self.path.file_name().and_then(|n| n.to_str()))
            .unwrap_or("?")
    }
}

fn confirm(prompt: &str) -> Result<bool> {
    let mut stderr = std::io::stderr();
    write!(stderr, "{prompt} [y/N] ")?;
    stderr.flush()?;
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    Ok(matches!(line.trim(), "y" | "Y" | "yes" | "YES"))
}

fn list_worktrees(cwd: &Path) -> Result<Vec<Worktree>> {
    let out = git::capture(&["worktree", "list", "--porcelain"], Some(cwd))?;
    Ok(out.split("\n\n").filter_map(parse_worktree).collect())
}

fn parse_worktree(block: &str) -> Option<Worktree> {
    let mut path = None;
    let mut branch = None;
    for line in block.lines() {
        if let Some(p) = line.strip_prefix("worktree ") {
            path = Some(PathBuf::from(p));
        } else if let Some(b) = line.strip_prefix("branch refs/heads/") {
            branch = Some(b.to_string());
        }
    }
    Some(Worktree {
        path: path?,
        branch,
    })
}

fn is_dirty(dir: &Path) -> bool {
    git::capture(&["status", "--porcelain"], Some(dir))
        .map(|s| !s.trim().is_empty())
        .unwrap_or(true)
}

fn stashed_branches(trunk: &Path) -> HashSet<String> {
    let Ok(out) = git::capture(&["stash", "list"], Some(trunk)) else {
        return HashSet::new();
    };
    out.lines().filter_map(parse_stash_branch).collect()
}

fn parse_stash_branch(line: &str) -> Option<String> {
    let (_, rest) = line.split_once("}: ")?;
    let rest = rest
        .strip_prefix("WIP on ")
        .or_else(|| rest.strip_prefix("On "))?;
    let (branch, _) = rest.split_once(':')?;
    Some(branch.to_string())
}

fn last_commit_ts(dir: &Path) -> Result<Duration> {
    let out = git::capture(&["log", "-1", "--format=%ct"], Some(dir))?;
    let secs: u64 = out
        .trim()
        .parse()
        .map_err(|e| format!("parse commit timestamp: {e}"))?;
    Ok(Duration::from_secs(secs))
}
