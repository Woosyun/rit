use super::*;
use std::{error, fs, io, path};

impl Workspace {
    pub fn new<P: AsRef<path::Path>>(path: P) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
        }
    }

    /// This method returns vector of paths representing all files in the workspace.
    ///
    /// **Note** Result is not garanteed to be sorted.
    pub fn list_files(&self) -> Result<Vec<path::PathBuf>, Box<dyn error::Error>> {
        fn read_dir_recursively(
            base: &path::Path,
            dir: &path::Path,
            hash: &mut Vec<path::PathBuf>,
        ) -> io::Result<()> {
            for direntry in fs::read_dir(dir)? {
                let direntry = direntry?;
                let target_path = direntry.path();

                //todo: filter with .gitignore

                let file_type = direntry.file_type()?;
                if file_type.is_symlink() {
                    // todo: deal with symlink
                    continue;
                } else if file_type.is_dir() {
                    read_dir_recursively(base, &target_path, hash)?;
                } else {
                    let relative_path = target_path
                        .strip_prefix(base)
                        .map_err(|_| {
                            io::Error::new(io::ErrorKind::InvalidData, "Cannot strip path")
                        })?
                        .to_path_buf();
                    hash.push(relative_path);
                }
            }

            Ok(())
        }

        let mut hash = vec![];
        read_dir_recursively(&self.path, &self.path, &mut hash)?;
        Ok(hash)
    }
}

#[cfg(test)]
pub mod tests {

    #[test]
    pub fn read_correctly() {
        use super::Workspace;
        use std::os::unix::fs::symlink;
        use std::{collections, fs, path};
        use tempdir::TempDir;

        let tempdir = TempDir::new("test_read_correctly").unwrap();

        let workdir = tempdir.path().canonicalize().unwrap();
        let mut expected = collections::HashSet::new();

        let path1 = workdir.join("a.txt");
        fs::write(&path1, "a").expect("should be able to write to a.txt");

        expected.insert(path::Path::new("a.txt").to_path_buf());

        let dir2 = workdir.join("b");
        fs::create_dir(&dir2).expect("should be able to create directory b/");
        let path2 = dir2.join("c.txt");
        fs::write(&path2, "c").expect("should be able to write to c.txt");

        expected.insert(path::Path::new("b/c.txt").to_path_buf());

        //add symlink which is not valid entry
        symlink(workdir.join("a.txt"), workdir.join("a_link")).unwrap();

        let real = Workspace::new(workdir)
            .list_files()
            .unwrap()
            .into_iter()
            .collect::<collections::HashSet<path::PathBuf>>();
        assert_eq!(expected, real);
    }
}
