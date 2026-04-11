use crate::git;
use crate::util::{Result, emit_cd, info};
use std::path::PathBuf;

pub fn run(project: &str) -> Result<()> {
    let root = PathBuf::from(project);
    let tree = root.join("tree");
    if tree.exists() {
        return Err(format!("{} already exists", tree.display()).into());
    }
    std::fs::create_dir_all(&tree)?;
    if git::live(&["init", "-b", "main"], Some(&tree)).is_err() {
        git::live(&["init"], Some(&tree))?;
    }
    info(format!("🌳 created project at {}", tree.display()));
    emit_cd(&tree);
    Ok(())
}
