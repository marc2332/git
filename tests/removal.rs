mod common;

use common::{git, project};
use marcgit::{Marcgit, RemovalOutcome};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn project_with_submodule(root: &Path) -> (Marcgit, PathBuf) {
    let source = project(root, "source");
    std::fs::write(source.directory().join("tracked.txt"), "original\n").unwrap();
    git(source.directory(), &["add", "tracked.txt"]);
    git(
        source.directory(),
        &["-c", "commit.gpgsign=false", "commit", "-m", "tracked file"],
    );

    let client = project(root, "project");
    let worktree = client.work("topic", false).unwrap();
    git(
        &worktree.path,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            source.directory().to_str().unwrap(),
            "example",
        ],
    );
    git(
        &worktree.path,
        &[
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-am",
            "add submodule",
        ],
    );
    (client, worktree.path)
}

#[test]
fn removal_refuses_dirty_submodules_even_when_configuration_hides_them() {
    for change in ["modified", "staged", "untracked"] {
        let temporary = TempDir::new().unwrap();
        let (client, worktree) = project_with_submodule(temporary.path());
        let submodule = worktree.join("example");
        git(&worktree, &["config", "submodule.example.ignore", "all"]);
        git(&submodule, &["config", "status.showUntrackedFiles", "no"]);
        let file = submodule.join(if change == "untracked" {
            "unfinished.txt"
        } else {
            "tracked.txt"
        });
        std::fs::write(&file, "keep this work\n").unwrap();
        if change == "staged" {
            git(&submodule, &["add", "tracked.txt"]);
        }

        let RemovalOutcome::NeedsConfirmation(worktrees) =
            client.archive("topic", false, false).unwrap()
        else {
            panic!("{change} must require confirmation");
        };
        assert_eq!(worktrees.len(), 1);
        assert_eq!(worktrees[0].path, worktree);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "keep this work\n");

        let RemovalOutcome::NeedsConfirmation(worktrees) =
            client.prune(0, false, false, false).unwrap()
        else {
            panic!("{change} must require confirmation");
        };
        assert_eq!(worktrees.len(), 1);
        assert_eq!(worktrees[0].path, worktree);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "keep this work\n");

        client.archive("topic", false, true).unwrap();
        assert!(!worktree.exists(), "{change}");
        assert!(git(client.directory(), &["branch", "--list", "topic"]).contains("topic"));
    }
}

#[test]
fn prune_requests_all_dirty_worktrees_before_removing_clean_ones() {
    let temporary = TempDir::new().unwrap();
    let client = project(temporary.path(), "project");
    let clean = client.work("clean", false).unwrap();
    let first = client.work("first", false).unwrap();
    let second = client.work("second", false).unwrap();
    for worktree in [&first, &second] {
        std::fs::write(worktree.path.join("unfinished.txt"), "keep me").unwrap();
    }
    let locked = client.work("locked", false).unwrap();
    git(
        client.directory(),
        &["worktree", "lock", locked.path.to_str().unwrap()],
    );

    let RemovalOutcome::NeedsConfirmation(worktrees) = client.prune(0, false, true, false).unwrap()
    else {
        panic!("dirty worktrees must require confirmation");
    };
    assert_eq!(worktrees.len(), 2);
    assert!(worktrees.iter().any(|worktree| worktree.path == first.path));
    assert!(
        worktrees
            .iter()
            .any(|worktree| worktree.path == second.path)
    );
    for worktree in [&clean, &first, &second] {
        assert!(worktree.path.exists());
        assert!(
            !git(
                client.directory(),
                &[
                    "branch",
                    "--list",
                    worktree.path.file_name().unwrap().to_str().unwrap()
                ]
            )
            .trim()
            .is_empty()
        );
    }

    let RemovalOutcome::Completed(report) = client.prune(0, false, false, true).unwrap() else {
        panic!("forced prune must complete");
    };
    assert_eq!(report.candidates.len(), 3);
    assert!(
        report
            .skipped
            .iter()
            .any(|skipped| skipped.worktree.path == locked.path)
    );
    assert!(locked.path.exists());
    assert!(!clean.path.exists());
    assert!(!first.path.exists());
    assert!(!second.path.exists());
}

#[test]
fn batch_archive_preserves_dirty_submodules_until_force_is_explicit() {
    let temporary = TempDir::new().unwrap();
    let (client, worktree) = project_with_submodule(temporary.path());
    let clean = client.work("clean", true).unwrap();
    let file = worktree.join("example/unfinished.txt");
    std::fs::write(&file, "keep this work").unwrap();
    let paths = vec![clean.path.clone(), worktree.clone()];

    let RemovalOutcome::NeedsConfirmation(dirty) =
        client.archive_worktrees(&paths, false, false).unwrap()
    else {
        panic!("submodule changes must require confirmation");
    };
    assert_eq!(dirty.len(), 1);
    assert_eq!(dirty[0].path, worktree);
    assert!(clean.path.exists());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "keep this work");

    let RemovalOutcome::Completed(preview) = client.archive_worktrees(&paths, true, true).unwrap()
    else {
        panic!("forced preview must complete without deletion");
    };
    assert_eq!(preview.len(), 2);
    assert!(clean.path.exists());
    assert!(file.exists());

    let RemovalOutcome::Completed(removed) = client.archive_worktrees(&paths, true, false).unwrap()
    else {
        panic!("forced archive must complete");
    };
    assert_eq!(removed.len(), 2);
    assert!(!clean.path.exists());
    assert!(!worktree.exists());
    assert!(git(client.directory(), &["branch", "--list", "topic"]).contains("topic"));
}

#[test]
fn removal_allows_clean_submodules_without_force() {
    let temporary = TempDir::new().unwrap();
    let (client, worktree) = project_with_submodule(temporary.path());

    client.archive("topic", false, false).unwrap();

    assert!(!worktree.exists());
    assert!(git(client.directory(), &["branch", "--list", "topic"]).contains("topic"));
}

#[test]
fn removal_refuses_untracked_files_even_when_status_hides_them() {
    let temporary = TempDir::new().unwrap();
    let client = project(temporary.path(), "project");
    let worktree = client.work("topic", false).unwrap();
    git(
        &worktree.path,
        &["config", "status.showUntrackedFiles", "no"],
    );
    let file = worktree.path.join("unfinished.txt");
    std::fs::write(&file, "keep this work").unwrap();

    let RemovalOutcome::NeedsConfirmation(worktrees) =
        client.archive("topic", false, false).unwrap()
    else {
        panic!("dirty worktree must require confirmation");
    };
    assert_eq!(worktrees.len(), 1);
    assert_eq!(worktrees[0].path, worktree.path);
    assert_eq!(std::fs::read_to_string(file).unwrap(), "keep this work");
}

#[test]
fn removal_still_refuses_staged_top_level_changes_with_submodules() {
    let temporary = TempDir::new().unwrap();
    let client = project(temporary.path(), "project");
    let worktree = client.work("topic", false).unwrap();
    let file = worktree.path.join(".gitmodules");
    std::fs::write(&file, "[submodule \"example\"]\npath = example\n").unwrap();
    git(&worktree.path, &["add", ".gitmodules"]);

    let RemovalOutcome::NeedsConfirmation(worktrees) =
        client.archive("topic", false, false).unwrap()
    else {
        panic!("staged changes must require confirmation");
    };
    assert_eq!(worktrees.len(), 1);
    assert_eq!(worktrees[0].path, worktree.path);
    assert!(file.exists());
}
