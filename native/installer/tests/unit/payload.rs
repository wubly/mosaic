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
