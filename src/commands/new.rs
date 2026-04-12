use crate::git;
use crate::util::{Result, emit_cd, info};
use std::path::PathBuf;

pub fn run(project: &str) -> Result<()> {
    let root = PathBuf::from(project);
    let trunk = root.join("trunk");
    if trunk.exists() {
        return Err(format!("{} already exists", trunk.display()).into());
    }
    std::fs::create_dir_all(&trunk)?;
    if git::live(&["init", "-b", "main"], Some(&trunk)).is_err() {
        git::live(&["init"], Some(&trunk))?;
    }
    info(format!("🌳 created project at {}", trunk.display()));
    emit_cd(&trunk);
    Ok(())
}
