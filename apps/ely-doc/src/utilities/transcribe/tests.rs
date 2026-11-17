use super::*;
use crate::files::Template;
use crate::tests::{docs, settle, with_window};
use gpui::TestAppContext;

fn setup(cx: &mut TestAppContext, dir: &std::path::Path) -> (Entity<Docs>, Entity<Transcribe>) {
    let docs = docs(cx, dir).expect("built engine required");
    with_window(cx, &docs, |docs, _, cx| docs.new_from(Template::Blank, cx));
    settle(cx, |app| {
        docs.read(app)
            .active_tab()
            .is_some_and(|t| t.view.read(app).settled())
    });
    with_window(cx, &docs, |docs, w, cx| {
        docs.on_transcribe(&crate::utilities::TranscribeText, w, cx)
    });
    let panel = cx.update(|app| match docs.read(app).dialog.as_ref().unwrap() {
        crate::actions::Dialog::Transcribe(p) => p.clone(),
        _ => panic!("transcription panel"),
    });
    (docs, panel)
}

fn input(cx: &mut TestAppContext, docs: &Entity<Docs>) -> String {
    cx.update(|app| {
        let docs = docs.read(app);
        let doc = docs.active_tab().unwrap().doc.clone();
        let mut worker = docs.core.worker.lock().unwrap();
        worker.run(&doc, "edit.select_all", &[]).unwrap();
        let entries = worker.copy(&doc).expect("read the complete selection");
        if entries.is_empty() {
            return String::new();
        }
        let (_, bytes) = entries
            .into_iter()
            .find(|(mime, _)| mime.starts_with("text/plain"))
            .expect("plain text for the complete text document");
        String::from_utf8(bytes)
            .expect("UTF-8 document text")
            .replace("\r\n", "\n")
    })
}

fn begin(cx: &mut TestAppContext, panel: &Entity<Transcribe>, text: &str) {
    panel.update(cx, |p, cx| {
        p.source.update(cx, |f, cx| f.set_text(text, cx));
        p.speed.update(cx, |f, cx| f.set_text("3000", cx));
        p.start(cx);
    });
}

#[test]
fn timed_transcription_pauses_resumes_and_inserts_unicode_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let (docs, panel) = setup(&mut cx, dir.path());
    begin(&mut cx, &panel, "中e\u{301}👨‍👩‍👧‍👦\n尾");
    settle(&cx, |app| panel.read(app).position >= 1);
    panel.update(&mut cx, |p, cx| p.pause(cx));
    settle(&cx, |app| !panel.read(app).inflight);
    let before = cx.update(|app| panel.read(app).position);
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.executor().run_until_parked();
    assert_eq!(
        cx.update(|app| panel.read(app).position),
        before,
        "paused input stays put"
    );
    panel.update(&mut cx, |p, cx| p.resume(cx));
    settle(&cx, |app| panel.read(app).message == "transcribe.done");
    assert_eq!(cx.update(|app| panel.read(app).position), 5);
    assert_eq!(input(&mut cx, &docs), "中e\u{301}👨‍👩‍👧‍👦\n尾");
}

#[test]
fn timed_transcription_stop_keeps_only_acknowledged_prefix() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let (docs, panel) = setup(&mut cx, dir.path());
    begin(&mut cx, &panel, &"甲".repeat(100));
    settle(&cx, |app| panel.read(app).position >= 1);
    panel.update(&mut cx, |p, cx| p.stop("transcribe.stopped", cx));
    settle(&cx, |app| !panel.read(app).inflight);
    let before = cx.update(|app| panel.read(app).position);
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.executor().run_until_parked();
    assert_eq!(cx.update(|app| panel.read(app).position), before);
    assert!(before < 100);
    assert_eq!(input(&mut cx, &docs), "甲".repeat(before));
}

#[test]
fn timed_transcription_closing_or_switching_tab_cancels_before_first_character() {
    for switch in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let mut cx = TestAppContext::single();
        let _quit = ely_ui::testing::quit_on_drop(&cx);
        let (docs, panel) = setup(&mut cx, dir.path());
        begin(&mut cx, &panel, "SHOULD_NOT_APPEAR");
        if switch {
            with_window(&mut cx, &docs, |docs, _, cx| {
                docs.new_from(Template::Blank, cx)
            });
        } else {
            docs.update(&mut cx, |docs, cx| {
                docs.dialog = None;
                cx.notify();
            });
        }
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.executor().run_until_parked();
        assert_eq!(cx.update(|app| panel.read(app).position), 0);
        assert_eq!(input(&mut cx, &docs), "");
    }
}

#[test]
fn timed_transcription_does_not_follow_an_external_cursor_change() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let (docs, panel) = setup(&mut cx, dir.path());
    begin(&mut cx, &panel, "UNCHANGED");
    cx.update(|app| {
        let docs = docs.read(app);
        let tab = docs.active_tab().unwrap();
        docs.core
            .worker
            .lock()
            .unwrap()
            .post_key(&tab.doc, 0, 1025)
            .unwrap();
    });
    settle(&cx, |app| panel.read(app).message == "transcribe.failed");
    assert_eq!(cx.update(|app| panel.read(app).position), 0);
    assert_eq!(input(&mut cx, &docs), "");
}

#[test]
fn transcription_form_keeps_oversized_input_and_rejects_it_without_truncation() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let (docs, panel) = setup(&mut cx, dir.path());
    let long = "a".repeat(65537);
    panel.update(&mut cx, |p, cx| {
        p.source.update(cx, |f, cx| f.set_text(long.clone(), cx));
        p.start(cx);
        assert_eq!(p.source.read(cx).text(), long);
        assert_eq!(p.message, "transcribe.invalid");
        assert!(!p.running);
        p.source.update(cx, |f, cx| f.set_text("safe", cx));
        p.speed.update(cx, |f, cx| f.set_text("30000", cx));
        p.start(cx);
        assert_eq!(p.speed.read(cx).text(), "30000");
        assert_eq!(p.message, "transcribe.invalid");
        assert!(!p.running);
    });
    assert_eq!(input(&mut cx, &docs), "");
}

#[test]
fn variable_speed_can_be_applied_while_waiting_and_paused_without_duplicate_characters() {
    let dir=tempfile::tempdir().unwrap();
    let mut cx=TestAppContext::single();
    let _quit=ely_ui::testing::quit_on_drop(&cx);
    let (docs,panel)=setup(&mut cx,dir.path());
    panel.update(&mut cx,|p,cx| {
        p.source.update(cx,|f,cx|f.set_text("中e\u{301}尾文",cx));
        p.speed.update(cx,|f,cx|f.set_text("1",cx));
        p.start(cx);
    });
    cx.executor().run_until_parked();
    panel.update(&mut cx,|p,cx| {
        p.variable=true;
        p.speed.update(cx,|f,cx|f.set_text("2400",cx));
        p.max_speed.update(cx,|f,cx|f.set_text("3000",cx));
        p.apply_speed(cx);
    });
    settle(&cx,|app|panel.read(app).position>=1);
    panel.update(&mut cx,|p,cx|p.pause(cx));
    settle(&cx,|app|!panel.read(app).inflight);
    let before=cx.update(|app|panel.read(app).position);
    panel.update(&mut cx,|p,cx| {
        p.speed.update(cx,|f,cx|f.set_text("3000",cx));
        p.max_speed.update(cx,|f,cx|f.set_text("2999",cx));
        p.apply_speed(cx);
        assert_eq!(p.message,"transcribe.invalid_speed");
        assert!((2400..=3000).contains(&p.pace.rate(p.position)));
        p.max_speed.update(cx,|f,cx|f.set_text("3000",cx));
        p.apply_speed(cx);
    });
    cx.executor().advance_clock(Duration::from_secs(2));cx.executor().run_until_parked();
    assert_eq!(cx.update(|app|panel.read(app).position),before);
    panel.update(&mut cx,|p,cx|p.resume(cx));
    settle(&cx,|app|panel.read(app).message=="transcribe.done");
    cx.executor().advance_clock(Duration::from_secs(65));cx.executor().run_until_parked();
    assert_eq!(input(&mut cx,&docs),"中e\u{301}尾文");
}

#[test]
fn selection_transcription_prefills_then_replaces_only_the_selected_text() {
    use crate::tests::type_into;
    let dir=tempfile::tempdir().unwrap();let mut cx=TestAppContext::single();
    let _quit=ely_ui::testing::quit_on_drop(&cx);
    let (docs,_)=setup(&mut cx,dir.path());
    docs.update(&mut cx,|d,cx| {d.dialog=None;cx.notify();});
    type_into(&mut cx,&docs,"KEEP 中e\u{301}尾END");
    let selected=cx.update(|app| {
        let d=docs.read(app);let tab=d.active_tab().unwrap();let mut w=d.core.worker.lock().unwrap();
        for _ in 0..3 {w.post_key(&tab.doc,0,1026|4096).unwrap();}
        w.now(&tab.doc).unwrap()
    });
    settle(&cx,|app|docs.read(app).active_tab().unwrap().view.read(app).read_at()==selected);
    with_window(&mut cx,&docs,|d,_,cx|d.open_selection(crate::utilities::selection::Action::Transcribe,cx));
    settle(&cx,|app|docs.read(app).dialog.is_some());
    let panel=cx.update(|app|match docs.read(app).dialog.as_ref().unwrap() {
        crate::actions::Dialog::Transcribe(p)=>p.clone(),_=>panic!("transcription"),
    });
    panel.update(&mut cx,|p,cx| {
        assert_eq!(p.source.read(cx).text(),"END");
        assert!(p.bound.is_some());
        p.speed.update(cx,|f,cx|f.set_text("3000",cx));p.start(cx);
    });
    settle(&cx,|app|panel.read(app).message=="transcribe.done");
    assert_eq!(input(&mut cx,&docs),"KEEP 中e\u{301}尾END");
}

#[test]
fn selected_source_rejects_a_new_caret_before_start() {
    use crate::tests::{type_into,settled};
    let dir=tempfile::tempdir().unwrap();let mut cx=TestAppContext::single();
    let _quit=ely_ui::testing::quit_on_drop(&cx);
    let (docs,_)=setup(&mut cx,dir.path());
    docs.update(&mut cx,|d,cx| {d.dialog=None;cx.notify();});
    type_into(&mut cx,&docs,"KEEP");
    docs.update(&mut cx,|d,cx|d.run_active("edit.select_all",&[],cx));settled(&cx,&docs);
    with_window(&mut cx,&docs,|d,_,cx|d.open_selection(crate::utilities::selection::Action::Transcribe,cx));
    settle(&cx,|app|docs.read(app).dialog.is_some());
    let panel=cx.update(|app|match docs.read(app).dialog.as_ref().unwrap() {crate::actions::Dialog::Transcribe(p)=>p.clone(),_=>panic!("panel")});
    cx.update(|app| {let d=docs.read(app);let mut w=d.core.worker.lock().unwrap();w.post_key(&d.active_tab().unwrap().doc,0,1027).unwrap();});
    settled(&cx,&docs);
    panel.update(&mut cx,|p,cx|p.start(cx));
    cx.executor().advance_clock(Duration::from_secs(2));cx.executor().run_until_parked();
    assert_eq!(cx.update(|app|panel.read(app).position),0);
    assert_eq!(input(&mut cx,&docs),"KEEP");
}
