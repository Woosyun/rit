use rit_database::database::hash;
use rit_database::{
    Author, Blob, Commit, EntryMode, Object, ObjectId, ObjectKind, ObjectRaw, Tree, TreeEntry,
};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use test_utils::{
    DEFAULT_AUTHOR, EMPTY_BLOB_OID, EMPTY_TREE_OID, commit_env, git, git_with_env, read_objects,
    resolve_head_oid, temp_dir,
};

#[test]
fn blob_matches_canonical_git_hashes_and_roundtrips_binary_with_nulls() {
    // 1. Canonical empty blob
    let empty_raw = ObjectRaw::from(Object::from(Blob::new(vec![])));
    assert_eq!(empty_raw.data, b"blob 0\0");
    assert_eq!(hash(&empty_raw.data).to_string(), EMPTY_BLOB_OID);

    // 2. Canonical "hello\n" blob
    let hello_raw = ObjectRaw::from(Object::from(Blob::new(b"hello\n".to_vec())));
    assert_eq!(hello_raw.data, b"blob 6\0hello\n");
    assert_eq!(
        hash(&hello_raw.data).to_string(),
        "ce013625030ba8dba906f756967f9e9ca394464a"
    );

    // 3. Binary payload containing every byte 0x00..=0xFF and embedded NULs roundtrips cleanly.
    let mut payload: Vec<u8> = (0u8..=255).collect();
    payload.extend_from_slice(b"\0tail\0");

    let raw = ObjectRaw::from(Object::from(Blob::new(payload.clone())));
    let parsed = Object::try_from(raw).unwrap();
    assert!(matches!(parsed.kind, ObjectKind::Blob));
    assert_eq!(parsed.size, payload.len() as u32);
    assert_eq!(parsed.data, payload);
}

#[test]
fn object_try_from_rejects_malformed_raw_objects() {
    let malformed: &[&[u8]] = &[
        b"",
        b"blob 5",                 // missing NUL separator
        b"blob5\0hello",           // missing space separator
        b"blob\0 5",               // NUL appears before space
        b"unknown 5\0hello",       // unsupported object kind
        b"blob abc\0hello",        // non-numeric size
        b"blob 99999999999\0data", // size overflows u32
    ];

    for bytes in malformed {
        assert!(
            Object::try_from(ObjectRaw::new(bytes.to_vec())).is_err(),
            "Object::try_from should reject {:?}",
            String::from_utf8_lossy(bytes)
        );
    }
}

#[test]
fn entry_mode_conversions_and_directory_sorting() {
    assert_eq!(
        EntryMode::try_from(0o100644).unwrap(),
        EntryMode::ReadonlyFile
    );
    assert_eq!(
        EntryMode::try_from(0o100755).unwrap(),
        EntryMode::ExecutableFile
    );
    assert_eq!(EntryMode::try_from(0o040000).unwrap(), EntryMode::Directory);

    for invalid in [0, 0o100600, 0o100777, 0o120000] {
        assert!(
            EntryMode::try_from(invalid).is_err(),
            "EntryMode::try_from should reject {invalid:#o}"
        );
    }

    // In Git, directories sort as if suffixed with '/':
    // '-' (45) < '.' (46) < '/' (47) < '0' (48) < '_' (95)
    let oid = ObjectId::from([0x11; 20]);
    let mut entries = [
        TreeEntry::new(EntryMode::ReadonlyFile, oid.clone(), "foo_bar".into()),
        TreeEntry::new(EntryMode::ReadonlyFile, oid.clone(), "foo0".into()),
        TreeEntry::new(EntryMode::Directory, oid.clone(), "foo".into()),
        TreeEntry::new(EntryMode::ReadonlyFile, oid.clone(), "foo.txt".into()),
        TreeEntry::new(EntryMode::ReadonlyFile, oid, "foo-bar".into()),
    ];
    entries.sort();

    let names: Vec<&str> = entries.iter().map(TreeEntry::base_name).collect();
    assert_eq!(names, vec!["foo-bar", "foo.txt", "foo", "foo0", "foo_bar"]);
}

#[test]
fn empty_tree_matches_canonical_git_oid() {
    let raw = ObjectRaw::from(Object::from(Tree::default()));
    assert_eq!(raw.data, b"tree 0\0");
    assert_eq!(hash(&raw.data).to_string(), EMPTY_TREE_OID);
}

#[test]
fn serialized_tree_matches_real_git_tree_bytes() {
    // Build the exact same tree using real `git` as our reference oracle.
    let dir = temp_dir("rit-db-tree-oracle");
    let root = dir.path();
    let env = commit_env(DEFAULT_AUTHOR, DEFAULT_AUTHOR);

    git(root, &["init", "-b", "main"]);
    fs::write(root.join("foo-bar"), "a").unwrap();
    fs::create_dir(root.join("foo")).unwrap();
    fs::write(root.join("foo/inside"), "b").unwrap();
    let exe = root.join("foo0");
    fs::write(&exe, "c").unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();

    git_with_env(root, &["add", "-A"], &env);
    git_with_env(root, &["commit", "-m", "tree test"], &env);

    // Fetch exact OIDs for each entry from git and construct the equivalent `Tree`.
    let foo_bar_oid = ObjectId::try_from(git(root, &["rev-parse", "HEAD:foo-bar"]).trim()).unwrap();
    let foo_dir_oid = ObjectId::try_from(git(root, &["rev-parse", "HEAD:foo"]).trim()).unwrap();
    let foo0_oid = ObjectId::try_from(git(root, &["rev-parse", "HEAD:foo0"]).trim()).unwrap();
    let root_tree_oid = git(root, &["rev-parse", "HEAD^{tree}"]).trim().to_string();

    let git_objects = read_objects(&root.join(".git")).unwrap();
    let expected_raw = &git_objects[&root_tree_oid];

    let tree = Tree::new(vec![
        TreeEntry::new(EntryMode::ExecutableFile, foo0_oid, "foo0".into()),
        TreeEntry::new(EntryMode::Directory, foo_dir_oid, "foo".into()),
        TreeEntry::new(EntryMode::ReadonlyFile, foo_bar_oid, "foo-bar".into()),
    ]);
    let actual_raw = ObjectRaw::from(Object::from(tree));

    assert_eq!(actual_raw.data, *expected_raw);
    assert_eq!(hash(&actual_raw.data).to_string(), root_tree_oid);
}

#[test]
fn serialized_commit_matches_real_git_commit_bytes() {
    let dir = temp_dir("rit-db-commit-oracle");
    let root = dir.path();
    let env = commit_env(DEFAULT_AUTHOR, DEFAULT_AUTHOR);

    git(root, &["init", "-b", "main"]);
    git_with_env(
        root,
        &["commit", "--allow-empty", "--cleanup=verbatim", "-m", "c1"],
        &env,
    );
    let parent_hex = resolve_head_oid(&root.join(".git")).unwrap();

    git_with_env(
        root,
        &["commit", "--allow-empty", "--cleanup=verbatim", "-m", "c2"],
        &env,
    );
    let expected_commit_hex = resolve_head_oid(&root.join(".git")).unwrap();
    let git_objects = read_objects(&root.join(".git")).unwrap();
    let expected_raw = &git_objects[&expected_commit_hex];

    let author = Author::new(DEFAULT_AUTHOR.0.into(), DEFAULT_AUTHOR.1.into(), 0);
    let commit = Commit::new(
        ObjectId::try_from(EMPTY_TREE_OID).unwrap(),
        ObjectId::try_from(parent_hex.as_str()).unwrap(),
        author.clone(),
        author,
        "c2\n".into(),
    );
    let actual_raw = ObjectRaw::from(Object::from(&commit));

    assert_eq!(actual_raw.data, *expected_raw);
    assert_eq!(hash(&actual_raw.data).to_string(), expected_commit_hex);
}
