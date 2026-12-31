use crate::prelude::*;
use crate::repository::{HEADS, REFS};
use std::{io, path};

#[derive(Default)]
pub enum BranchOption {
    #[default]
    Add,
    Delete,
}

pub struct Command {
    branch: String,
    branch_option: BranchOption,
    repository: Repository,
}
impl Command {
    pub fn execute(self) -> io::Result<()> {
        let relative_path = path::Path::new(REFS).join(HEADS).join(self.branch);

        match self.branch_option {
            BranchOption::Add => {
                let current_reference = self.repository.read_head()?;
                self.repository
                    .write_reference(&relative_path, &current_reference)
            }
            _ => Ok(()),
        }
    }
}

#[derive(Default)]
pub struct Builder {
    branch: Option<String>,
    working_directory: Option<path::PathBuf>,
    // tothink: authorization problem?
    branch_option: Option<BranchOption>,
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
    pub fn branch_option(mut self, branch_option: BranchOption) -> Self {
        self.branch_option = Some(branch_option);
        self
    }
    pub fn build(self) -> io::Result<Command> {
        let workdir = self.working_directory.ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "working directory is needed")
        })?;
        let repository = Repository::build(workdir)?;

        let cmd = Command {
            branch: self.branch.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "branch name is needed")
            })?,
            repository,
            branch_option: self.branch_option.unwrap_or_default(),
        };
        Ok(cmd)
    }
}
