mod reference;
mod refs;

use rit_common::RelativePath;
use rit_database::ObjectId;

pub const SYM_REF_PREFIX: &str = "ref: ";

pub struct Refs {
    path: std::path::PathBuf,
}

pub enum Reference {
    Oid(ObjectId),
    Sym(RelativePath),
    // LocalBranch(String)
}
