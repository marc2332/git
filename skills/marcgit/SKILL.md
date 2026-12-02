---
name: marcgit
description: Use when the user wants to manage git worktrees with marcgit (a.k.a. `mg`) — creating a worktree for a feature/branch/PR, switching to trunk, listing or pruning worktrees, or moving in-progress edits into a fresh worktree. Triggers on phrases like "marcgit", "mg work", "create a worktree", "make a worktree for this feature", "spin up a branch worktree", "checkout PR N as a worktree", "prune old worktrees".
---

# marcgit (`mg`)

`marcgit` is a git worktree manager. Each project is laid out as a `trunk/`
directory (the main worktree) plus **sibling** folders next to it, one per
branch / PR:

```
myproject/
├── trunk/        # main worktree — the anchor, never rename it
├── feat-login/   # mg work feat/login
└── fix-typo/     # mg pr 42  (PR head branch fix/typo)
```

A branch name's slashes become dashes in the folder name: `feat/login` →
`feat-login`. No nested subfolders are created.

## CRITICAL: call the binary directly, not `mg`

`mg` is a **shell function** users install into their interactive shell
(`eval "$(marcgit init bash)"`). It will **not** exist in the non-interactive
shell you run Bash commands in. **Always invoke the real binary `marcgit`**, and
handle the printed path yourself.

How output works:
- **Navigating** commands (`work`, `fetch`, `pr`, `new`, `clone`, `trunk`) print the
  **target directory to stdout** (the `mg` wrapper would `cd` there). Capture
  stdout to learn where the worktree is.
- Everything else (status/info, `🌱`/`🧹` messages) goes to **stderr**.

So instead of relying on `cd`, capture the path and act on it explicitly:

```bash
dir="$(marcgit work feat/login)"   # stdout = new/existing worktree path
git -C "$dir" status               # operate without changing your own cwd
```

If `marcgit` is not on PATH, tell the user to install it
(`cargo install --git https://github.com/marc2332/git`); do not silently fall
back to raw `git worktree` unless they ask.

## Command reference

| Command | Alias | Effect | stdout |
| --- | --- | --- | --- |
| `marcgit new <project>` | `n` | Create `<project>/trunk` and `git init -b main` it. | trunk path |
| `marcgit clone <url> <project>` | `c` | Clone `<url>` into `<project>/trunk`. | trunk path |
| `marcgit work <branch>` | `w` | Create (or jump to) a sibling worktree for `<branch>`; creates the branch off trunk's HEAD if it doesn't exist. Idempotent. | worktree path |
| `marcgit fetch <branch>` | none | Fetch from `origin` and create a tracking worktree. Reuse an existing local branch without resetting it, or jump to an existing worktree without fetching. | worktree path |
| `marcgit pr <number>` | `p` | Use `gh` to resolve the PR's source repository and branch, then fetch and track that branch in a worktree. Needs `gh`. | worktree path |
| `marcgit trunk` | `t` | Resolve the project's `trunk` path. | trunk path |
| `marcgit list` | `l` | `git worktree list` for the current project. | listing |
| `marcgit archive <branch> [--force] [--remove]` | `a` | Remove a worktree and point back at trunk. `--force` discards uncommitted changes, including inside submodules. Keep its branch unless `--remove` is passed. | trunk path |
| `marcgit prune <days> [-n\|--dry-run] [--remove] [--force]` | none | Remove sibling worktrees whose last commit is older than `<days>` days. **Prompts `[y/N]` on stdin**. Dirty candidates block removal unless `--force` is passed. Locked worktrees and branches with stashes remain protected. Keep branches unless `--remove` is passed. `-n` previews only. | none |
| `marcgit init <bash\|zsh\|fish\|nushell>` | — | Print the shell wrapper code. | wrapper |
| `marcgit config init` | — | Write a default `marcgit.toml` at the project root. | config path |
| `marcgit config path` | — | Print the `marcgit.toml` reachable from cwd. | config path |

Notes:
- Every command except `new`, `clone`, and `init` must run **inside a project**
  (any worktree of it). marcgit finds the project by locating the worktree
  literally named `trunk`. If it errors with "no `trunk` worktree found", you're
  not in a marcgit project — use `marcgit new`/`clone` first, or `cd` into one.
- `work` returns an existing worktree's path unchanged. `pr` fetches the source branch and sets its upstream without resetting local commits. It adds a remote when needed, including for forks, so plain `git push` works with default Git settings and push permission.
- `work`, `fetch`, and `pr` accept `-s` / `--still`, which moves the worktree path to stderr so
  the user's `mg` wrapper doesn't `cd`. Don't pass it yourself — you need the
  path on stdout. Mention it when the user wants a worktree set up without
  leaving their current directory.
- `prune` blocks on a `y/N` confirmation prompt. When running it
  non-interactively, **always do a `--dry-run` first**, show the user what would
  be pruned, and only then run the real prune (piping `yes` only with explicit
  user approval). Never auto-confirm destructive prunes.
- `config init`: `init-submodules = true` (default) makes `work`/`pr` run
  `git submodule update --init --recursive` when a `.gitmodules` exists.

## Workflow: "create a worktree for this feature and copy my changes into it"

This is the headline use case. The user is working in one worktree (often
`trunk`), has in-progress edits, and wants a clean feature worktree that
contains those same edits. **Literally copy the file edits across.**

1. **Identify the source worktree** — your current location, or the path the
   user names. Capture its absolute path:
   ```bash
   src="$(git rev-parse --show-toplevel)"
   ```
2. **Pick the branch name** from what the user said (e.g. "login feature" →
   `feat/login`). Confirm the name if it's ambiguous.
3. **Create the worktree** and capture its path:
   ```bash
   dst="$(marcgit work feat/login)"
   ```
4. **Copy the edits** from `src` into `dst`. Cover both tracked and untracked:
   ```bash
   # tracked, staged + unstaged modifications → as a patch
   git -C "$src" diff HEAD > /tmp/mg-feature.patch
   if [ -s /tmp/mg-feature.patch ]; then
       git -C "$dst" apply /tmp/mg-feature.patch
   fi
   # untracked files → copy verbatim, preserving relative paths
   git -C "$src" ls-files --others --exclude-standard -z |
       while IFS= read -r -d '' f; do
           mkdir -p "$dst/$(dirname "$f")"
           cp -p "$src/$f" "$dst/$f"
       done
   ```
   If `git apply` fails (e.g. the worktree branched from a different base), fall
   back to a 3-way apply: `git -C "$dst" apply --3way /tmp/mg-feature.patch`, and
   if that still conflicts, tell the user which files conflicted instead of
   guessing.
5. **Verify** the copy landed and report the destination:
   ```bash
   git -C "$dst" status --short
   ```
   Tell the user the new worktree path (`$dst`) and what was copied.

**Decide tracked-vs-everything by intent:** `git diff HEAD` carries every change
relative to the last commit (staged + unstaged). If the user only wants specific
files, scope the patch with pathspecs: `git -C "$src" diff HEAD -- path/a path/b`.

**Do NOT remove the edits from the source** unless the user asks to *move* (not
copy) them. If they want a move, after verifying the copy you can
`git -C "$src" checkout -- .` / clean untracked — but confirm first, it's
destructive.

When the user instead describes a feature in prose (no existing edits), just
create the worktree (step 3), `cd`/operate inside `$dst`, and implement the work
there fresh.

## Other common requests

- **"work on PR 42"** → `dst="$(marcgit pr 42)"`, then operate in `$dst`.
  Requires `gh` authenticated for the repo.
- **"go back to trunk"** → `marcgit trunk` (path on stdout).
- **"what worktrees exist"** → `marcgit list`.
- **"archive the login worktree"** or **"delete the login worktree"** →
  `marcgit archive feat/login` (removes only a clean worktree and keeps its branch).
  Pass `--remove` only if the user explicitly wants to delete the branch too.
  Pass `--force` only with approval to discard uncommitted changes and untracked files, including inside submodules.
- **"clean up stale worktrees older than 30 days"** → `marcgit prune 30 -n`
  first, show the list, then `marcgit prune 30` with user sign-off.
- **"start a new project"** → `marcgit new <name>` or
  `marcgit clone <url> <name>`.

## Gotchas

- `archive` replaces `remove` and immediately deletes the worktree folder.
  `archive` and `prune` refuse uncommitted changes, including inside submodules.
  `archive --force` and `prune --force` discard those changes and untracked files, independently of
  branch deletion. Both keep branches by default. `--remove` only controls
  branch deletion, including unmerged commits, so require explicit user approval.
- There is no separate archived-state tracking. Recreate an archived worktree with
  `marcgit work <branch>` while its branch still exists.

- The shell wrapper only `cd`s when stdout is a single existing directory;
  multi-line output (like `list`) is printed, not `cd`'d. You read stdout
  directly anyway, so this only matters when you advise the user.
- Folder names are sanitized (`/` → `-`); when you need the folder for a branch,
  derive it the same way, or just trust the path marcgit prints.
- `prune` measures age by each worktree's last commit and protects locked worktrees
  and branches with stashes even with `--force`. Dirty candidates require approval
  to discard uncommitted changes, including inside submodules, before using `--force`.
