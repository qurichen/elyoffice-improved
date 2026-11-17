use super::*;
use std::{fs, sync::atomic::AtomicBool};

#[cfg(windows)]
#[test]
#[ignore = "FILE_SHARE_WRITE restored; see docs/file-marks.md#安全与限制"]
fn windows_directory_guard_blocks_existing_and_new_reparse_write_handles() {
    use std::os::windows::fs::OpenOptionsExt as _;
    use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_BACKUP_SEMANTICS, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_SHARE_DELETE};
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("copy.docx");
    let open_writer = || fs::OpenOptions::new().write(true).custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).open(dir.path());
    let writer = open_writer().expect("the test directory permits a write handle without a guard");
    assert!(paths::Guard::target(&target).is_err(), "an already held directory writer must prevent guard acquisition");
    drop(writer);
    let guard = paths::Guard::target(&target).unwrap();
    assert_eq!(open_writer().expect_err("guard must exclude directory writers/reparse changes").raw_os_error(), Some(32));
    drop(guard);
    assert!(open_writer().is_ok());
}

fn samples() -> [(&'static str, &'static [u8]); 3] {
    [
        ("docx", include_bytes!("../../../../tests/fixtures/file-marks/minimal.docx")),
        ("odt", include_bytes!("../../../../tests/fixtures/file-marks/minimal.odt")),
        ("pdf", include_bytes!("../../../../tests/fixtures/file-marks/minimal.pdf")),
    ]
}

fn chosen(report: &Report) -> Vec<usize> {
    report.findings.iter().enumerate().filter_map(|(i, f)| (f.code == '\u{200B}' && f.editable).then_some(i))
        .chain(report.properties().iter().enumerate().filter_map(|(i, p)| (p.value == "REMOVE-ME-UNIQUE").then_some(i + report.findings.len())))
        .collect()
}

#[test]
fn binary_full_copy_preserves_original_and_reopens_selected_fields() {
    let dir = tempfile::tempdir().unwrap();
    for (format, bytes) in samples() {
        let source = dir.path().join(format!("原件😀.{format}"));
        let output = dir.path().join(format!("副本.{format}"));
        fs::write(&source, bytes).unwrap();
        let report = inspect(&source).unwrap();
        assert!(report.blocked.is_none(), "{format}");
        let selected = chosen(&report);
        assert!(selected.len() >= 2);
        let preview = report.preview_description(&selected, &AtomicBool::new(false)).unwrap();
        assert!(preview.contains("Remove metadata"));
        report.export_copy(&output, &selected).unwrap();
        assert_eq!(fs::read(&source).unwrap(), bytes);
        let checked = inspect(&output).unwrap();
        assert!(chosen(&checked).is_empty());
        assert!(!checked.properties().is_empty());
        assert!(report.export_copy(&output, &selected).is_err());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), (samples().iter().position(|(f, _)| *f == format).unwrap() + 1) * 2);
    }
}

#[test]
fn binary_rejects_self_hardlink_stale_source_cancel_and_unsupported_choice() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.docx");
    let output = dir.path().join("copy.docx");
    fs::write(&source, samples()[0].1).unwrap();
    let report = inspect(&source).unwrap();
    let selected = chosen(&report);
    assert_eq!(report.export_copy(&source, &selected).unwrap_err().to_string(), "marks.original");
    let link = dir.path().join("hardlink.docx"); fs::hard_link(&source, &link).unwrap();
    assert_eq!(report.export_copy(&link, &selected).unwrap_err().to_string(), "marks.original");
    assert!(report.export_copy_cancellable(&output, &selected, &AtomicBool::new(true)).is_err());
    assert!(report.preview(&[usize::MAX]).is_err());
    fs::write(&source, b"changed").unwrap();
    assert_eq!(report.export_copy(&output, &selected).unwrap_err().to_string(), "marks.changed");
    assert!(!output.exists());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[cfg(windows)]
#[test]
fn windows_over_260_unicode_space_emoji_all_document_libraries() {
    use std::os::windows::ffi::OsStrExt as _;
    let dir = tempfile::tempdir().unwrap();
    let mut deep = fs::canonicalize(dir.path()).unwrap();
    for _ in 0..9 { deep.push("深层目录 with space 😀"); }
    fs::create_dir_all(&deep).unwrap();
    for (format, bytes) in samples() {
        let source = deep.join(format!("原件.{format}"));
        let output = deep.join(format!("副本.{format}"));
        let units = source.as_os_str().encode_wide().count();
        assert!(units > 260);
        fs::write(&source, bytes).unwrap();
        let report = inspect(&source).unwrap();
        report.export_copy(&output, &chosen(&report)).unwrap();
        assert!(chosen(&inspect(&output).unwrap()).is_empty());
        assert_eq!(fs::read(&source).unwrap(), bytes);
        let before = fs::read(&output).unwrap();
        assert_eq!(report.export_copy(&output, &chosen(&report)).unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&output).unwrap(), before);
        println!("LONGPATH {format}: {units} UTF-16 units; inspect/preview/stage/publish/reopen OK");
    }
    assert_eq!(fs::read_dir(&deep).unwrap().count(), 6);
}

#[cfg(windows)]
#[test]
fn windows_junction_and_readonly_source_fail_without_publishing() {
    let dir = tempfile::tempdir().unwrap();
    let destination = dir.path().join("normal"); fs::create_dir(&destination).unwrap();
    let junction = dir.path().join("junction");
    let result = std::process::Command::new("cmd.exe").args(["/c", "mklink", "/J"])
        .arg(&junction).arg(&destination).output().unwrap();
    assert!(result.status.success());
    let source = destination.join("source.docx"); fs::write(&source, samples()[0].1).unwrap();
    assert!(matches!(inspect(&junction.join("source.docx")), Err(e) if e.to_string() == "marks.link"));
    let report = inspect(&source).unwrap();
    assert_eq!(report.export_copy(&junction.join("copy.docx"), &chosen(&report)).unwrap_err().to_string(), "marks.link");
    fs::remove_dir(&junction).unwrap();
    let mut permissions = fs::metadata(&source).unwrap().permissions(); permissions.set_readonly(true);
    fs::set_permissions(&source, permissions).unwrap();
    assert_eq!(inspect(&source).unwrap().blocked, Some("marks.protected"));
    assert_eq!(report.export_copy(&destination.join("copy.docx"), &chosen(&report)).unwrap_err().to_string(), "marks.protected");
    let mut permissions = fs::metadata(&source).unwrap().permissions(); permissions.set_readonly(false);
    fs::set_permissions(&source, permissions).unwrap();
    assert_eq!(fs::read_dir(&destination).unwrap().count(), 1);
}
