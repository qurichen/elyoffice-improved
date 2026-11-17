use std::{fs, io, os::windows::fs::OpenOptionsExt, path::Path};

use crate::{SaveError, SaveState, Session, save, save_as};
use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};

fn prevent_replace(path: &Path) -> fs::File {
    fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(path)
        .expect("the owned fixture is held without delete sharing")
}

fn dirty(path: &Path) -> Session {
    let mut session = Session::load(path.to_owned()).expect("load fixture");
    session.edit();
    session
}

fn failed(result: Result<crate::Saved, SaveError>, session: &Session) {
    assert!(matches!(result, Err(SaveError::Io(ref error))
        if matches!(error.kind(), io::ErrorKind::PermissionDenied | io::ErrorKind::Other)),
        "the real filesystem must refuse replacement");
    assert_eq!(session.state(), SaveState::SaveFailed, "failure cannot report saved");
}

#[test]
fn an_in_use_target_keeps_original_and_draft_then_retries() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("busy.docx");
    fs::write(&path, b"original document").unwrap();
    let mut session = dirty(&path);
    let revision = session.revision();
    let held = prevent_replace(&path);
    failed(save(&mut session, b"edited document"), &session);
    assert_eq!(fs::read(&path).unwrap(), b"original document");
    assert_eq!(session.revision(), revision, "the draft revision remains unsaved");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1, "no partial file remains");
    drop(held);
    save(&mut session, b"edited document").expect("retry after releasing owned lock");
    assert_eq!(fs::read(&path).unwrap(), b"edited document");
    assert_eq!(session.state(), SaveState::Saved);
}

#[test]
fn a_target_becoming_read_only_keeps_draft_until_retry() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("readonly.xlsx");
    fs::write(&path, b"original workbook").unwrap();
    let mut session = dirty(&path);
    let permissions = fs::metadata(&path).unwrap().permissions();
    let mut locked = permissions.clone();
    locked.set_readonly(true);
    fs::set_permissions(&path, locked).unwrap();
    let result = save(&mut session, b"unsaved workbook");
    fs::set_permissions(&path, permissions).expect("restore fixture permissions");
    failed(result, &session);
    assert_eq!(fs::read(&path).unwrap(), b"original workbook");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    save(&mut session, b"unsaved workbook").expect("retry");
    assert_eq!(fs::read(&path).unwrap(), b"unsaved workbook");
    assert_eq!(session.state(), SaveState::Saved);
}

#[test]
fn failed_save_as_keeps_source_identity_and_target_until_retry() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.pptx");
    let target = dir.path().join("target.pptx");
    fs::write(&source, b"original presentation").unwrap();
    fs::write(&target, b"other presentation").unwrap();
    let mut session = dirty(&source);
    let held = prevent_replace(&target);
    failed(save_as(&mut session, &target, b"draft presentation"), &session);
    assert_eq!(session.path(), Some(source.as_path()));
    assert_eq!(fs::read(&source).unwrap(), b"original presentation");
    assert_eq!(fs::read(&target).unwrap(), b"other presentation");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    drop(held);
    save_as(&mut session, &target, b"draft presentation").expect("retry");
    assert_eq!(session.path(), Some(target.as_path()));
    assert_eq!(fs::read(&source).unwrap(), b"original presentation");
    assert_eq!(fs::read(&target).unwrap(), b"draft presentation");
    assert_eq!(session.state(), SaveState::Saved);
}

#[test]
fn an_external_change_is_kept_when_the_draft_saves_as_a_copy() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("changed.docx");
    let copy = dir.path().join("my-copy.docx");
    fs::write(&source, b"original").unwrap();
    let mut session = dirty(&source);
    fs::write(&source, b"external version with a different length").unwrap();
    assert!(matches!(save(&mut session, b"my unsaved draft"), Err(SaveError::Conflict)));
    assert_eq!(session.state(), SaveState::ExternalModified);
    assert!(!copy.exists());
    save_as(&mut session, &copy, b"my unsaved draft").expect("keep draft in another file");
    assert_eq!(fs::read(&source).unwrap(), b"external version with a different length");
    assert_eq!(fs::read(&copy).unwrap(), b"my unsaved draft");
    assert_eq!(session.state(), SaveState::Saved);
}

const COMPETING_CONTENT: &[u8] = b"created independently before the move";
const CHILD_TEST: &str = "save::tests::failure::create_competing_save_target";

thread_local! {
    static AFTER_SYNC: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        const { std::cell::RefCell::new(None) };
}

pub(in crate::save) fn run_after_sync() {
    if let Some(hook) = AFTER_SYNC.with(|slot| slot.take()) {
        hook();
    }
}

struct ClearAfterSync;

impl Drop for ClearAfterSync {
    fn drop(&mut self) {
        AFTER_SYNC.with(|slot| slot.take());
    }
}

#[test]
#[ignore = "subprocess fixture for the Windows Save As race test"]
fn create_competing_save_target() {
    use std::io::Write as _;
    let mut file = fs::File::create_new("target.docx").expect("create the competing target");
    file.write_all(COMPETING_CONTENT).expect("write competing bytes");
    file.sync_all().expect("flush competing bytes");
}

#[test]
fn save_as_new_refuses_a_target_created_before_move() {
    use sha2::{Digest as _, Sha256};

    let dir = tempfile::tempdir().expect("temporary folder");
    let source = dir.path().join("source.docx");
    let target = dir.path().join("target.docx");
    fs::write(&source, b"original source").expect("write source");
    let mut session = dirty(&source);
    let revision = session.revision();
    let saved_revision = session.saved_revision();
    assert!(!target.try_exists().expect("check target before selection"));

    let root = dir.path().to_path_buf();
    let _reset = ClearAfterSync;
    AFTER_SYNC.with(|slot| {
        let previous = slot.replace(Some(Box::new(move || {
            let child = std::process::Command::new(std::env::current_exe().expect("test executable"))
                .current_dir(&root)
                .args(["--exact", CHILD_TEST, "--ignored"])
                .output()
                .expect("launch competing process");
            let stdout = String::from_utf8_lossy(&child.stdout);
            assert!(child.status.success() && stdout.contains("1 passed"), "{stdout}");
            let written = fs::read(root.join("target.docx")).expect("read competing file");
            assert_eq!(Sha256::digest(written), Sha256::digest(COMPETING_CONTENT));
        })));
        assert!(previous.is_none(), "only one pause per save");
    });

    let result = crate::save_as_selected(&mut session, &target, b"edited draft", Some(false).into());
    assert_eq!(
        Sha256::digest(fs::read(&target).expect("read target after save")),
        Sha256::digest(COMPETING_CONTENT),
        "competing file hash changed after save"
    );
    assert!(
        matches!(&result, Err(SaveError::Io(error))
            if error.kind() == io::ErrorKind::AlreadyExists
                && error.get_ref().is_some_and(|cause| cause.is::<crate::SaveAsTargetExists>())),
        "the save must report the selected target collision"
    );
    assert_eq!(session.state(), SaveState::SaveFailed);
    assert_eq!(session.revision(), revision);
    assert_eq!(session.saved_revision(), saved_revision);
    assert_ne!(session.revision(), session.saved_revision());
    assert_eq!(session.path(), Some(source.as_path()));
    assert_eq!(fs::read(source).expect("read source"), b"original source");
    let mut names: Vec<_> = fs::read_dir(dir.path())
        .expect("read test directory")
        .map(|entry| entry.expect("directory entry").file_name())
        .collect();
    names.sort();
    assert_eq!(names, ["source.docx", "target.docx"]);
}

#[test]
fn save_as_selected_creates_a_new_target_without_a_race() {
    let dir = tempfile::tempdir().expect("temporary folder");
    let source = dir.path().join("source.docx");
    let target = dir.path().join("target.docx");
    fs::write(&source, b"source").expect("write source");
    let mut session = dirty(&source);
    crate::save_as_selected(&mut session, &target, b"draft", Some(false).into()).expect("save new target");
    assert_eq!(fs::read(&target).expect("read target"), b"draft");
    assert_eq!(session.path(), Some(target.as_path()));
    assert_eq!(session.state(), SaveState::Saved);
}

#[test]
fn save_as_selected_true_and_unknown_keep_legacy_overwrite() {
    for existed in [Some(true), None] {
        let dir = tempfile::tempdir().expect("temporary folder");
        let source = dir.path().join("source.docx");
        let target = dir.path().join("target.docx");
        fs::write(&source, b"source").expect("write source");
        fs::write(&target, b"existing target").expect("write existing target");
        let mut session = dirty(&source);
        crate::save_as_selected(&mut session, &target, b"draft", existed.into()).expect("replace target");
        assert_eq!(fs::read(target).expect("read target"), b"draft");
        assert_eq!(session.state(), SaveState::Saved);
    }
}
