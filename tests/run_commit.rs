mod common;

use common::{DEFAULT_AUTHOR, EMPTY_TREE_OID, TestHarness, read_objects, read_references};
use rit::prelude::*;
use std::fs;
use tempdir::TempDir;

// =============================================================================
// Builder & Precondition Error Cases
// =============================================================================

#[test]
fn commit_fails_without_repository_initialized() {
    // 1. Empty uninitialized directory
    let empty_dir = TestHarness::new();
    let res = empty_dir.try_rit_commit("erroneous commit", DEFAULT_AUTHOR, DEFAULT_AUTHOR);
    assert!(
        res.is_err(),
        "commit must return Err on an empty uninitialized directory"
    );
    assert!(
        !empty_dir.rit_repo().exists(),
        "failed commit must not create a .git directory"
    );

    // 2. Uninitialized directory with files
    let with_files = TestHarness::new();
    with_files.write_file("a.txt", "hello\n");
    let res = with_files.try_rit_commit("erroneous commit", DEFAULT_AUTHOR, DEFAULT_AUTHOR);
    assert!(
        res.is_err(),
        "commit must return Err when repository is not initialized"
    );
    assert!(
        !with_files.rit_repo().exists(),
        "failed commit must not create a .git directory"
    );
}

#[test]
fn commit_builder_fails_when_required_fields_are_missing() {
    let temp = TempDir::new("rit-commit-builder-validation").unwrap();
    let (name, email) = DEFAULT_AUTHOR;

    assert!(
        commit::Builder::new()
            .message("msg")
            .author(name, email)
            .committer(name, email)
            .build()
            .is_err(),
        "build should fail without working_directory"
    );

    assert!(
        commit::Builder::new()
            .working_directory(temp.path())
            .author(name, email)
            .committer(name, email)
            .build()
            .is_err(),
        "build should fail without commit message"
    );

    assert!(
        commit::Builder::new()
            .working_directory(temp.path())
            .message("msg")
            .committer(name, email)
            .build()
            .is_err(),
        "build should fail without author"
    );

    assert!(
        commit::Builder::new()
            .working_directory(temp.path())
            .message("msg")
            .author(name, email)
            .build()
            .is_err(),
        "build should fail without committer"
    );
}

#[test]
fn commit_fails_when_working_directory_does_not_exist() {
    let temp = TempDir::new("rit-commit-missing-dir").unwrap();
    let (name, email) = DEFAULT_AUTHOR;

    let res = commit::Builder::new()
        .working_directory(temp.path().join("nope"))
        .message("msg")
        .author(name, email)
        .committer(name, email)
        .build();
    assert!(res.is_err(), "build should fail for nonexistent directory");
}

// =============================================================================
// Basic & Multi-Commit History
// =============================================================================

#[test]
fn empty_repository_sequential_commits() {
    let th = TestHarness::new();
    th.init();

    // First (root) commit on an empty working tree: no `parent` header, empty tree OID.
    th.commit("first commit");
    let first_oid = th.head_oid_rit().unwrap();

    // Subsequent commits form a linear parent chain.
    th.commit("second commit");
    let second_oid = th.head_oid_rit().unwrap();
    assert_ne!(first_oid, second_oid);

    th.commit("third commit");
    let third_oid = th.head_oid_rit().unwrap();
    assert_ne!(second_oid, third_oid);

    let empty_tree_oid = ObjectId::try_from(EMPTY_TREE_OID).unwrap();
    let objects = read_objects(&th.rit_repo()).unwrap();
    assert!(
        objects.contains_key(&empty_tree_oid),
        "Empty tree object {EMPTY_TREE_OID} should be stored"
    );
}

#[test]
fn commit_single_file() {
    let th = TestHarness::new();
    th.init();
    th.write_file("hello.txt", "hello world\n");
    th.commit("add hello.txt");
}

#[test]
fn commit_add_modify_delete_and_delete_all_lifecycle() {
    let th = TestHarness::new();
    th.init();

    // Commit 1: initial files
    th.write_file("a.txt", "alpha v1\n");
    th.write_file("b.txt", "beta v1\n");
    th.commit("c1: add a and b");
    let objects_after_c1 = read_objects(&th.rit_repo()).unwrap();

    // Commit 2: modify a.txt, add c.txt
    th.write_file("a.txt", "alpha v2\n");
    th.write_file("c.txt", "gamma v1\n");
    th.commit("c2: edit a and add c");

    // Commit 3: delete b.txt, modify c.txt
    th.remove_file("b.txt");
    th.write_file("c.txt", "gamma v2\n");
    th.commit("c3: delete b and edit c");

    // Commit 4: delete all remaining files (back to empty tree)
    th.remove_file("a.txt");
    th.remove_file("c.txt");
    th.commit("c4: remove everything");

    // Historical objects from c1 must remain intact in the object database.
    let objects_after_c4 = read_objects(&th.rit_repo()).unwrap();
    for (oid, raw) in &objects_after_c1 {
        assert_eq!(
            objects_after_c4.get(oid),
            Some(raw),
            "Historical object {oid} must not be lost or altered"
        );
    }
}

#[test]
fn commit_deduplicates_identical_blobs_within_and_across_commits() {
    let th = TestHarness::new();
    th.init();

    // Three files in different directories with identical content must share one blob object.
    th.write_file("copy1.txt", "identical payload\n");
    th.write_file("copy2.txt", "identical payload\n");
    th.write_file("nested/copy3.txt", "identical payload\n");
    th.commit("add identical files");

    // Committing again with no file changes must reuse existing blob and tree objects cleanly.
    th.commit("no-op commit");

    // Modify one file, commit, then revert it back to original content.
    th.write_file("copy1.txt", "temporarily modified\n");
    th.commit("modify copy1");

    th.write_file("copy1.txt", "identical payload\n");
    th.commit("revert copy1");
}

// =============================================================================
// Author, Committer & Message Edge Cases
// =============================================================================

#[test]
fn commit_with_distinct_author_and_committer() {
    let th = TestHarness::new();
    th.init();
    th.write_file("patch.txt", "submitted by author, applied by committer\n");

    th.commit_as(
        "apply external patch",
        ("Original Author", "author@example.org"),
        ("Repo Maintainer", "maintainer@example.com"),
    );
}

#[test]
fn commit_message_formatting_and_unicode_edge_cases() {
    let th = TestHarness::new();
    th.init();

    // Without trailing newline (Git ensures a single trailing '\n')
    th.write_file("f.txt", "1");
    th.commit("no trailing newline");

    // Already ending with trailing newline (must not double-append '\n')
    th.write_file("f.txt", "2");
    th.commit("with trailing newline\n");

    // Multiline message with blank line separating subject and body
    th.write_file("f.txt", "3");
    th.commit("Subject line\n\nDetailed body paragraph 1.\n\n- bullet 1\n- bullet 2\n");

    // Unicode / CJK / emoji message and identities
    th.write_file("f.txt", "4");
    th.commit_as(
        "한글 커밋 메시지 🚀 café\n\n본문 내용",
        ("홍길동", "hong@example.kr"),
        ("José García", "jose@example.es"),
    );

    // Empty commit message
    th.write_file("f.txt", "5");
    th.commit("");
}

// =============================================================================
// References, Detached HEAD & Symbolic Ref Chains
// =============================================================================

#[test]
fn commit_on_detached_head_updates_head_directly_without_moving_branch() {
    let th = TestHarness::new();
    th.init();

    th.write_file("v.txt", "v1\n");
    th.commit("c1 on branch");

    let refs_before = read_references(&th.rit_repo()).unwrap();
    let detached_base = th.detach_head_to_current();

    th.write_file("v.txt", "v2\n");
    th.commit("c2 on detached HEAD");

    let new_head = fs::read_to_string(th.rit_repo().join(HEAD)).unwrap();
    assert_ne!(
        new_head.trim(),
        detached_base,
        "Detached HEAD should advance to new commit"
    );
    assert_eq!(
        read_references(&th.rit_repo()).unwrap(),
        refs_before,
        "Committing on detached HEAD must not modify branch refs under refs/heads"
    );
}

#[test]
fn commit_on_nested_branch_name_creates_ref_parent_directories() {
    let th = TestHarness::new();
    th.init();

    th.set_head_branch("feature/deep/topic");

    th.write_file("feature.txt", "new feature\n");
    th.commit("commit on nested branch");

    let ref_file = th
        .rit_repo()
        .join(REFS)
        .join(HEADS)
        .join("feature/deep/topic");
    assert!(
        ref_file.is_file(),
        "Nested branch ref {:?} should exist",
        ref_file
    );

    th.write_file("feature.txt", "new feature v2\n");
    th.commit("second commit on nested branch");
}

#[test]
fn commit_through_chained_symbolic_refs_updates_target_ref() {
    let th = TestHarness::new();
    th.init();

    th.write_file("base.txt", "base\n");
    th.commit("base commit");

    // Set up: HEAD -> refs/heads/alias -> refs/heads/<initial_branch>
    let initial_branch = th
        .head_branch_name()
        .expect("HEAD should point to an initial branch");
    let initial_target = format!("{REFS}/{HEADS}/{initial_branch}");

    th.write_symref("refs/heads/alias", &initial_target);
    th.set_head_branch("alias");

    th.write_file("base.txt", "updated through symref chain\n");
    th.commit("commit via chained symref");

    // Both HEAD and refs/heads/alias must remain symbolic refs; only the final target ref moves.
    let alias_raw = fs::read_to_string(th.rit_repo().join("refs/heads/alias")).unwrap();
    assert_eq!(alias_raw, format!("ref: {initial_target}\n"));
}

#[test]
fn commit_fails_when_index_lock_is_held() {
    let th = TestHarness::new();
    th.init();
    th.write_file("a.txt", "v1\n");
    th.commit("initial");

    let index_path = th.rit_repo().join(INDEX);
    let index_before = fs::read(&index_path).unwrap();
    let head_before = th.head_oid_rit().unwrap();

    // Hold `.git/index.lock` externally to simulate a concurrent writer.
    let mut lock = LockFile::new(&index_path);
    lock.hold().expect("Should acquire index.lock");

    th.write_file("a.txt", "v2\n");
    let res = th.try_rit_commit("blocked by lock", DEFAULT_AUTHOR, DEFAULT_AUTHOR);
    assert!(
        res.is_err(),
        "commit should fail cleanly when .git/index.lock is already held"
    );

    drop(lock);

    assert_eq!(fs::read(&index_path).unwrap(), index_before);
    assert_eq!(th.head_oid_rit().unwrap(), head_before);
}
