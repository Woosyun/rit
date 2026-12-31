use super::ObjectId;
use std::fmt;
use std::io;

/// Changes u8 of char to hex of u4 representation
/// treating upper/lower cases same.
fn decode_hex(c: char) -> io::Result<u8> {
    let i = match c {
        'a'..='f' => c as u8 - b'a' + 10,
        'A'..='F' => c as u8 - b'A' + 10,
        '0'..='9' => c as u8 - b'0',
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid character",
            ));
        }
    };
    Ok(i)
}

impl ObjectId {
    pub fn new(oid: [u8; 20]) -> Self {
        Self(oid)
    }
}
impl AsRef<[u8]> for ObjectId {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl TryFrom<&str> for ObjectId {
    type Error = io::Error;

    fn try_from(hex: &str) -> Result<Self, Self::Error> {
        if hex.len() != 40 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Should be 40 characters to be ObjectId",
            ));
        }
        let v = hex
            .chars()
            .collect::<Vec<char>>()
            .chunks(2)
            .map(|vals| Ok(decode_hex(vals[0])? << 4 | decode_hex(vals[1])?))
            .collect::<io::Result<Vec<u8>>>()?;
        let mut re = [0_u8; 20];
        re.copy_from_slice(&v[..]);

        Ok(Self::new(re))
    }
}
impl From<[u8; 20]> for ObjectId {
    fn from(oid: [u8; 20]) -> Self {
        Self::new(oid)
    }
}
impl TryFrom<&[u8]> for ObjectId {
    type Error = io::Error;

    fn try_from(bytes: &[u8]) -> Result<Self, Self::Error> {
        if bytes.len() != 20 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Valid object id of sha1 is 20 bytes",
            ));
        }
        let mut oid = [0; 20];
        oid.copy_from_slice(bytes);
        Ok(Self::new(oid))
    }
}
impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{:02x}", b))
    }
}
