use super::*;
use gpui::{Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window};
use crate::{actions::Dialog, docs::Docs, tests::{docs, settle, with_window}, translate::{Translation, WriteText}};

struct Host(Entity<Docs>);
impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        gpui::div().size_full().relative().children(self.0.update(cx, |docs, cx| docs.dialog_element(window, cx)))
    }
}

fn panel(cx: &TestAppContext, docs: &Entity<Docs>) -> Entity<Translation> {
    cx.update(|app| match docs.read(app).dialog.as_ref().unwrap() {
        Dialog::Translation(panel) => panel.clone(), _ => unreachable!(),
    })
}

fn frames(shown: &mut VisualTestContext) {
    for _ in 0..3 { shown.update(|window, _| window.refresh()); shown.run_until_parked(); }
}

#[test]
fn writing_opens_without_a_document_or_selection_and_blocks_empty_or_disabled_requests() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = docs(&mut cx, dir.path()).expect("built LOK required");
    cx.update(ely_gpui_component::init_for_tests);
    assert!(cx.update(|app| docs.read(app).core.active.is_none()));
    with_window(&mut cx, &docs, |docs, window, cx| docs.on_write(&WriteText, window, cx));
    let panel = panel(&cx, &docs);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    panel.update(&mut cx, |panel, cx| {
        assert!(panel.writing() && panel.source.is_empty() && !panel.enabled);
        panel.store = Some(Store::at(dir.path().join("translation.json")));
        panel.endpoint.update(cx, |field, cx| field.set_text(format!("http://{}/api", listener.local_addr().unwrap()), cx));
        panel.model.update(cx, |field, cx| field.set_text("fixture", cx));
        panel.write(cx);
        assert_eq!(panel.failure, Some(Failure::Disabled));
        panel.enabled = true;
        panel.write(cx);
        assert_eq!(panel.failure, Some(Failure::Empty));
        panel.start(Some("English"), false, cx);
        assert_eq!(panel.failure, Some(Failure::Configuration));
    });
    listener.set_nonblocking(true).unwrap();
    assert!(listener.accept().is_err());
    assert!(!dir.path().join("translation.json").exists());
}

#[test]
fn writing_preview_copy_and_mode_toggles_keep_the_complete_generated_origin() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = docs(&mut cx, dir.path()).expect("built LOK required");
    cx.update(ely_gpui_component::init_for_tests);
    with_window(&mut cx, &docs, |docs, window, cx| {
        docs.on_trace_mode(&crate::trace::ToggleTraceMode, window, cx);
        docs.on_write(&WriteText, window, cx);
    });
    let panel = panel(&cx, &docs);
    let output = format!("草稿\u{200B}\n{}tail", "中".repeat(8200));
    let (config, job) = serve(200, answer(&output), String::new());
    panel.update(&mut cx, |panel, cx| {
        panel.store = Some(Store::at(dir.path().join("translation.json")));
        panel.endpoint.update(cx, |field, cx| field.set_text(config.endpoint, cx));
        panel.model.update(cx, |field, cx| field.set_text(config.model, cx));
        panel.enabled = true;
        panel.prompt.as_ref().unwrap().update(cx, |field, cx| field.set_text("写一段欢迎词", cx));
    });
    cx.run_until_parked();
    let window = cx.add_window(|_, _| Host(docs.clone()));
    let mut shown = VisualTestContext::from_window(window.into(), &cx);
    frames(&mut shown);
    let generate = shown.debug_bounds("writing-generate").unwrap();
    shown.simulate_click(generate.center(), gpui::Modifiers::none());
    settle(&cx, |app| !panel.read(app).busy);
    let request = job.join().unwrap();
    let body: Value = serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(body["messages"][1]["content"], "写一段欢迎词");
    cx.update(|app| {
        let panel = panel.read(app);
        assert_eq!(panel.output, output);
        assert_eq!(panel.origin.as_ref().unwrap().target, None);
    });
    panel.update(&mut cx, |panel, cx| panel.model.update(cx, |field, cx| field.set_text("edited-model", cx)));
    frames(&mut shown);
    let copy = shown.debug_bounds("translation-copy").unwrap();
    shown.simulate_click(copy.center(), gpui::Modifiers::none());
    let copied = cx.update(|app| app.read_from_clipboard().unwrap().text().unwrap());
    assert!(copied.starts_with("[[ElyOffice AI generated text]]\nRequested model: fixture-model\n\n"));
    assert!(copied.ends_with(&output) && !copied.contains("edited-model"));
    with_window(&mut cx, &docs, |docs, window, cx| docs.on_trace_mode(&crate::trace::ToggleTraceMode, window, cx));
    assert!(!cx.update(|app| panel.read(app).trace_mode || docs.read(app).trace_mode));
    frames(&mut shown);
    let copy = shown.debug_bounds("translation-copy").unwrap();
    shown.simulate_click(copy.center(), gpui::Modifiers::none());
    assert_eq!(cx.update(|app| app.read_from_clipboard().unwrap().text().unwrap()), output);
    panel.update(&mut cx, |panel, cx| panel.prompt.as_ref().unwrap().update(cx, |field, cx| field.set_text("改写为另一段", cx)));
    cx.run_until_parked();
    assert!(cx.update(|app| panel.read(app).output.is_empty() && panel.read(app).origin.is_none()));
    assert!(cx.update(|app| docs.read(app).core.active.is_none()));
    assert!(!dir.path().join("translation.json").exists());
}

#[test]
fn closed_writing_dialog_discards_a_late_result_with_no_origin_or_copy() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = docs(&mut cx, dir.path()).expect("built LOK required");
    cx.update(ely_gpui_component::init_for_tests);
    with_window(&mut cx, &docs, |docs, window, cx| docs.on_write(&WriteText, window, cx));
    let panel = panel(&cx, &docs);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1/chat/completions", listener.local_addr().unwrap());
    let received = Arc::new(AtomicBool::new(false)); let sent = received.clone();
    let (release, wait) = std::sync::mpsc::channel();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap(); request(&mut stream);
        sent.store(true, Ordering::SeqCst);
        wait.recv_timeout(Duration::from_secs(10)).unwrap();
        let body = answer("late writing result");
        write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    });
    panel.update(&mut cx, |panel, cx| {
        panel.store = Some(Store::at(dir.path().join("translation.json")));
        panel.endpoint.update(cx, |field, cx| field.set_text(url, cx));
        panel.model.update(cx, |field, cx| field.set_text("fixture", cx));
        panel.enabled = true;
        panel.prompt.as_ref().unwrap().update(cx, |field, cx| field.set_text("write", cx));
    });
    cx.run_until_parked();
    panel.update(&mut cx, |panel, cx| panel.write(cx));
    settle(&cx, |_| received.load(Ordering::SeqCst));
    let window = cx.add_window(|_, _| Host(docs.clone()));
    let mut shown = VisualTestContext::from_window(window.into(), &cx);
    frames(&mut shown);
    let close = shown.debug_bounds("translation-close").unwrap();
    shown.simulate_click(close.center(), gpui::Modifiers::none());
    assert!(cx.update(|app| docs.read(app).dialog.is_none()));
    release.send(()).unwrap(); server.join().unwrap();
    settle(&cx, |app| !panel.read(app).busy);
    cx.update(|app| {
        let panel = panel.read(app);
        assert!(panel.cancelled.load(Ordering::SeqCst));
        assert!(panel.output.is_empty() && panel.origin.is_none());
    });
}
