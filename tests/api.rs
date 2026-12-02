mod common;

use common::{git, project};
use marcgit::{Marcgit, RemovalOutcome, Shell};
#[cfg(feature = "cli")]
use std::process::Command;
use tempfile::TempDir;

#[test]
fn clients_are_independent_and_navigation_is_returned() {
    let temporary = TempDir::new().unwrap();
    let process_directory = std::env::current_dir().unwrap();
    let first = project(temporary.path(), "first");
    let second = project(temporary.path(), "second");
    let navigation = first.work("feature/topic", true).unwrap();
    assert!(navigation.still);
    assert_eq!(
        navigation.path,
        temporary.path().join("first/feature-topic")
    );
    assert!(!first.work("feature/topic", false).unwrap().still);
    assert_eq!(first.list().unwrap().len(), 2);
    assert_eq!(second.list().unwrap().len(), 1);
    let worktree_client = Marcgit::open(&navigation.path).unwrap();
    assert_eq!(worktree_client.trunk().unwrap().path, first.directory());
    assert_eq!(std::env::current_dir().unwrap(), process_directory);
    assert!(first.work("../escape", false).is_err());
    assert!(first.work("feature-topic", false).is_err());
    assert!(first.archive("trunk", true, true).is_err());
}

#[test]
fn listing_includes_unborn_and_detached_heads() {
    let temporary = TempDir::new().unwrap();
    let navigation = Marcgit::open(temporary.path())
        .unwrap()
        .new_project("unborn")
        .unwrap();
    let client = Marcgit::open(&navigation.path).unwrap();
    let listing = client.list().unwrap();
    assert_eq!(listing.len(), 1);
    assert_eq!(listing[0].branch.as_deref(), Some("main"));
    assert!(listing[0].head.is_none());

    let client = project(temporary.path(), "committed");
    let navigation = client.work("detached", false).unwrap();
    git(&navigation.path, &["checkout", "--detach"]);
    let listing = client.list().unwrap();
    let detached = listing
        .iter()
        .find(|worktree| worktree.path == navigation.path)
        .unwrap();
    assert!(detached.branch.is_none());
    assert!(detached.head.is_some());
    git(
        client.directory(),
        &[
            "worktree",
            "lock",
            "--reason",
            "keep",
            navigation.path.to_str().unwrap(),
        ],
    );
    assert!(
        client
            .list()
            .unwrap()
            .iter()
            .any(|worktree| worktree.path == navigation.path && worktree.locked)
    );
    let RemovalOutcome::Completed(preview) = client.prune(0, true, false, false).unwrap() else {
        panic!("dry run must return a report");
    };
    assert!(
        preview
            .skipped
            .iter()
            .any(|skipped| skipped.reason == "is locked")
    );
    git(
        client.directory(),
        &["worktree", "unlock", navigation.path.to_str().unwrap()],
    );
    std::fs::remove_dir_all(&navigation.path).unwrap();
    assert!(
        client
            .list()
            .unwrap()
            .iter()
            .any(|worktree| worktree.path == navigation.path && worktree.prunable)
    );
}

#[test]
fn listing_keeps_healthy_worktrees_when_a_linked_head_is_missing() {
    let temporary = TempDir::new().unwrap();
    let client = project(temporary.path(), "project");
    let stale = client.work("stale", true).unwrap();
    let healthy = client.work("healthy", true).unwrap();
    let git_directory = git(&stale.path, &["rev-parse", "--absolute-git-dir"]);
    std::fs::remove_file(std::path::Path::new(git_directory.trim()).join("HEAD")).unwrap();

    let worktrees = client.list().unwrap();
    assert_eq!(worktrees.len(), 3);
    assert_eq!(worktrees[0].path, client.directory());
    assert!(
        worktrees
            .iter()
            .any(|worktree| worktree.path == healthy.path
                && worktree.branch.as_deref() == Some("healthy"))
    );
    let stale = worktrees
        .iter()
        .find(|worktree| worktree.path == stale.path)
        .unwrap();
    assert!(stale.branch.is_none());
    assert!(stale.head.is_none());
    assert!(
        client
            .archive_worktrees(&[healthy.path.clone(), stale.path.clone()], false, false)
            .is_err()
    );
    assert!(healthy.path.exists());
    assert!(stale.path.exists());
}

#[test]
fn archive_preserves_branches_and_requires_force_for_dirty_files() {
    let temporary = TempDir::new().unwrap();
    let client = project(temporary.path(), "project");
    let navigation = client.work("feature", false).unwrap();
    let unfinished = navigation.path.join("unfinished.txt");
    std::fs::write(&unfinished, "keep me").unwrap();
    let RemovalOutcome::NeedsConfirmation(worktrees) =
        client.archive("feature", false, false).unwrap()
    else {
        panic!("dirty worktree must require confirmation");
    };
    assert_eq!(worktrees.len(), 1);
    assert_eq!(worktrees[0].path, navigation.path);
    assert!(unfinished.exists());
    let RemovalOutcome::Completed(archived) = client.archive("feature", false, true).unwrap()
    else {
        panic!("forced archive must complete");
    };
    assert_eq!(archived.path, client.directory());
    assert!(!navigation.path.exists());
    git(
        client.directory(),
        &["show-ref", "--verify", "refs/heads/feature"],
    );
    client.work("feature", true).unwrap();
    client.archive("feature", true, false).unwrap();
    assert!(!git(client.directory(), &["branch", "--list", "feature"]).contains("feature"));
}

#[test]
fn prune_returns_a_preview_and_protects_dirty_and_stashed_worktrees() {
    let temporary = TempDir::new().unwrap();
    let client = project(temporary.path(), "project");
    let clean = client.work("clean", false).unwrap();
    let dirty = client.work("dirty", false).unwrap();
    std::fs::write(dirty.path.join("unfinished.txt"), "keep me").unwrap();
    let stashed = client.work("stashed", false).unwrap();
    std::fs::write(stashed.path.join("saved.txt"), "stash me").unwrap();
    git(&stashed.path, &["stash", "push", "--include-untracked"]);

    let RemovalOutcome::Completed(preview) = client.prune(0, true, true, false).unwrap() else {
        panic!("dry run must return a report");
    };
    assert!(preview.dry_run);
    assert!(preview.remove);
    assert_eq!(preview.candidates.len(), 2);
    assert!(
        preview
            .candidates
            .iter()
            .any(|candidate| candidate.worktree.path == dirty.path && candidate.dirty)
    );
    assert_eq!(preview.skipped.len(), 1);
    assert_eq!(preview.skipped[0].worktree.path, stashed.path);
    assert!(clean.path.exists());
    let RemovalOutcome::NeedsConfirmation(worktrees) =
        client.prune(0, false, false, false).unwrap()
    else {
        panic!("dirty candidates must require confirmation");
    };
    assert_eq!(worktrees.len(), 1);
    assert_eq!(worktrees[0].path, dirty.path);
    assert!(clean.path.exists());
    assert!(dirty.path.exists());

    let RemovalOutcome::Completed(report) = client.prune(0, false, false, true).unwrap() else {
        panic!("forced prune must complete");
    };
    assert!(!report.dry_run);
    assert!(!clean.path.exists());
    assert!(!dirty.path.exists());
    assert!(stashed.path.exists());
    git(
        client.directory(),
        &["show-ref", "--verify", "refs/heads/clean"],
    );
    client.work("clean", false).unwrap();
    client.prune(0, false, true, false).unwrap();
    assert!(
        git(client.directory(), &["branch", "--list", "clean"])
            .trim()
            .is_empty()
    );
    let RemovalOutcome::Completed(preview) = client.prune(u32::MAX, true, false, false).unwrap()
    else {
        panic!("dry run must return a report");
    };
    assert!(preview.candidates.is_empty());
}

#[test]
fn config_is_scoped_to_the_client_and_runs_create_hooks() {
    let temporary = TempDir::new().unwrap();
    let client = project(temporary.path(), "project");
    assert!(client.config_path().is_err());
    assert!(client.config().unwrap().init_submodules);
    let path = client.config_init().unwrap();
    assert_eq!(path, temporary.path().join("project/marcgit.toml"));
    assert_eq!(client.config_path().unwrap(), path);
    assert!(client.config_init().is_err());
    std::fs::write(
        &path,
        "init-submodules = false\ncreate-hook = 'printf ready > hook-result'\n",
    )
    .unwrap();
    assert!(!client.config().unwrap().init_submodules);
    let navigation = client.work("hooked", false).unwrap();
    assert_eq!(
        std::fs::read_to_string(navigation.path.join("hook-result")).unwrap(),
        "ready"
    );
    let nested = Marcgit::open(navigation.path).unwrap();
    assert_eq!(nested.config_path().unwrap(), path);
    std::fs::write(path, "invalid = [").unwrap();
    assert!(client.config().is_err());
}

#[test]
fn local_clone_and_fetch_use_the_client_directory() {
    let temporary = TempDir::new().unwrap();
    let source = project(temporary.path(), "source");
    git(source.directory(), &["branch", "remote-topic"]);
    let client = Marcgit::open(temporary.path()).unwrap();
    let cloned = client
        .clone(source.directory().to_str().unwrap(), "cloned")
        .unwrap();
    assert!(!cloned.still);
    assert_eq!(cloned.path, temporary.path().join("cloned/trunk"));
    let clone_client = Marcgit::open(&cloned.path).unwrap();
    let fetched = clone_client.fetch("remote-topic", true).unwrap();
    assert!(fetched.still);
    assert!(fetched.path.is_dir());
    assert_eq!(
        clone_client.fetch("remote-topic", false).unwrap().path,
        fetched.path
    );
    assert!(clone_client.fetch("-invalid", false).is_err());
    assert!(
        clone_client
            .fetch("missing-branch", false)
            .unwrap_err()
            .to_string()
            .contains("git fetch")
    );
    assert!(
        client
            .clone(source.directory().to_str().unwrap(), "cloned")
            .is_err()
    );
    std::fs::create_dir(temporary.path().join("cloned/collision")).unwrap();
    assert!(clone_client.fetch("collision", false).is_err());
}

#[test]
fn shell_scripts_are_available_without_terminal_output() {
    let temporary = TempDir::new().unwrap();
    let client = Marcgit::open(temporary.path()).unwrap();
    for shell in [Shell::Bash, Shell::Zsh, Shell::Fish, Shell::Nushell] {
        assert!(client.init(shell).contains("mg"));
    }
}

#[test]
fn client_and_errors_can_cross_threads() {
    fn assert_send_sync<Value: Send + Sync>() {}
    assert_send_sync::<Marcgit>();
    assert_send_sync::<marcgit::Result<()>>();
}

#[cfg(feature = "cli")]
#[test]
fn cli_keeps_stdout_reserved_for_navigation() {
    let temporary = TempDir::new().unwrap();
    let client = project(temporary.path(), "project");
    let output = Command::new(env!("CARGO_BIN_EXE_marcgit"))
        .args(["work", "topic", "--still"])
        .current_dir(client.directory())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty());
    let output = Command::new(env!("CARGO_BIN_EXE_marcgit"))
        .args(["work", "topic"])
        .current_dir(client.directory())
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        temporary.path().join("project/topic").to_str().unwrap()
    );
}
