mod common;

use common::TestHarness;
use rit::prelude::*;
use std::fs;
use tempdir::TempDir;

// =============================================================================
// Builder & Precondition Errors
// =============================================================================

#[test]
fn checkout_builder_fails_when_required_fields_are_missing() {
    let temp = TempDir::new("rit-checkout-builder").unwrap();

    assert!(
        checkout::Builder::new()
            .working_directory(temp.path())
            .build()
            .is_err(),
        "build should fail when target is missing"
    );

    assert!(
        checkout::Builder::new()
            .target_oid([0u8; 20])
            .build()
            .is_err(),
        "build should fail when working_directory is missing"
    );

    assert!(
        checkout::Builder::new()
            .working_directory(temp.path().join("nonexistent"))
            .target_oid([0u8; 20])
            .build()
            .is_err(),
        "build should fail when working_directory does not exist"
    );
}

#[test]
fn checkout_fails_without_repository_initialized() {
    let th = TestHarness::new();
    assert!(
        th.try_rit_checkout_branch("main").is_err(),
        "checkout must fail when repository is not initialized"
    );
}

#[test]
fn checkout_fails_for_nonexistent_branch_or_oid() {
    let th = TestHarness::new();
    th.init();
    th.write_file("a.txt", "hello\n");
    th.commit("c1");

    let head_before = fs::read_to_string(th.rit_repo().join(HEAD)).unwrap();

    assert!(
        th.try_rit_checkout_branch("does-not-exist").is_err(),
        "checkout must fail for nonexistent branch"
    );

    let missing_oid = ObjectId::new([0xab; 20]);
    assert!(
        th.try_rit_checkout_oid(&missing_oid).is_err(),
        "checkout must fail for nonexistent commit OID"
    );

    assert_eq!(
        fs::read_to_string(th.rit_repo().join(HEAD)).unwrap(),
        head_before,
        "failed checkout must not modify HEAD"
    );
}

#[test]
fn checkout_fails_when_target_oid_is_not_a_commit() {
    let th = TestHarness::new();
    th.init();
    th.write_file("a.txt", "hello\n");
    th.commit("c1");

    // Compute the blob OID for "hello\n" (stored in the object database, but not a commit).
    let blob_raw = ObjectRaw::from(Object::from(Blob::new(b"hello\n".to_vec())));
    let blob_oid = hash(&blob_raw.data);

    let head_before = fs::read_to_string(th.rit_repo().join(HEAD)).unwrap();
    assert!(
        th.try_rit_checkout_oid(&blob_oid).is_err(),
        "checkout must reject a non-commit object OID (e.g. blob)"
    );
    assert_eq!(
        fs::read_to_string(th.rit_repo().join(HEAD)).unwrap(),
        head_before
    );
}

// =============================================================================
// Branch Switching & Worktree Synchronization
// =============================================================================

#[test]
fn checkout_switches_between_diverging_branches_and_updates_worktree() {
    let th = TestHarness::new();
    th.init();
    let main_branch = th.head_branch_name().expect("initial branch");

    // Base commit shared by both branches.
    th.write_file("shared.txt", "base\n");
    th.write_file("only_main.txt", "from main\n");
    th.commit("c1: base");

    // Create `feature` and switch to it.
    th.branch("feature");
    th.checkout_branch("feature");

    // Diverge on `feature`: modify shared, delete only_main, add only_feature.
    th.write_file("shared.txt", "feature version\n");
    th.remove_file("only_main.txt");
    th.write_file("only_feature.txt", "from feature\n");
    th.commit("c2: feature changes");

    // Switch back to main -> worktree, index, and HEAD revert cleanly to c1.
    th.checkout_branch(&main_branch);

    // Advance main independently so the two branches truly diverge.
    th.write_file("shared.txt", "main version\n");
    th.commit("c3: main changes");

    // Switch back and forth between the two diverged tips.
    th.checkout_branch("feature");
    th.checkout_branch(&main_branch);
}

#[test]
fn checkout_removes_emptied_directories_and_restores_nested_trees() {
    let th = TestHarness::new();
    th.init();
    let main_branch = th.head_branch_name().expect("initial branch");

    th.write_file("dir_a/nested/a.txt", "a\n");
    th.commit("c1: dir_a");

    th.branch("other");
    th.checkout_branch("other");

    th.remove_file("dir_a/nested/a.txt");
    th.write_file("dir_b/deep/b.txt", "b\n");
    th.commit("c2: replace dir_a with dir_b");

    // Switching back to main must remove `dir_b/` completely and restore `dir_a/nested/a.txt`.
    th.checkout_branch(&main_branch);
    assert!(!th.rit_path().join("dir_b").exists());

    // Switching to `other` must remove `dir_a/` completely and restore `dir_b/deep/b.txt`.
    th.checkout_branch("other");
    assert!(!th.rit_path().join("dir_a").exists());
}

#[test]
fn checkout_handles_directory_file_swaps() {
    let th = TestHarness::new();
    th.init();
    let main_branch = th.head_branch_name().expect("initial branch");

    // On main: `entry` is a regular file.
    th.write_file("entry", "regular file\n");
    th.commit("c1: entry is file");

    th.branch("as_dir");
    th.checkout_branch("as_dir");

    // On as_dir: `entry` is a directory containing a file.
    th.remove_file("entry");
    th.write_file("entry/child.txt", "inside dir\n");
    th.commit("c2: entry is dir");

    // Swap directory -> file and file -> directory cleanly.
    th.checkout_branch(&main_branch);
    assert!(th.rit_path().join("entry").is_file());

    th.checkout_branch("as_dir");
    assert!(th.rit_path().join("entry/child.txt").is_file());
}

#[test]
fn checkout_preserves_file_modes_and_binary_contents() {
    let th = TestHarness::new();
    th.init();
    let main_branch = th.head_branch_name().expect("initial branch");

    th.write_file("script.sh", "#!/bin/sh\necho v1\n");
    th.set_mode("script.sh", 0o644);
    th.write_file("blob.bin", [0x00, 0x01, 0xff, 0x00, b'A']);
    th.commit("c1: 0644 + bin v1");

    th.branch("exec");
    th.checkout_branch("exec");

    th.set_mode("script.sh", 0o755);
    th.write_file("blob.bin", [0xff, 0x00, 0xfe, b'B', 0x00]);
    th.commit("c2: 0755 + bin v2");

    th.checkout_branch(&main_branch);
    th.checkout_branch("exec");
}

#[test]
fn checkout_nested_branch_name() {
    let th = TestHarness::new();
    th.init();
    let main_branch = th.head_branch_name().expect("initial branch");

    th.write_file("base.txt", "base\n");
    th.commit("c1");

    th.branch("feature/deep/topic");
    th.checkout_branch("feature/deep/topic");

    th.write_file("topic.txt", "nested branch work\n");
    th.commit("c2 on nested branch");

    th.checkout_branch(&main_branch);
    th.checkout_branch("feature/deep/topic");
}

#[test]
fn checkout_same_branch_is_a_noop() {
    let th = TestHarness::new();
    th.init();
    let main_branch = th.head_branch_name().expect("initial branch");

    th.write_file("a.txt", "hello\n");
    th.commit("c1");

    th.checkout_branch(&main_branch);
}

// =============================================================================
// Detached HEAD Checkout by OID
// =============================================================================

#[test]
fn checkout_by_oid_detaches_head_and_restores_historical_snapshot() {
    let th = TestHarness::new();
    th.init();
    let main_branch = th.head_branch_name().expect("initial branch");

    th.write_file("version.txt", "v1\n");
    th.commit("c1");
    let c1_oid = ObjectId::try_from(th.head_oid_rit().unwrap().as_str()).unwrap();

    th.write_file("version.txt", "v2\n");
    th.write_file("later.txt", "added in c2\n");
    th.commit("c2");

    // Detach HEAD at c1: worktree reverts to v1 and `later.txt` is removed.
    th.checkout_oid(&c1_oid);
    assert_eq!(
        fs::read_to_string(th.rit_repo().join(HEAD)).unwrap(),
        format!("{c1_oid}\n")
    );
    assert!(!th.rit_path().join("later.txt").exists());

    // Re-attach to main branch: restores c2 snapshot and symbolic HEAD.
    th.checkout_branch(&main_branch);
    assert_eq!(
        fs::read_to_string(th.rit_path().join("version.txt")).unwrap(),
        "v2\n"
    );
}

// =============================================================================
// Dirty Worktree & Untracked File Safety
// =============================================================================

#[test]
fn checkout_preserves_non_colliding_untracked_files() {
    let th = TestHarness::new();
    th.init();
    let main_branch = th.head_branch_name().expect("initial branch");

    th.write_file("a.txt", "v1\n");
    th.commit("c1");
    th.branch("feature");
    th.checkout_branch("feature");

    th.write_file("a.txt", "v2\n");
    th.commit("c2");

    // Create an untracked file that exists on neither branch.
    th.write_file("untracked.tmp", "keep me\n");

    th.checkout_branch(&main_branch);
    assert_eq!(
        fs::read_to_string(th.rit_path().join("untracked.tmp")).unwrap(),
        "keep me\n",
        "Non-colliding untracked files must be preserved across checkout"
    );
}

#[test]
fn checkout_refuses_to_overwrite_dirty_tracked_file() {
    let th = TestHarness::new();
    th.init();
    let main_branch = th.head_branch_name().expect("initial branch");

    th.write_file("a.txt", "v1\n");
    th.commit("c1");
    th.branch("feature");
    th.checkout_branch("feature");

    th.write_file("a.txt", "v2\n");
    th.commit("c2");

    // Uncommitted local modification to `a.txt`, which differs on `main_branch`.
    fs::write(th.rit_path().join("a.txt"), "uncommitted edits\n").unwrap();
    let head_before = fs::read_to_string(th.rit_repo().join(HEAD)).unwrap();

    assert!(
        th.try_rit_checkout_branch(&main_branch).is_err(),
        "checkout must refuse to clobber uncommitted changes in a tracked file"
    );
    assert_eq!(
        fs::read_to_string(th.rit_path().join("a.txt")).unwrap(),
        "uncommitted edits\n"
    );
    assert_eq!(
        fs::read_to_string(th.rit_repo().join(HEAD)).unwrap(),
        head_before
    );
}

#[test]
fn checkout_refuses_to_overwrite_colliding_untracked_file() {
    let th = TestHarness::new();
    th.init();
    let main_branch = th.head_branch_name().expect("initial branch");

    th.write_file("base.txt", "base\n");
    th.commit("c1");
    th.branch("feature");
    th.checkout_branch("feature");

    th.write_file("collision.txt", "tracked on feature\n");
    th.commit("c2: add collision.txt");

    // Switch back to main where `collision.txt` is not tracked, then create an untracked one.
    th.checkout_branch(&main_branch);
    fs::write(
        th.rit_path().join("collision.txt"),
        "important untracked data\n",
    )
    .unwrap();
    let head_before = fs::read_to_string(th.rit_repo().join(HEAD)).unwrap();

    assert!(
        th.try_rit_checkout_branch("feature").is_err(),
        "checkout must refuse to overwrite an untracked file colliding with target tree"
    );
    assert_eq!(
        fs::read_to_string(th.rit_path().join("collision.txt")).unwrap(),
        "important untracked data\n"
    );
    assert_eq!(
        fs::read_to_string(th.rit_repo().join(HEAD)).unwrap(),
        head_before
    );
}
