use crate::git;
use crate::util::{Result, emit_cd_unless_still, info, path_str, sanitize};

pub fn run(branch: &str, still: bool) -> Result<()> {
    let (trunk, parent) = git::project_parent()?;
    let branch_ref = format!("refs/heads/{branch}");
    if branch.starts_with('-') || !git::ok(&["check-ref-format", &branch_ref], Some(&trunk)) {
        return Err(format!("invalid branch name: {branch}").into());
    }

    let directory = parent.join(sanitize(branch));
    if directory.exists() {
        let canonical_directory = std::fs::canonicalize(&directory)?;
        let listing = git::capture(&["worktree", "list", "--porcelain"], Some(&trunk))?;
        let expected_branch = format!("branch {branch_ref}");
        let matching_worktree = listing.split("\n\n").any(|block| {
            let matches_path = block.lines().any(|line| {
                line.strip_prefix("worktree ")
                    .and_then(|path| std::fs::canonicalize(path).ok())
                    .is_some_and(|path| path == canonical_directory)
            });
            matches_path && block.lines().any(|line| line == expected_branch)
        });
        if !matching_worktree {
            return Err(format!("{} is not a worktree for {branch}", directory.display()).into());
        }
        emit_cd_unless_still(&directory, still);
        return Ok(());
    }

    info(format!("🌱 fetching branch {branch} from origin"));
    let remote_ref = format!("refs/remotes/origin/{branch}");
    let refspec = format!("+{branch_ref}:{remote_ref}");
    git::live(&["fetch", "origin", &refspec], Some(&trunk))?;

    if git::ok(
        &["show-ref", "--verify", "--quiet", &branch_ref],
        Some(&trunk),
    ) {
        git::live(
            &["worktree", "add", &path_str(&directory), branch],
            Some(&trunk),
        )?;
    } else {
        git::live(
            &[
                "worktree",
                "add",
                "--track",
                "-b",
                branch,
                &path_str(&directory),
                &remote_ref,
            ],
            Some(&trunk),
        )?;
    }

    crate::commands::finalize_worktree(&directory, still)
}
