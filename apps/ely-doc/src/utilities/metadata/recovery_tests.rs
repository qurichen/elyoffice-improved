use super::*;
use crate::tests::{docs, settle, with_window};
use gpui::TestAppContext;

#[test]
fn metadata_preserves_an_oversized_existing_description_when_only_title_changes() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = docs(&mut cx, dir.path()).unwrap();
    let description = "长".repeat(20000);
    let source = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:dc="http://purl.org/dc/elements/1.1/" office:mimetype="application/vnd.oasis.opendocument.text" office:version="1.3"><office:meta><dc:description>{description}</dc:description></office:meta><office:body><office:text><text:p>BODY</text:p></office:text></office:body></office:document>"#
    );
    let file = dir.path().join("metadata.fodt");
    std::fs::write(&file, &source).unwrap();
    with_window(&mut cx, &docs, |d, _, cx| d.open_file(file.clone(), cx));
    settle(&cx, |app| {
        docs.read(app)
            .active_tab()
            .is_some_and(|t| t.view.read(app).settled())
    });
    with_window(&mut cx, &docs, |d, w, cx| {
        d.on_properties(&crate::utilities::DocumentProperties, w, cx)
    });
    settle(&cx, |app| {
        matches!(
            docs.read(app).dialog,
            Some(crate::actions::Dialog::Metadata(_))
        )
    });
    let panel = cx.update(|app| match docs.read(app).dialog.as_ref().unwrap() {
        crate::actions::Dialog::Metadata(p) => p.clone(),
        _ => panic!("properties"),
    });
    panel.update(&mut cx, |p, cx| {
        assert!(
            p.fields[3].read(cx).text() == description,
            "the complete existing description is loaded"
        );
        p.fields[0].update(cx, |f, cx| f.set_text("Title only", cx));
        p.apply(cx);
    });
    settle(&cx, |app| !panel.read(app).busy);
    cx.update(|app| {
        assert!(
            panel.read(app).data.values[3] == description,
            "the complete existing description is preserved"
        );
        assert_eq!(panel.read(app).data.values[0], "Title only");
    });
    assert_eq!(
        std::fs::read_to_string(file).unwrap(),
        source,
        "opening/applying does not overwrite the source"
    );
}

#[test]
fn later_utility_edits_produce_new_recovery_points_and_pending_edits_wait() {
    use ely_office::Recovering as _;
    assert!(
        std::env::var_os("ELY_DATA_DIR").is_some(),
        "use the isolated Windows regression runner"
    );
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let (docs, panel) = super::tests::setup(&mut cx, dir.path());
    let id = cx.update(|app| docs.read(app).core.active.unwrap());
    docs.update(&mut cx, |d, cx| {
        d.core.keeping = Some(ely_office::Keeping::start(ely_platform::AppId::Doc).unwrap());
        d.keep_tab(id, "draft.fodt", false, cx);
    });
    let folder = ely_platform::data_dir(ely_platform::AppId::Doc)
        .unwrap()
        .join("recovery")
        .join(format!("{}-{id}", std::process::id()));
    let recovery = ely_files::Recovery::new(folder);
    let mut previous = Vec::new();
    let mut edited = 0;
    for title in ["FIRST_UTILITY_POINT", "SECOND_UTILITY_POINT"] {
        panel.update(&mut cx, |p, cx| {
            p.fields[0].update(cx, |f, cx| f.set_text(title, cx));
            p.apply(cx);
        });
        docs.update(&mut cx, |d, cx| {
            assert!(!d.active_tab().unwrap().view.read(cx).settled());
            d.keep_points(cx);
        });
        settle(&cx, |app| {
            !panel.read(app).busy && docs.read(app).active_tab().unwrap().dirty(app)
        });
        let now = cx.update(|app| docs.read(app).active_tab().unwrap().view.read(app).edited());
        assert!(now > edited, "utility edits advance the recovery clock");
        edited = now;
        docs.update(&mut cx, |d, cx| d.keep_points(cx));
        settle(&cx, |_| {
            recovery
                .newest()
                .unwrap()
                .is_some_and(|p| std::fs::read(&p.content).unwrap() != previous)
        });
        previous = std::fs::read(recovery.newest().unwrap().unwrap().content).unwrap();
        assert!(String::from_utf8_lossy(&previous).contains(title));
    }
    docs.update(&mut cx, |d, _| d.core.keeping.as_mut().unwrap().end());
}
