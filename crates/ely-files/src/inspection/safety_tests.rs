use super::*;
use std::io::Write;

#[test]
fn signed_mime_and_structured_json_are_not_plain_text_cleanup_inputs() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("signed.txt");
    for header in [
        "Content-Type: multipart/signed",
        "Content-Type: application/pkcs7-mime",
    ] {
        std::fs::write(&source, format!("{header}\r\n\r\n中\u{200B}文")).unwrap();
        assert_eq!(inspect(&source).unwrap().blocked, Some("marks.protected"));
    }
    std::fs::write(&source, "{\"claim\":\"中\u{200B}文\"}").unwrap();
    assert!(inspect(&source).is_err());
}

#[test]
fn unsafe_encodings_structured_disguises_and_unsupported_formats_stop() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.txt");
    for bytes in [&b"\xff\xfeA\0"[..], &b"a\0b"[..], &b"<root/>"[..]] {
        std::fs::write(&path, bytes).unwrap();
        assert!(inspect(&path).is_err());
    }
    for ext in ["docx", "odt", "pdf", "png", "rtf", "doc", "md"] {
        let path = path.with_extension(ext);
        std::fs::write(&path, "plain but wrong format").unwrap();
        assert!(inspect(&path).is_err());
    }
}

#[test]
fn protected_and_changed_sources_never_publish_a_copy() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.txt");
    let copy = dir.path().join("copy.txt");
    std::fs::write(&path, "\u{200B}body").unwrap();
    let report = inspect(&path).unwrap();
    assert_eq!(report.preview(&[0]).unwrap(), b"body");
    std::fs::write(&path, "changed by someone else").unwrap();
    assert!(report.export_copy(&copy, &[0]).is_err());
    assert!(!copy.exists());
    std::fs::write(&path, "-----BEGIN PGP SIGNED MESSAGE-----\n\u{200B}body").unwrap();
    let signed = inspect(&path).unwrap();
    assert_eq!(signed.blocked, Some("marks.protected"));
    assert!(signed.export_copy(&copy, &[0]).is_err());
    std::fs::write(&path, "\u{200B}body").unwrap();
    std::fs::write(path.with_extension("txt.sig"), "signature marker").unwrap();
    assert_eq!(inspect(&path).unwrap().blocked, Some("marks.protected"));
    assert!(!copy.exists());
}

#[test]
fn racing_target_and_failed_staging_preserve_files_and_leave_no_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("target.txt");
    let failed = crate::recovery::publish_copy(&target, |file| {
        file.write_all(b"reviewed copy")?;
        std::fs::write(&target, b"competitor")?;
        Ok(())
    })
    .unwrap_err();
    assert_eq!(failed.kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(std::fs::read(&target).unwrap(), b"competitor");
    let other = dir.path().join("other.txt");
    assert!(
        crate::recovery::publish_copy(&other, |file| {
            file.write_all(b"partial")?;
            Err(std::io::Error::new(
                std::io::ErrorKind::StorageFull,
                "injected",
            ))
        })
        .is_err()
    );
    assert!(!other.exists());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn inspection_enforces_size_and_finding_budgets_and_escapes_display() {
    assert!(text("x".repeat(LIMIT + 1)).is_err());
    assert!(text("\u{200B}".repeat(FINDINGS + 1)).is_err());
    assert_eq!(visible("a\u{202E}b", 10), "a⟦U+202E⟧b");
    assert_eq!(visible("abcd", 2), "ab…");
}

#[test]
fn cancellation_and_empty_choices_do_not_create_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.txt");
    let target = dir.path().join("new.txt");
    std::fs::write(&source, "\u{200B}body").unwrap();
    let report = inspect(&source).unwrap();
    let cancelled = std::sync::atomic::AtomicBool::new(true);
    let error = report
        .export_copy_cancellable(&target, &[0], &cancelled)
        .unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::Interrupted);
    assert!(report.export_copy(&target, &[]).is_err());
    assert!(!target.exists());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[cfg(windows)]
#[test]
fn readonly_sources_and_directory_targets_are_not_modified() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.txt");
    let target = dir.path().join("directory.txt");
    std::fs::write(&source, "中\u{200B}文").unwrap();
    let original = std::fs::metadata(&source).unwrap().permissions();
    let mut protected = original.clone();
    protected.set_readonly(true);
    std::fs::set_permissions(&source, protected).unwrap();
    let report = inspect(&source).unwrap();
    assert_eq!(report.blocked, Some("marks.protected"));
    assert!(report.export_copy(&target, &[0]).is_err());
    std::fs::set_permissions(&source, original).unwrap();
    std::fs::create_dir(&target).unwrap();
    assert!(
        inspect(&source)
            .unwrap()
            .export_copy(&target, &[0])
            .is_err()
    );
    assert!(target.is_dir());
    assert_eq!(std::fs::read_to_string(&source).unwrap(), "中\u{200B}文");
}
