use rit_lock::LockFile;
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::sync::{Arc, Barrier};
use std::thread;
use test_utils::temp_dir;

#[test]
fn hold_write_commit_replaces_target_atomically() {
    let dir = temp_dir("rit-lock-atomic");
    let target = dir.path().join("HEAD");
    let lock_path = dir.path().join("HEAD.lock");
    fs::write(&target, "old\n").unwrap();

    let mut lock = LockFile::new(&target);
    lock.hold().unwrap();
    lock.write_all(b"new\n").unwrap();
    lock.flush().unwrap();

    // Before commit: target still holds old contents while `.lock` exists.
    assert!(lock_path.exists());
    assert_eq!(fs::read_to_string(&target).unwrap(), "old\n");

    lock.commit().unwrap();

    // After commit: target has new contents and `.lock` is gone.
    assert!(!lock_path.exists());
    assert_eq!(fs::read_to_string(&target).unwrap(), "new\n");
}

#[test]
fn creates_new_target_file_on_commit() {
    let dir = temp_dir("rit-lock-create");
    let target = dir.path().join("index");

    let mut lock = LockFile::new(&target);
    lock.hold().unwrap();
    assert!(!target.exists());

    lock.write_all(b"DIRC").unwrap();
    lock.commit().unwrap();

    assert_eq!(fs::read(&target).unwrap(), b"DIRC");
    assert!(!dir.path().join("index.lock").exists());
}

#[test]
fn appends_lock_extension_without_replacing_existing_extensions() {
    let dir = temp_dir("rit-lock-ext");

    for (file_name, expected_lock) in [
        ("HEAD", "HEAD.lock"),
        ("config.toml", "config.toml.lock"),
        ("archive.tar.gz", "archive.tar.gz.lock"),
    ] {
        let target = dir.path().join(file_name);
        let lock_path = dir.path().join(expected_lock);

        let mut lock = LockFile::new(&target);
        lock.hold().unwrap();
        assert!(lock_path.exists(), "expected {expected_lock} to exist");
        lock.write_all(b"ok").unwrap();
        lock.commit().unwrap();

        assert!(!lock_path.exists());
        assert_eq!(fs::read(&target).unwrap(), b"ok");
    }
}

#[test]
fn second_hold_fails_and_unheld_drop_does_not_delete_active_lock() {
    let dir = temp_dir("rit-lock-double");
    let target = dir.path().join("index");
    let lock_path = dir.path().join("index.lock");
    fs::write(&target, b"original").unwrap();

    {
        let mut first = LockFile::new(&target);
        first.hold().unwrap();
        first.write_all(b"uncommitted").unwrap();

        let mut second = LockFile::new(&target);
        let err = second.hold().unwrap_err();
        assert_eq!(err.kind(), ErrorKind::AlreadyExists);

        // Dropping the unheld lock must not touch the first holder's `.lock` file.
        drop(second);
        assert!(lock_path.exists());
    }

    // Dropping the held lock without committing cleans up `.lock` and preserves original target.
    assert!(!lock_path.exists());
    assert_eq!(fs::read(&target).unwrap(), b"original");

    // Re-acquiring works cleanly afterwards.
    let mut third = LockFile::new(&target);
    third.hold().unwrap();
    third.write_all(b"committed").unwrap();
    third.commit().unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"committed");
}

#[test]
fn commit_without_hold_returns_permission_denied() {
    let dir = temp_dir("rit-lock-no-hold");
    let target = dir.path().join("ref");

    let err = LockFile::new(&target).commit().unwrap_err();
    assert_eq!(err.kind(), ErrorKind::PermissionDenied);
    assert!(!target.exists());
}

#[test]
fn write_and_read_without_hold_are_noops() {
    let dir = temp_dir("rit-lock-unheld-io");
    let target = dir.path().join("ref");
    let mut lock = LockFile::new(&target);

    assert_eq!(lock.write(b"ignored").unwrap(), 0);
    lock.flush().unwrap();

    let mut buf = [0u8; 8];
    assert_eq!(lock.read(&mut buf).unwrap(), 0);
    assert!(!target.exists());
    assert!(!dir.path().join("ref.lock").exists());
}

#[test]
fn hold_fails_when_parent_directory_does_not_exist() {
    let dir = temp_dir("rit-lock-missing-parent");
    let target = dir.path().join("missing/dir/ref");

    let err = LockFile::new(&target).hold().unwrap_err();
    assert_eq!(err.kind(), ErrorKind::NotFound);
}

#[test]
fn concurrent_threads_achieve_mutual_exclusion_without_corruption() {
    let dir = temp_dir("rit-lock-threads");
    let target = Arc::new(dir.path().join("shared_ref"));
    let threads = 8;
    let barrier = Arc::new(Barrier::new(threads));

    let handles: Vec<_> = (0..threads)
        .map(|id| {
            let target = Arc::clone(&target);
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                barrier.wait();
                let mut lock = LockFile::new(target.as_ref());
                match lock.hold() {
                    Ok(()) => {
                        lock.write_all(format!("writer-{id}\n").as_bytes()).unwrap();
                        lock.commit().unwrap();
                        true
                    }
                    Err(e) => {
                        assert_eq!(e.kind(), ErrorKind::AlreadyExists);
                        false
                    }
                }
            })
        })
        .collect();

    let winners: usize = handles
        .into_iter()
        .map(|h| usize::from(h.join().unwrap()))
        .sum();
    assert!(winners >= 1);

    let content = fs::read_to_string(target.as_ref()).unwrap();
    assert!(content.starts_with("writer-") && content.ends_with('\n'));
    assert!(!dir.path().join("shared_ref.lock").exists());
}
