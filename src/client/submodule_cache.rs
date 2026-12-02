//! Global cache of submodule git dirs, shared across worktrees.

use crate::Marcgit;
use crate::client::git;
use crate::client::util::{Result, path_str};
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const MAX_VERSIONS: usize = 5;

/// Initialize submodules in `dir`, seeding their git dirs from the cache when
/// possible. Cache failures fall back to a plain clone.
pub fn init_submodules(client: &Marcgit, dir: &Path) {
    if !git::has_submodules(dir) {
        return;
    }
    let Some((cache, modules)) = Cache::open().zip(modules_root(dir)) else {
        git::init_submodules(client, dir);
        return;
    };
    let subs = Submodule::discover(dir);
    for sub in &subs {
        if let Err(e) = sub.restore_from(client, &cache, &modules) {
            client.info(format!("mg: cache restore failed for {}: {e}", sub.name));
        }
    }
    git::init_submodules(client, dir);
    for sub in &subs {
        if let Err(e) = sub.store_into(&cache, &modules) {
            client.info(format!("mg: cache store failed for {}: {e}", sub.name));
        }
    }
}

/// Directory where git keeps this worktree's submodule git dirs.
fn modules_root(dir: &Path) -> Option<PathBuf> {
    let out = git::capture(&["rev-parse", "--absolute-git-dir"], Some(dir)).ok()?;
    Some(PathBuf::from(out.trim()).join("modules"))
}

struct Submodule {
    name: String,
    url: String,
    sha: Option<String>,
}

impl Submodule {
    fn discover(dir: &Path) -> Vec<Self> {
        let Ok(out) = git::capture(
            &[
                "config",
                "-f",
                ".gitmodules",
                "--get-regexp",
                r"^submodule\.",
            ],
            Some(dir),
        ) else {
            return Vec::new();
        };
        let mut paths = Vec::new();
        let mut urls = HashMap::new();
        for line in out.lines() {
            let Some((key, value)) = line.split_once(' ') else {
                continue;
            };
            let Some(key) = key.strip_prefix("submodule.") else {
                continue;
            };
            if let Some(name) = key.strip_suffix(".path") {
                paths.push((name.to_string(), value.to_string()));
            } else if let Some(name) = key.strip_suffix(".url") {
                urls.insert(name.to_string(), value.to_string());
            }
        }
        let shas = Self::gitlinks(dir, paths.iter().map(|(_, p)| p.as_str()));
        paths
            .into_iter()
            .filter_map(|(name, path)| {
                Some(Self {
                    url: urls.get(&name)?.clone(),
                    sha: shas.get(&path).cloned(),
                    name,
                })
            })
            .collect()
    }

    /// The commits the superproject pins the given submodule paths to.
    fn gitlinks<'a>(dir: &Path, paths: impl Iterator<Item = &'a str>) -> HashMap<String, String> {
        let mut args = vec!["ls-tree", "-z", "HEAD", "--"];
        args.extend(paths);
        let Ok(out) = git::capture(&args, Some(dir)) else {
            return HashMap::new();
        };
        out.split('\0')
            .filter_map(|entry| {
                let (meta, path) = entry.split_once('\t')?;
                let mut fields = meta.split(' ');
                match (fields.next()?, fields.next()?, fields.next()?) {
                    ("160000", "commit", sha) => Some((path.to_string(), sha.to_string())),
                    _ => None,
                }
            })
            .collect()
    }

    fn git_dir(&self, modules: &Path) -> PathBuf {
        modules.join(&self.name)
    }

    /// Restore this submodule's git dir from the cache, if a matching
    /// version exists.
    fn restore_from(&self, client: &Marcgit, cache: &Cache, modules: &Path) -> Result<()> {
        let Some(sha) = &self.sha else {
            return Ok(());
        };
        let entry = cache.entry(&self.url, sha);
        if !entry.is_dir() {
            return Ok(());
        }
        let dest = self.git_dir(modules);
        if dest.exists() {
            return Ok(());
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        copy_git_dir(&entry, &dest)?;
        Cache::touch(&entry);
        client.info(format!("📦 {} {} from cache", self.name, &sha[..8]));
        Ok(())
    }

    /// Save this submodule's git dir under its pinned commit.
    fn store_into(&self, cache: &Cache, modules: &Path) -> Result<()> {
        let Some(sha) = &self.sha else {
            return Ok(());
        };
        let module = self.git_dir(modules);
        if !module.is_dir() {
            return Ok(());
        }
        cache.insert(&self.url, sha, &module)
    }
}

/// Store of submodule git dirs under `~/.mg/cache/submodules`, keyed by repo
/// url and commit sha, keeping the MAX_VERSIONS most recently used per repo.
struct Cache {
    root: PathBuf,
}

impl Cache {
    fn open() -> Option<Self> {
        let home = std::env::var_os("HOME")?;
        Some(Self {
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
        let trimmed = url.trim_end_matches(".git");
        let start = trimmed.char_indices().rev().nth(39).map_or(0, |(i, _)| i);
        let slug: String = trimmed[start..]
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let mut hasher = DefaultHasher::new();
        url.hash(&mut hasher);
        format!("{}-{:016x}", slug.trim_matches('-'), hasher.finish())
    }

    fn insert(&self, url: &str, sha: &str, git_dir: &Path) -> Result<()> {
        let repo_dir = self.repo_dir(url);
        let entry = repo_dir.join(sha);
        if entry.exists() {
            Self::touch(&entry);
            return Ok(());
        }
        std::fs::create_dir_all(&repo_dir)?;
        let tmp = repo_dir.join(format!(".tmp-{sha}"));
        if tmp.exists() {
            std::fs::remove_dir_all(&tmp)?;
        }
        copy_git_dir(git_dir, &tmp)?;
        detach_worktree(&tmp);
        if std::fs::rename(&tmp, &entry).is_err() {
            let _ = std::fs::remove_dir_all(&tmp);
        }
        Self::touch(&entry);
        Self::evict(&repo_dir);
        Ok(())
    }

    fn evict(repo_dir: &Path) {
        let Ok(entries) = std::fs::read_dir(repo_dir) else {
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
    let config = path_str(&git_dir.join("config"));
    git::ok(
        &["config", "--file", &config, "--unset", "core.worktree"],
        None,
    );
}

/// Copy a git directory, hard-linking immutable objects when possible.
fn copy_git_dir(source: &Path, destination: &Path) -> Result<()> {
    copy_tree(source, destination, false)
}

fn copy_tree(source: &Path, destination: &Path, link: bool) -> Result<()> {
    std::fs::create_dir_all(destination)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_tree(&from, &to, link || entry.file_name() == "objects")?;
        } else if ty.is_symlink() {
            std::os::unix::fs::symlink(std::fs::read_link(&from)?, &to)?;
        } else if link {
            std::fs::hard_link(&from, &to).or_else(|_| std::fs::copy(&from, &to).map(|_| ()))?;
        } else {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}
