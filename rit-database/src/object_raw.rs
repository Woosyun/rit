use super::{Object, ObjectRaw};
use std::io;
use std::io::Write;

impl ObjectRaw {
    pub fn new(data: Vec<u8>) -> Self {
        Self { data }
    }
}
impl From<Object> for ObjectRaw {
    fn from(obj: Object) -> ObjectRaw {
        let mut out = Vec::new();
        write!(&mut out, "{} {}\0", obj.kind, obj.size).unwrap();
        out = [out, obj.data].concat();

        ObjectRaw::new(out)
    }
}
impl io::Write for ObjectRaw {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.data.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.data.flush()
    }
}
impl io::Read for ObjectRaw {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        self.data.as_slice().read(out)
    }
}
