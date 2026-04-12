use crate::git;
use crate::util::{Result, emit_cd, info, path_str};
use std::path::PathBuf;

pub fn run(url: &str, project: &str) -> Result<()> {
    let root = PathBuf::from(project);
    let trunk = root.join("trunk");
    if trunk.exists() {
        return Err(format!("{} already exists", trunk.display()).into());
    }
    std::fs::create_dir_all(&root)?;
    git::live(&["clone", url, &path_str(&trunk)], None)?;
    info(format!("🌳 cloned into {}", trunk.display()));
    emit_cd(&trunk);
    Ok(())
}
