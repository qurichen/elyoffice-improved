use super::*;
use sha2::{Digest as _, Sha256};

const COMPETITOR: &[u8] = b"created by a different process after selection";

fn choose(cx: &mut TestAppContext, directory: &Path, target: &Path) -> gpui::WindowsSaveSelection {
    let result = cx.update(|cx| {
        cx.prompt_for_new_file(
            directory,
            Some("source.docx"),
            "docx",
            Some(("overwrite?", "missing")),
        )
    });
    cx.simulate_new_path_selection(|_| Some(target.to_path_buf()));
    cx.run_until_parked();
    gpui::block_on(result)
        .expect("picker receiver")
        .expect("picker result")
        .expect("selected file")
}

#[test]
#[ignore = "child process fixture for the selected-value race"]
fn create_competitor() {
    use std::io::Write as _;
    let mut file = std::fs::File::create_new("competing.docx").expect("create competitor");
    file.write_all(COMPETITOR).expect("write competitor");
    file.sync_all().expect("flush competitor");
}

#[gpui::test]
fn selected_false_same_value_refuses_another_process(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("fixture directory");
    let (window, source) = window(cx, dir.path());
    let target = dir.path().join("competing.docx");
    let selected = choose(cx, dir.path(), &target);
    assert_eq!(selected.path, target);
    assert_eq!(selected.existed, Some(false));
    assert!(!target.try_exists().expect("target missing at selection"));

    let child = std::process::Command::new(std::env::current_exe().expect("test executable"))
        .current_dir(dir.path())
        .args([
            "--exact",
            "save::tests::batch::closeout::create_competitor",
            "--ignored",
        ])
        .output()
        .expect("start other process after selection");
    let output = String::from_utf8_lossy(&child.stdout);
    assert!(
        child.status.success() && output.contains("1 passed"),
        "{output}"
    );
    let before = Sha256::digest(std::fs::read(&target).expect("competitor before Save As"));
    assert_eq!(before, Sha256::digest(COMPETITOR));

    window
        .update(cx, |host, window, cx| {
            host.write_as_selected(0, selected, Some(After::Window), window, cx);
        })
        .expect("move the same returned value into the writer");
    cx.run_until_parked();

    let after = Sha256::digest(std::fs::read(&target).expect("competitor after Save As"));
    assert_eq!(after, before, "the other process's file was overwritten");
    assert_eq!(std::fs::read(&source).expect("source"), b"original");
    window
        .update(cx, |host, _, cx| {
            let tab = &host.core.tabs[0];
            assert!(tab.dirty(cx), "document must remain unsaved");
            assert_eq!(tab.view.read(cx).content, "edited draft");
            assert_eq!(tab.session.state(), ely_files::SaveState::SaveFailed);
            assert_eq!(tab.session.path(), Some(source.as_path()));
            assert_eq!(host.cancelled, 1, "pending close must stop");
        })
        .expect("document window stays open");
    assert_eq!(
        root_entries(dir.path()),
        ["competing.docx", "scratch", "source.docx"]
    );
    println!(
        "Some(false) same-value: refused; child exit=0; SHA256={after:x}; unsaved=true; source path retained; edits retained; close stopped; staging leftovers=0"
    );
}

#[gpui::test]
fn selected_false_recreates_deleted_own_path(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("fixture directory");
    let (window, source) = window(cx, dir.path());
    std::fs::remove_file(&source).expect("delete only this test's source fixture");
    let selected = choose(cx, dir.path(), &source);
    assert_eq!(selected.path, source);
    assert_eq!(selected.existed, Some(false));
    window
        .update(cx, |host, window, cx| {
            host.write_as_selected(0, selected, None, window, cx);
        })
        .expect("save to the selected own path");
    cx.run_until_parked();
    assert_eq!(
        std::fs::read(&source).expect("own file recreated"),
        b"edited draft"
    );
    window
        .update(cx, |host, _, _| {
            let tab = &host.core.tabs[0];
            assert_eq!(tab.session.path(), Some(source.as_path()));
            assert_eq!(tab.session.state(), ely_files::SaveState::Saved);
            assert_eq!(tab.session.revision(), tab.session.saved_revision());
            assert_eq!(host.cancelled, 0, "no conflict or failure");
        })
        .expect("document window remains");
    assert_eq!(root_entries(dir.path()), ["scratch", "source.docx"]);
    println!(
        "Deleted own path: created=true; content=edited draft; session path unchanged; saved=true; conflict=false; staging leftovers=0"
    );
}

fn root_entries(root: &Path) -> Vec<String> {
    let mut entries: Vec<_> = std::fs::read_dir(root)
        .expect("root contents")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .into_string()
                .expect("fixture name")
        })
        .collect();
    entries.sort();
    entries
}
