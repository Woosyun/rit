use super::*;
use flate2::Compression;
use flate2::write::ZlibEncoder;
use rit_lock::LockFile;
use sha1::{Digest, Sha1};
use std::io::Write;
use std::{fs, io, path};

pub fn hash<U: AsRef<[u8]>>(obj: U) -> ObjectId {
    let mut oid = [0u8; 20];
    let hash = Sha1::digest(obj);
    oid.copy_from_slice(hash.as_slice());
    ObjectId::new(oid)
}

pub fn compress(before: &[u8]) -> io::Result<Vec<u8>> {
    let mut e = ZlibEncoder::new(Vec::new(), Compression::default());
    e.write_all(before)?;
    let compressed = e.finish()?;
    Ok(compressed)
}

impl Database {
    pub fn new(path: path::PathBuf) -> Self {
        Self { path }
    }
    pub fn store(&self, obj: Object) -> io::Result<ObjectId> {
        let obj_raw = <ObjectRaw as From<Object>>::from(obj);
        let oid = hash(&obj_raw.data);
        // let oid_str = <String as From<&ObjectId>>::from(&oid);
        let oid_str = oid.to_string();

        let compressed = compress(&obj_raw.data)?;

        let dir = self.path.join(&oid_str[..2]);
        if !dir.exists() {
            fs::create_dir(&dir)?;
        }
        let target = dir.join(&oid_str[2..]);
        //if target is exists, finish. Return what?
        let mut lf = LockFile::new(target);
        lf.hold()?;
        lf.write_all(&compressed)?;
        lf.commit()?;

        Ok(oid)
    }
    /*
    pub fn retrieve(&self, oid: oid::Oid) -> Result<impl IntoObject, Box<dyn error::Error>> {
        let target_path = self.path.join(oid.dir_name()).join(oid.file_name());
        let compressed = fs::read(target_path)?;

        let mut decompressed: Vec<u8> = Vec::new();
        let mut decoder = ZlibDecoder::new(&decompressed[..]);
        decoder.read_to_end(&mut compressed)?;

        let object_type = decompressed

        //todo: read type, size, content

        Ok()
    }
    */
}
