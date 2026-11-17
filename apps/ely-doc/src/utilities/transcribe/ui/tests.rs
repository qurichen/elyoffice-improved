use super::*;
use crate::tests::{docs, blank, settle, settled, with_window};
use gpui::{TestAppContext, VisualTestContext};

struct Host(Entity<Docs>);
impl Render for Host {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().relative().size_full().children(self.0.update(cx,|d,cx|d.dialog_element(w,cx)))
    }
}

fn frames(shown: &mut VisualTestContext) {
    for _ in 0..3 {shown.update(|w,_|w.refresh());shown.run_until_parked();}
}

#[test]
fn variable_speed_buttons_apply_and_show_visible_validation() {
    let dir=tempfile::tempdir().unwrap();let mut cx=TestAppContext::single();
    let _quit=ely_ui::testing::quit_on_drop(&cx);
    let docs=docs(&mut cx,dir.path()).unwrap();
    cx.update(ely_gpui_component::init_for_tests);blank(&mut cx,&docs);settled(&cx,&docs);
    with_window(&mut cx,&docs,|d,w,cx|d.on_transcribe(&crate::utilities::TranscribeText,w,cx));
    let panel=cx.update(|app|match docs.read(app).dialog.as_ref().unwrap() {crate::actions::Dialog::Transcribe(p)=>p.clone(),_=>panic!("panel")});
    let window=cx.add_window(|_,_|Host(docs.clone()));
    let mut shown=VisualTestContext::from_window(window.into(),&cx);
    frames(&mut shown);
    let variable=shown.debug_bounds("transcribe-variable").unwrap();
    shown.simulate_click(variable.center(),gpui::Modifiers::none());frames(&mut shown);
    assert!(cx.update(|app|panel.read(app).variable));
    panel.update(&mut cx,|p,cx| {
        p.speed.update(cx,|f,cx|f.set_text("300",cx));
        p.max_speed.update(cx,|f,cx|f.set_text("100",cx));
    });
    let apply=shown.debug_bounds("transcribe-apply-speed").unwrap();
    shown.simulate_click(apply.center(),gpui::Modifiers::none());frames(&mut shown);
    assert_eq!(cx.update(|app|panel.read(app).message),"transcribe.invalid_speed");
    let feedback=shown.debug_bounds("transcribe-feedback").unwrap();
    let start=shown.debug_bounds("transcribe-start").unwrap();
    assert!(feedback.origin.y>=start.bottom());
    panel.update(&mut cx,|p,cx| {
        p.source.update(cx,|f,cx|f.set_text("AB",cx));
        p.speed.update(cx,|f,cx|f.set_text("2400",cx));
        p.max_speed.update(cx,|f,cx|f.set_text("3000",cx));
    });
    frames(&mut shown);
    let apply=shown.debug_bounds("transcribe-apply-speed").unwrap();
    shown.simulate_click(apply.center(),gpui::Modifiers::none());frames(&mut shown);
    assert_eq!(cx.update(|app|panel.read(app).message),"transcribe.speed_applied");
    let start=shown.debug_bounds("transcribe-start").unwrap();
    shown.simulate_click(start.center(),gpui::Modifiers::none());
    settle(&cx,|app|panel.read(app).message=="transcribe.done");
    assert_eq!(cx.update(|app|panel.read(app).position),2);
}
