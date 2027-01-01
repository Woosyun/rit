use std::fs;
use std::path::PathBuf;
use test_utils::{
    DEFAULT_AUTHOR, EMPTY_BLOB_OID, EMPTY_TREE_OID, TestHarness, commit_env, find_lock_files, git,
    git_with_env, read_objects, read_references, read_worktree, resolve_head_oid, sha1_hex,
};

#[test]
fn harness_matches_identical_git_repositories() {
    let h = TestHarness::new();
    let env = commit_env(DEFAULT_AUTHOR, DEFAULT_AUTHOR);

    // Initialize both sides with git and verify state equivalence after init.
    git(h.rit_path(), &["init", "-b", "main"]);
    h.git_init("main");
    h.assert_repo_equal();
    h.assert_worktree_equal();

    // Mirror files (regular + executable + nested) and commit on both sides.
    h.write_file("a.txt", "hello\n");
    h.write_executable("bin/run.sh", "#!/bin/sh\necho hi\n");

    git_with_env(h.rit_path(), &["add", "-A"], &env);
    git_with_env(
        h.rit_path(),
        &["commit", "--cleanup=verbatim", "-m", "c1"],
        &env,
    );
    h.git_commit("c1");

    h.assert_repo_equal();
    h.assert_worktree_equal();

    // Inspect helpers return expected objects, refs, HEAD OID, and worktree snapshot.
    let head_oid = resolve_head_oid(&h.rit_repo()).unwrap();
    let refs = read_references(&h.rit_repo()).unwrap();
    assert_eq!(
        refs.get(&PathBuf::from("refs/heads/main")),
        Some(&format!("{head_oid}\n"))
    );

    let objects = read_objects(&h.rit_repo()).unwrap();
    assert!(objects.contains_key(&head_oid));

    let tree = read_worktree(h.rit_path()).unwrap();
    assert!(!tree.files[&PathBuf::from("a.txt")].executable);
    assert!(tree.files[&PathBuf::from("bin/run.sh")].executable);
}

#[test]
fn sha1_hex_matches_canonical_empty_git_objects() {
    assert_eq!(sha1_hex(b"blob 0\0"), EMPTY_BLOB_OID);
    assert_eq!(sha1_hex(b"tree 0\0"), EMPTY_TREE_OID);
}

#[test]
fn find_lock_files_detects_nested_lock_files() {
    let dir = test_utils::temp_dir("test-utils-locks");
    fs::create_dir_all(dir.path().join("refs/heads")).unwrap();
    fs::write(dir.path().join("index.lock"), "").unwrap();
    fs::write(dir.path().join("refs/heads/main.lock"), "").unwrap();
    fs::write(dir.path().join("HEAD"), "ref: refs/heads/main\n").unwrap();

    let mut locks = find_lock_files(dir.path()).unwrap();
    locks.sort();
    assert_eq!(locks.len(), 2);
}
