use super::ObjectKind;
use std::fmt;

impl fmt::Display for ObjectKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Blob => "blob",
            Self::Tree => "tree",
            Self::Commit => "commit",
        };

        write!(f, "{}", s)
    }
}
