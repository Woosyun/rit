#![allow(dead_code, unused_imports)]

pub mod git_cli;
pub mod harness;
pub mod inspect;

pub use git_cli::{git_commit_env, run_git, run_git_checked};
pub use harness::TestHarness;
pub use inspect::{
    NormalizedIndexEntry, WorktreeSnapshot, normalize_index, read_index, read_objects,
    read_references, read_worktree, resolve_head_oid,
};

use std::error::Error;

pub type TestResult<T> = Result<T, Box<dyn Error>>;

/// Canonical Git OIDs for empty objects.
pub const EMPTY_BLOB_OID: &str = "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391";
pub const EMPTY_TREE_OID: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// Default identity used by tests that do not focus on author/committer metadata.
pub const DEFAULT_AUTHOR: (&str, &str) = ("Alice", "alice@example.com");
