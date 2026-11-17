use super::*;

#[test]
fn leading_feff_in_a_selection_is_content_not_a_file_bom() {
    let report = text("\u{FEFF}中".into()).unwrap();
    assert_eq!(report.total, 2);
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].code, '\u{FEFF}');
}

#[test]
fn inspection_reports_unicode_type_and_real_positions() {
    let report = text("中😀\u{200B}\nx\u{202E}y\u{A0}".into()).unwrap();
    assert_eq!(report.total, 8);
    assert_eq!(report.findings.len(), 3);
    let first = &report.findings[0];
    assert_eq!(
        (first.byte, first.line, first.column, first.kind),
        (7, 1, 3, Kind::Hidden)
    );
    let second = &report.findings[1];
    assert_eq!(
        (second.line, second.column, second.kind),
        (2, 2, Kind::Bidi)
    );
    assert_eq!(report.findings[2].kind, Kind::Space);
    assert_eq!(report.percentage(), 37.5);
    assert_eq!(report.blocked, Some("marks.selection_only"));
}

#[test]
fn inspection_preserves_normal_scripts_and_distinguishes_joiners() {
    let report = text("中文 café\t\r\n👩\u{200D}💻\u{FE0F}".into()).unwrap();
    assert_eq!(report.findings.len(), 2);
    assert!(report.findings.iter().all(|hit| !hit.editable));
    assert!(text("hello".into()).unwrap().findings.is_empty());
    assert_eq!(text(String::new()).unwrap().percentage(), 0.0);
}

#[test]
fn txt_preview_is_explicit_and_preserves_bom_crlf_and_origin() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("中文.txt");
    let original = "\u{FEFF}Author © 2026\r\n中\u{200B}文\u{A0}x👩\u{200D}💻";
    std::fs::write(&path, original).unwrap();
    let report = inspect(&path).unwrap();
    assert_eq!(report.format, "txt");
    assert!(report.blocked.is_none());
    assert_eq!(report.findings.len(), 3);
    assert_eq!(report.preview(&[]).unwrap(), original.as_bytes());
    let expected = "\u{FEFF}Author © 2026\r\n中文 x👩\u{200D}💻";
    assert_eq!(report.preview(&[0, 1]).unwrap(), expected.as_bytes());
    assert!(report.preview(&[2]).is_err());
    assert!(report.preview(&[0, 0]).is_err());
    assert!(report.preview(&[usize::MAX]).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), original.as_bytes());
    assert!(
        report
            .metadata
            .iter()
            .any(|(name, _)| name == "marks.meta.encoding")
    );
}

#[test]
fn txt_copy_is_new_reopened_and_does_not_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("original.txt");
    let target = dir.path().join("copy.txt");
    std::fs::write(&source, "中\u{200B}文").unwrap();
    let report = inspect(&source).unwrap();
    report.export_copy(&target, &[0]).unwrap();
    assert!(inspect(&target).unwrap().findings.is_empty());
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "中文");
    std::fs::write(&target, "other process").unwrap();
    assert!(report.export_copy(&target, &[0]).is_err());
    assert!(report.export_copy(&source, &[0]).is_err());
    assert_eq!(std::fs::read_to_string(&source).unwrap(), "中\u{200B}文");
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "other process");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
}
