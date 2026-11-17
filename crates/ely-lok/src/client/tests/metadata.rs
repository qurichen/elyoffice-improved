use super::input::{open, paragraphs, saved};
use crate::file_url;
use crate::metadata::{FIELDS, validate};

const SOURCE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:meta="urn:oasis:names:tc:opendocument:xmlns:meta:1.0" office:mimetype="application/vnd.oasis.opendocument.text" office:version="1.3">
<office:meta><dc:title>Original</dc:title><meta:initial-creator>Original author</meta:initial-creator><meta:creation-date>2024-02-29T12:30:00Z</meta:creation-date><meta:user-defined meta:name="KeepMe" meta:value-type="string">UNKNOWN_PROPERTY</meta:user-defined></office:meta>
<office:body><office:text><text:p>BODY_SENTINEL</text:p></office:text></office:body></office:document>"#;

#[test]
fn metadata_dates_counts_and_fields_are_validated_before_writes() {
    for (name, value) in [
        ("CreationDate", "2024-02-29T12:30:00Z"),
        ("CreationDate", ""),
        ("EditingDuration", "2147483647"),
        ("EditingCycles", "32767"),
        ("Title", ""),
    ] {
        validate(name, value).expect("valid property");
    }
    for (name, value) in [
        ("CreationDate", "2025-02-29T12:30:00Z"),
        ("ModificationDate", "2024-01-01T25:00:00Z"),
        ("CreationDate", "2024-01-01"),
        ("EditingDuration", "2147483648"),
        ("EditingDuration", "-1"),
        ("EditingCycles", "32768"),
        ("Author", "bad\0value"),
        ("Generator", "made up"),
    ] {
        assert!(validate(name, value).is_err(), "{name}: {value:?}");
    }
}

#[test]
fn metadata_edits_roundtrip_without_losing_body_or_unknown_properties() {
    let (dir, mut worker, doc) = open(SOURCE);
    let original = worker.metadata(&doc).expect("read document properties");
    assert_eq!(original.values[0], "Original");
    assert_eq!(original.values[2], "Original author");
    let changes = [
        ("Title", "New title"),
        ("Subject", "New subject"),
        ("Author", "新作者"),
        ("Description", "A description"),
        ("Keywords", "alpha, beta"),
        ("CreationDate", "2020-02-29T12:34:56Z"),
        ("ModificationDate", "2024-12-31T12:30:00Z"),
        ("ModifiedBy", "Manual editor"),
        ("EditingDuration", "600"),
        ("EditingCycles", "7"),
    ];
    let args: Vec<_> = changes.iter().map(|(k, v)| [*k, *v]).collect();
    let commands: Vec<_> = args
        .iter()
        .map(|v| ("doc.metadata", v.as_slice()))
        .collect();
    let at = worker.now(&doc).unwrap();
    worker.run_all_at(&at, &commands).expect("apply properties");
    let read = worker.metadata(&doc).unwrap();
    for (i, (name, value)) in changes.iter().enumerate() {
        assert_eq!(FIELDS[i], *name);
        assert_eq!(read.values[i], *value, "{name}");
    }
    let xml = saved(&dir, &mut worker, &doc, "metadata.fodt");
    assert_eq!(paragraphs(&xml), ["BODY_SENTINEL"]);
    assert!(xml.contains("UNKNOWN_PROPERTY"));
    assert!(xml.contains("KeepMe"));
    let path = dir.path().join("metadata.docx");
    doc.save_as(&mut worker, &file_url(&path), "docx").unwrap();
    let reopened = worker.load(&file_url(&path)).unwrap();
    let final_data = worker.metadata(&reopened).unwrap();
    for i in [0, 1, 2, 3, 4] {
        assert_eq!(
            final_data.values[i], read.values[i],
            "persist {}",
            FIELDS[i]
        );
    }
    // DOCX import omits the UTC suffix.
    assert_eq!(
        final_data.values[5].trim_end_matches('Z'),
        read.values[5].trim_end_matches('Z')
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("in.fodt")).unwrap(),
        SOURCE,
        "source stays untouched"
    );
}

#[test]
fn metadata_stale_requests_and_timed_text_keep_the_original_position() {
    let (dir, mut worker, doc) = open(SOURCE);
    let at = worker.now(&doc).unwrap();
    worker.post_key(&doc, 0, 1025).unwrap();
    assert!(crate::is_stale(
        &worker
            .run_all_at(&at, &[("doc.metadata", &["Title", "wrong"])])
            .unwrap_err()
    ));
    assert!(crate::is_stale(&worker.type_at(&at, "wrong").unwrap_err()));
    let mut at = worker.now(&doc).unwrap();
    for part in ["中", "e\u{301}", "👨‍👩‍👧‍👦", "\n", "\t", "末"] {
        at = worker.type_at(&at, part).expect("one complete character");
    }
    let xml = saved(&dir, &mut worker, &doc, "timed.fodt");
    assert!(
        xml.contains("<text:tab/>"),
        "literal tab remains inside the paragraph"
    );
    assert_eq!(paragraphs(&xml), ["中e\u{301}👨‍👩‍👧‍👦", "末BODY_SENTINEL"]);
    assert_eq!(worker.metadata(&doc).unwrap().values[0], "Original");
    for _ in 0..240 {
        at = worker
            .type_at(&at, "甲")
            .expect("long repeated typing has a reliable completion result");
    }
    let full = saved(&dir, &mut worker, &doc, "long.fodt");
    let expected = format!("末{}BODY_SENTINEL", "甲".repeat(240));
    assert_eq!(
        paragraphs(&full),
        ["中e\u{301}👨‍👩‍👧‍👦".to_string(), expected.clone()]
    );
    worker.run(&doc, "edit.undo", &[]).unwrap();
    assert_ne!(
        paragraphs(&saved(&dir, &mut worker, &doc, "undo.fodt"))[1],
        expected
    );
    worker.run(&doc, "edit.redo", &[]).unwrap();
    assert_eq!(
        paragraphs(&saved(&dir, &mut worker, &doc, "redo.fodt"))[1],
        expected
    );
}
