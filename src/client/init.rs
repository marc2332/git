use crate::Marcgit;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Shell {
    Bash,
    Zsh,
    Fish,
    Nushell,
}

impl Marcgit {
    /// Return the shell wrapper source without printing or installing it.
    pub fn init(&self, shell: Shell) -> &'static str {
        match shell {
            Shell::Bash | Shell::Zsh => include_str!("shells/bash.sh"),
            Shell::Fish => include_str!("shells/fish.fish"),
            Shell::Nushell => include_str!("shells/nushell.nu"),
        }
    }
}
