use std::path::Path;
use std::process::{Command, Output};

/// Default author/committer identity for tests that do not focus on metadata.
pub const DEFAULT_AUTHOR: (&str, &str) = ("Alice", "alice@example.com");

/// Fixed timestamp for deterministic commit hashes across `rit` and `git`.
pub const FIXED_GIT_DATE: &str = "@0 +0000";

/// Runs `git -C <workdir> <args>` isolated from host global/system config.
pub fn run_git(workdir: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(workdir)
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null");
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd.output().expect("failed to execute git binary")
}

/// Runs `git`, panicking on non-zero exit, and returns stdout as a `String`.
pub fn git(workdir: &Path, args: &[&str]) -> String {
    git_with_env(workdir, args, &[])
}

/// Runs `git` with extra environment variables, panicking on failure, and returns stdout.
pub fn git_with_env(workdir: &Path, args: &[&str], env: &[(&str, &str)]) -> String {
    let output = run_git(workdir, args, env);
    assert!(
        output.status.success(),
        "git {:?} failed in {:?}\nstdout: {}\nstderr: {}",
        args,
        workdir,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Deterministic author/committer environment variables for `git commit`.
pub fn commit_env<'a>(
    author: (&'a str, &'a str),
    committer: (&'a str, &'a str),
) -> [(&'static str, &'a str); 6] {
    [
        ("GIT_AUTHOR_NAME", author.0),
        ("GIT_AUTHOR_EMAIL", author.1),
        ("GIT_AUTHOR_DATE", FIXED_GIT_DATE),
        ("GIT_COMMITTER_NAME", committer.0),
        ("GIT_COMMITTER_EMAIL", committer.1),
        ("GIT_COMMITTER_DATE", FIXED_GIT_DATE),
    ]
}
