use rit_workspace::Workspace;
use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use test_utils::temp_dir;

fn list_sorted(ws: &Workspace) -> BTreeSet<PathBuf> {
    ws.list_files().unwrap().into_iter().collect()
}

#[test]
fn empty_workspace_returns_no_files() {
    let dir = temp_dir("rit-ws-empty");
    let ws = Workspace::new(dir.path());
    assert!(list_sorted(&ws).is_empty());
}

#[test]
fn lists_nested_files_as_relative_paths() {
    let dir = temp_dir("rit-ws-nested");
    let root = dir.path();

    fs::write(root.join("root.txt"), "root").unwrap();
    fs::create_dir_all(root.join("a/b/c")).unwrap();
    fs::write(root.join("a/1.txt"), "1").unwrap();
    fs::write(root.join("a/b/c/leaf.txt"), "leaf").unwrap();

    let expected = BTreeSet::from([
        PathBuf::from("root.txt"),
        PathBuf::from("a/1.txt"),
        PathBuf::from("a/b/c/leaf.txt"),
    ]);
    assert_eq!(list_sorted(&Workspace::new(root)), expected);
}

#[test]
fn ignores_empty_directories() {
    let dir = temp_dir("rit-ws-empty-dirs");
    let root = dir.path();

    fs::create_dir_all(root.join("empty_top")).unwrap();
    fs::create_dir_all(root.join("nested/empty/deep")).unwrap();
    fs::create_dir_all(root.join("tracked")).unwrap();
    fs::write(root.join("tracked/file.txt"), "ok").unwrap();

    let expected = BTreeSet::from([PathBuf::from("tracked/file.txt")]);
    assert_eq!(list_sorted(&Workspace::new(root)), expected);
}

#[test]
fn skips_file_dir_and_dangling_symlinks() {
    let dir = temp_dir("rit-ws-symlinks");
    let root = dir.path();

    fs::write(root.join("real.txt"), "data").unwrap();
    fs::create_dir_all(root.join("sub")).unwrap();
    fs::write(root.join("sub/inner.txt"), "inner").unwrap();

    // File symlink, directory cycle symlink, and broken/dangling symlink.
    symlink(root.join("real.txt"), root.join("file_link")).unwrap();
    symlink(root, root.join("sub/loop_link")).unwrap();
    symlink(root.join("does_not_exist"), root.join("dangling_link")).unwrap();

    let expected = BTreeSet::from([PathBuf::from("real.txt"), PathBuf::from("sub/inner.txt")]);
    assert_eq!(list_sorted(&Workspace::new(root)), expected);
}

#[test]
fn handles_dotfiles_spaces_and_unicode_filenames() {
    let dir = temp_dir("rit-ws-special");
    let root = dir.path();

    let paths = [
        ".env",
        ".hidden/secret.txt",
        "hello world.txt",
        "dir with spaces/my file.txt",
        "한글/café_🚀.txt",
    ];
    for rel in paths {
        let full = root.join(rel);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(full, "x").unwrap();
    }

    let expected: BTreeSet<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    assert_eq!(list_sorted(&Workspace::new(root)), expected);
}

#[test]
fn excludes_dot_git_directory_but_includes_dot_git_prefixed_files() {
    let dir = temp_dir("rit-ws-dotgit");
    let root = dir.path();

    // Internal `.git/` metadata must never be listed as workspace files.
    fs::create_dir_all(root.join(".git/objects/aa")).unwrap();
    fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(root.join(".git/objects/aa/bb"), "obj").unwrap();

    // Files whose names merely start with `.git` MUST still be listed.
    fs::write(root.join(".gitkeep"), "").unwrap();
    fs::write(root.join(".gitattributes"), "* text=auto\n").unwrap();
    fs::create_dir_all(root.join(".github/workflows")).unwrap();
    fs::write(root.join(".github/workflows/ci.yml"), "name: CI\n").unwrap();
    fs::write(root.join("app.txt"), "hi").unwrap();

    let expected = BTreeSet::from([
        PathBuf::from(".gitkeep"),
        PathBuf::from(".gitattributes"),
        PathBuf::from(".github/workflows/ci.yml"),
        PathBuf::from("app.txt"),
    ]);
    assert_eq!(list_sorted(&Workspace::new(root)), expected);
}

#[test]
fn returns_error_for_nonexistent_directory() {
    let dir = temp_dir("rit-ws-missing");
    let ws = Workspace::new(dir.path().join("does-not-exist"));
    assert!(ws.list_files().is_err());
}
