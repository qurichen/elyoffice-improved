use gpui::{AppContext as _, TestAppContext};
use crate::{actions::Dialog, tests::{docs, with_window}, translate::Translation};

#[test]
fn menu_mode_toggle_updates_an_already_open_translation_both_ways() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = docs(&mut cx, dir.path()).expect("built LOK required");
    cx.update(ely_gpui_component::init_for_tests);
    with_window(&mut cx, &docs, |docs, window, cx| {
        let owner = cx.weak_entity();
        docs.dialog = Some(Dialog::Translation(cx.new(|cx| Translation::new(owner, "hello".into(), window, cx))));
    });
    let panel = cx.update(|app| match docs.read(app).dialog.as_ref().unwrap() {
        Dialog::Translation(panel) => panel.clone(), _ => unreachable!(),
    });
    for expected in [true, false] {
        with_window(&mut cx, &docs, |docs, window, cx| docs.on_trace_mode(&crate::trace::ToggleTraceMode, window, cx));
        cx.update(|app| {
            assert_eq!(docs.read(app).trace_mode, expected);
            assert_eq!(panel.read(app).trace_mode, expected, "open translation follows menu mode");
        });
    }
}
