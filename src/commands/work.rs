use crate::config;
use crate::git;
use crate::submodule_cache;
use crate::util::{Result, emit_cd, path_str, sanitize};

pub fn run(name: &str) -> Result<()> {
    let (trunk, parent) = git::project_parent()?;
    let dir = parent.join(sanitize(name));
    if dir.exists() {
        emit_cd(&dir);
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
    let cfg = config::load()?;
    if cfg.init_submodules {
        submodule_cache::init_submodules(&dir, cfg.cache_submodules);
    }
    emit_cd(&dir);
    Ok(())
}
