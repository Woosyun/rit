use rit_database::{Blob, Database, EntryMode, Object, Tree, TreeEntry};
use std::fs;
use test_utils::{assert_git_fsck_clean, decompress_zlib, find_lock_files, git, temp_dir};

#[test]
fn store_writes_2_38_fanout_zlib_object_readable_by_git() {
    let dir = temp_dir("rit-db-store-git");
    git(dir.path(), &["init", "-b", "main"]);

    let objects_dir = dir.path().join(".git/objects");
    let db = Database::new(objects_dir.clone());

    let oid = db.store(Blob::new(b"hello\n".to_vec()).into()).unwrap();
    let hex = oid.to_string();
    assert_eq!(hex, "ce013625030ba8dba906f756967f9e9ca394464a");

    // Stored under `<objects>/<2hex>/<38hex>` with no leftover `.lock` files.
    let object_path = objects_dir.join(&hex[..2]).join(&hex[2..]);
    assert!(object_path.is_file());
    assert!(find_lock_files(&objects_dir).unwrap().is_empty());

    // Zlib-decompressed payload matches Git's loose object format.
    let raw = decompress_zlib(&fs::read(&object_path).unwrap()).unwrap();
    assert_eq!(raw, b"blob 6\0hello\n");

    // Real git reads and validates the object written by `rit-database`.
    assert_eq!(git(dir.path(), &["cat-file", "-t", &hex]).trim(), "blob");
    assert_eq!(git(dir.path(), &["cat-file", "-p", &hex]), "hello\n");
    assert_git_fsck_clean(dir.path());
}

#[test]
fn store_is_idempotent_for_identical_objects() {
    let dir = temp_dir("rit-db-idempotent");
    let db = Database::new(dir.path().to_path_buf());

    let first = db
        .store(Blob::new(b"same content".to_vec()).into())
        .unwrap();
    let second = db
        .store(Blob::new(b"same content".to_vec()).into())
        .unwrap();

    assert_eq!(first, second);
    assert!(find_lock_files(dir.path()).unwrap().is_empty());
}

#[test]
fn store_handles_large_binary_payload_and_git_reads_it_back() {
    let dir = temp_dir("rit-db-large");
    git(dir.path(), &["init", "-b", "main"]);

    let payload: Vec<u8> = (0..262_144u32)
        .map(|i| (i.wrapping_mul(31).wrapping_add(17) & 0xff) as u8)
        .collect();

    let db = Database::new(dir.path().join(".git/objects"));
    let oid = db.store(Blob::new(payload.clone()).into()).unwrap();
    let hex = oid.to_string();

    let raw = decompress_zlib(
        &fs::read(
            dir.path()
                .join(".git/objects")
                .join(&hex[..2])
                .join(&hex[2..]),
        )
        .unwrap(),
    )
    .unwrap();
    let parsed = Object::try_from(rit_database::ObjectRaw::new(raw)).unwrap();
    assert_eq!(parsed.data, payload);

    assert_git_fsck_clean(dir.path());
}

#[test]
fn store_multiple_blobs_and_tree_into_same_database() {
    let dir = temp_dir("rit-db-multi");
    let db = Database::new(dir.path().to_path_buf());

    let blob_a = db.store(Blob::new(b"alpha".to_vec()).into()).unwrap();
    let blob_b = db.store(Blob::new(b"beta".to_vec()).into()).unwrap();
    let tree = Tree::new(vec![
        TreeEntry::new(EntryMode::ReadonlyFile, blob_a.clone(), "a.txt".into()),
        TreeEntry::new(EntryMode::ExecutableFile, blob_b.clone(), "b.sh".into()),
    ]);
    let tree_oid = db.store(tree.into()).unwrap();

    for oid in [blob_a, blob_b, tree_oid] {
        let hex = oid.to_string();
        assert!(dir.path().join(&hex[..2]).join(&hex[2..]).is_file());
    }
    assert!(find_lock_files(dir.path()).unwrap().is_empty());
}
