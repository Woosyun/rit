use super::{Object, ObjectKind, ObjectRaw};
use std::io;

impl Object {
    pub fn new(kind: ObjectKind, size: usize, data: Vec<u8>) -> Self {
        Self {
            kind,
            size: size as u32,
            data,
        }
    }
}
impl TryFrom<ObjectRaw> for Object {
    type Error = io::Error;
    fn try_from(raw: ObjectRaw) -> Result<Self, Self::Error> {
        fn decode_u32_from_bytes(bytes: &[u8]) -> io::Result<u32> {
            let mut t = 0_u64;
            for &b in bytes {
                let n = (b as char).to_digit(10).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidData, "something went wrong")
                })?;
                t *= 10;
                t += n as u64;

                if t > u32::MAX as u64 {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "size cannot be larger than u32::MAX",
                    ));
                }
            }
            Ok(t as u32)
        }

        // 1. Get seperator indices.
        let err_fn = || io::Error::new(io::ErrorKind::InvalidData, "Cannot parse");

        let space_pointer = raw
            .data
            .iter()
            .position(|&b| b == b' ')
            .ok_or_else(err_fn)?;
        let null_pointer = raw
            .data
            .iter()
            .position(|&b| b == b'\0')
            .ok_or_else(err_fn)?;

        // 2. Seperate raw data
        let kind_raw = raw.data.get(..space_pointer).unwrap();
        let size_raw = raw.data.get(space_pointer + 1..null_pointer).unwrap();
        let data = raw.data.get(null_pointer + 1..).unwrap();

        // 3. Parse them
        let kind = match kind_raw {
            b"blob" => ObjectKind::Blob,
            b"tree" => ObjectKind::Tree,
            b"commit" => ObjectKind::Commit,
            _ => {
                return Err(err_fn());
            }
        };
        let size = decode_u32_from_bytes(size_raw)?;

        // 4. Create new object
        let obj = Object::new(kind, size as usize, data.to_vec());
        // let obj = Object::new(kind, 0, data.to_vec());
        Ok(obj)
    }
}
