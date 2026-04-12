use crate::config::{self, DEFAULT_CONTENTS, FILE_NAME};
use crate::git;
use crate::util::Result;
use clap::Subcommand;

#[derive(Subcommand)]
pub enum ConfigCmd {
    /// Write a default marcgit.toml at the project root and print its path
    Init,
    /// Print the path of the marcgit.toml reachable from the current directory
    Path,
}

pub fn run(cmd: ConfigCmd) -> Result<()> {
    match cmd {
        ConfigCmd::Init => init(),
        ConfigCmd::Path => path(),
    }
}

fn init() -> Result<()> {
    let (_trunk, parent) = git::project_parent()?;
    let target = parent.join(FILE_NAME);
    if target.exists() {
        return Err(format!("{} already exists", target.display()).into());
    }
    std::fs::write(&target, DEFAULT_CONTENTS)?;
    println!("{}", target.display());
    Ok(())
}

fn path() -> Result<()> {
    let found = config::find_from_cwd()?;
    println!("{}", found.display());
    Ok(())
}
