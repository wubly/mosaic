//! The setup file layout: `[installer stub][zstd(mosaic.exe)][trailer]`.
//!
//! The trailer is the last 32 bytes: `b"MOSAICPK"`, then the stub length, the compressed length
//! and the uncompressed length, each a little-endian `u64`. Windows ignores data after the PE
//! image (an "overlay"), so the stub runs as it is and reads the payload from its own file. The
//! uninstaller is the stub alone (the first `stub_len` bytes), so it stays small.

use std::io::{self, Read, Seek, SeekFrom};

pub const MAGIC: &[u8; 8] = b"MOSAICPK";
pub const TRAILER_LEN: u64 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trailer {
    pub stub_len: u64,
    pub packed_len: u64,
    pub unpacked_len: u64,
}

impl Trailer {
    pub fn encode(&self) -> [u8; TRAILER_LEN as usize] {
        let mut out = [0u8; TRAILER_LEN as usize];
        out[..8].copy_from_slice(MAGIC);
        out[8..16].copy_from_slice(&self.stub_len.to_le_bytes());
        out[16..24].copy_from_slice(&self.packed_len.to_le_bytes());
        out[24..32].copy_from_slice(&self.unpacked_len.to_le_bytes());
        out
    }

    pub fn decode(bytes: &[u8; TRAILER_LEN as usize]) -> Option<Trailer> {
        if &bytes[..8] != MAGIC {
            return None;
        }
        let num = |r: std::ops::Range<usize>| u64::from_le_bytes(bytes[r].try_into().unwrap());
        Some(Trailer {
            stub_len: num(8..16),
            packed_len: num(16..24),
            unpacked_len: num(24..32),
        })
    }

    /// Reads the trailer at the end of `file`, if it has a valid one.
    pub fn read<F: Read + Seek>(file: &mut F) -> io::Result<Option<Trailer>> {
        let len = file.seek(SeekFrom::End(0))?;
        if len < TRAILER_LEN {
            return Ok(None);
        }
        file.seek(SeekFrom::Start(len - TRAILER_LEN))?;
        let mut buf = [0u8; TRAILER_LEN as usize];
        file.read_exact(&mut buf)?;
        Ok(Trailer::decode(&buf).filter(|t| {
            t.stub_len
                .checked_add(t.packed_len)
                .and_then(|n| n.checked_add(TRAILER_LEN))
                == Some(len)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn round_trip() {
        let t = Trailer {
            stub_len: 5,
            packed_len: 3,
            unpacked_len: 9,
        };
        let mut file = b"stub!abc".to_vec();
        file.extend_from_slice(&t.encode());
        assert_eq!(Trailer::read(&mut Cursor::new(file)).unwrap(), Some(t));
    }

    #[test]
    fn rejects_bare_stub_and_bad_lengths() {
        assert_eq!(
            Trailer::read(&mut Cursor::new(b"MZ".to_vec())).unwrap(),
            None
        );
        let t = Trailer {
            stub_len: 50,
            packed_len: 3,
            unpacked_len: 9,
        };
        let mut file = b"stub!abc".to_vec();
        file.extend_from_slice(&t.encode());
        assert_eq!(Trailer::read(&mut Cursor::new(file)).unwrap(), None);
    }
}
