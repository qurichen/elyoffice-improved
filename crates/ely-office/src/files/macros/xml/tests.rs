use super::*;
use std::io::{self, BufReader, Cursor, Read};

fn limits() -> Limits {
    Limits { event: 512, active: 4096, depth: 64 }
}

fn overlong(prefix: &str, suffix: &str) {
    let bytes = [prefix.as_bytes(), &vec![b'x'; 128 * 1024], suffix.as_bytes()].concat();
    let mut reader = Cursor::new(bytes);
    let result = scan_with_limits(&mut reader, limits());
    assert!(reader.position() <= 2048, "read {} bytes before failure", reader.position());
    assert!(result.is_err(), "a large event must not be called macro-free");
}

#[test]
fn overlong_text_is_stopped_before_it_is_collected() {
    overlong("<r>", "</r>");
}

#[test]
fn overlong_cdata_is_stopped_before_it_is_collected() {
    overlong("<r><![CDATA[", "]]></r>");
}

#[test]
fn overlong_comment_is_stopped_before_it_is_collected() {
    overlong("<r><!--", "--></r>");
}

#[test]
fn overlong_attribute_is_stopped_before_it_is_collected() {
    overlong("<r value='", "'/>");
}

#[test]
fn overlong_processing_instruction_is_stopped() {
    overlong("<?hint ", "?><r/>");
}

#[test]
fn overlong_reference_is_stopped() {
    overlong("<r>&", ";</r>");
}

#[test]
fn many_small_nested_elements_have_a_depth_budget() {
    let bytes = ["<a>".repeat(50), "</a>".repeat(50)].concat();
    let how = Limits { depth: 4, ..limits() };
    let mut reader = Cursor::new(bytes);
    assert!(scan_with_limits(&mut reader, how).is_err(), "depth must be bounded");
}

#[test]
fn active_start_tags_have_a_combined_byte_budget() {
    let tag = format!("<a value='{}'>", "x".repeat(100));
    let bytes = [tag.repeat(10), "</a>".repeat(10)].concat();
    let how = Limits { active: 128, ..limits() };
    assert!(scan_with_limits(Cursor::new(bytes), how).is_err(), "active tags must be bounded");
}

#[test]
fn a_large_document_of_small_siblings_is_not_a_large_event() {
    let tag = format!("<a value='{}'>text</a>", "x".repeat(80));
    let bytes = format!("<r>{}</r>", tag.repeat(2000));
    let how = Limits { active: 128, depth: 4, ..limits() };
    assert!(!scan_with_limits(Cursor::new(bytes), how).expect("many small siblings"));
}

#[test]
fn namespaces_and_short_reads_still_find_a_real_macro() {
    let bytes = format!("<r xmlns:b='{0}'><p xmlns:b='urn:other'><b:library-embedded/></p><简:library-embedded xmlns:简='{0}'/></r>", String::from_utf8_lossy(OOO));
    let reader = BufReader::with_capacity(3, Cursor::new(bytes));
    assert!(scan_with_limits(reader, limits()).expect("bound and shadowed prefixes"));
}

#[test]
fn a_found_macro_does_not_require_reading_a_large_tail() {
    let bytes = format!("<r xmlns:b='{}'><b:library-embedded/>{}</r>", String::from_utf8_lossy(OOO), "x".repeat(128 * 1024));
    let mut reader = Cursor::new(bytes);
    assert!(scan_with_limits(&mut reader, limits()).expect("a macro was found"));
    assert!(reader.position() < 512);
}

#[test]
fn underlying_read_failures_are_still_errors() {
    struct Broken;
    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::new(io::ErrorKind::PermissionDenied, "fixture read error"))
        }
    }
    impl BufRead for Broken {
        fn fill_buf(&mut self) -> io::Result<&[u8]> {
            Err(io::Error::new(io::ErrorKind::PermissionDenied, "fixture read error"))
        }
        fn consume(&mut self, _: usize) {}
    }
    assert!(scan_with_limits(Broken, limits()).is_err());
}

#[test]
fn the_production_event_budget_stops_a_generated_large_cdata() {
    use std::{cell::Cell, rc::Rc};
    struct Counted<R> { inner: R, count: Rc<Cell<usize>> }
    impl<R: Read> Read for Counted<R> {
        fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
            let count = self.inner.read(bytes)?;
            self.count.set(self.count.get() + count);
            Ok(count)
        }
    }
    let data = Cursor::new(b"<r><![CDATA[")
        .chain(io::repeat(b'x').take((Limits::DEFAULT.event * 2) as u64))
        .chain(Cursor::new(b"]]></r>"));
    let count = Rc::new(Cell::new(0));
    let reader = BufReader::new(Counted { inner: data, count: Rc::clone(&count) });
    let result = scan(reader);
    assert!(count.get() <= Limits::DEFAULT.event + 16384, "read {} bytes", count.get());
    assert!(result.is_err(), "the production budget must be enforced");
}
