# marcgit

A fancy git worktree manager. You call it as `mc` through a shell wrapper.

Projects live at `<project>/tree`, and every other worktree (PRs, feature branches) lives as a sibling folder next to `tree`:

```
myproject/
├── tree/              # main worktree
├── feat-login/        # mc work feat/login
└── fix-typo/          # mc pr 42 (branch: fix/typo)
```

## Install

```sh
cargo install --path .
```

Then wire the `mc` shell function into your rc:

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

**`mc pr` requires `gh`** (GitHub CLI) to look up the PR's branch name.

## Commands

Every command has a short alias in parentheses.

### `mc new <name>` (`mc n`)

Creates `./<name>/tree` and `git init`s it. Jumps you into `tree`.

```sh
mc new myproject
# → ./myproject/tree, main branch, empty repo
```

### `mc clone <url> <name>` (`mc c`)

Like `new` but clones a remote into `./<name>/tree`. Jumps in.

```sh
mc clone git@github.com:user/repo.git myproject
# → ./myproject/tree with the cloned repo
```

### `mc work <branch>` (`mc w`)

Creates a sibling worktree for a branch. If the branch doesn't exist, it's created. If the worktree already exists, just jumps there.

```sh
mc work feat/login
# → ./myproject/feat-login (branch feat/login)
```

Slashes in the branch name become dashes in the folder name — no nested subfolders.

### `mc pr <number>` (`mc p`)

Fetches a PR from `origin` via `gh pr view`, creates a worktree named after the PR's head branch, and jumps in. Re-running after the worktree exists just jumps.

```sh
mc pr 42
# → ./myproject/fix-typo (fetched pull/42/head into local branch fix/typo)
```

### `mc tree` (`mc t`)

Jumps to the project's `tree` worktree from anywhere inside the project (works from any sibling worktree).

```sh
mc tree
# → ./myproject/tree
```

### `mc list` (`mc l`)

Prints `git worktree list` for the current project. No `cd`.

### `mc remove <branch>` (`mc r`)

Removes the worktree and deletes its local branch. Jumps back to `tree`.

```sh
mc remove feat/login
# removes ./myproject/feat-login and branch feat/login
```

### `mc init <shell>`

Prints the shell wrapper code. One of `bash`, `zsh`, `fish`, `nushell`. You normally invoke this once via `eval`/`source` in your rc — see [Install](#install).

## How it finds the project

Every command other than `new`, `clone`, and `init` needs to know which project you're in. It runs `git worktree list --porcelain` and picks the worktree whose folder is literally named `tree`. That's the anchor — so don't rename it.
