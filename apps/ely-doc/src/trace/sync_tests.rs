use super::*;
use gpui::{AppContext as _, TestAppContext};
use crate::tests::{docs, with_window};

#[test]
fn menu_mode_toggle_updates_an_already_open_inspector_both_ways() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = docs(&mut cx, dir.path()).expect("built LOK required");
    let panel = cx.new(|_| Traces { owner: docs.downgrade(), source: "a\u{200B}".into(),
        scan: text::scan("a\u{200B}"), enabled: false, selected: Vec::new() });
    docs.update(&mut cx, |docs, _| docs.dialog = Some(crate::actions::Dialog::Traces(panel.clone())));
    for expected in [true, false] {
        with_window(&mut cx, &docs, |docs, window, cx| docs.on_trace_mode(&ToggleTraceMode, window, cx));
        cx.update(|app| {
            assert_eq!(docs.read(app).trace_mode, expected);
            assert_eq!(panel.read(app).enabled, expected, "open inspector follows menu mode");
        });
    }
}
