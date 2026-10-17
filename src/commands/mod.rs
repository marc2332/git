pub mod clone;
pub mod config;
pub mod fetch;
pub mod init;
pub mod list;
pub mod new;
pub mod pr;
pub mod prune;
pub mod remove;
pub mod trunk;
pub mod work;

use crate::util::{Result, emit_cd_unless_still, info};
use crate::{git, submodule_cache};
use std::path::Path;

/// Shared tail of worktree creation: submodules, create-hook, cd emission.
fn finalize_worktree(dir: &Path, still: bool) -> Result<()> {
    let cfg = crate::config::load()?;
    if cfg.init_submodules {
        if cfg.cache_submodules {
            submodule_cache::init_submodules(dir);
        } else {
            git::init_submodules(dir);
        }
    }
    if let Some(hook) = &cfg.create_hook {
        run_create_hook(hook, dir);
    }
    emit_cd_unless_still(dir, still);
    Ok(())
}

/// Run the `create-hook` command inside a freshly created worktree.
fn run_create_hook(cmd: &str, dir: &Path) {
    info(format!("🪝 {cmd}"));
    // stdout is reserved for the cd path; hook output goes to stderr
    let status = std::process::Command::new("sh")
        .args(["-c", &format!("exec 1>&2\n{cmd}")])
        .current_dir(dir)
        .status();
    match status {
        Ok(s) if s.success() => {}
        Ok(_) => info("mg: create-hook failed"),
        Err(e) => info(format!("mg: create-hook failed: {e}")),
    }
}
