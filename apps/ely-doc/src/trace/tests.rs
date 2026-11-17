use super::*;
use gpui::{Entity, TestAppContext, VisualTestContext};
use crate::{files::Template, tests::{docs, settle, type_into, with_window, written}};

struct Host(Entity<Docs>);
impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().relative().children(self.0.update(cx, |docs, cx| docs.dialog_element(window, cx)))
    }
}

#[test]
fn inspecting_and_toggling_traces_never_edits_or_saves_the_document() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = docs(&mut cx, dir.path()).expect("built LOK required");
    cx.update(ely_gpui_component::init_for_tests);
    with_window(&mut cx, &docs, |docs, _, cx| docs.new_from(Template::Blank, cx));
    settle(&cx, |app| docs.read(app).core.active.is_some());
    type_into(&mut cx, &docs, "中文\u{200B}trace");
    let path = dir.path().join("original.docx");
    with_window(&mut cx, &docs, |docs, window, cx| docs.write_as(docs.core.active.unwrap(), path.clone(), None, window, cx));
    written(&cx, &path, None);
    settle(&cx, |app| !docs.read(app).active_tab().unwrap().dirty(app));
    let before = std::fs::read(&path).unwrap();
    let (worker, doc) = cx.update(|app| {
        let docs = docs.read(app); (docs.core.worker.clone(), docs.active_tab().unwrap().doc.clone())
    });
    worker.lock().unwrap().run(&doc, "edit.select_all", &[]).unwrap();
    let selected = doc.selection_text(&mut worker.lock().unwrap()).unwrap();
    assert!(selected.contains('\u{200B}'));
    with_window(&mut cx, &docs, |docs, window, cx| docs.on_traces(&ShowTraces, window, cx));
    settle(&cx, |app| matches!(docs.read(app).dialog, Some(crate::actions::Dialog::Traces(_))));
    let panel = cx.update(|app| match docs.read(app).dialog.as_ref().unwrap() {
        crate::actions::Dialog::Traces(panel) => panel.clone(), _ => unreachable!(),
    });
    assert_eq!(cx.update(|app| panel.read(app).source.clone()), selected);
    assert!(cx.update(|app| panel.read(app).scan.preview.contains("⟦U+200B⟧")));
    let window = cx.add_window(|_, _| Host(docs.clone()));
    let mut shown = VisualTestContext::from_window(window.into(), &cx);
    for _ in 0..3 { shown.update(|window, _| window.refresh()); shown.run_until_parked(); }
    let toggle = shown.debug_bounds("trace-mode").expect("visible trace switch");
    shown.simulate_click(toggle.center(), gpui::Modifiers::none());
    assert!(cx.update(|app| docs.read(app).trace_mode && panel.read(app).enabled));
    assert!(!cx.update(|app| docs.read(app).active_tab().unwrap().dirty(app)));
    assert_eq!(std::fs::read(path).unwrap(), before);
    assert_eq!(doc.selection_text(&mut worker.lock().unwrap()).unwrap(), selected);
    assert!(!dir.path().join("translation.json").exists());
}
