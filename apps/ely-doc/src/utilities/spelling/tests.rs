use super::*;
use crate::tests::{blank, docs, settle, settled, type_into, with_window};
use gpui::TestAppContext;

#[test]
fn spelling_switch_reports_actual_state_without_marking_a_saved_document_dirty() {
    let dir=tempfile::tempdir().unwrap();
    let mut cx=TestAppContext::single();
    let _quit=ely_ui::testing::quit_on_drop(&cx);
    let docs=docs(&mut cx,dir.path()).unwrap();
    blank(&mut cx,&docs);
    settled(&cx,&docs);
    for enabled in [false,true,true,false] {
        with_window(&mut cx,&docs,|docs,w,cx| {
            if enabled {docs.on_spelling_enable(&EnableSpelling,w,cx)}
            else {docs.on_spelling_disable(&DisableSpelling,w,cx)}
        });
        let expected=if enabled {"true"} else {"false"};
        settle(&cx,|app| {let d=docs.read(app);let v=d.active_tab().unwrap().view.read(app);v.settled()&&v.state(".uno:SpellOnline")==Some(expected)});
        cx.update(|app|assert!(!docs.read(app).active_tab().unwrap().dirty(app)));
    }
}

#[test]
fn spelling_on_and_off_changes_actual_error_underlines() {
    let dir=tempfile::tempdir().unwrap();
    let mut cx=TestAppContext::single();
    let _quit=ely_ui::testing::quit_on_drop(&cx);
    let docs=docs(&mut cx,dir.path()).unwrap();
    blank(&mut cx,&docs);
    type_into(&mut cx,&docs,"Teh qqqqqqq end ");
    let paint=|cx: &mut TestAppContext| cx.update(|app| {
        let d=docs.read(app);let tab=d.active_tab().unwrap();
        let mut w=d.core.worker.lock().unwrap();
        let tile=tab.doc.paint_tile(&mut w,(0,0,7680,7680),(512,512)).unwrap();
        tile.pixels.chunks_exact(4).filter(|p| p[2]>120 && p[2]>p[1].saturating_add(60) && p[2]>p[0].saturating_add(60)).count()
    });
    with_window(&mut cx,&docs,|d,w,cx|d.on_spelling_enable(&EnableSpelling,w,cx));
    settled(&cx,&docs);
    let mut on=0;
    for _ in 0..30 {on=paint(&mut cx);if on>5 {break;}cx.executor().run_until_parked();std::thread::sleep(std::time::Duration::from_millis(50));}
    with_window(&mut cx,&docs,|d,w,cx|d.on_spelling_disable(&DisableSpelling,w,cx));
    settled(&cx,&docs);
    let off=paint(&mut cx);
    assert!(on>off+5,"error underline pixels: enabled={on}, disabled={off}");
}
