use rit_common::RelativePath;
use std::path::Path;

#[test]
fn stores_simple_and_nested_relative_paths() {
    let file = RelativePath::new("README.md");
    assert_eq!(file.as_path(), Path::new("README.md"));
    assert_eq!(file.file_name().unwrap(), "README.md");

    let nested = RelativePath::new("src/object/tree.rs");
    assert_eq!(nested.as_path(), Path::new("src/object/tree.rs"));
    assert_eq!(nested.parent(), Some(Path::new("src/object")));
    assert_eq!(nested.file_name().unwrap(), "tree.rs");
}

#[test]
fn handles_dotfiles_spaces_and_unicode_paths() {
    for raw in [
        ".gitkeep",
        ".github/workflows/ci.yml",
        "dir with spaces/my file.txt",
        "한글/café_🚀.txt",
    ] {
        let rel = RelativePath::new(raw);
        assert_eq!(rel.as_path(), Path::new(raw));
    }
}

#[test]
fn empty_path_has_no_components() {
    let empty = RelativePath::new("");
    assert_eq!(empty.components().count(), 0);
}
