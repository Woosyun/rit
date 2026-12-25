#![allow(unused)]

use crate::prelude::*;
use std::{error, io, path};

pub struct Command {
    target: Reference,
    repository: Repository,
}
impl Command {
    pub fn execute(self) -> Result<(), Box<dyn error::Error>> {
        Ok(())
    }
}

#[derive(Default)]
pub struct Builder {
    target: Option<Reference>,
    working_directory: Option<path::PathBuf>,
}
impl Builder {
    pub fn new() -> Self {
        Default::default()
    }
    pub fn working_directory<P: AsRef<path::Path>>(mut self, workdir: P) -> Self {
        self.working_directory = Some(workdir.as_ref().to_path_buf());
        self
    }
    pub fn target_oid(mut self, oid: [u8; 20]) -> Self {
        todo!("set target with object id")
    }
    pub fn target_sym_ref(mut self, sym_ref: &str) -> Self {
        todo!("set target with sym ref")
    }
    pub fn build(self) -> io::Result<Command> {
        let workdir = self.working_directory.ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "working directory is needed")
        })?;
        let repository = Repository::build(workdir)?;
        let cmd = Command {
            target: self.target.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "target must be given")
            })?,
            repository,
        };
        Ok(cmd)
    }
}
