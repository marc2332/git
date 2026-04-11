use crate::git;
use crate::util::Result;

pub fn run() -> Result<()> {
    let out = git::capture(&["worktree", "list"], None)?;
    print!("{out}");
    Ok(())
}
