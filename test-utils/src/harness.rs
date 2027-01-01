use crate::git::{DEFAULT_AUTHOR, commit_env, git, git_with_env};
use crate::inspect::{assert_repo_state_equal, assert_worktree_equal};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use tempdir::TempDir;

/// Paired working directories (`rit` + reference `git`) for differential testing.
///
/// Filesystem helpers mirror mutations into both directories; `git_*` methods run
/// the reference `git` command in `git_dir` so tests can invoke `rit` directly
/// and then call `assert_repo_equal` / `assert_worktree_equal`.
pub struct TestHarness {
    pub rit_dir: TempDir,
    pub git_dir: TempDir,
}

impl Default for TestHarness {
    fn default() -> Self {
        Self::new()
    }
}

impl TestHarness {
    pub fn new() -> Self {
        Self {
            rit_dir: TempDir::new("rit-test").expect("failed to create rit temp dir"),
            git_dir: TempDir::new("git-test").expect("failed to create git temp dir"),
        }
    }

    pub fn rit_path(&self) -> &Path {
        self.rit_dir.path()
    }

    pub fn git_path(&self) -> &Path {
        self.git_dir.path()
    }

    pub fn rit_repo(&self) -> PathBuf {
        self.rit_path().join(".git")
    }

    pub fn git_repo(&self) -> PathBuf {
        self.git_path().join(".git")
    }

    fn both(&self) -> [&Path; 2] {
        [self.rit_path(), self.git_path()]
    }

    // -------------------------------------------------------------------------
    // Mirrored workspace filesystem helpers
    // -------------------------------------------------------------------------

    pub fn write_file(&self, rel: impl AsRef<Path>, content: impl AsRef<[u8]>) {
        let (rel, content) = (rel.as_ref(), content.as_ref());
        for root in self.both() {
            let path = root.join(rel);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).expect("failed to create parent dirs");
            }
            fs::write(path, content).expect("failed to write file");
        }
    }

    pub fn write_executable(&self, rel: impl AsRef<Path>, content: impl AsRef<[u8]>) {
        let rel = rel.as_ref();
        self.write_file(rel, content);
        self.set_mode(rel, 0o755);
    }

    pub fn set_mode(&self, rel: impl AsRef<Path>, mode: u32) {
        let rel = rel.as_ref();
        for root in self.both() {
            fs::set_permissions(root.join(rel), fs::Permissions::from_mode(mode))
                .expect("failed to set file permissions");
        }
    }

    pub fn create_dir(&self, rel: impl AsRef<Path>) {
        let rel = rel.as_ref();
        for root in self.both() {
            fs::create_dir_all(root.join(rel)).expect("failed to create dir");
        }
    }

    pub fn remove_file(&self, rel: impl AsRef<Path>) {
        let rel = rel.as_ref();
        for root in self.both() {
            fs::remove_file(root.join(rel)).expect("failed to remove file");
        }
    }

    pub fn remove_dir_all(&self, rel: impl AsRef<Path>) {
        let rel = rel.as_ref();
        for root in self.both() {
            fs::remove_dir_all(root.join(rel)).expect("failed to remove dir");
        }
    }

    pub fn rename(&self, from: impl AsRef<Path>, to: impl AsRef<Path>) {
        let (from, to) = (from.as_ref(), to.as_ref());
        for root in self.both() {
            let dst = root.join(to);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).expect("failed to create destination parent dir");
            }
            fs::rename(root.join(from), dst).expect("failed to rename path");
        }
    }

    // -------------------------------------------------------------------------
    // Reference `git` oracle helpers
    // -------------------------------------------------------------------------

    pub fn git_init(&self, branch: &str) {
        git(self.git_path(), &["init", "-b", branch]);
    }

    pub fn git_commit(&self, msg: &str) {
        self.git_commit_as(msg, DEFAULT_AUTHOR, DEFAULT_AUTHOR);
    }

    pub fn git_commit_as(&self, msg: &str, author: (&str, &str), committer: (&str, &str)) {
        let env = commit_env(author, committer);
        git_with_env(self.git_path(), &["add", "-A"], &env);
        git_with_env(
            self.git_path(),
            &[
                "commit",
                "--allow-empty",
                "--allow-empty-message",
                "--cleanup=verbatim",
                "-m",
                msg,
            ],
            &env,
        );
    }

    pub fn git_branch(&self, name: &str) {
        git(self.git_path(), &["branch", name]);
    }

    pub fn git_checkout(&self, target: &str) {
        git(self.git_path(), &["checkout", target]);
    }

    // -------------------------------------------------------------------------
    // Differential assertions
    // -------------------------------------------------------------------------

    pub fn assert_repo_equal(&self) {
        assert_repo_state_equal(self.rit_path(), self.git_path());
    }

    pub fn assert_worktree_equal(&self) {
        assert_worktree_equal(self.rit_path(), self.git_path());
    }
}
