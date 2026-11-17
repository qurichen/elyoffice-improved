use super::*;
use crate::tests::{blank, docs, settle, settled, with_window, written};
use gpui::{TestAppContext, VisualTestContext};

struct Host(Entity<Docs>);
impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().relative().size_full().children(self.0.update(cx, |docs, cx| docs.dialog_element(window, cx)))
    }
}

fn frames(shown: &mut VisualTestContext) {
    for _ in 0..3 { shown.update(|window, _| window.refresh()); shown.run_until_parked(); }
}

#[test]
fn apply_button_shows_invalid_dates_and_success_below_the_scrolling_form() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let (docs, panel) = super::tests::setup(&mut cx, dir.path());
    cx.update(ely_gpui_component::init_for_tests);
    let window = cx.add_window(|_, _| Host(docs.clone()));
    let mut shown = VisualTestContext::from_window(window.into(), &cx);
    panel.update(&mut cx, |p, cx| p.fields[5].update(cx, |f, cx| f.set_text("2025-02-29", cx)));
    frames(&mut shown);
    let apply = shown.debug_bounds("metadata-apply").expect("apply button");
    shown.simulate_click(apply.center(), gpui::Modifiers::none());
    frames(&mut shown);
    assert!(cx.update(|app| panel.read(app).message_error));
    let body = shown.debug_bounds("metadata-body").unwrap();
    let feedback = shown.debug_bounds("metadata-feedback").unwrap();
    let apply = shown.debug_bounds("metadata-apply").unwrap();
    assert!(feedback.origin.y >= body.bottom());
    assert!(feedback.bottom() <= apply.origin.y);
    assert!(feedback.size.height > gpui::px(0.));
    panel.update(&mut cx, |p, cx| p.fields[5].update(cx, |f, cx| f.set_text("2024-02-29 12:34:56", cx)));
    shown.simulate_click(apply.center(), gpui::Modifiers::none());
    settle(&cx, |app| panel.read(app).data.values[5] == "2024-02-29T12:34:56Z");
    frames(&mut shown);
    assert!(!cx.update(|app| panel.read(app).message_error));
    assert!(cx.update(|app| docs.read(app).active_tab().unwrap().dirty(app)));
}

#[test]
fn apply_and_save_button_persists_creation_date_in_docx_and_odt() {
    for extension in ["docx", "odt"] {
        let dir = tempfile::tempdir().unwrap();
        let mut cx = TestAppContext::single();
        let _quit = ely_ui::testing::quit_on_drop(&cx);
        let docs = docs(&mut cx, dir.path()).unwrap();
        let id = blank(&mut cx, &docs);
        let root = crate::tests::feedback::wire(&mut cx, &docs);
        let target = dir.path().join(format!("created.{extension}"));
        with_window(&mut cx, &docs, |docs, window, cx| docs.write_as(id, target.clone(), None, window, cx));
        written(&cx, &target, None);
        settle(&cx, |app| !docs.read(app).tab(id).unwrap().dirty(app));
        settled(&cx, &docs);
        let before = std::fs::read(&target).unwrap();
        with_window(&mut cx, &docs, |docs, window, cx| docs.on_properties(&crate::utilities::DocumentProperties, window, cx));
        settle(&cx, |app| docs.read(app).dialog.is_some());
        let panel = cx.update(|app| match docs.read(app).dialog.as_ref().unwrap() {
            crate::actions::Dialog::Metadata(p) => p.clone(), _ => panic!("properties panel"),
        });
        let window = cx.add_window(|_, _| Host(docs.clone()));
        docs.update(&mut cx, |docs, _| docs.core.window = Some(window.into()));
        let mut shown = VisualTestContext::from_window(window.into(), &cx);
        panel.update(&mut cx, |p, cx| p.fields[5].update(cx, |f, cx| f.set_text("2024-02-29 12:34:56", cx)));
        frames(&mut shown);
        let save = shown.debug_bounds("metadata-save").expect("apply and save button");
        shown.simulate_click(save.center(), gpui::Modifiers::none());
        written(&cx, &target, Some(&before));
        settle(&cx, |app| docs.read(app).dialog.is_none() && !docs.read(app).tab(id).unwrap().exporting);
        cx.update(|app| {
            let docs = docs.read(app);
            let mut worker = docs.core.worker.lock().unwrap();
            let reopened = worker.load(&ely_lok::file_url(&target)).unwrap();
            assert_eq!(worker.metadata(&reopened).unwrap().values[5].trim_end_matches('Z'), "2024-02-29T12:34:56");
            worker.close_doc(reopened).unwrap();
            assert!(root.read(app).toasts(app).iter().any(|(s, _)| s.contains("created.")));
        });
    }
}

#[test]
fn invalidated_metadata_panel_keeps_the_changed_notice_and_never_starts_save() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let (docs, panel) = super::tests::setup(&mut cx, dir.path());
    panel.update(&mut cx, |p, cx| {
        p.fields[0].update(cx, |field, cx| field.set_text("RACE_TEST", cx));
        p.save_after = true;
        p.apply(cx);
    });
    docs.update(&mut cx, |docs, cx| { docs.core.active = None; cx.notify(); });
    settle(&cx, |app| !panel.read(app).busy && panel.read(app).cancelled.load(Ordering::SeqCst));
    cx.update(|app| {
        assert!(panel.read(app).message_error);
        assert_eq!(panel.read(app).message.as_deref(), Some(Docs::text(app, "utilities.changed", &[]).as_ref()));
    });
    assert!(!cx.did_prompt_for_new_path());
}

#[test]
fn apply_and_save_with_no_changes_can_cancel_save_as_without_false_success() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let (docs, panel) = super::tests::setup(&mut cx, dir.path());
    let root = crate::tests::feedback::wire(&mut cx, &docs);
    panel.update(&mut cx, |p, cx| { p.save_after = true; p.apply(cx); });
    settle(&cx, |app| docs.read(app).dialog.is_none());
    assert!(cx.did_prompt_for_new_path());
    cx.simulate_new_path_selection(|_| None);
    for _ in 0..30 { cx.executor().tick(); }
    assert!(cx.update(|app| root.read(app).toasts(app).iter().all(|(_, level)| *level != Some(ely_gpui_component::primitives::Severity::Success))));
    assert!(cx.update(|app| docs.read(app).active_tab().unwrap().session.path().is_none()));
}
