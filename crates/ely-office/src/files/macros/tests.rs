use super::*;
use std::io::{Cursor, Read, Seek, SeekFrom};

struct Meter {
    inner: Cursor<Vec<u8>>,
    read: usize,
    chunk: usize,
}

impl Meter {
    fn new(bytes: Vec<u8>) -> Self {
        Self { inner: Cursor::new(bytes), read: 0, chunk: usize::MAX }
    }
}

impl Read for Meter {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let limit = buffer.len().min(self.chunk);
        let count = self.inner.read(&mut buffer[..limit])?;
        self.read += count;
        Ok(count)
    }
}

impl Seek for Meter {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        self.inner.seek(position)
    }
}

fn archive(payload: usize, names: &[&str], comment: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0; 30 + payload];
    bytes[..4].copy_from_slice(b"PK\x03\x04");
    let offset = bytes.len();
    for name in names {
        let mut entry = [0u8; 46];
        entry[..4].copy_from_slice(b"PK\x01\x02");
        entry[28..30].copy_from_slice(&(name.len() as u16).to_le_bytes());
        bytes.extend_from_slice(&entry);
        bytes.extend_from_slice(name.as_bytes());
    }
    let size = bytes.len() - offset;
    let mut end = [0u8; 22];
    end[..4].copy_from_slice(b"PK\x05\x06");
    end[8..10].copy_from_slice(&(names.len() as u16).to_le_bytes());
    end[10..12].copy_from_slice(&(names.len() as u16).to_le_bytes());
    end[12..16].copy_from_slice(&(size as u32).to_le_bytes());
    end[16..20].copy_from_slice(&(offset as u32).to_le_bytes());
    end[20..22].copy_from_slice(&(comment.len() as u16).to_le_bytes());
    bytes.extend_from_slice(&end);
    bytes.extend_from_slice(comment);
    bytes
}

#[test]
fn ordinary_large_text_only_needs_a_prefix() {
    let mut reader = Meter::new(vec![b'A'; 8 * 1024 * 1024]);
    assert!(!scan(&mut reader).expect("plain text"));
    assert!(reader.read <= 8192, "read {} bytes of ordinary text", reader.read);
}

#[test]
fn zip_payload_is_not_read_to_find_macros() {
    let mut reader = Meter::new(archive(8 * 1024 * 1024, &["word/vbaProject.bin"], &[]));
    assert!(scan(&mut reader).expect("ZIP macro directory"));
    assert!(reader.read <= 128 * 1024, "read {} bytes of ZIP payload", reader.read);
}

#[test]
fn a_zip_comment_cannot_hide_the_real_directory() {
    let mut comment = vec![0; 40];
    comment[4..8].copy_from_slice(b"PK\x05\x06");
    let mut reader = Cursor::new(archive(0, &["word/vbaProject.bin"], &comment));
    assert!(scan(&mut reader).expect("macro despite comment signature"));
}

#[test]
fn a_terminating_false_end_record_cannot_hide_macros() {
    let mut comment = [0; 22];
    comment[..4].copy_from_slice(b"PK\x05\x06");
    let mut reader = Cursor::new(archive(0, &["word/vbaProject.bin"], &comment));
    assert!(scan(&mut reader).expect("a false empty directory in the comment"));
}

#[test]
fn a_directory_digital_signature_is_still_supported() {
    let mut bytes = archive(0, &["word/vbaProject.bin"], &[]);
    let end = bytes.len() - 22;
    bytes.splice(end..end, b"PK\x05\x05\x04\x00DEMO".iter().copied());
    assert!(scan(&mut Cursor::new(bytes)).expect("a signed directory"));
}

#[test]
fn a_digital_signature_counted_in_the_directory_size_is_supported() {
    let mut bytes = archive(0, &["word/vbaProject.bin"], &[]);
    let end = bytes.len() - 22;
    let size = u32::from_le_bytes(bytes[end + 12..end + 16].try_into().unwrap());
    bytes[end + 12..end + 16].copy_from_slice(&(size + 10).to_le_bytes());
    bytes.splice(end..end, b"PK\x05\x05\x04\x00DEMO".iter().copied());
    assert!(scan(&mut Cursor::new(bytes)).expect("a signature included in directory size"));
}

#[test]
fn a_declared_directory_cannot_extend_into_the_end_record() {
    let mut bytes = archive(0, &["word/document.xml"], &[]);
    let end = bytes.len() - 22;
    bytes[end + 12..end + 16].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(scan(&mut Cursor::new(bytes)).is_err(), "invalid directory extent");
}

#[test]
fn a_split_archive_is_not_mistaken_for_macro_free() {
    let mut bytes = archive(0, &["word/document.xml"], &[]);
    let end = bytes.len() - 22;
    bytes[end + 4..end + 6].copy_from_slice(&1u16.to_le_bytes());
    assert!(scan(&mut Cursor::new(bytes)).is_err(), "unsupported split archive");
}

#[test]
fn a_missing_zip_comment_is_an_error() {
    let mut bytes = archive(0, &["word/document.xml"], &[]);
    let end = bytes.len() - 22;
    bytes[end + 20..end + 22].copy_from_slice(&3u16.to_le_bytes());
    assert!(scan(&mut Cursor::new(bytes)).is_err(), "truncated comment");
}

#[test]
fn ole_stops_at_a_found_directory_entry() {
    let mut bytes = vec![0u8; 8 * 1024 * 1024];
    bytes[..8].copy_from_slice(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]);
    let name: Vec<_> = "_VBA_PROJECT".encode_utf16().flat_map(u16::to_le_bytes).collect();
    bytes[512..512 + name.len()].copy_from_slice(&name);
    bytes[576..578].copy_from_slice(&((name.len() + 2) as u16).to_le_bytes());
    bytes[578] = 2;
    let mut reader = Meter::new(bytes);
    assert!(scan(&mut reader).expect("OLE macro entry"));
    assert!(reader.read <= 16384, "read {} bytes past a found entry", reader.read);
}

#[test]
fn the_stream_retains_namespace_scope_and_short_reads() {
    let body = b"\xef\xbb\xbf \n<d xmlns:b='http://openoffice.org/2004/office'><b:library-embedded/></d>";
    let mut reader = Meter::new(body.to_vec());
    reader.chunk = 3;
    assert!(scan(&mut reader).expect("short UTF-8 reads"));
    let mut reader = Meter::new(archive(17, &["Basic/Standard/script.xml"], &[]));
    reader.chunk = 3;
    assert!(scan(&mut reader).expect("short ZIP reads"));
}

#[test]
fn unrelated_zip_names_remain_macro_free() {
    let names = ["word/document.xml", "NotBasic/script.xml", "vbaProject.bin.txt"];
    assert!(!scan(&mut Cursor::new(archive(32, &names, b"note"))).expect("normal ZIP"));
}

#[test]
fn scan_read_errors_are_not_treated_as_macro_free() {
    struct Broken;
    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::new(io::ErrorKind::PermissionDenied, "fixture read error"))
        }
    }
    impl Seek for Broken {
        fn seek(&mut self, _: SeekFrom) -> io::Result<u64> { Ok(0) }
    }
    assert_eq!(scan(&mut Broken).unwrap_err().kind(), io::ErrorKind::PermissionDenied);
}
