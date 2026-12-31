use super::RelativePath;
use std::{ops, path};

impl RelativePath {
    pub fn new(path: impl AsRef<path::Path>) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
        }
    }
}
impl ops::Deref for RelativePath {
    type Target = path::PathBuf;

    fn deref(&self) -> &Self::Target {
        &self.path
    }
}
