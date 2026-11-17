use super::*;
use gpui::{Context, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, TestAppContext, VisualTestContext, Window};
use crate::{actions::Dialog, docs::Docs, files::Template, tests::{docs, settle, type_into, with_window}};
use crate::translate::TranslateSelection;
use ely_office::prelude::*;

struct Host(Entity<Docs>);
impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        gpui::div().size_full().relative().children(self.0.update(cx, |docs, cx| docs.dialog_element(window, cx)))
    }
}

fn frames(shown: &mut VisualTestContext) {
    for _ in 0..3 { shown.update(|window, _| window.refresh()); shown.run_until_parked(); }
}

#[test]
fn ai_traces_keep_request_origin_and_copy_whole_text_with_or_without_a_marker() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = docs(&mut cx, dir.path()).expect("built LOK required");
    cx.update(ely_gpui_component::init_for_tests);
    with_window(&mut cx, &docs, |docs, _, cx| docs.new_from(Template::Blank, cx));
    settle(&cx, |app| docs.read(app).core.active.is_some());
    type_into(&mut cx, &docs, "Hello");
    let (worker, doc) = cx.update(|app| {
        let docs = docs.read(app); (docs.core.worker.clone(), docs.active_tab().unwrap().doc.clone())
    });
    worker.lock().unwrap().run(&doc, "edit.select_all", &[]).unwrap();
    let selected = worker.lock().unwrap().now(&doc).unwrap();
    settle(&cx, |app| docs.read(app).active_tab().unwrap().view.read(app).read_at() == selected);
    with_window(&mut cx, &docs, |docs, window, cx| {
        docs.on_trace_mode(&crate::trace::ToggleTraceMode, window, cx);
        docs.on_translate(&TranslateSelection, window, cx);
    });
    settle(&cx, |app| matches!(docs.read(app).dialog, Some(Dialog::Translation(_))));
    let panel = cx.update(|app| match docs.read(app).dialog.as_ref().unwrap() {
        Dialog::Translation(panel) => panel.clone(), _ => unreachable!(),
    });
    assert!(cx.update(|app| panel.read(app).trace_mode));
    let output = format!("你好\u{200B}{}tail", "中".repeat(8200));
    let (config, job) = serve(200, answer(&output), String::new());
    panel.update(&mut cx, |panel, cx| {
        panel.store = Some(Store::at(dir.path().join("translation.json")));
        panel.endpoint.update(cx, |field, cx| field.set_text(config.endpoint, cx));
        panel.model.update(cx, |field, cx| field.set_text(config.model, cx));
        panel.enabled = true;
    });
    cx.run_until_parked();
    panel.update(&mut cx, |panel, cx| panel.start(Some("English"), false, cx));
    settle(&cx, |app| !panel.read(app).busy);
    let wire = job.join().unwrap();
    assert!(wire.contains("fixture-model"));
    assert_eq!(cx.update(|app| panel.read(app).origin.as_ref().unwrap().model.clone()), "fixture-model");
    panel.update(&mut cx, |panel, cx| panel.model.update(cx, |field, cx| field.set_text("changed-after-response", cx)));
    let window = cx.add_window(|_, _| Host(docs.clone()));
    let mut shown = VisualTestContext::from_window(window.into(), &cx);
    frames(&mut shown);
    let copy = shown.debug_bounds("translation-copy").unwrap();
    shown.simulate_click(copy.center(), gpui::Modifiers::none());
    let copied = cx.update(|app| app.read_from_clipboard().unwrap().text().unwrap());
    assert!(copied.starts_with("[[ElyOffice AI translation]]\nRequested model: fixture-model\n"));
    assert!(!copied.contains("changed-after-response"));
    assert!(copied.ends_with(&output));
    let toggle = shown.debug_bounds("translation-trace").unwrap();
    shown.simulate_click(toggle.center(), gpui::Modifiers::none());
    frames(&mut shown);
    assert!(!cx.update(|app| panel.read(app).trace_mode || docs.read(app).trace_mode));
    let copy = shown.debug_bounds("translation-copy").unwrap();
    shown.simulate_click(copy.center(), gpui::Modifiers::none());
    assert_eq!(cx.update(|app| app.read_from_clipboard().unwrap().text().unwrap()), output);
    assert_eq!(doc.selection_text(&mut worker.lock().unwrap()).unwrap().trim_end(), "Hello");
    assert!(!dir.path().join("translation.json").exists());
}
