use super::git_cli::{git_commit_env, run_git_checked};
use super::inspect::{
    assert_git_fsck_clean, assert_git_interop, assert_repo_state_equal, assert_worktree_equal,
    detect_head_branch, resolve_head_oid,
};
use super::{DEFAULT_AUTHOR, TestResult};
use rit::prelude::*;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use tempdir::TempDir;

const DEFAULT_FALLBACK_BRANCH: &str = "master";

/// Differential test harness that mirrors workspace mutations and VCS commands
/// across a `rit` repository and a real `git` oracle, verifying full repository
/// equivalence, working-tree equivalence, and `git` interoperability.
pub struct TestHarness {
    pub rit_workdir: TempDir,
    pub git_workdir: TempDir,
}

impl TestHarness {
    pub fn new() -> Self {
        Self {
            rit_workdir: TempDir::new("test-for-rit").expect("Failed to create rit temp dir"),
            git_workdir: TempDir::new("test-for-git").expect("Failed to create git temp dir"),
        }
    }

    pub fn rit_path(&self) -> &Path {
        self.rit_workdir.path()
    }

    pub fn git_path(&self) -> &Path {
        self.git_workdir.path()
    }

    pub fn rit_repo(&self) -> std::path::PathBuf {
        self.rit_path().join(REPOSITORY)
    }

    fn both_workdirs(&self) -> [&Path; 2] {
        [self.rit_path(), self.git_path()]
    }

    // -------------------------------------------------------------------------
    // Mirrored workspace filesystem operations
    // -------------------------------------------------------------------------

    pub fn write_file<P: AsRef<Path>, C: AsRef<[u8]>>(&self, rel_path: P, content: C) {
        let rel_path = rel_path.as_ref();
        let content = content.as_ref();
        for workdir in self.both_workdirs() {
            let full = workdir.join(rel_path);
            if let Some(parent) = full.parent() {
                fs::create_dir_all(parent).expect("Failed to create parent directories");
            }
            fs::write(&full, content).expect("Failed to write test file");
        }
    }

    pub fn write_executable<P: AsRef<Path>, C: AsRef<[u8]>>(&self, rel_path: P, content: C) {
        self.write_file(rel_path.as_ref(), content);
        self.set_mode(rel_path, 0o755);
    }

    pub fn set_mode<P: AsRef<Path>>(&self, rel_path: P, mode: u32) {
        let rel_path = rel_path.as_ref();
        for workdir in self.both_workdirs() {
            fs::set_permissions(workdir.join(rel_path), fs::Permissions::from_mode(mode))
                .expect("Failed to set file permissions");
        }
    }

    pub fn create_dir<P: AsRef<Path>>(&self, rel_path: P) {
        let rel_path = rel_path.as_ref();
        for workdir in self.both_workdirs() {
            fs::create_dir_all(workdir.join(rel_path)).expect("Failed to create directory");
        }
    }

    pub fn remove_file<P: AsRef<Path>>(&self, rel_path: P) {
        let rel_path = rel_path.as_ref();
        for workdir in self.both_workdirs() {
            fs::remove_file(workdir.join(rel_path)).expect("Failed to remove file");
        }
    }

    pub fn remove_dir_all<P: AsRef<Path>>(&self, rel_path: P) {
        let rel_path = rel_path.as_ref();
        for workdir in self.both_workdirs() {
            fs::remove_dir_all(workdir.join(rel_path)).expect("Failed to remove directory");
        }
    }

    pub fn rename<P: AsRef<Path>, Q: AsRef<Path>>(&self, from: P, to: Q) {
        let from = from.as_ref();
        let to = to.as_ref();
        for workdir in self.both_workdirs() {
            let dst = workdir.join(to);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).expect("Failed to create destination parent dir");
            }
            fs::rename(workdir.join(from), dst).expect("Failed to rename path");
        }
    }

    pub fn create_symlink<P: AsRef<Path>, Q: AsRef<Path>>(&self, target: P, link_path: Q) {
        let target = target.as_ref();
        let link_path = link_path.as_ref();
        for workdir in self.both_workdirs() {
            let full_link = workdir.join(link_path);
            if let Some(parent) = full_link.parent() {
                fs::create_dir_all(parent).expect("Failed to create symlink parent dir");
            }
            symlink(target, &full_link).expect("Failed to create symlink");
        }
    }

    // -------------------------------------------------------------------------
    // Mirrored reference helpers
    // -------------------------------------------------------------------------

    pub fn set_head_branch(&self, branch: &str) {
        let content = format!("{SYM_REF_PREFIX}{REFS}/{HEADS}/{branch}\n");
        for workdir in self.both_workdirs() {
            fs::write(workdir.join(REPOSITORY).join(HEAD), &content)
                .expect("Failed to write HEAD symref");
        }
    }

    pub fn write_symref<P: AsRef<Path>>(&self, repo_rel_path: P, target: &str) {
        let repo_rel_path = repo_rel_path.as_ref();
        let content = format!("{SYM_REF_PREFIX}{target}\n");
        for workdir in self.both_workdirs() {
            let full = workdir.join(REPOSITORY).join(repo_rel_path);
            if let Some(parent) = full.parent() {
                fs::create_dir_all(parent).expect("Failed to create ref parent dir");
            }
            fs::write(full, &content).expect("Failed to write symbolic ref");
        }
    }

    pub fn detach_head_to_current(&self) -> String {
        let oid = resolve_head_oid(&self.git_path().join(REPOSITORY))
            .expect("Expected HEAD to resolve to a commit OID before detaching");
        let content = format!("{oid}\n");
        for workdir in self.both_workdirs() {
            fs::write(workdir.join(REPOSITORY).join(HEAD), &content)
                .expect("Failed to detach HEAD");
        }
        oid
    }

    pub fn head_branch_name(&self) -> Option<String> {
        detect_head_branch(&self.rit_repo())
    }

    pub fn head_oid_rit(&self) -> TestResult<String> {
        resolve_head_oid(&self.rit_repo())
    }

    pub fn head_oid_git(&self) -> TestResult<String> {
        resolve_head_oid(&self.git_path().join(REPOSITORY))
    }

    // -------------------------------------------------------------------------
    // Fallible `rit`-only command runners (for error-path testing)
    // -------------------------------------------------------------------------

    pub fn try_rit_init(&self) -> TestResult<()> {
        init::Builder::new()
            .working_directory(self.rit_path())
            .build()?
            .execute()
    }

    pub fn try_rit_commit(
        &self,
        msg: &str,
        author: (&str, &str),
        committer: (&str, &str),
    ) -> TestResult<()> {
        commit::Builder::new()
            .working_directory(self.rit_path())
            .message(msg)
            .author(author.0, author.1)
            .committer(committer.0, committer.1)
            .build()?
            .execute()
    }

    pub fn try_rit_branch(&self, name: &str) -> TestResult<()> {
        branch::Builder::new()
            .working_directory(self.rit_path())
            .branch(name)
            .build()?
            .execute()
            .map_err(Into::into)
    }

    /// Invokes `rit checkout` with a symbolic ref (`refs/heads/<branch>`).
    pub fn try_rit_checkout_branch(&self, branch_name: &str) -> TestResult<()> {
        let sym_ref = format!("{REFS}/{HEADS}/{branch_name}");
        checkout::Builder::new()
            .working_directory(self.rit_path())
            .target_sym_ref(&sym_ref)
            .build()?
            .execute()
    }

    /// Invokes `rit checkout` with a raw 20-byte OID (detached HEAD).
    pub fn try_rit_checkout_oid(&self, oid: &ObjectId) -> TestResult<()> {
        let bytes: [u8; 20] = oid
            .as_ref()
            .try_into()
            .expect("ObjectId must be exactly 20 bytes");
        checkout::Builder::new()
            .working_directory(self.rit_path())
            .target_oid(bytes)
            .build()?
            .execute()
    }

    // -------------------------------------------------------------------------
    // Differential command runners (execute on both `rit` and `git` + assert)
    // -------------------------------------------------------------------------

    pub fn init(&self) {
        self.try_rit_init().expect("rit init failed");

        let branch = detect_head_branch(&self.rit_repo())
            .unwrap_or_else(|| DEFAULT_FALLBACK_BRANCH.to_string());
        run_git_checked(self.git_path(), &["init", "-b", &branch], &[]);

        self.assert_repo_state_equal();
        self.assert_git_fsck_clean();
    }

    pub fn reinit(&self) {
        self.try_rit_init().expect("rit re-init failed");
        run_git_checked(self.git_path(), &["init"], &[]);

        self.assert_repo_state_equal();
        self.assert_git_fsck_clean();
    }

    /// Commits with the default author/committer (`Alice <alice@example.com>`).
    pub fn commit(&self, msg: &str) {
        self.commit_as(msg, DEFAULT_AUTHOR, DEFAULT_AUTHOR);
    }

    /// Commits with explicit author and committer `(name, email)` tuples.
    pub fn commit_as(&self, msg: &str, author: (&str, &str), committer: (&str, &str)) {
        self.try_rit_commit(msg, author, committer)
            .expect("rit commit failed");

        let env = git_commit_env(author, committer);
        run_git_checked(self.git_path(), &["add", "-A"], &env);
        run_git_checked(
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

        self.assert_repo_state_equal();
        self.assert_git_interop();
    }

    /// Creates a branch at `HEAD` in both repos and asserts full state equivalence.
    pub fn branch(&self, name: &str) {
        self.try_rit_branch(name).expect("rit branch failed");
        run_git_checked(self.git_path(), &["branch", name], &[]);

        self.assert_repo_state_equal();
        self.assert_git_interop();
    }

    /// Checks out an existing branch in both repos and asserts repo + worktree equivalence.
    pub fn checkout_branch(&self, branch_name: &str) {
        self.try_rit_checkout_branch(branch_name)
            .expect("rit checkout branch failed");
        run_git_checked(self.git_path(), &["checkout", branch_name], &[]);

        self.assert_repo_state_equal();
        self.assert_worktree_equal();
        self.assert_git_interop();
    }

    /// Checks out a commit OID (detached HEAD) in both repos and asserts repo + worktree equivalence.
    pub fn checkout_oid(&self, oid: &ObjectId) {
        self.try_rit_checkout_oid(oid)
            .expect("rit checkout oid failed");
        let hex = oid.to_string();
        run_git_checked(self.git_path(), &["checkout", "--detach", &hex], &[]);

        self.assert_repo_state_equal();
        self.assert_worktree_equal();
        self.assert_git_interop();
    }

    // -------------------------------------------------------------------------
    // Assertions
    // -------------------------------------------------------------------------

    pub fn assert_repo_state_equal(&self) {
        assert_repo_state_equal(self.rit_path(), self.git_path());
    }

    pub fn assert_worktree_equal(&self) {
        assert_worktree_equal(self.rit_path(), self.git_path());
    }

    pub fn assert_git_fsck_clean(&self) {
        assert_git_fsck_clean(self.rit_path());
    }

    pub fn assert_git_interop(&self) {
        assert_git_interop(self.rit_path(), self.git_path());
    }
}
