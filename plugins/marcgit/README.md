# marcgit plugin for Claude Code

A Claude Code [plugin](https://code.claude.com/docs/en/plugins-reference) that
teaches Claude every [`marcgit`](https://github.com/marc2332/git) (`mg`)
command, so you can drive your worktrees in plain language:

> "Create a marcgit worktree for this feature and copy my current changes into it"

Claude will run `marcgit work <branch>`, then literally copy your tracked and
untracked edits into the new sibling worktree.

## Install

Add this repo as a marketplace, then install the plugin:

```
/plugin marketplace add marc2332/git
/plugin install marcgit@marcgit
```

(or, testing locally: `/plugin marketplace add ./` from the repo root.)

The plugin assumes the `marcgit` binary is on your `PATH`:

```sh
cargo install --git https://github.com/marc2332/git
```

## What it knows

`new`, `clone`, `work`, `pr`, `trunk`, `list`, `archive`, `prune`, `init`,
`config init`, `config path`, including the project layout
(`<project>/trunk` + siblings), the stdout-path convention, and safe handling of
`archive`/`prune` with explicit branch deletion via `--remove`.

See [`skills/marcgit/SKILL.md`](skills/marcgit/SKILL.md) for the full skill.
