//! Global cache of submodule git dirs, shared across worktrees.

use crate::git;
use crate::util::{Result, info};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const MAX_VERSIONS: usize = 5;

/// Initialize submodules in `dir`, seeding their git dirs from the cache when
/// possible. Cache failures fall back to a plain clone.
pub fn init_submodules(dir: &Path, use_cache: bool) {
    if !dir.join(".gitmodules").exists() {
        return;
    }
    let cache = if use_cache { Cache::open().ok() } else { None };
    let Some(cache) = cache else {
        git::init_submodules(dir);
        return;
    };
    let subs = Submodule::discover(dir);
    for sub in &subs {
        if let Err(e) = sub.restore_from(&cache, dir) {
            info(format!("mg: cache restore failed for {}: {e}", sub.name));
        }
    }
    git::init_submodules(dir);
    for sub in &subs {
        if let Err(e) = sub.store_into(&cache, dir) {
            info(format!("mg: cache store failed for {}: {e}", sub.name));
        }
    }
}

struct Submodule {
    name: String,
    url: String,
    sha: Option<String>,
}

impl Submodule {
    fn discover(dir: &Path) -> Vec<Self> {
        let pattern = r"^submodule\..*\.path$";
        let Ok(out) = git::capture(
            &["config", "-f", ".gitmodules", "--get-regexp", pattern],
            Some(dir),
        ) else {
            return Vec::new();
        };
        out.lines()
            .filter_map(|line| {
                let (key, path) = line.split_once(' ')?;
                let name = key.strip_prefix("submodule.")?.strip_suffix(".path")?;
                let url_key = format!("submodule.{name}.url");
                let url = git::capture(&["config", "-f", ".gitmodules", "--get", &url_key], Some(dir)).ok()?;
                Some(Self {
                    name: name.into(),
                    url: url.trim().into(),
                    sha: Self::gitlink(dir, path),
                })
            })
            .collect()
    }

    /// The commit the superproject pins this submodule to.
    fn gitlink(dir: &Path, path: &str) -> Option<String> {
        let out = git::capture(&["ls-tree", "HEAD", "--", path], Some(dir)).ok()?;
        let mut fields = out.split_whitespace();
        match (fields.next()?, fields.next()?, fields.next()?) {
            ("160000", "commit", sha) => Some(sha.into()),
            _ => None,
        }
    }

    /// Where git keeps this submodule's git dir for the given worktree.
    fn git_dir(&self, dir: &Path) -> Result<PathBuf> {
        let out = git::capture(&["rev-parse", "--absolute-git-dir"], Some(dir))?;
        Ok(PathBuf::from(out.trim()).join("modules").join(&self.name))
    }

    /// Restore this submodule's git dir from the cache, if a matching
    /// version exists.
    fn restore_from(&self, cache: &Cache, dir: &Path) -> Result<()> {
        let Some(sha) = &self.sha else {
            return Ok(());
        };
        let entry = cache.entry(&self.url, sha);
        if !entry.is_dir() {
            return Ok(());
        }
        let dest = self.git_dir(dir)?;
        if dest.exists() {
            return Ok(());
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        copy_dir(&entry, &dest)?;
        detach_worktree(&dest);
        Cache::touch(&entry);
        info(format!("📦 {} {} from cache", self.name, &sha[..8]));
        Ok(())
    }

    /// Save this submodule's git dir under its current HEAD commit.
    fn store_into(&self, cache: &Cache, dir: &Path) -> Result<()> {
        let module = self.git_dir(dir)?;
        if !module.is_dir() {
            return Ok(());
        }
        let head = git::capture(
            &["--git-dir", &module.to_string_lossy(), "rev-parse", "HEAD"],
            None,
        )?;
        cache.insert(&self.url, head.trim(), &module)
    }
}

/// Store of submodule git dirs under `~/.mg/cache/submodules`, keyed by repo
/// url and commit sha, keeping the MAX_VERSIONS most recently used per repo.
struct Cache {
    root: PathBuf,
}

impl Cache {
    fn open() -> Result<Self> {
        let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
        Ok(Self {
            root: PathBuf::from(home).join(".mg/cache/submodules"),
        })
    }

    fn repo_dir(&self, url: &str) -> PathBuf {
        self.root.join(Self::repo_key(url))
    }

    fn entry(&self, url: &str, sha: &str) -> PathBuf {
        self.repo_dir(url).join(sha)
    }

    /// Directory name for a submodule repo: url slug plus url hash.
    fn repo_key(url: &str) -> String {
        let slug: String = url
            .trim_end_matches(".git")
            .chars()
            .rev()
            .take(40)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '-' })
            .collect();
        let mut hasher = DefaultHasher::new();
        url.hash(&mut hasher);
        format!("{}-{:016x}", slug.trim_matches('-'), hasher.finish())
    }

    fn insert(&self, url: &str, sha: &str, git_dir: &Path) -> Result<()> {
        let entry = self.entry(url, sha);
        if entry.exists() {
            Self::touch(&entry);
            return Ok(());
        }
        let repo_dir = self.repo_dir(url);
        std::fs::create_dir_all(&repo_dir)?;
        let tmp = repo_dir.join(format!(".tmp-{sha}"));
        if tmp.exists() {
            std::fs::remove_dir_all(&tmp)?;
        }
        copy_dir(git_dir, &tmp)?;
        detach_worktree(&tmp);
        if std::fs::rename(&tmp, &entry).is_err() {
            let _ = std::fs::remove_dir_all(&tmp);
        }
        Self::touch(&entry);
        self.evict(url);
        Ok(())
    }

    fn evict(&self, url: &str) {
        let Ok(entries) = std::fs::read_dir(self.repo_dir(url)) else {
            return;
        };
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .filter(|e| !e.file_name().to_string_lossy().starts_with(".tmp-"))
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        if versions.len() <= MAX_VERSIONS {
            return;
        }
        versions.sort_by_key(|p| Self::last_used(p));
        for path in &versions[..versions.len() - MAX_VERSIONS] {
            let _ = std::fs::remove_dir_all(path);
        }
    }

    fn touch(entry: &Path) {
        let _ = std::fs::write(entry.join("last-used"), b"");
    }

    fn last_used(entry: &Path) -> SystemTime {
        std::fs::metadata(entry.join("last-used"))
            .or_else(|_| std::fs::metadata(entry))
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH)
    }
}

/// Remove a git dir's stale `core.worktree` pointer.
fn detach_worktree(git_dir: &Path) {
    let config = git_dir.join("config").to_string_lossy().into_owned();
    git::ok(&["config", "--file", &config, "--unset", "core.worktree"], None);
}

fn copy_dir(src: &Path, dst: &Path) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_dir(&from, &to)?;
        } else if ty.is_symlink() {
            let target = std::fs::read_link(&from)?;
            #[cfg(unix)]
            std::os::unix::fs::symlink(target, &to)?;
            #[cfg(not(unix))]
            let _ = target;
        } else {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}
