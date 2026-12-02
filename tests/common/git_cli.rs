use std::path::Path;
use std::process::{Command, Output};

/// Fixed author/committer timestamp matching `rit::commit::Builder`'s current `now = 0`.
/// Update here when `commit::Builder` supports configurable timestamps.
pub const FIXED_GIT_DATE: &str = "@0 +0000";

/// Runs `git` isolated from the host's global and system configuration.
pub fn run_git(workdir: &Path, args: &[&str], extra_env: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(workdir)
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null");
    for (key, value) in extra_env {
        cmd.env(key, value);
    }
    cmd.output().expect("Failed to execute git binary")
}

/// Runs `git` and panics with stdout/stderr diagnostics if the command fails.
pub fn run_git_checked(workdir: &Path, args: &[&str], extra_env: &[(&str, &str)]) -> Output {
    let output = run_git(workdir, args, extra_env);
    assert!(
        output.status.success(),
        "git {:?} failed in {:?}\nstdout: {}\nstderr: {}",
        args,
        workdir,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    output
}

/// Builds deterministic environment variables for `git commit`.
pub fn git_commit_env<'a>(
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
