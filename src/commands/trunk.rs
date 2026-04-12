use crate::git;
use crate::util::{Result, emit_cd};

pub fn run() -> Result<()> {
    let trunk = git::find_trunk()?;
    emit_cd(&trunk);
    Ok(())
}
