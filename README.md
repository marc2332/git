[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE.md)

# marcgit

A fancy git worktree manager. You call it as `mg` through a shell wrapper.

Projects live at `<project>/tree`, and every other worktree (PRs, feature branches) lives as a sibling folder next to `tree`:

```
myproject/
├── tree/              # main worktree
├── feat-login/        # mg work feat/login
└── fix-typo/          # mg pr 42 (branch: fix/typo)
```

## Install

```sh
cargo install --git https://github.com/marc2332/git
```

Then wire the `mg` shell function into your rc:

```sh
# bash
eval "$(marcgit init bash)"

# zsh
eval "$(marcgit init zsh)"

# fish
marcgit init fish | source

# nushell — add to config.nu
marcgit init nushell | save -f ~/.config/nushell/marcgit.nu
# then: source ~/.config/nushell/marcgit.nu
```

The binary prints target paths on stdout; the wrapper captures them and `cd`s the shell. That's the only way a CLI can move your shell — same trick `zoxide`, `direnv`, and friends use.

**`mg pr` requires `gh`** (GitHub CLI) to look up the PR's branch name.

## Commands

| Command                          | What it does                                                                   |
| -------------------------------- | ------------------------------------------------------------------------------ |
| `mg new <name>` / `mg n`         | Create `./<name>/tree` and `git init` it. Jump in.                             |
| `mg clone <url> <name>` / `mg c` | Clone a repo into `./<name>/tree`. Jump in.                                    |
| `mg work <branch>` / `mg w`      | Create (or jump to) a sibling worktree for `<branch>`. Creates branch if new.  |
| `mg pr <number>` / `mg p`        | Fetch the PR via `gh`, create a worktree named after its head branch, jump in. |
| `mg tree` / `mg t`               | Jump to the project's `tree` from any sibling worktree.                        |
| `mg list` / `mg l`               | Print `git worktree list` for the current project.                             |
| `mg remove <branch>` / `mg r`    | Remove the worktree and delete its branch. Jump back to `tree`.                |
| `mg init <shell>`                | Print the shell wrapper for `bash` / `zsh` / `fish` / `nushell`.               |

### Examples

```sh
mg new myproject                              # → ./myproject/tree
mg clone https://github.com/user/repo.git foo # → ./foo/tree
mg work feat/login                            # → ./myproject/feat-login (branch feat/login)
mg pr 42                                      # → ./myproject/fix-typo (PR #42's head branch)
mg tree                                       # → ./myproject/tree
mg remove feat/login                          # removes worktree + branch
```

### Notes

- Slashes in a branch name become dashes in the folder — `feat/login` → `feat-login`. No nested subfolders.
- `mg work` and `mg pr` are idempotent: if the worktree already exists, they just jump.
- `mg pr` requires `gh` (GitHub CLI) to look up the PR's head branch name.

## How it finds the project

Every command other than `new`, `clone`, and `init` needs to know which project you're in. It runs `git worktree list --porcelain` and picks the worktree whose folder is literally named `tree`. That's the anchor — so don't rename it.

## License

[MIT](./LICENSE.md) © Marc Espín Sanz
