use super::*;
use crate::files::Template;
use crate::tests::{docs, settle, with_window};
use gpui::TestAppContext;

pub(super) fn setup(
    cx: &mut TestAppContext,
    dir: &std::path::Path,
) -> (Entity<Docs>, Entity<Properties>) {
    let docs = docs(cx, dir).expect("built engine required");
    with_window(cx, &docs, |docs, _, cx| docs.new_from(Template::Blank, cx));
    settle(cx, |app| {
        docs.read(app)
            .active_tab()
            .is_some_and(|t| t.view.read(app).settled())
    });
    with_window(cx, &docs, |docs, w, cx| {
        docs.on_properties(&crate::utilities::DocumentProperties, w, cx)
    });
    settle(cx, |app| {
        matches!(
            docs.read(app).dialog,
            Some(crate::actions::Dialog::Metadata(_))
        )
    });
    let panel = cx.update(|app| match docs.read(app).dialog.as_ref().unwrap() {
        crate::actions::Dialog::Metadata(p) => p.clone(),
        _ => panic!("properties panel"),
    });
    (docs, panel)
}

#[test]
fn metadata_panel_validates_the_entire_form_and_marks_the_document_dirty() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let (docs, panel) = setup(&mut cx, dir.path());
    panel.update(&mut cx, |p, cx| {
        p.fields[0].update(cx, |f, cx| f.set_text("Changed title", cx));
        p.fields[5].update(cx, |f, cx| f.set_text("2025-02-29T00:00:00Z", cx));
        p.apply(cx);
        assert!(!p.busy);
        assert!(p.message.is_some());
        assert_ne!(p.data.values[0], "Changed title");
        p.fields[5].update(cx, |f, cx| f.set_text("2024-02-29T00:00:00Z", cx));
        p.apply(cx);
        assert!(
            docs.read(cx)
                .active_tab()
                .unwrap()
                .view
                .read(cx)
                .edit_pending()
        );
    });
    settle(&cx, |app| !panel.read(app).busy);
    cx.update(|app| {
        let p = panel.read(app);
        assert_eq!(p.data.values[0], "Changed title");
        assert_eq!(p.data.values[5], "2024-02-29T00:00:00Z");
    });
    settle(&cx, |app| docs.read(app).active_tab().unwrap().dirty(app));
}

#[test]
fn metadata_panel_never_follows_a_switched_tab() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let (docs, panel) = setup(&mut cx, dir.path());
    with_window(&mut cx, &docs, |docs, _, cx| {
        docs.new_from(Template::Blank, cx)
    });
    settle(&cx, |app| panel.read(app).cancelled.load(Ordering::SeqCst));
    panel.update(&mut cx, |p, cx| {
        p.fields[0].update(cx, |f, cx| f.set_text("WRONG TAB", cx));
        p.apply(cx);
        assert!(!p.busy);
    });
    cx.update(|app| {
        let docs = docs.read(app);
        for tab in &docs.core.tabs {
            let data = docs.core.worker.lock().unwrap().metadata(&tab.doc).unwrap();
            assert_ne!(data.values[0], "WRONG TAB");
        }
    });
}
