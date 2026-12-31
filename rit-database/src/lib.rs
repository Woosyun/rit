pub mod blob;
pub mod commit;
pub mod database;
pub mod object;
pub mod object_id;
pub mod object_kind;
pub mod object_raw;
pub mod tree;

pub struct Database {
    path: std::path::PathBuf,
}

/// Represents Object(Commit, Tree, Blob),
/// with byte-content, type, length of the byte-content.
pub struct Object {
    pub kind: ObjectKind,
    pub size: u32,
    pub data: Vec<u8>,
}
/// ObjectId is equal as \[u8; 20],
/// pointing Object(Tree, Blob, Commit).
#[derive(Ord, PartialOrd, Clone, PartialEq, Eq, Debug)]
pub struct ObjectId([u8; 20]);
#[derive(Debug)]
pub enum ObjectKind {
    Blob,
    Tree,
    Commit,
}
/// Byte representation of [`Object`],
/// actual one to store/retrieve.
pub struct ObjectRaw {
    pub data: Vec<u8>,
}

pub struct Blob {
    data: Vec<u8>,
}
pub struct Commit {
    tree: ObjectId,
    parent: ObjectId,
    author: Author,
    committer: Author,
    message: String,
}
#[derive(Clone)]
pub struct Author {
    name: String,
    email: String,
    timestamp: u64,
}

#[derive(Default)]
pub struct Tree {
    entries: Vec<TreeEntry>,
}
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryMode {
    ExecutableFile = 0o100755,
    ReadonlyFile = 0o100644,
    Directory = 0o040000,
}
/// Mode would be stored as 6-bytes
#[derive(PartialEq, Eq)]
pub struct TreeEntry {
    pub mode: EntryMode,
    pub object_id: ObjectId,
    pub base_name: String,
}
