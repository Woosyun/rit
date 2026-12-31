use super::Repository;
use std::{io, path};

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
        let data = fs::read_to_string(path)?;
        let data = data
            .split("\0")
            .next()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Cannot get reference"))?;

        let reference = if let Some(raw_ref) = data.strip_prefix(SYM_REF_PREFIX) {
            let reference = validate_reference(raw_ref)?;
            //todo: when read,
            let sym_ref = path::Path::new(reference).join("\0");

            <Reference as From<RelativePath>>::from(sym_ref)
        } else {
            let oid = <ObjectId as TryFrom<&str>>::try_from(data)?;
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
