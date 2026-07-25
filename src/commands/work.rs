use crate::git;
use crate::util::{Result, emit_cd_unless_still, path_str, sanitize};

pub fn run(name: &str, still: bool) -> Result<()> {
    let (trunk, parent) = git::project_parent()?;
    let dir = parent.join(sanitize(name));
    if dir.exists() {
        emit_cd_unless_still(&dir, still);
        return Ok(());
    }
    let branch_ref = format!("refs/heads/{name}");
    let branch_exists = git::ok(
        &["show-ref", "--verify", "--quiet", &branch_ref],
        Some(&trunk),
    );
    if branch_exists {
        git::live(&["worktree", "add", &path_str(&dir), name], Some(&trunk))?;
    } else {
        git::live(
            &["worktree", "add", "-b", name, &path_str(&dir)],
            Some(&trunk),
        )?;
    }
    super::finalize_worktree(&dir, still)
}
