use super::*;
use std::path;

impl Refs {
    pub fn new(path: impl AsRef<path::Path>) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
        }
    }
}
