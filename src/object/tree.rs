use super::{Object, ObjectId, ObjectKind};
use std::cmp;
use std::fmt;
use std::io;

#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryMode {
    ExecutableFile = 0o100755,
    ReadonlyFile = 0o040000,
    Directory = 0o100644,
}
impl fmt::Octal for EntryMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Octal::fmt(&self, f)
    }
}
impl fmt::Display for EntryMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:o}", &self)
    }
}
impl TryFrom<u32> for EntryMode {
    type Error = io::Error;
    fn try_from(n: u32) -> Result<Self, Self::Error> {
        let mode = match n {
            0o100644 => Self::ReadonlyFile,
            0o40000 => Self::Directory,
            0o100755 => Self::ExecutableFile,
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Cannot guess entry mode from this",
                ));
            }
        };
        Ok(mode)
    }
}

// pub const EXECUTABLE_FILE_MODE: Mode = 0o100755;
// pub const READONLY_FILE_MODE: Mode = 0o100644;
// pub const DIRECTORY_MODE: Mode = 0o040000;

/// Mode would be stored as 6-bytes
#[derive(PartialEq, Eq)]
pub struct TreeEntry {
    pub mode: EntryMode,
    pub object_id: ObjectId,
    pub base_name: String,
}
impl TreeEntry {
    pub fn new(mode: EntryMode, object_id: ObjectId, base_name: String) -> Self {
        Self {
            mode,
            object_id,
            base_name,
        }
    }

    pub fn is_dir(&self) -> bool {
        self.mode == EntryMode::Directory
    }

    pub fn base_name_bytes(&self) -> Vec<u8> {
        if self.is_dir() {
            [self.base_name.as_bytes(), b"/"].concat()
        } else {
            self.base_name.as_bytes().to_vec()
        }
    }
}
impl Ord for TreeEntry {
    fn cmp(&self, other: &Self) -> cmp::Ordering {
        // todo: use reference to optimize?
        self.base_name_bytes().cmp(&other.base_name_bytes())
    }
}
impl PartialOrd for TreeEntry {
    fn partial_cmp(&self, other: &Self) -> Option<cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Default)]
pub struct Tree {
    entries: Vec<TreeEntry>,
}
impl Tree {
    pub fn new(entries: Vec<TreeEntry>) -> Self {
        Tree { entries }
    }
}

impl From<Tree> for Object {
    fn from(tree: Tree) -> Object {
        let mut entries = tree.entries;
        entries.sort();

        //SPACE, NULL(\0)?
        let data = entries
            .into_iter()
            .map(|entry| {
                [
                    format!("{} ", entry.mode).into_bytes(),
                    format!("{}\0", entry.base_name).into_bytes(),
                    entry.object_id.as_ref().to_vec(),
                ]
                .concat()
            })
            .collect::<Vec<Vec<u8>>>()
            .concat();

        Object::new(ObjectKind::Tree, data.len(), data)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::object::ObjectRaw;

    #[test]
    pub fn base_name_for_directory() {
        let tree_entry = TreeEntry::new(EntryMode::Directory, [0x11u8; 20].into(), "a".to_string());
        assert_eq!(tree_entry.base_name_bytes(), b"a/");
    }
    #[test]
    fn convert_empty_tree_to_raw_data() {
        let empty_raw = ObjectRaw::from(Object::from(Tree::default()));
        assert_eq!(empty_raw.data, b"tree 0\0");
    }
    #[test]
    pub fn convert_tree_to_raw_data() {
        let tree = Tree::new(vec![
            TreeEntry::new(
                EntryMode::ExecutableFile,
                [0x11u8; 20].into(),
                "foo-bar".to_string(),
            ),
            TreeEntry::new(EntryMode::Directory, [0x22u8; 20].into(), "foo".to_string()),
            TreeEntry::new(
                EntryMode::ReadonlyFile,
                [0x33u8; 20].into(),
                "foo0".to_string(),
            ),
        ]);

        let mut expected_body = Vec::new();
        // "foo-bar" ('-') < "foo/" ('/') < "foo0" ('0')
        expected_body.extend_from_slice(b"100755 foo-bar\0");
        expected_body.extend_from_slice(&[0x11u8; 20]);
        expected_body.extend_from_slice(b"40000 foo\0");
        expected_body.extend_from_slice(&[0x22u8; 20]);
        expected_body.extend_from_slice(b"100644 foo0\0");
        expected_body.extend_from_slice(&[0x33u8; 20]);

        let mut expected = format!("tree {}\0", expected_body.len()).into_bytes();
        expected.extend_from_slice(&expected_body);

        assert_eq!(
            ObjectRaw::from(<Object as From<Tree>>::from(tree)).data,
            expected
        );
    }
}
