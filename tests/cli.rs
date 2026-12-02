#![cfg(feature = "cli")]

mod common;

use common::{git, project};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use tempfile::TempDir;

fn run(directory: &Path, arguments: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_marcgit"))
        .args(arguments)
        .current_dir(directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn archive_keeps_branches_unless_removal_is_explicit() {
    for command in ["archive", "a"] {
        for remove in [false, true] {
            for force in [false, true] {
                let temporary = TempDir::new().unwrap();
                let client = project(temporary.path(), "project");
                let worktree = client.work("feat/login", false).unwrap();
                std::fs::write(worktree.path.join("unfinished.txt"), "keep this work").unwrap();
                let mut arguments = vec![command, "feat/login"];
                if remove {
                    arguments.push("--remove");
                }
                if force {
                    arguments.push("--force");
                }
                let output = run(client.directory(), &arguments, "");
                assert_eq!(
                    output.status.success(),
                    force,
                    "{}",
                    String::from_utf8_lossy(&output.stderr)
                );
                assert_eq!(worktree.path.exists(), !force);
                let branch = git(client.directory(), &["branch", "--list", "feat/login"]);
                assert_eq!(branch.trim().is_empty(), force && remove);
            }
        }
    }
}

#[test]
fn prune_branch_removal_is_independent_of_dry_run() {
    for remove in [false, true] {
        for dry_run in [false, true] {
            let temporary = TempDir::new().unwrap();
            let client = project(temporary.path(), "project");
            let worktree = client.work("topic", false).unwrap();
            let mut arguments = vec!["prune", "0"];
            if remove {
                arguments.push("--remove");
            }
            if dry_run {
                arguments.push("--dry-run");
            }
            let output = run(client.directory(), &arguments, "y\n");
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert_eq!(worktree.path.exists(), dry_run);
            let branch = git(client.directory(), &["branch", "--list", "topic"]);
            assert_eq!(branch.trim().is_empty(), !dry_run && remove);
        }
    }
}

#[test]
fn prune_requires_force_for_dirty_worktrees_and_supports_aborting() {
    for force in [false, true] {
        for approve in [false, true] {
            let temporary = TempDir::new().unwrap();
            let client = project(temporary.path(), "project");
            let clean = client.work("clean", false).unwrap();
            let dirty = client.work("dirty", false).unwrap();
            let unfinished = dirty.path.join("unfinished.txt");
            std::fs::write(&unfinished, "keep me").unwrap();
            let mut arguments = vec!["prune", "0"];
            if force {
                arguments.push("--force");
            }
            let output = run(
                client.directory(),
                &arguments,
                if approve { "y\n" } else { "n\n" },
            );
            assert_eq!(
                output.status.success(),
                force,
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(output.stdout.is_empty());
            assert_eq!(clean.path.exists(), !(force && approve));
            assert_eq!(dirty.path.exists(), !(force && approve));
            if !(force && approve) {
                assert_eq!(std::fs::read_to_string(unfinished).unwrap(), "keep me");
            }
        }
    }
}

#[test]
fn remove_command_is_replaced_by_archive() {
    let temporary = TempDir::new().unwrap();
    for command in ["remove", "r"] {
        let output = run(temporary.path(), &[command, "feat/login"], "");
        assert_eq!(output.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&output.stderr).contains("unrecognized subcommand"));
    }
}
