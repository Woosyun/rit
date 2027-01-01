use rit_common::RelativePath;
use rit_database::ObjectId;
use rit_refs::{Reference, Refs, SYM_REF_PREFIX};
use std::path::Path;
use test_utils::temp_dir;

#[test]
fn oid_reference_predicates_and_display() {
    let hex = "8108bdc25ef58ffcfe56b8b5e406d64818ddf849";
    let oid = ObjectId::try_from(hex).unwrap();
    let reference = Reference::from(oid.clone());

    assert!(reference.is_oid());
    assert!(!reference.is_symref());
    assert_eq!(reference.oid(), Some(&oid));
    assert!(reference.relative_path().is_none());
    assert_eq!(reference.to_string(), hex);
}

#[test]
fn sym_reference_predicates_and_display() {
    for target in ["refs/heads/main", "refs/heads/feature/deep/topic"] {
        let reference = Reference::from(RelativePath::new(target));

        assert!(reference.is_symref());
        assert!(!reference.is_oid());
        assert!(reference.oid().is_none());
        assert_eq!(
            reference.relative_path().unwrap().as_path(),
            Path::new(target)
        );
        assert_eq!(reference.to_string(), target);
    }
}

#[test]
fn sym_ref_prefix_matches_git_format() {
    assert_eq!(SYM_REF_PREFIX, "ref: ");
}

#[test]
fn refs_constructs_with_directory_path() {
    let dir = temp_dir("rit-refs");
    let _refs = Refs::new(dir.path().join("refs"));
}
