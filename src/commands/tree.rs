use crate::git;
use crate::util::{Result, emit_cd};

pub fn run() -> Result<()> {
    let tree = git::find_tree()?;
    emit_cd(&tree);
    Ok(())
}
