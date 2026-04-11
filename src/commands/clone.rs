use crate::git;
use crate::util::{Result, emit_cd, info, path_str};
use std::path::PathBuf;

pub fn run(url: &str, project: &str) -> Result<()> {
    let root = PathBuf::from(project);
    let tree = root.join("tree");
    if tree.exists() {
        return Err(format!("{} already exists", tree.display()).into());
    }
    std::fs::create_dir_all(&root)?;
    git::live(&["clone", url, &path_str(&tree)], None)?;
    info(format!("🌳 cloned into {}", tree.display()));
    emit_cd(&tree);
    Ok(())
}
