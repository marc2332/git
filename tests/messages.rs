use marcgit::Marcgit;
use std::sync::{Arc, Mutex};

#[test]
fn best_effort_hook_failures_are_reported_without_failing_the_operation() {
    let temporary = tempfile::TempDir::new().unwrap();
    let navigation = Marcgit::open(temporary.path())
        .unwrap()
        .new_project("project")
        .unwrap();
    let status = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=Test User",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "--allow-empty",
            "-m",
            "initial",
        ])
        .current_dir(&navigation.path)
        .output()
        .unwrap();
    assert!(status.status.success());
    let messages = Arc::new(Mutex::new(Vec::new()));
    let captured = messages.clone();
    let client = Marcgit::open(&navigation.path)
        .unwrap()
        .with_message_handler(move |message| {
            captured.lock().unwrap().push(message.to_owned());
        });
    let config = client.config_init().unwrap();
    std::fs::write(
        config,
        "init-submodules = false\ncreate-hook = 'echo hook-output && exit 7'\n",
    )
    .unwrap();
    let worktree = client.work("topic", true).unwrap();
    assert!(worktree.path.exists());
    let messages = messages.lock().unwrap();
    assert!(messages.iter().any(|message| message == "hook-output"));
    assert!(
        messages
            .iter()
            .any(|message| message == "mg: create-hook failed")
    );
}
