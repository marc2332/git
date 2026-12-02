use crate::client::git;
use crate::client::util::{Result, path_str, sanitize};
use crate::{Marcgit, Navigation};
use gix::url::{self, Scheme};
use std::path::Path;
use std::process::Command;

impl Marcgit {
    /// Fetch and track the PR's source branch without resetting an existing local branch.
    pub fn pr(&self, num: u32, still: bool) -> Result<Navigation> {
        let (trunk, parent) = git::project_parent(self.directory())?;
        let source = PrSource::lookup(num, &trunk)?;
        let branch = &source.branch;
        let branch_ref = format!("refs/heads/{branch}");
        if branch.starts_with('-') || !git::ok(&["check-ref-format", &branch_ref], Some(&trunk)) {
            return Err(format!("invalid PR branch name: {branch}").into());
        }
        let directory = parent.join(sanitize(branch));
        let existing = self.existing_worktree(&directory, branch, still)?;
        let branch_exists = git::branch_exists(&trunk, branch)?;
        let upstream = git::capture(
            &[
                "for-each-ref",
                "--format=%(upstream:remotename)%09%(upstream:remoteref)",
                &branch_ref,
            ],
            Some(&trunk),
        )?;
        let (upstream_remote, upstream_ref) = upstream
            .trim_end_matches('\n')
            .split_once('\t')
            .unwrap_or_default();
        let remote = if upstream_remote.is_empty() {
            source.find_or_add_remote(&trunk)?
        } else if upstream_ref == branch_ref && source.matches_remote(upstream_remote, &trunk) {
            upstream_remote.to_owned()
        } else {
            return Err(format!("local branch {branch} already tracks a different source: {upstream_remote}:{upstream_ref}").into());
        };

        self.info(format!("🌱 fetching PR #{num} ({remote}/{branch})"));
        let remote_ref = format!("refs/remotes/{remote}/{branch}");
        let refspec = format!("+{branch_ref}:{remote_ref}");
        git::live(
            &["fetch", "--no-tags", "--", &remote, &refspec],
            Some(&trunk),
        )?;
        if existing.is_none() {
            let directory = path_str(&directory);
            let arguments = if branch_exists {
                vec!["worktree", "add", "--", &directory, branch]
            } else {
                vec![
                    "worktree",
                    "add",
                    "--no-track",
                    "-b",
                    branch,
                    "--",
                    &directory,
                    &remote_ref,
                ]
            };
            git::live(&arguments, Some(&trunk))?;
        }
        git::live(
            &["branch", "--set-upstream-to", &remote_ref, "--", branch],
            Some(&trunk),
        )?;
        git::live(
            &[
                "config",
                "--local",
                &format!("branch.{branch}.pushRemote"),
                &remote,
            ],
            Some(&trunk),
        )?;
        match existing {
            Some(navigation) => Ok(navigation),
            None => self.finalize_worktree(&directory, still),
        }
    }
}

struct PrSource {
    branch: String,
    host: String,
    repository: String,
}

impl PrSource {
    fn lookup(num: u32, directory: &Path) -> Result<Self> {
        let output = Command::new("gh")
            .args([
                "pr", "view", &num.to_string(), "--json",
                "headRefName,headRepository,headRepositoryOwner,url", "--jq",
                r#"[.headRefName, (.url | split("/")[2]), .headRepositoryOwner.login, .headRepository.name] | @tsv"#,
            ])
            .current_dir(directory)
            .output()
            .map_err(|error| format!("failed to run gh: {error}, is the GitHub CLI installed?"))?;
        if !output.status.success() {
            return Err(format!(
                "gh pr view {num} failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )
            .into());
        }
        let result = String::from_utf8(output.stdout)?;
        let fields: Vec<_> = result.trim_end_matches(['\r', '\n']).split('\t').collect();
        match fields.as_slice() {
            [branch, host, owner, name] if fields.iter().all(|field| !field.is_empty()) => {
                Ok(Self {
                    branch: (*branch).to_owned(),
                    host: (*host).to_owned(),
                    repository: format!("{owner}/{name}"),
                })
            }
            _ => Err(format!("PR #{num} has no available source repository or branch").into()),
        }
    }

    fn matches_remote(&self, remote: &str, directory: &Path) -> bool {
        let matches_url = |value: &str| {
            let Ok(parsed) = url::parse(value) else {
                return false;
            };
            matches!(parsed.scheme, Scheme::Https | Scheme::Ssh)
                && parsed
                    .host()
                    .is_some_and(|host| host.eq_ignore_ascii_case(&self.host))
                && std::str::from_utf8(parsed.path.as_ref()).is_ok_and(|path| {
                    let path = path.trim_matches('/');
                    path.strip_suffix(".git")
                        .unwrap_or(path)
                        .eq_ignore_ascii_case(&self.repository)
                })
        };
        let fetch_url = git::capture(&["remote", "get-url", "--", remote], Some(directory));
        let push_urls = || {
            git::capture(
                &["remote", "get-url", "--push", "--all", "--", remote],
                Some(directory),
            )
        };
        fetch_url.is_ok_and(|value| matches_url(value.trim_end()))
            && push_urls().is_ok_and(|value| {
                let mut urls = value.lines();
                urls.next().is_some_and(matches_url) && urls.all(matches_url)
            })
    }

    fn find_or_add_remote(&self, directory: &Path) -> Result<String> {
        let remotes = git::capture(&["remote"], Some(directory))?;
        if let Some(remote) = remotes
            .lines()
            .find(|remote| self.matches_remote(remote, directory))
        {
            return Ok(remote.to_owned());
        }
        let base = format!("github/{}", self.repository);
        let mut remote = base.clone();
        let mut suffix = 2;
        while remotes.lines().any(|name| name == remote) {
            remote = format!("{base}-{suffix}");
            suffix += 1;
        }
        let use_ssh = git::capture(&["remote", "get-url", "origin"], Some(directory))
            .ok()
            .and_then(|value| url::parse(value.trim_end()).ok())
            .is_some_and(|url| url.scheme == Scheme::Ssh);
        let clone_url = if use_ssh {
            format!("git@{}:{}.git", self.host, self.repository)
        } else {
            format!("https://{}/{}.git", self.host, self.repository)
        };
        git::live(
            &["remote", "add", "--", &remote, &clone_url],
            Some(directory),
        )?;
        Ok(remote)
    }
}
