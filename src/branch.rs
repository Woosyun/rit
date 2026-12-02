use crate::prelude::*;
use std::{error, io, path};

pub struct Command {
    branch: String,
    repository: Repository,
}
impl Command {
    pub fn execute(self) -> Result<(), Box<dyn error::Error>> {
        Ok(())
    }
}

#[derive(Default)]
pub struct Builder {
    branch: Option<String>,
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
    pub fn branch(mut self, branch: &str) -> Self {
        self.branch = Some(branch.to_string());
        self
    }
    pub fn build(self) -> io::Result<Command> {
        let workdir = self.working_directory.ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "working directory is needed")
        })?;
        let repository = Repository::build(workdir)?;
        let cmd = Command {
            branch: self.branch.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "branch name is needed")
            })?,
            repository,
        };
        Ok(cmd)
    }
}
