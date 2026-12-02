use marcgit::Marcgit;
use std::path::Path;
use std::process::Command;

pub fn git(directory: &Path, arguments: &[&str]) -> String {
    let output = Command::new("git")
        .args(arguments)
        .current_dir(directory)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

pub fn project(root: &Path, name: &str) -> Marcgit {
    let navigation = Marcgit::open(root).unwrap().new_project(name).unwrap();
    git(&navigation.path, &["config", "user.name", "Test User"]);
    git(
        &navigation.path,
        &["config", "user.email", "test@example.invalid"],
    );
    git(
        &navigation.path,
        &[
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--allow-empty",
            "-m",
            "initial",
        ],
    );
    Marcgit::open(navigation.path).unwrap()
}
