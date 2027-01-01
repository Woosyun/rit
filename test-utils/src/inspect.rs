use crate::git::{git, run_git};
use flate2::read::ZlibDecoder;
use sha1::{Digest, Sha1};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::{fs, io};

/// Canonical Git OIDs for empty blob (`blob 0\0`) and empty tree (`tree 0\0`).
pub const EMPTY_BLOB_OID: &str = "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391";
pub const EMPTY_TREE_OID: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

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

/// Computes the 40-character lowercase SHA-1 hex digest of `bytes`.
pub fn sha1_hex(bytes: &[u8]) -> String {
    let digest = Sha1::digest(bytes);
    let mut hex = String::with_capacity(40);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

/// Decompresses zlib-encoded bytes.
pub fn decompress_zlib(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let mut decoder = ZlibDecoder::new(bytes);
    let mut out = Vec::new();
    decoder.read_to_end(&mut out)?;
    Ok(out)
}

/// Reads all branch references under `<repo>/refs/heads/**` keyed by repo-relative path.
pub fn read_references(repo: &Path) -> io::Result<BTreeMap<PathBuf, String>> {
    let repo_canon = fs::canonicalize(repo)?;
    let heads_dir = repo_canon.join("refs").join("heads");
    if !heads_dir.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("refs/heads does not exist at {heads_dir:?}"),
        ));
    }

    let mut refs = BTreeMap::new();
    walk_files(&heads_dir, &mut |path| {
        let rel = path
            .strip_prefix(&repo_canon)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?
            .to_path_buf();
        refs.insert(rel, fs::read_to_string(path)?);
        Ok(())
    })?;
    Ok(refs)
}

/// Reads and decompresses all loose objects under `<repo>/objects/??/*`,
/// verifying `2/38` hex fan-out layout and SHA-1 integrity for every object.
pub fn read_objects(repo: &Path) -> io::Result<BTreeMap<String, Vec<u8>>> {
    let objects_dir = repo.join("objects");
    if !objects_dir.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("objects directory does not exist at {objects_dir:?}"),
        ));
    }

    let mut objects = BTreeMap::new();
    for dir_entry in fs::read_dir(fs::canonicalize(&objects_dir)?)? {
        let dir_entry = dir_entry?;
        let fanout = dir_entry.file_name().to_string_lossy().into_owned();

        // Real git creates empty `info` and `pack` directories under `.git/objects`.
        if dir_entry.file_type()?.is_dir() && matches!(fanout.as_str(), "info" | "pack") {
            continue;
        }
        if !dir_entry.file_type()?.is_dir() || !is_hex_of_len(&fanout, 2) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("unexpected entry in objects/: {fanout:?}"),
            ));
        }

        for obj_entry in fs::read_dir(dir_entry.path())? {
            let obj_entry = obj_entry?;
            let rest = obj_entry.file_name().to_string_lossy().into_owned();
            if !is_hex_of_len(&rest, 38) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("invalid loose object filename: {fanout}/{rest}"),
                ));
            }

            let oid = format!("{fanout}{rest}");
            let raw = decompress_zlib(&fs::read(obj_entry.path())?)?;
            let actual_oid = sha1_hex(&raw);
            if actual_oid != oid {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("SHA-1 mismatch for {oid}: content hashes to {actual_oid}"),
                ));
            }
            objects.insert(oid, raw);
        }
    }
    Ok(objects)
}

/// Snapshots all files (content + executable bit) and subdirectories in `workdir`, excluding `.git`.
pub fn read_worktree(workdir: &Path) -> io::Result<WorktreeSnapshot> {
    let root = fs::canonicalize(workdir)?;
    let mut snapshot = WorktreeSnapshot {
        dirs: BTreeSet::new(),
        files: BTreeMap::new(),
    };

    fn walk(root: &Path, dir: &Path, out: &mut WorktreeSnapshot) -> io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let rel = path
                .strip_prefix(root)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?
                .to_path_buf();
            if rel == Path::new(".git") {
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

/// Follows `<repo>/HEAD` through symbolic refs (up to 16 hops) and returns the 40-char hex OID.
pub fn resolve_head_oid(repo: &Path) -> io::Result<String> {
    let mut current = repo.join("HEAD");
    for _ in 0..16 {
        let raw = fs::read_to_string(&current)?;
        let trimmed = raw.trim_end_matches('\n');
        if let Some(target) = trimmed.strip_prefix("ref: ") {
            current = repo.join(target);
        } else if is_hex_of_len(trimmed, 40) {
            return Ok(trimmed.to_string());
        } else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("invalid OID in {current:?}: {raw:?}"),
            ));
        }
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        "symbolic ref chain exceeded maximum depth",
    ))
}

/// Finds any leftover `*.lock` files anywhere under `dir`.
pub fn find_lock_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut locks = Vec::new();
    walk_files(dir, &mut |path| {
        if path.extension().and_then(|s| s.to_str()) == Some("lock") {
            locks.push(path.to_path_buf());
        }
        Ok(())
    })?;
    Ok(locks)
}

/// Asserts that `git fsck --full --strict` passes on `workdir`.
pub fn assert_git_fsck_clean(workdir: &Path) {
    let output = run_git(workdir, &["fsck", "--full", "--strict"], &[]);
    assert!(
        output.status.success(),
        "git fsck --full --strict failed in {workdir:?}\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}

/// Asserts full repository state equivalence and `git` CLI interoperability
/// between a `rit` workdir and a reference `git` workdir.
pub fn assert_repo_state_equal(rit_workdir: &Path, git_workdir: &Path) {
    let rit_repo = rit_workdir.join(".git");
    let git_repo = git_workdir.join(".git");

    // 1. No leftover `.lock` files.
    let locks = find_lock_files(&rit_repo).expect("failed to scan .git for lock files");
    assert!(locks.is_empty(), "leftover .lock files found: {locks:?}");

    // 2. Identical HEAD.
    let rit_head = fs::read_to_string(rit_repo.join("HEAD")).expect("failed to read rit HEAD");
    let git_head = fs::read_to_string(git_repo.join("HEAD")).expect("failed to read git HEAD");
    assert_eq!(rit_head, git_head, "HEAD mismatch");

    // 3. Identical branch refs under refs/heads/**.
    let rit_refs = read_references(&rit_repo).expect("failed to read rit refs/heads");
    let git_refs = read_references(&git_repo).expect("failed to read git refs/heads");
    assert_eq!(rit_refs, git_refs, "refs/heads mismatch");

    // 4. Identical decompressed objects (with verified SHA-1 integrity).
    let rit_objects = read_objects(&rit_repo).expect("failed to read rit objects");
    let git_objects = read_objects(&git_repo).expect("failed to read git objects");
    assert_eq!(rit_objects, git_objects, "object database mismatch");

    // 5. Real git accepts the repository, index, and working-tree status identically.
    assert_git_fsck_clean(rit_workdir);
    assert_eq!(
        rit_repo.join("index").exists(),
        git_repo.join("index").exists(),
        "index existence mismatch"
    );
    if rit_repo.join("index").exists() {
        assert_eq!(
            git(rit_workdir, &["ls-files", "--stage"]),
            git(git_workdir, &["ls-files", "--stage"]),
            "`git ls-files --stage` mismatch"
        );
    }
    assert_eq!(
        git(rit_workdir, &["status", "--porcelain"]),
        git(git_workdir, &["status", "--porcelain"]),
        "`git status --porcelain` mismatch"
    );
}

/// Asserts that both workdirs have identical files, executable bits, and directories.
pub fn assert_worktree_equal(rit_workdir: &Path, git_workdir: &Path) {
    let rit_tree = read_worktree(rit_workdir).expect("failed to read rit worktree");
    let git_tree = read_worktree(git_workdir).expect("failed to read git worktree");
    assert_eq!(rit_tree, git_tree, "working tree mismatch");
}

fn is_hex_of_len(s: &str, len: usize) -> bool {
    s.len() == len && s.chars().all(|c| c.is_ascii_hexdigit())
}

fn walk_files(dir: &Path, visit: &mut dyn FnMut(&Path) -> io::Result<()>) -> io::Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            walk_files(&path, visit)?;
        } else {
            visit(&path)?;
        }
    }
    Ok(())
}
