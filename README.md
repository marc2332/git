[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE.md)

# 🚧 marcgit

A fancy git worktree manager with a Rust library API. You call the CLI as `mg` through a shell wrapper.

Projects live at `<project>/trunk`, and every other worktree (PRs, feature branches) lives as a sibling folder next to `trunk`:

```
myproject/
├── trunk/             # main worktree
├── feat-login/        # mg work feat/login
└── fix-typo/          # mg pr 42 (branch: fix/typo)
```

## Features

- [x] Submodules cache
- [x] Automatic submodules pulling on worktree creation
- [x] Seamless integration with GitHub PRs
- [x] Easy worktree pruning
- [x] Custom hook on worktree creation

## Install

```sh
cargo install --git https://github.com/marc2332/git
```

Then wire the `mg` shell function:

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

**`mg pr` requires `gh`** (GitHub CLI) to look up the PR's source repository and branch. It reuses a matching remote or adds one for the source repository, including forks. With Git's default push settings and permission to write to the source branch, `git push` updates the PR. Running `mg pr` again refreshes the remote-tracking ref without resetting local commits.

## Rust library

Use the library without Clap or the CLI target:

```toml
[dependencies]
marcgit = { git = "https://github.com/marc2332/git", default-features = false }
```

```rust,no_run
use marcgit::{Marcgit, Result};

fn main() -> Result<()> {
    let client = Marcgit::open("/projects/myproject/trunk")?;
    let destination = client.work("feature/terminal", true)?;
    let worktrees = client.list()?;
    let preview = client.prune(30, true, false, false)?;
    Ok(())
}
```

## Commands

| Command                          | What it does                                                                   |
| -------------------------------- | ------------------------------------------------------------------------------ |
| `mg new <name>` / `mg n`         | Create `./<name>/trunk` and `git init` it. Jump in.                            |
| `mg clone <url> <name>` / `mg c` | Clone a repo into `./<name>/trunk`. Jump in.                                   |
| `mg work <branch>` / `mg w`      | Create (or jump to) a sibling worktree for `<branch>`. Creates branch if new. `-s` / `--still` to set it up without jumping in. |
| `mg fetch <branch>`              | Fetch a branch from `origin` and create a tracking worktree. `-s` / `--still` to stay put. |
| `mg pr <number>` / `mg p`        | Fetch and track the PR's source branch in a worktree. `-s` / `--still` to set it up without jumping in. |
| `mg trunk` / `mg t`              | Jump to the project's `trunk` from any sibling worktree.                       |
| `mg list` / `mg l`               | Print `git worktree list` for the current project.                             |
| `mg archive <branch>` / `mg a`   | Remove a worktree, keeping its branch. Jump back to `trunk`. `--force` discards uncommitted changes, including inside submodules. `--remove` also deletes the branch. |
| `mg prune <days>`                | Remove sibling worktrees whose last commit is older than `<days>` days. Asks for confirmation. Dirty candidates block removal unless `--force` is passed. Locked worktrees and branches with stashes remain protected. Keeps branches unless `--remove` is passed. `-n` / `--dry-run` to preview. |
| `mg init <shell>`                | Print the shell wrapper for `bash` / `zsh` / `fish` / `nushell`.               |
| `mg config init`                 | Write a default `marcgit.toml` at the project root. Print its path.            |
| `mg config path`                 | Print the path of the `marcgit.toml` reachable from the current directory.    |

### Examples

```sh
mg new myproject                              # → ./myproject/trunk
mg clone https://github.com/user/repo.git foo # → ./foo/trunk
mg work feat/login                            # → ./myproject/feat-login (branch feat/login)
mg fetch branch-x                             # fetch origin/branch-x into ./myproject/branch-x
mg pr 42                                      # → ./myproject/fix-typo (PR #42's head branch)
mg pr 42 --still                              # same, but stay in the current directory
mg trunk                                      # → ./myproject/trunk
mg archive feat/login                         # removes clean worktree, keeps branch
mg work feat/login                            # recreates the worktree from the kept branch
mg archive feat/login --remove                # removes worktree and deletes branch
mg archive feat/login --force                 # discards changes, keeps branch
mg prune 30                                   # prune worktrees idle ≥ 30 days (asks first)
mg prune 30 -n                                # dry-run: just list what would be pruned
mg prune 30 --remove                          # also delete branches of pruned worktrees
mg prune 30 --force                           # allow discarding uncommitted changes
```

## Config

Optional `marcgit.toml` at the project root (next to `trunk/`). `mg config init` writes the default:

```toml
init-submodules = true         # pull submodules on `mg work` (default: true)
cache-submodules = true        # reuse submodule clones from ~/.mg/cache/submodules (default: true)
# create-hook = "npm install"  # shell command run inside a newly created worktree
```

## License

[MIT](./LICENSE.md) © Marc Espín Sanz
