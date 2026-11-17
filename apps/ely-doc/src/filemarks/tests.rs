use super::*;
use gpui::{AppContext as _, TestAppContext};

#[cfg(windows)]
#[test]
fn windows_long_picker_uses_an_explicit_safe_ancestor_without_writing() {
    use std::{path::PathBuf, os::windows::ffi::OsStrExt as _};
    let short = PathBuf::from("C:/Users/example/Documents");
    assert_eq!(super::save::picker_directory(&short), Some(short.as_path()));
    let mut long = short;
    for _ in 0..20 { long.push("中文目录 with space 😀"); }
    let selected = super::save::picker_directory(&long).unwrap();
    assert!(long.starts_with(selected));
    assert_ne!(selected, long);
    assert!(selected.as_os_str().encode_wide().count() <= 240);
    assert!(super::save::picker_directory(std::path::Path::new("")).is_none());
}

#[test]
fn unsupported_format_failure_has_a_real_localized_message() {
    let cx = TestAppContext::single();
    cx.update(ely_ui::settings::install_defaults);
    cx.update(ely_ui::i18n::install);
    let error = std::io::Error::other("marks.unsupported");
    let message = cx.update(|app| failure(&error, app));
    assert!(message.contains("UTF-8"));
    assert_ne!(message, "marks.unsupported");
}

#[test]
fn choices_start_empty_and_new_choices_invalidate_preview_without_editing_source() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.txt");
    std::fs::write(&source, "中\u{200B}文\u{A0}x").unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = crate::tests::docs(&mut cx, dir.path()).expect("built LOK required");
    let panel = cx.new(|_| FileMarks::new(docs.downgrade(), inspection::inspect(&source).unwrap()));
    panel.update(&mut cx, |panel, cx| {
        assert!(panel.selected.is_empty() && panel.ready.is_none());
        panel.preview(cx);
        assert!(panel.ready.is_none());
        panel.choose(0, true);
        panel.preview(cx);
        assert_eq!(panel.ready.as_ref().unwrap().0, vec![0]);
        panel.choose(1, true);
        assert!(panel.ready.is_none());
        panel.preview(cx);
        assert_eq!(panel.ready.as_ref().unwrap().1, "中文 x");
    });
    assert_eq!(
        std::fs::read_to_string(source).unwrap(),
        "中\u{200B}文\u{A0}x"
    );
}

#[test]
fn cleaned_txt_reopens_through_the_existing_lok_document_engine() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("中文原件.txt");
    let target = dir.path().join("中文副本.txt");
    std::fs::write(&source, "中\u{200B}文\r\nAuthor © 2026").unwrap();
    inspection::inspect(&source)
        .unwrap()
        .export_copy(&target, &[0])
        .unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = crate::tests::docs(&mut cx, dir.path()).expect("built LOK required");
    cx.update(|app| {
        let mut worker = docs.read(app).core.worker.lock().unwrap();
        let doc = worker.unlock(&ely_lok::file_url(&target), "").unwrap();
        worker.run(&doc, "edit.select_all", &[]).unwrap();
        let reopened = doc.selection_text(&mut worker).unwrap();
        assert!(reopened.contains("中文") && reopened.contains("Author © 2026"));
        assert!(!reopened.contains('\u{200B}'));
        worker.close_doc(doc).unwrap();
    });
    assert_eq!(
        std::fs::read_to_string(source).unwrap(),
        "中\u{200B}文\r\nAuthor © 2026"
    );
}

#[test]
fn cleaned_packages_reopen_in_lok_with_equations_media_comments_and_long_paths() {
    let dir = tempfile::tempdir().unwrap();
    let mut deep = std::fs::canonicalize(dir.path()).unwrap();
    for _ in 0..9 { deep.push("深目录 with space 😀"); }
    std::fs::create_dir_all(&deep).unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = crate::tests::docs(&mut cx, dir.path()).expect("built LOK required");
    for (format, bytes) in [
        ("docx", &include_bytes!("../../../../tests/fixtures/file-marks/complex.docx")[..]),
        ("odt", &include_bytes!("../../../../tests/fixtures/file-marks/complex.odt")[..]),
    ] {
        let source = deep.join(format!("原件.{format}"));
        let target = deep.join(format!("副本.{format}"));
        std::fs::write(&source, bytes).unwrap();
        let report = inspection::inspect(&source).unwrap();
        let selected: Vec<_> = report.findings.iter().enumerate()
            .filter_map(|(i, f)| (f.code == '\u{200B}' && f.editable).then_some(i)).collect();
        assert!(!selected.is_empty());
        report.export_copy(&target, &selected).unwrap();
        cx.update(|app| {
            let mut worker = docs.read(app).core.worker.lock().unwrap();
            let document = worker.unlock(&ely_lok::file_url(&target), "").unwrap();
            assert!(!document.pages(&mut worker).unwrap().is_empty());
            worker.run(&document, "edit.select_all", &[]).unwrap();
            let text = document.selection_text(&mut worker).unwrap();
            assert!(text.contains("中文") && text.contains("KEEP-CITATION"), "{text}");
            worker.close_doc(document).unwrap();
        });
        assert_eq!(std::fs::read(&source).unwrap(), bytes);
        println!("ELY LOK {format}: complex copy reopened at {} Unicode scalars", target.to_string_lossy().chars().count());
    }
}

#[test]
fn package_metadata_choices_are_explicit_and_preview_runs_in_background() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.docx");
    let original = include_bytes!("../../../../tests/fixtures/file-marks/minimal.docx");
    std::fs::write(&source, original).unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = crate::tests::docs(&mut cx, dir.path()).expect("built LOK required");
    let report = inspection::inspect(&source).unwrap();
    let index = report.findings.len() + report.properties().iter().position(|p| p.value == "REMOVE-ME-UNIQUE").unwrap();
    let panel = cx.new(|_| FileMarks::new(docs.downgrade(), report));
    panel.update(&mut cx, |panel, cx| {
        assert!(panel.selected.is_empty());
        panel.choose(index, true);
        panel.preview(cx);
        assert!(panel.busy && panel.ready.is_none());
    });
    crate::tests::settle(&cx, |app| !panel.read(app).busy);
    cx.update(|app| {
        let panel = panel.read(app);
        assert!(panel.message.is_none(), "{:?}", panel.message);
        assert!(panel.ready.as_ref().unwrap().1.contains("REMOVE-ME-UNIQUE"));
    });
    assert_eq!(std::fs::read(&source).unwrap(), original);
}
