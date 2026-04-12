use crate::git;
use crate::util::{Result, emit_cd, info, path_str, sanitize};

pub fn run(name: &str) -> Result<()> {
    let (trunk, parent) = git::project_parent()?;
    let dir = parent.join(sanitize(name));
    git::live(&["worktree", "remove", "-f", &path_str(&dir)], Some(&trunk))?;
    let _ = git::live(&["branch", "-D", name], Some(&trunk));
    info(format!("🧹 removed worktree {name}"));
    emit_cd(&trunk);
    Ok(())
}
