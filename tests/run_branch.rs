mod common;

use common::TestHarness;
use rit::prelude::*;
use std::fs;
use tempdir::TempDir;

// =============================================================================
// Builder & Precondition Errors
// =============================================================================

#[test]
fn branch_builder_fails_when_required_fields_are_missing() {
    let temp = TempDir::new("rit-branch-builder").unwrap();

    assert!(
        branch::Builder::new().branch("feature").build().is_err(),
        "build should fail when working_directory is missing"
    );
    assert!(
        branch::Builder::new()
            .working_directory(temp.path())
            .build()
            .is_err(),
        "build should fail when branch name is missing"
    );
    assert!(
        branch::Builder::new()
            .working_directory(temp.path().join("nonexistent"))
            .branch("feature")
            .build()
            .is_err(),
        "build should fail when working_directory does not exist"
    );
}

#[test]
fn branch_fails_without_repository_initialized() {
    let th = TestHarness::new();
    assert!(
        th.try_rit_branch("feature").is_err(),
        "branch must fail when repository is not initialized"
    );
}

#[test]
fn branch_fails_on_unborn_repository_without_commits() {
    let th = TestHarness::new();
    th.init();

    assert!(
        th.try_rit_branch("feature").is_err(),
        "creating a branch before any commit exists must fail"
    );
    assert!(
        !th.rit_repo()
            .join(REFS)
            .join(HEADS)
            .join("feature")
            .exists(),
        "failed branch creation must not leave a ref file behind"
    );
}

#[test]
fn branch_fails_when_branch_already_exists() {
    let th = TestHarness::new();
    th.init();
    th.write_file("a.txt", "v1\n");
    th.commit("c1");
    th.branch("feature");

    let feature_ref = th.rit_repo().join(REFS).join(HEADS).join("feature");
    let feature_oid_before = fs::read_to_string(&feature_ref).unwrap();

    // Advance HEAD to a new commit; recreating `feature` must fail and preserve its old target.
    th.write_file("a.txt", "v2\n");
    th.commit("c2");

    assert!(
        th.try_rit_branch("feature").is_err(),
        "creating a duplicate branch must fail"
    );
    assert_eq!(
        fs::read_to_string(&feature_ref).unwrap(),
        feature_oid_before,
        "failed duplicate branch creation must not overwrite the existing branch"
    );
}

#[test]
fn branch_rejects_invalid_ref_names() {
    let th = TestHarness::new();
    th.init();
    th.write_file("a.txt", "a\n");
    th.commit("c1");

    let invalid_names = [
        "",
        "a..b",
        "-leading-dash",
        "trailing/",
        "/leading",
        "has space",
        "bad~1",
        "bad^1",
        "bad:ref",
        "bad.lock",
        "../escape",
    ];
    for name in invalid_names {
        assert!(
            th.try_rit_branch(name).is_err(),
            "branch should reject invalid git ref name {:?}",
            name
        );
    }
}

#[test]
fn branch_rejects_directory_file_ref_conflicts() {
    let th = TestHarness::new();
    th.init();
    th.write_file("a.txt", "a\n");
    th.commit("c1");

    // 1. File ref `topic` blocks nested ref `topic/sub`.
    th.branch("topic");
    assert!(
        th.try_rit_branch("topic/sub").is_err(),
        "cannot create 'topic/sub' when branch 'topic' already exists"
    );

    // 2. Nested ref `feature/sub` (directory `feature/`) blocks file ref `feature`.
    th.branch("feature/sub");
    assert!(
        th.try_rit_branch("feature").is_err(),
        "cannot create 'feature' when nested branch 'feature/sub' already exists"
    );
}

// =============================================================================
// Core Branch Creation Behavior
// =============================================================================

#[test]
fn branch_creates_ref_at_head_without_switching_head() {
    let th = TestHarness::new();
    th.init();

    let default_branch = th
        .head_branch_name()
        .expect("HEAD should point to default branch");
    th.write_file("file.txt", "v1\n");
    th.commit("c1");
    let c1_oid = th.head_oid_rit().unwrap();

    th.branch("feature");

    // HEAD stays on the original branch; `feature` points to c1.
    assert_eq!(
        th.head_branch_name().as_deref(),
        Some(default_branch.as_str())
    );
    let feature_oid = fs::read_to_string(th.rit_repo().join(REFS).join(HEADS).join("feature"))
        .expect("refs/heads/feature should exist");
    assert_eq!(feature_oid, format!("{c1_oid}\n"));

    // Subsequent commits advance only the current branch, leaving `feature` at c1.
    th.write_file("file.txt", "v2\n");
    th.commit("c2");
    assert_eq!(
        fs::read_to_string(th.rit_repo().join(REFS).join(HEADS).join("feature")).unwrap(),
        format!("{c1_oid}\n")
    );
}

#[test]
fn branch_supports_nested_slash_names() {
    let th = TestHarness::new();
    th.init();
    th.write_file("app.txt", "v1\n");
    th.commit("c1");

    th.branch("feature/auth/oauth");

    let ref_path = th
        .rit_repo()
        .join(REFS)
        .join(HEADS)
        .join("feature/auth/oauth");
    assert!(
        ref_path.is_file(),
        "Nested branch ref file should be created"
    );
}

#[test]
fn branch_can_be_created_from_detached_head() {
    let th = TestHarness::new();
    th.init();
    th.write_file("a.txt", "v1\n");
    th.commit("c1");

    let detached_oid = th.detach_head_to_current();
    th.branch("rescue");

    // HEAD remains detached while the new branch points to the detached commit.
    let head_raw = fs::read_to_string(th.rit_repo().join(HEAD)).unwrap();
    assert_eq!(head_raw, format!("{detached_oid}\n"));

    let rescue_raw =
        fs::read_to_string(th.rit_repo().join(REFS).join(HEADS).join("rescue")).unwrap();
    assert_eq!(rescue_raw, format!("{detached_oid}\n"));
}

#[test]
fn multiple_branches_at_same_and_diverging_commits() {
    let th = TestHarness::new();
    th.init();

    th.write_file("file.txt", "v1\n");
    th.commit("c1");
    th.branch("branch-a");
    th.branch("branch-b");

    th.write_file("file.txt", "v2\n");
    th.commit("c2");
    th.branch("branch-c");
}
