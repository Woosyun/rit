mod common;

use common::{DEFAULT_AUTHOR, git_commit_env, run_git_checked};
use rit::prelude::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use tempdir::TempDir;

// -----------------------------------------------------------------------------
// Local concise command wrappers for interop readability
// -----------------------------------------------------------------------------

fn rit_init(root: &Path) {
    init::Builder::new()
        .working_directory(root)
        .build()
        .unwrap()
        .execute()
        .unwrap();
}

fn rit_commit(root: &Path, msg: &str, identity: (&str, &str)) {
    commit::Builder::new()
        .working_directory(root)
        .message(msg)
        .author(identity.0, identity.1)
        .committer(identity.0, identity.1)
        .build()
        .unwrap()
        .execute()
        .unwrap();
}

fn rit_branch(root: &Path, name: &str) {
    branch::Builder::new()
        .working_directory(root)
        .branch(name)
        .build()
        .unwrap()
        .execute()
        .unwrap();
}

fn rit_checkout_branch(root: &Path, name: &str) {
    let sym_ref = format!("{REFS}/{HEADS}/{name}");
    checkout::Builder::new()
        .working_directory(root)
        .target_sym_ref(&sym_ref)
        .build()
        .unwrap()
        .execute()
        .unwrap();
}

fn git_stdout(root: &Path, args: &[&str], env: &[(&str, &str)]) -> String {
    String::from_utf8_lossy(&run_git_checked(root, args, env).stdout).into_owned()
}

// =============================================================================
// Bidirectional `rit` <-> `git` Interoperability Tests
// =============================================================================

#[test]
fn git_reads_full_history_and_trees_created_by_rit() {
    let dir = TempDir::new("rit-interop-git-reads-rit").unwrap();
    let root = dir.path();
    let bob = ("Bob", "bob@example.com");

    rit_init(root);

    // Commit 1: nested file + file to be deleted later
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/lib.rs"), "pub fn v() -> u32 { 1 }\n").unwrap();
    fs::write(root.join("obsolete.txt"), "will be removed\n").unwrap();
    rit_commit(root, "c1: initial layout", DEFAULT_AUTHOR);

    // Commit 2: update file + add executable script
    fs::write(root.join("src/lib.rs"), "pub fn v() -> u32 { 2 }\n").unwrap();
    let script = root.join("run.sh");
    fs::write(&script, "#!/bin/sh\necho ok\n").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    rit_commit(root, "c2: add script and bump version", bob);

    // Commit 3: delete obsolete.txt
    fs::remove_file(root.join("obsolete.txt")).unwrap();
    rit_commit(root, "c3: remove obsolete file", DEFAULT_AUTHOR);

    // Real git must accept the repository and inspect all snapshots cleanly.
    run_git_checked(root, &["fsck", "--full", "--strict"], &[]);
    assert_eq!(
        git_stdout(root, &["log", "--format=%s"], &[]),
        "c3: remove obsolete file\nc2: add script and bump version\nc1: initial layout\n"
    );
    assert_eq!(
        git_stdout(root, &["show", "HEAD:src/lib.rs"], &[]),
        "pub fn v() -> u32 { 2 }\n"
    );
    assert_eq!(
        git_stdout(root, &["show", "HEAD~2:obsolete.txt"], &[]),
        "will be removed\n"
    );

    let ls_tree = git_stdout(root, &["ls-tree", "-r", "HEAD"], &[]);
    assert!(
        ls_tree.contains("100755 blob "),
        "run.sh should have mode 100755"
    );
    assert!(ls_tree.contains("\trun.sh\n"));
    assert!(ls_tree.contains("\tsrc/lib.rs\n"));
    assert!(!ls_tree.contains("obsolete.txt"));

    assert_eq!(
        git_stdout(root, &["status", "--porcelain"], &[]),
        "",
        "git status should be clean immediately after rit commit"
    );
}

#[test]
fn rit_commits_on_top_of_git_created_repository() {
    let dir = TempDir::new("rit-interop-rit-on-git").unwrap();
    let root = dir.path();
    let env = git_commit_env(DEFAULT_AUTHOR, DEFAULT_AUTHOR);

    run_git_checked(root, &["init", "-b", "main"], &env);
    fs::write(root.join("README.md"), "# Hello\n").unwrap();
    run_git_checked(root, &["add", "-A"], &env);
    run_git_checked(root, &["commit", "-m", "c1 from git"], &env);
    let c1_oid = git_stdout(root, &["rev-parse", "HEAD"], &env)
        .trim()
        .to_string();

    // Commit on top using rit.
    fs::write(root.join("README.md"), "# Hello from rit\n").unwrap();
    fs::write(root.join("added_by_rit.txt"), "works!\n").unwrap();
    rit_commit(root, "c2 from rit", ("Bob", "bob@example.com"));

    run_git_checked(root, &["fsck", "--full", "--strict"], &env);
    assert_eq!(
        git_stdout(root, &["rev-parse", "HEAD~1"], &env).trim(),
        c1_oid,
        "rit commit must point to git's commit as its parent"
    );
    assert_eq!(
        git_stdout(root, &["log", "--format=%s"], &env),
        "c2 from rit\nc1 from git\n"
    );
    assert_eq!(git_stdout(root, &["status", "--porcelain"], &env), "");
}

#[test]
fn git_and_rit_interleaved_commits_produce_valid_history() {
    let dir = TempDir::new("rit-interop-interleaved").unwrap();
    let root = dir.path();
    let env = git_commit_env(DEFAULT_AUTHOR, DEFAULT_AUTHOR);

    // 1. Init + c1 with rit
    rit_init(root);
    fs::write(root.join("step.txt"), "1\n").unwrap();
    rit_commit(root, "step 1 (rit)", DEFAULT_AUTHOR);

    // 2. c2 with git
    fs::write(root.join("step.txt"), "2\n").unwrap();
    run_git_checked(root, &["add", "-A"], &env);
    run_git_checked(root, &["commit", "-m", "step 2 (git)"], &env);

    // 3. c3 with rit
    fs::write(root.join("step.txt"), "3\n").unwrap();
    rit_commit(root, "step 3 (rit)", DEFAULT_AUTHOR);

    // 4. c4 with git
    fs::write(root.join("step.txt"), "4\n").unwrap();
    run_git_checked(root, &["add", "-A"], &env);
    run_git_checked(root, &["commit", "-m", "step 4 (git)"], &env);

    run_git_checked(root, &["fsck", "--full", "--strict"], &env);
    assert_eq!(
        git_stdout(root, &["log", "--format=%s"], &env),
        "step 4 (git)\nstep 3 (rit)\nstep 2 (git)\nstep 1 (rit)\n"
    );
    for (rev, expected) in [
        ("HEAD:step.txt", "4\n"),
        ("HEAD~1:step.txt", "3\n"),
        ("HEAD~2:step.txt", "2\n"),
        ("HEAD~3:step.txt", "1\n"),
    ] {
        assert_eq!(git_stdout(root, &["show", rev], &env), expected);
    }
    assert_eq!(git_stdout(root, &["status", "--porcelain"], &env), "");
}

#[test]
fn branch_and_checkout_interoperate_between_rit_and_git() {
    let dir = TempDir::new("rit-interop-branch-checkout").unwrap();
    let root = dir.path();
    let env = git_commit_env(DEFAULT_AUTHOR, DEFAULT_AUTHOR);

    // Create repo + initial commit + `feature` branch using rit.
    rit_init(root);
    fs::write(root.join("file.txt"), "from main\n").unwrap();
    rit_commit(root, "c1: main", DEFAULT_AUTHOR);
    let main_branch = git_stdout(root, &["branch", "--show-current"], &env)
        .trim()
        .to_string();
    rit_branch(root, "feature");

    // Switch to `feature` and commit using real git.
    run_git_checked(root, &["checkout", "feature"], &env);
    fs::write(root.join("file.txt"), "from feature via git\n").unwrap();
    fs::write(root.join("feat.txt"), "extra\n").unwrap();
    run_git_checked(root, &["add", "-A"], &env);
    run_git_checked(root, &["commit", "-m", "c2: feature via git"], &env);

    // Switch back to main using rit, then back to feature using rit.
    rit_checkout_branch(root, &main_branch);
    assert_eq!(
        fs::read_to_string(root.join("file.txt")).unwrap(),
        "from main\n"
    );
    assert!(!root.join("feat.txt").exists());
    assert_eq!(git_stdout(root, &["status", "--porcelain"], &env), "");

    rit_checkout_branch(root, "feature");
    assert_eq!(
        fs::read_to_string(root.join("file.txt")).unwrap(),
        "from feature via git\n"
    );
    assert_eq!(
        fs::read_to_string(root.join("feat.txt")).unwrap(),
        "extra\n"
    );

    run_git_checked(root, &["fsck", "--full", "--strict"], &env);
    assert_eq!(git_stdout(root, &["status", "--porcelain"], &env), "");
}
