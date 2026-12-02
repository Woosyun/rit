mod common;

use common::{TestHarness, TestResult, read_objects};
use rit::prelude::*;
use std::fs;
use std::path::Path;
use tempdir::TempDir;

fn run_init(path: &Path) -> TestResult<()> {
    init::Builder::new()
        .working_directory(path)
        .build()?
        .execute()
}

// =============================================================================
// Initialization & Re-Initialization
// =============================================================================

#[test]
fn init_succeeds_on_empty_directory() {
    let th = TestHarness::new();
    th.init();

    let repo = th.rit_repo();
    assert!(repo.is_dir(), ".git directory should exist");
    assert!(repo.join(DATABASE).is_dir(), ".git/objects should exist");
    assert!(
        repo.join(REFS).join(HEADS).is_dir(),
        ".git/refs/heads should exist"
    );
    assert!(repo.join(HEAD).is_file(), ".git/HEAD should exist");
    assert!(
        !repo.join(INDEX).exists(),
        ".git/index should not exist immediately after init"
    );

    let head = fs::read_to_string(repo.join(HEAD)).expect("HEAD should be readable");
    assert!(
        head.starts_with("ref: refs/heads/") && head.ends_with('\n'),
        "HEAD should point to an unborn branch symref ending in newline, got: {:?}",
        head
    );
}

#[test]
fn init_is_idempotent_on_existing_empty_repository() {
    let th = TestHarness::new();
    th.init();
    th.reinit();
    th.reinit();
}

#[test]
fn init_preserves_existing_commits_and_objects_on_reinit() {
    let th = TestHarness::new();
    th.init();
    th.write_file("hello.txt", "world\n");
    th.commit("initial commit");

    let head_before = th.head_oid_rit().expect("HEAD should resolve");
    let objects_before = read_objects(&th.rit_repo()).expect("objects before reinit");

    // Re-initializing an existing repository must never wipe history, refs, or index.
    th.reinit();

    assert_eq!(th.head_oid_rit().unwrap(), head_before);
    assert_eq!(read_objects(&th.rit_repo()).unwrap(), objects_before);
}

#[test]
fn init_preserves_custom_branch_head_on_reinit() {
    let th = TestHarness::new();
    th.init();
    th.set_head_branch("develop");
    th.write_file("file.txt", "content");
    th.commit("commit on develop");

    th.reinit();

    let head = fs::read_to_string(th.rit_repo().join(HEAD)).expect("HEAD should still exist");
    assert_eq!(head, "ref: refs/heads/develop\n");
}

#[test]
fn init_preserves_detached_head_on_reinit() {
    let th = TestHarness::new();
    th.init();
    th.write_file("a.txt", "a");
    th.commit("first");

    let detached_oid = th.detach_head_to_current();
    th.reinit();

    let head = fs::read_to_string(th.rit_repo().join(HEAD)).expect("HEAD should still exist");
    assert_eq!(head, format!("{detached_oid}\n"));
}

#[test]
fn init_on_directory_with_preexisting_files_leaves_files_untouched() {
    let th = TestHarness::new();
    th.write_file("README.md", "# Project\n");
    th.write_file("src/main.rs", "fn main() {}\n");

    th.init();

    assert_eq!(
        fs::read_to_string(th.rit_path().join("README.md")).unwrap(),
        "# Project\n"
    );
    assert_eq!(
        fs::read_to_string(th.rit_path().join("src/main.rs")).unwrap(),
        "fn main() {}\n"
    );
    assert!(
        !th.rit_repo().join(INDEX).exists(),
        "init must not automatically stage preexisting files"
    );
}

// =============================================================================
// Builder & Precondition Errors
// =============================================================================

#[test]
fn init_builder_fails_when_working_directory_not_set() {
    assert!(
        init::Builder::new().build().is_err(),
        "init::Builder::build should fail when working_directory is omitted"
    );
}

#[test]
fn init_fails_when_working_directory_does_not_exist() {
    let temp = TempDir::new("rit-init-missing").unwrap();
    let nonexistent = temp.path().join("does-not-exist");

    assert!(
        run_init(&nonexistent).is_err(),
        "init should fail when target working directory does not exist"
    );
}

#[test]
fn init_fails_when_working_directory_is_a_regular_file() {
    let temp = TempDir::new("rit-init-file").unwrap();
    let file_path = temp.path().join("regular_file");
    fs::write(&file_path, "not a directory").unwrap();

    assert!(
        run_init(&file_path).is_err(),
        "init should fail when working directory path is a regular file"
    );
}

#[test]
fn init_fails_when_dot_git_exists_as_a_regular_file() {
    let temp = TempDir::new("rit-init-dotgit-file").unwrap();
    fs::write(temp.path().join(REPOSITORY), "not a directory").unwrap();

    assert!(
        run_init(temp.path()).is_err(),
        "init should fail when .git already exists as a regular file"
    );
}
