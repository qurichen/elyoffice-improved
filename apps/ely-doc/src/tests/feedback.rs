use super::*;
use ely_gpui_component::primitives::Severity;
use gpui::{AppContext as _, Entity};

pub(crate) fn wire(cx: &mut TestAppContext, docs: &Entity<Docs>) -> Entity<ely_ui::Root> {
    cx.update(ely_gpui_component::init_for_tests);
    let mut root = None;
    with_window(cx, docs, |docs, window, cx| {
        let view = cx.entity().clone().into();
        let entity = ely_ui::document_root(
            ely_platform::AppId::Doc, view, &ely_ui::commands::FILE,
            vec![crate::utilities::menu(cx)], window, cx,
        );
        docs.core.root = entity.downgrade();
        root = Some(entity);
    });
    root.unwrap()
}

fn successes(root: &Entity<ely_ui::Root>, app: &gpui::App) -> Vec<String> {
    root.read(app).toasts(app).into_iter()
        .filter(|(_, severity)| *severity == Some(Severity::Success))
        .map(|(text, _)| text.to_string()).collect()
}

#[test]
fn save_as_and_save_report_success_only_after_the_file_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = docs(&mut cx, dir.path()).unwrap();
    let id = blank(&mut cx, &docs);
    let root = wire(&mut cx, &docs);
    type_into(&mut cx, &docs, "FIRST_SAVE");
    let path = dir.path().join("saved.docx");
    with_window(&mut cx, &docs, |docs, window, cx| {
        docs.write_as(id, path.clone(), None, window, cx);
        assert!(successes(&root, cx).is_empty(), "queuing a save is not completion");
    });
    settle(&cx, |app| successes(&root, app).iter().any(|s| s.contains("saved.docx")));
    assert!(std::fs::read(&path).unwrap().starts_with(b"PK"));
    let before = std::fs::read(&path).unwrap();
    settle(&cx, |app| !docs.read(app).active_tab().unwrap().dirty(app));
    let root = wire(&mut cx, &docs);
    type_into(&mut cx, &docs, "SECOND_SAVE");
    with_window(&mut cx, &docs, |docs, window, cx| docs.save(id, None, window, cx));
    written(&cx, &path, Some(&before));
    settle(&cx, |app| !docs.read(app).tab(id).unwrap().exporting);
    assert!(text_of(&mut cx, &docs, &path).contains("SECOND_SAVE"));
    assert!(cx.update(|app| successes(&root, app).iter().any(|s| s.contains("saved.docx"))));
}

#[test]
fn batches_acknowledge_once_and_search_recounts_do_not_show_completion() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = docs(&mut cx, dir.path()).unwrap();
    let id = blank(&mut cx, &docs);
    let _root = wire(&mut cx, &docs);
    type_into(&mut cx, &docs, "cat cat");
    let notices = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let view = cx.update(|app| docs.read(app).tab(id).unwrap().view.clone());
    cx.update(|app| {
        let seen = notices.clone();
        app.subscribe(&view, move |_, done: &ely_lok::OperationFinished, _| seen.borrow_mut().push(done.0)).detach();
    });
    docs.update(&mut cx, |docs, cx| docs.run_all_in(id, &[("format.bold", &[]), ("format.italic", &[])], cx));
    settle(&cx, |_| notices.borrow().len() == 1);
    assert_eq!(*notices.borrow(), [ely_lok::Operation::Applied]);
    with_window(&mut cx, &docs, |docs, window, cx| docs.on_find(&ely_office::FindReplace, window, cx));
    let query = cx.update(|app| docs.read(app).core.finder.as_ref().unwrap().query.clone());
    query.update(&mut cx, |field, cx| field.set_text("cat", cx));
    settle(&cx, |app| docs.read(app).core.finder.as_ref().unwrap().all.len() == 2);
    assert_eq!(notices.borrow().len(), 1, "typing a query only updates its match count");
    docs.update(&mut cx, |docs, cx| docs.step(true, cx));
    settle(&cx, |_| notices.borrow().len() == 2);
    assert_eq!(notices.borrow()[1], ely_lok::Operation::Processed);
}

#[test]
fn a_canceled_or_refused_save_never_reports_success() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = docs(&mut cx, dir.path()).unwrap();
    let id = blank(&mut cx, &docs);
    let root = wire(&mut cx, &docs);
    with_window(&mut cx, &docs, |docs, _, cx| docs.save_as(id, None, cx));
    assert!(cx.did_prompt_for_new_path());
    cx.simulate_new_path_selection(|_| None);
    for _ in 0..30 { cx.executor().tick(); }
    with_window(&mut cx, &docs, |docs, window, cx| {
        docs.write_as(id, dir.path().join("refused.exe"), None, window, cx);
    });
    for _ in 0..30 { cx.executor().tick(); }
    assert!(cx.update(|app| successes(&root, app).is_empty()));
    assert!(!dir.path().join("refused.exe").exists());
}

#[test]
fn commands_acknowledge_worker_completion_and_stale_commands_never_succeed() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = docs(&mut cx, dir.path()).unwrap();
    let id = blank(&mut cx, &docs);
    let root = wire(&mut cx, &docs);
    type_into(&mut cx, &docs, "APPLY_FONT");
    docs.update(&mut cx, |docs, cx| {
        docs.run_active("format.bold", &[], cx);
        assert!(successes(&root, cx).is_empty());
    });
    settle(&cx, |app| !successes(&root, app).is_empty());
    settle(&cx, |app| docs.read(app).tab(id).unwrap().view.read(app).state(".uno:Bold") == Some("true"));
    let other = blank(&mut cx, &docs);
    let root2 = wire(&mut cx, &docs);
    let at = cx.update(|app| docs.read(app).tab(other).unwrap().view.read(app).read_at());
    type_into(&mut cx, &docs, "NEW_REVISION");
    docs.update(&mut cx, |docs, cx| docs.run_on(other, &at, "format.italic", &[], cx));
    settle(&cx, |app| root2.read(app).toasts(app).iter().any(|(_, level)| *level == Some(Severity::Danger)));
    assert!(cx.update(|app| successes(&root2, app).is_empty()));
}
