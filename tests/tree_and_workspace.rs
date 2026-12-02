mod common;

use common::{EMPTY_BLOB_OID, TestHarness, read_index, read_objects};
use rit::prelude::*;

#[test]
fn nested_directories_and_deep_hierarchy() {
    let th = TestHarness::new();
    th.init();

    th.write_file("root.txt", "root\n");
    th.write_file("a/1.txt", "level 1\n");
    th.write_file("a/b/2.txt", "level 2\n");
    th.write_file("a/b/c/d/e/leaf.txt", "deep leaf\n");
    th.write_file("a/sibling/s.txt", "sibling\n");
    th.write_file("x/y/z.txt", "another branch\n");
    th.commit("deep directory tree");

    // Modify one deeply nested leaf; unchanged subtrees (e.g. `x/y`) must still match git.
    th.write_file("a/b/c/d/e/leaf.txt", "updated deep leaf\n");
    th.commit("update deep leaf");
}

#[test]
fn empty_directories_are_ignored_and_pruned_when_emptied() {
    let th = TestHarness::new();
    th.init();

    // Empty directories must never appear in Git trees or index.
    th.create_dir("empty_top");
    th.create_dir("nested/empty/deep");
    th.write_file("tracked/keep.txt", "keep\n");
    th.write_file("will_empty/temp.txt", "temp\n");
    th.commit("commit with empty dirs present");

    // Deleting the last file inside `will_empty/` must prune `will_empty` from the root tree.
    th.remove_file("will_empty/temp.txt");
    th.commit("prune emptied directory");
}

#[test]
fn git_tree_sorting_order_files_vs_directories() {
    // In Git tree objects, directory entries sort as if they had a trailing '/'.
    // ASCII order: '-' (45) < '.' (46) < '/' (47) < '0' (48) < '_' (95)
    // Expected order: "foo-bar" < "foo.txt" < "foo/" < "foo0" < "foo_bar"
    let th = TestHarness::new();
    th.init();

    th.write_file("foo_bar", "underscore\n");
    th.write_file("foo0", "digit\n");
    th.write_file("foo/inside.txt", "dir child\n");
    th.write_file("foo.txt", "dot\n");
    th.write_file("foo-bar", "hyphen\n");

    // Same ordering inside a nested subtree.
    th.write_file("sub/a_b", "1");
    th.write_file("sub/a0", "2");
    th.write_file("sub/a/child", "3");
    th.write_file("sub/a.b", "4");
    th.write_file("sub/a-b", "5");

    th.commit("verify canonical git tree sorting");
}

#[test]
fn file_mode_normalization_regular_and_executable() {
    let th = TestHarness::new();
    th.init();

    // Non-executable regular files normalize to 100644 in Git.
    for (name, mode) in [
        ("m600.txt", 0o600),
        ("m644.txt", 0o644),
        ("m664.txt", 0o664),
        ("m444.txt", 0o444),
    ] {
        th.write_file(name, name);
        th.set_mode(name, mode);
    }

    // User-executable regular files normalize to 100755 in Git.
    for (name, mode) in [("m700.sh", 0o700), ("m711.sh", 0o711)] {
        th.write_file(name, format!("#!/bin/sh\necho {name}\n"));
        th.set_mode(name, mode);
    }
    th.write_executable("bin/run.sh", "#!/bin/sh\necho 755\n");

    th.commit("file modes normalized");

    // Restore write bit on 0o444 file for clean teardown.
    th.set_mode("m444.txt", 0o644);
}

#[test]
fn mode_only_change_updates_tree_and_index_reusing_blob() {
    let th = TestHarness::new();
    th.init();

    th.write_file("script.sh", "#!/bin/sh\necho hi\n");
    th.set_mode("script.sh", 0o644);
    th.commit("add non-executable script");

    // Flip only the executable bit without modifying file bytes.
    th.set_mode("script.sh", 0o755);
    th.commit("make script executable");

    th.set_mode("script.sh", 0o644);
    th.commit("remove executable bit");
}

#[test]
fn file_replaced_by_directory_and_directory_replaced_by_file() {
    let th = TestHarness::new();
    th.init();

    // Commit 1: `entry` is a regular file.
    th.write_file("entry", "i am a regular file\n");
    th.write_file("other.txt", "unchanged\n");
    th.commit("entry is a file");

    // Commit 2: replace file `entry` with directory `entry/child.txt`.
    th.remove_file("entry");
    th.write_file("entry/child.txt", "now inside a directory\n");
    th.commit("entry becomes a directory");

    // Commit 3: replace directory `entry/` back with regular file `entry`.
    th.remove_dir_all("entry");
    th.write_file("entry", "regular file again\n");
    th.commit("entry becomes a file again");
}

#[test]
fn empty_binary_and_large_files() {
    let th = TestHarness::new();
    th.init();

    // 1. 0-byte empty file
    th.write_file("empty.bin", b"");

    // 2. Binary file containing every byte 0x00..=0xFF, NULs, and invalid UTF-8
    let mut all_bytes: Vec<u8> = (0u8..=255).collect();
    all_bytes.extend_from_slice(&[0x00, 0xff, 0xfe, 0x00, b'b', b'l', b'o', b'b', 0x00]);
    th.write_file("binary.dat", &all_bytes);

    // 3. Large deterministic payload (~512 KiB)
    let large: Vec<u8> = (0..524_288u32)
        .map(|i| (i.wrapping_mul(31).wrapping_add(17) & 0xff) as u8)
        .collect();
    th.write_file("large.bin", &large);

    th.commit("empty, binary, and large blobs");

    let empty_blob_oid = ObjectId::try_from(EMPTY_BLOB_OID).unwrap();
    let objects = read_objects(&th.rit_repo()).unwrap();
    assert_eq!(
        objects.get(&empty_blob_oid).map(Vec::as_slice),
        Some(b"blob 0\0".as_slice()),
        "Empty blob object must match canonical Git OID and payload"
    );
}

#[test]
fn special_hidden_unicode_and_long_filenames() {
    let th = TestHarness::new();
    th.init();

    th.write_file("hello world.txt", "spaces in root name\n");
    th.write_file("dir with spaces/my file.txt", "spaces in dir and file\n");
    th.write_file(".env", "SECRET=1\n");
    th.write_file(".hidden_dir/.secret", "hidden\n");
    th.write_file("..double_dot", "two leading dots\n");
    th.write_file("한글파일.txt", "korean filename\n");
    th.write_file("café/naïve_🚀.txt", "unicode path\n");
    th.write_file("a+b=c,d;e@f#g.txt", "punctuation\n");
    th.write_file(format!("long_dir/{}.txt", "x".repeat(120)), "long path\n");

    th.commit("special and unicode filenames");
}

#[test]
fn dot_git_directory_is_never_committed_but_dot_git_prefixed_files_are() {
    let th = TestHarness::new();
    th.init();

    // Only `.git` itself is ignored; `.git*` files and `.github/**` must be tracked.
    th.write_file(".gitkeep", "");
    th.write_file(".gitattributes", "* text=auto\n");
    th.write_file(".github/workflows/ci.yml", "name: CI\n");
    th.write_file("src/app.txt", "app\n");
    th.commit("first commit");

    // Second commit after `.git/index`, `.git/objects/*`, and `.git/refs/heads/*` exist.
    th.write_file("src/app.txt", "app v2\n");
    th.commit("second commit");

    let index = read_index(&th.rit_repo()).unwrap();
    for entry in index.entries() {
        let first_component = entry
            .relative_path()
            .components()
            .next()
            .unwrap()
            .as_os_str()
            .to_string_lossy();
        assert_ne!(
            first_component,
            ".git",
            "Internal .git entry leaked into index: {:?}",
            entry.relative_path()
        );
    }
}

#[test]
fn rename_and_move_files_across_directories() {
    let th = TestHarness::new();
    th.init();

    th.write_file("old.txt", "moved content\n");
    th.write_file("a/b/deep.txt", "deep moved content\n");
    th.commit("before rename");

    th.rename("old.txt", "new.txt");
    th.rename("a/b/deep.txt", "c/d/deep.txt");
    th.commit("after rename and cross-dir move");
}

#[test]
fn index_entry_padding_covers_all_mod_8_path_lengths() {
    // Git index v2 fixed entry fields take 62 bytes (62 % 8 == 6).
    // Lengths 1..=16 cover every residue class mod 8, including len == 2 and len == 10
    // where (62 + len) % 8 == 0 and 8 NUL bytes (1 terminator + 7 padding) are required.
    let th = TestHarness::new();
    th.init();

    for len in 1..=16 {
        th.write_file("a".repeat(len), format!("len={len}\n"));
    }

    th.commit("all mod-8 index entry lengths");
}

#[test]
fn many_files_with_ascii_case_and_symbol_sorting() {
    // Verifies unsigned-byte lexicographical sorting:
    // '0' (48) < 'A' (65) < 'Z' (90) < '_' (95) < 'a' (97) < 'z' (122).
    let th = TestHarness::new();
    th.init();

    for (i, prefix) in ["0", "9", "A", "M", "Z", "_", "a", "m", "z"]
        .iter()
        .enumerate()
    {
        for j in 0..8 {
            th.write_file(format!("{prefix}_{j:02}.txt"), format!("item {i}-{j}\n"));
        }
    }
    th.write_file("DirA/file.txt", "upper dir\n");
    th.write_file("dira/file.txt", "lower dir\n");

    th.commit("many files sorted");
}
