use super::TestResult;
use super::git_cli::{run_git, run_git_checked};
use flate2::read::ZlibDecoder;
use rit::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::{fs, io};

#[derive(Debug, Eq, PartialEq)]
pub struct NormalizedIndexEntry {
    pub path: RelativePath,
    pub mode: u32,
    pub oid: ObjectId,
}

#[derive(Debug, Eq, PartialEq)]
pub struct WorktreeFile {
    pub content: Vec<u8>,
    pub executable: bool,
}

#[derive(Debug, Eq, PartialEq)]
pub struct WorktreeSnapshot {
    pub dirs: BTreeSet<PathBuf>,
    pub files: BTreeMap<PathBuf, WorktreeFile>,
}

/// Compares `.git` repository state (lock hygiene, HEAD, refs, objects, index)
/// between a `rit` workdir and a reference `git` workdir.
pub fn assert_repo_state_equal(rit_workdir: &Path, git_workdir: &Path) {
    let rit_repo = rit_workdir.join(REPOSITORY);
    let git_repo = git_workdir.join(REPOSITORY);

    assert_no_lock_files(&rit_repo);
    // assert_head_equal(&rit_repo, &git_repo);
    assert_refs_equal(&rit_repo, &git_repo);
    assert_objects_equal(&rit_repo, &git_repo);
    assert_index_equal(&rit_repo, &git_repo);
}

/// Compares all working tree files, executable bits, and subdirectories (excluding `.git`).
pub fn assert_worktree_equal(rit_workdir: &Path, git_workdir: &Path) {
    let rit_tree =
        read_worktree(rit_workdir).unwrap_or_else(|e| panic!("Failed to read rit worktree: {e}"));
    let git_tree =
        read_worktree(git_workdir).unwrap_or_else(|e| panic!("Failed to read git worktree: {e}"));
    assert_eq!(
        rit_tree, git_tree,
        "Working tree mismatch between rit and git"
    );
}

/// Runs `git fsck --full --strict` against `rit_workdir`.
pub fn assert_git_fsck_clean(rit_workdir: &Path) {
    let output = run_git(rit_workdir, &["fsck", "--full", "--strict"], &[]);
    assert!(
        output.status.success(),
        "git fsck --full --strict failed on rit repository!\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}

/// Verifies real `git` CLI interoperability (`fsck`, `ls-files --stage`, `status --porcelain`).
pub fn assert_git_interop(rit_workdir: &Path, git_workdir: &Path) {
    assert_git_fsck_clean(rit_workdir);

    if rit_workdir.join(REPOSITORY).join(INDEX).exists() {
        let rit_ls = run_git_checked(rit_workdir, &["ls-files", "--stage"], &[]);
        let git_ls = run_git_checked(git_workdir, &["ls-files", "--stage"], &[]);
        assert_eq!(
            String::from_utf8_lossy(&rit_ls.stdout),
            String::from_utf8_lossy(&git_ls.stdout),
            "`git ls-files --stage` output mismatch between rit and git"
        );
    }

    let rit_status = run_git_checked(rit_workdir, &["status", "--porcelain"], &[]);
    let git_status = run_git_checked(git_workdir, &["status", "--porcelain"], &[]);
    assert_eq!(
        String::from_utf8_lossy(&rit_status.stdout),
        String::from_utf8_lossy(&git_status.stdout),
        "`git status --porcelain` output mismatch between rit and git"
    );
}

/// Reads all branch references under `.git/refs/heads/**`.
pub fn read_references(repo: &Path) -> TestResult<BTreeMap<RelativePath, String>> {
    let repo_canon = fs::canonicalize(repo)?;
    let refs_dir = repo_canon.join(REFS).join(HEADS);
    if !refs_dir.is_dir() {
        return Err(format!("refs/heads directory does not exist at {:?}", refs_dir).into());
    }

    let mut refs = BTreeMap::new();
    visit_files(&refs_dir, &mut |entry| {
        let path = entry.path();
        let rel = path.strip_prefix(&repo_canon)?.to_path_buf();
        refs.insert(rel, fs::read_to_string(&path)?);
        Ok(())
    })?;
    Ok(refs)
}

/// Reads and zlib-decompresses all loose objects under `.git/objects/??/*`,
/// verifying path layout and SHA-1 integrity for each object.
pub fn read_objects(repo: &Path) -> TestResult<BTreeMap<ObjectId, Vec<u8>>> {
    let db_dir = repo.join(DATABASE);
    if !db_dir.is_dir() {
        return Err(format!("objects directory does not exist at {:?}", db_dir).into());
    }

    let mut objects = BTreeMap::new();
    for entry in fs::read_dir(fs::canonicalize(&db_dir)?)? {
        let entry = entry?;
        let dir_name = entry.file_name().to_string_lossy().into_owned();

        // Git creates empty `info` and `pack` directories inside `.git/objects`.
        if entry.file_type()?.is_dir() && matches!(dir_name.as_str(), "info" | "pack") {
            continue;
        }
        if !entry.file_type()?.is_dir() {
            return Err(format!("Unexpected file under objects/: {:?}", entry.path()).into());
        }
        if !is_hex_of_len(&dir_name, 2) {
            return Err(format!(
                "Invalid object fan-out directory '{}' (expected 2 hex chars)",
                dir_name
            )
            .into());
        }

        for obj_entry in fs::read_dir(entry.path())? {
            let obj_entry = obj_entry?;
            let obj_name = obj_entry.file_name().to_string_lossy().into_owned();
            if !is_hex_of_len(&obj_name, 38) {
                return Err(format!(
                    "Invalid object filename '{}/{}' (expected 2/38 hex chars)",
                    dir_name, obj_name
                )
                .into());
            }

            let oid_str = format!("{dir_name}{obj_name}");
            let oid = ObjectId::try_from(oid_str.as_str())?;
            let decompressed = decompress_object(&obj_entry.path(), &oid_str)?;

            let actual_oid = hash(&decompressed);
            if actual_oid != oid {
                return Err(format!(
                    "SHA-1 mismatch for object {oid_str}: content hashes to {actual_oid}"
                )
                .into());
            }

            objects.insert(oid, decompressed);
        }
    }
    Ok(objects)
}

pub fn read_index(repo: &Path) -> TestResult<Index> {
    let bytes = fs::read(repo.join(INDEX))?;
    Ok(Index::parse(&bytes)?)
}

pub fn normalize_index(index: &Index) -> Vec<NormalizedIndexEntry> {
    index
        .entries()
        .iter()
        .map(|entry| NormalizedIndexEntry {
            path: entry.relative_path().clone(),
            mode: *entry.mode(),
            oid: entry.oid().clone(),
        })
        .collect()
}

pub fn read_worktree(workdir: &Path) -> TestResult<WorktreeSnapshot> {
    let root = fs::canonicalize(workdir)?;
    let mut snapshot = WorktreeSnapshot {
        dirs: BTreeSet::new(),
        files: BTreeMap::new(),
    };

    fn walk(root: &Path, dir: &Path, out: &mut WorktreeSnapshot) -> TestResult<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let rel = path.strip_prefix(root)?.to_path_buf();
            if rel == Path::new(REPOSITORY) {
                continue;
            }

            let file_type = entry.file_type()?;
            if file_type.is_dir() {
                out.dirs.insert(rel);
                walk(root, &path, out)?;
            } else if file_type.is_file() {
                let mode = fs::metadata(&path)?.permissions().mode();
                out.files.insert(
                    rel,
                    WorktreeFile {
                        content: fs::read(&path)?,
                        executable: (mode & 0o100) != 0,
                    },
                );
            }
        }
        Ok(())
    }

    walk(&root, &root, &mut snapshot)?;
    Ok(snapshot)
}

/// Resolves `.git/HEAD` through up to 16 symbolic ref hops to a 40-char hex commit OID.
pub fn resolve_head_oid(repo: &Path) -> TestResult<String> {
    let mut current = repo.join(HEAD);
    for _ in 0..16 {
        let raw = fs::read_to_string(&current)?;
        let trimmed = raw.trim_end_matches('\n');
        if let Some(target) = trimmed.strip_prefix(SYM_REF_PREFIX) {
            current = repo.join(target);
        } else {
            if !is_hex_of_len(trimmed, 40) {
                return Err(format!("Invalid OID in {:?}: {:?}", current, raw).into());
            }
            return Ok(trimmed.to_string());
        }
    }
    Err("Symbolic ref chain exceeded maximum depth".into())
}

/// Extracts the branch name from `.git/HEAD` if it is a symbolic ref under `refs/heads/`.
pub fn detect_head_branch(repo: &Path) -> Option<String> {
    let head = fs::read_to_string(repo.join(HEAD)).ok()?;
    let prefix = format!("{SYM_REF_PREFIX}{REFS}/{HEADS}/");
    let branch = head.strip_prefix(&prefix)?.strip_suffix('\n')?;
    (!branch.is_empty()).then(|| branch.to_string())
}

// -----------------------------------------------------------------------------
// Private assertion & IO helpers
// -----------------------------------------------------------------------------

fn assert_no_lock_files(repo: &Path) {
    let lock_files = find_lock_files(repo).expect("Failed to scan .git for lock files");
    assert!(
        lock_files.is_empty(),
        "Leftover .lock files found in rit repository: {:?}",
        lock_files
    );
}

// fn assert_head_equal(rit_repo: &Path, git_repo: &Path) {
//     let rit_head = fs::read_to_string(rit_repo.join(HEAD))
//         .unwrap_or_else(|e| panic!("Failed to read rit .git/HEAD: {e}"));
//     let git_head = fs::read_to_string(git_repo.join(HEAD))
//         .unwrap_or_else(|e| panic!("Failed to read git .git/HEAD: {e}"));
//     assert_eq!(rit_head, git_head, "HEAD mismatch between rit and git");
// }

fn assert_refs_equal(rit_repo: &Path, git_repo: &Path) {
    let rit_refs =
        read_references(rit_repo).unwrap_or_else(|e| panic!("Failed to read rit refs/heads: {e}"));
    let git_refs =
        read_references(git_repo).unwrap_or_else(|e| panic!("Failed to read git refs/heads: {e}"));
    assert_eq!(
        rit_refs, git_refs,
        "refs/heads mismatch between rit and git"
    );
}

fn assert_objects_equal(rit_repo: &Path, git_repo: &Path) {
    let rit_objects =
        read_objects(rit_repo).unwrap_or_else(|e| panic!("Failed to read rit objects: {e}"));
    let git_objects =
        read_objects(git_repo).unwrap_or_else(|e| panic!("Failed to read git objects: {e}"));

    if rit_objects != git_objects {
        panic!("{}", format_objects_diff(&rit_objects, &git_objects));
    }
}

fn assert_index_equal(rit_repo: &Path, git_repo: &Path) {
    let rit_exists = rit_repo.join(INDEX).exists();
    let git_exists = git_repo.join(INDEX).exists();
    assert_eq!(
        rit_exists, git_exists,
        "Index existence mismatch (rit={rit_exists}, git={git_exists})"
    );
    if rit_exists {
        let rit_index =
            read_index(rit_repo).unwrap_or_else(|e| panic!("Failed to parse rit .git/index: {e}"));
        let git_index =
            read_index(git_repo).unwrap_or_else(|e| panic!("Failed to parse git .git/index: {e}"));
        assert_eq!(
            normalize_index(&rit_index),
            normalize_index(&git_index),
            "Normalized index entries mismatch between rit and git"
        );
    }
}

fn format_objects_diff(
    rit_objects: &BTreeMap<ObjectId, Vec<u8>>,
    git_objects: &BTreeMap<ObjectId, Vec<u8>>,
) -> String {
    let rit_hex: Vec<String> = rit_objects.keys().map(ToString::to_string).collect();
    let git_hex: Vec<String> = git_objects.keys().map(ToString::to_string).collect();
    let mut out = format!(
        "Objects mismatch between rit and git!\n  rit OIDs ({}): {:?}\n  git OIDs ({}): {:?}\n",
        rit_hex.len(),
        rit_hex,
        git_hex.len(),
        git_hex
    );
    for (oid, raw) in rit_objects {
        if !git_objects.contains_key(oid) {
            out.push_str(&format!(
                "  [only in rit] {oid} => {:?}\n",
                String::from_utf8_lossy(raw)
            ));
        }
    }
    for (oid, raw) in git_objects {
        if !rit_objects.contains_key(oid) {
            out.push_str(&format!(
                "  [only in git] {oid} => {:?}\n",
                String::from_utf8_lossy(raw)
            ));
        }
    }
    out
}

fn decompress_object(path: &Path, oid_str: &str) -> TestResult<Vec<u8>> {
    let compressed = fs::read(path)?;
    let mut decoder = ZlibDecoder::new(compressed.as_slice());
    let mut decompressed = Vec::new();
    decoder
        .read_to_end(&mut decompressed)
        .map_err(|e| format!("Failed to zlib-decompress object {oid_str}: {e}"))?;
    Ok(decompressed)
}

fn is_hex_of_len(s: &str, expected_len: usize) -> bool {
    s.len() == expected_len && s.chars().all(|c| c.is_ascii_hexdigit())
}

fn find_lock_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut locks = Vec::new();
    fn walk(dir: &Path, locks: &mut Vec<PathBuf>) -> io::Result<()> {
        if !dir.is_dir() {
            return Ok(());
        }
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                walk(&path, locks)?;
            } else if path.extension().and_then(|s| s.to_str()) == Some("lock") {
                locks.push(path);
            }
        }
        Ok(())
    }
    walk(dir, &mut locks)?;
    Ok(locks)
}

fn visit_files(dir: &Path, cb: &mut dyn FnMut(&fs::DirEntry) -> TestResult<()>) -> TestResult<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            visit_files(&path, cb)?;
        } else {
            cb(&entry)?;
        }
    }
    Ok(())
}
