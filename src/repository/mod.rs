//! This module is responsible for
//! Load database/refs/index
//! and representing file/directory name for them.

pub mod database;
use database::*;

// pub mod references;
// use references::*;

pub mod workspace;
use workspace::*;

pub const REPOSITORY: &str = ".git";
pub const DATABASE: &str = "objects";
pub const REFS: &str = "refs";
pub const HEADS: &str = "heads";
pub const INDEX: &str = "index";
pub const HEAD: &str = "HEAD";

use crate::prelude::*;
use std::io::Read;
use std::{fs, io, path};

pub struct Repository {
    pub path: path::PathBuf,
    pub workspace: Workspace,
    pub database: Database,
}
impl Repository {
    pub fn build<P: AsRef<path::Path>>(workdir: P) -> io::Result<Self> {
        let workdir = workdir.as_ref().canonicalize()?;

        let path = workdir.join(REPOSITORY);
        let workspace = Workspace::new(&workdir);
        let database = Database::new(path.join(DATABASE));

        let repo = Self {
            path,
            workspace,
            database,
        };
        Ok(repo)
    }

    pub fn read_index(&self) -> io::Result<Index> {
        let mut file = fs::File::open(self.path.join(INDEX))?;
        let mut buf = Vec::new();
        file.read_to_end(&mut buf)?;
        Index::parse(&buf)
    }
    pub fn write_index(&self, index: Index) -> io::Result<()> {
        fs::write(self.path.join(INDEX), <Vec<u8> as From<Index>>::from(index))
    }

    pub fn read_head(&self) -> io::Result<Reference> {
        self.read_reference(&HEAD.into())
    }

    pub fn read_reference(&self, src_rel: &RelativePath) -> io::Result<Reference> {
        let path = self.path.join(src_rel);
        let ref_str = fs::read_to_string(path)?;
        let reference = if let Some(sym_ref) = ref_str.strip_prefix(SYM_REF_PREFIX) {
            let sym_ref = sym_ref.trim();
            <Reference as From<RelativePath>>::from(sym_ref.into())
        } else {
            let oid = <ObjectId as TryFrom<&str>>::try_from(&ref_str)?;
            <Reference as From<ObjectId>>::from(oid)
        };

        Ok(reference)
    }
    pub fn write_reference(
        &self,
        dest_relative_path: &RelativePath,
        reference: &Reference,
    ) -> io::Result<()> {
        let path = self.path.join(dest_relative_path);
        let ref_str = reference.to_string();
        fs::write(path, ref_str)
    }
}

// fn validate_relative_path_as_reference(path: &path::path) -> io::result<reference> {
//     if !path.is_relative() {
//         return err(io::error::new(
//             io::errorkind::invaliddata,
//             "cannot convert pathbuf to symref if it is not relative",
//         ));
//     }

//     // tothink: sym ref may contains 3 components,
//     // or head?
//     if path.components().collect::<vec<_>>().len() != 3 {
//         return err(io::error::new(
//             io::errorkind::invaliddata,
//             "invalid pathbuf to be sym ref",
//         ));
//     }

//     ok(reference::sym(path.to_path_buf()))
// }
