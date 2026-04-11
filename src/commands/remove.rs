use crate::git;
use crate::util::{Result, emit_cd, info, path_str, sanitize};

pub fn run(name: &str) -> Result<()> {
    let (tree, parent) = git::project_parent()?;
    let dir = parent.join(sanitize(name));
    git::live(&["worktree", "remove", "-f", &path_str(&dir)], Some(&tree))?;
    let _ = git::live(&["branch", "-D", name], Some(&tree));
    info(format!("🧹 removed worktree {name}"));
    emit_cd(&tree);
    Ok(())
}
