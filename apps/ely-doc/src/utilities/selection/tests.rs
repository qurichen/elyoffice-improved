use super::*;
use crate::tests::{blank, docs, settle, settled, type_into, with_window};
use gpui::TestAppContext;

#[test]
fn empty_selection_does_not_open_a_panel_or_change_the_document() {
    let dir=tempfile::tempdir().unwrap();
    let mut cx=TestAppContext::single();
    let _quit=ely_ui::testing::quit_on_drop(&cx);
    let docs=docs(&mut cx,dir.path()).unwrap();
    blank(&mut cx,&docs);
    settled(&cx,&docs);
    for action in [Action::Translate,Action::Transcribe] {
        with_window(&mut cx,&docs,|docs,_,cx| docs.open_selection(action,cx));
        cx.executor().run_until_parked();
        for _ in 0..20 { cx.executor().advance_clock(std::time::Duration::from_millis(20)); cx.executor().run_until_parked(); std::thread::sleep(std::time::Duration::from_millis(10)); }
        cx.update(|app| {assert!(docs.read(app).dialog.is_none());assert!(!docs.read(app).active_tab().unwrap().dirty(app));});
    }
}

#[test]
fn context_action_refuses_a_changed_revision_or_a_different_tab() {
    let dir=tempfile::tempdir().unwrap();
    let mut cx=TestAppContext::single();
    let _quit=ely_ui::testing::quit_on_drop(&cx);
    let docs=docs(&mut cx,dir.path()).unwrap();
    let first=blank(&mut cx,&docs);
    type_into(&mut cx,&docs,"original");
    let at=cx.update(|app|docs.read(app).active_tab().unwrap().view.read(app).request_read());
    type_into(&mut cx,&docs," changed");
    docs.update(&mut cx,|d,cx|d.selection_menu_action(first,&at,Action::Translate,cx));
    cx.update(|app|assert!(docs.read(app).dialog.is_none()));
    blank(&mut cx,&docs);
    docs.update(&mut cx,|d,cx|d.selection_menu_action(first,&at,Action::Transcribe,cx));
    cx.update(|app|assert!(docs.read(app).dialog.is_none()));
}

#[test]
fn reading_a_selection_then_switching_tabs_cannot_write_into_the_new_tab() {
    let dir=tempfile::tempdir().unwrap();
    let mut cx=TestAppContext::single();
    let _quit=ely_ui::testing::quit_on_drop(&cx);
    let docs=docs(&mut cx,dir.path()).unwrap();
    let original=blank(&mut cx,&docs);
    type_into(&mut cx,&docs,"source");
    docs.update(&mut cx,|d,cx|d.run_active("edit.select_all",&[],cx));
    settled(&cx,&docs);
    with_window(&mut cx,&docs,|d,_,cx|d.open_selection(Action::Transcribe,cx));
    blank(&mut cx,&docs);
    settle(&cx,|app|docs.read(app).active_tab().unwrap().view.read(app).settled());
    let panel=cx.update(|app|match docs.read(app).dialog.as_ref() {
        Some(Dialog::Transcribe(p))=>Some(p.clone()),_=>None,
    });
    if let Some(panel)=panel {
        panel.update(&mut cx,|p,cx| {p.start(cx);p.resume(cx);});
        cx.executor().advance_clock(std::time::Duration::from_secs(2));
        cx.executor().run_until_parked();
    }
    cx.update(|app| {
        let d=docs.read(app);let current=d.active_tab().unwrap();
        assert_ne!(d.core.active,Some(original));
        assert!(!current.dirty(app));
        let mut w=d.core.worker.lock().unwrap();
        w.run(&current.doc,"edit.select_all",&[]).unwrap();
        assert!(w.copy(&current.doc).unwrap().is_empty());
        let source=d.tab(original).unwrap();
        w.run(&source.doc,"edit.select_all",&[]).unwrap();
        assert_eq!(source.doc.selection_text(&mut w).unwrap(),"source");
    });
}
