use crate::util::Result;
use clap::ValueEnum;

#[derive(Copy, Clone, ValueEnum)]
pub enum Shell {
    Bash,
    Zsh,
    Fish,
    Nushell,
}

pub fn run(shell: Shell) -> Result<()> {
    let src = match shell {
        Shell::Bash | Shell::Zsh => include_str!("../shells/bash.sh"),
        Shell::Fish => include_str!("../shells/fish.fish"),
        Shell::Nushell => include_str!("../shells/nushell.nu"),
    };
    print!("{src}");
    Ok(())
}
