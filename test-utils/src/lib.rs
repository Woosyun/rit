pub mod git;
pub mod harness;
pub mod inspect;

pub use git::{DEFAULT_AUTHOR, FIXED_GIT_DATE, commit_env, git, git_with_env, run_git};
pub use harness::TestHarness;
pub use inspect::{
    EMPTY_BLOB_OID, EMPTY_TREE_OID, WorktreeFile, WorktreeSnapshot, assert_git_fsck_clean,
    assert_repo_state_equal, assert_worktree_equal, decompress_zlib, find_lock_files, read_objects,
    read_references, read_worktree, resolve_head_oid, sha1_hex,
};
pub use tempdir::TempDir;

/// Creates an isolated temporary directory for tests.
pub fn temp_dir(prefix: &str) -> TempDir {
    TempDir::new(prefix).expect("failed to create temporary directory")
}
