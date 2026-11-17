use super::*;
use crate::tests::settle;
use gpui::{InteractiveElement as _,Entity,IntoElement,ParentElement as _,Render,Styled as _,TestAppContext,VisualTestContext,div};

struct Host(Entity<Docs>);
impl Render for Host {
    fn render(&mut self,_: &mut Window,cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(div().h_8().w_96().debug_selector(||"spelling-click-target".into())
            .children(self.0.update(cx,|d,cx|d.spelling_status(cx))))
    }
}

fn frames(shown: &mut VisualTestContext) {
    for _ in 0..3 {shown.update(|w,_|w.refresh());shown.run_until_parked();}
}

#[test]
fn the_rendered_spelling_status_click_switches_state_and_error_underlines() {
    let dir=tempfile::tempdir().unwrap();let mut cx=TestAppContext::single();
    let _quit=ely_ui::testing::quit_on_drop(&cx);
    cx.update(ely_gpui_component::init_for_tests);
    let docs=super::script_tests::open(&mut cx,dir.path(),"qqqqqqq end");
    let window=cx.add_window(|_,_|Host(docs.clone()));
    let mut shown=VisualTestContext::from_window(window.into(),&cx);
    let mut baseline = None;
    for expected in ["false","true","false"] {
        frames(&mut shown);
        let bounds=shown.debug_bounds("spelling-click-target").unwrap();
        shown.simulate_click(bounds.center(),gpui::Modifiers::none());
        settle(&cx,|app| {let d=docs.read(app);let v=d.active_tab().unwrap().view.read(app);v.settled()&&v.state(".uno:SpellOnline")==Some(expected)});
        match (expected, baseline) {
            ("true", Some(off)) => assert!(super::script_tests::wait_for_underline(&mut cx, &docs, off) > off + 5),
            (_, Some(off)) => assert_eq!(super::script_tests::red(&mut cx, &docs), off),
            (_, None) => baseline = Some(super::script_tests::red(&mut cx, &docs)),
        }
        cx.update(|app|assert!(!docs.read(app).active_tab().unwrap().dirty(app)));
    }
}
