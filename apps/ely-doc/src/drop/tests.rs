use crate::{docs::Docs, files::Template, tests::*};
use ely_office::prelude::*;
use gpui::{AppContext as _, Entity, ExternalPaths, FileDropEvent, InputEvent as _, IntoElement, Render, TestAppContext, Window};
use std::path::PathBuf;

struct Host(Entity<Docs>);

fn initialize(cx: &mut TestAppContext) {
    cx.update(ely_gpui_component::init_for_tests);
    cx.update(|app| {
        ely_lok::init(app);
        ely_ui::set_document_menus(
            ely_platform::AppId::Doc, &ely_ui::commands::FILE,
            vec![crate::utilities::menu(app)], app,
        );
    });
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        self.0.clone()
    }
}

fn event(cx: &mut TestAppContext, window: gpui::AnyWindowHandle, event: FileDropEvent) {
    cx.update_window(window, |_, window, app| {
        window.draw(app).clear(app);
        window.dispatch_event(event.to_platform_input(), app);
    }).unwrap();
}

fn drop_paths(cx: &mut TestAppContext, window: gpui::AnyWindowHandle, paths: &[PathBuf]) {
    let position = gpui::point(gpui::px(600.), gpui::px(400.));
    event(cx, window, FileDropEvent::Entered {
        position, paths: ExternalPaths(paths.iter().cloned().collect()),
    });
    event(cx, window, FileDropEvent::Submit { position });
}

#[test]
fn dropping_unicode_files_keeps_the_unsaved_draft_and_deduplicates_open_files() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = docs(&mut cx, dir.path()).expect("built LOK required");
    initialize(&mut cx);
    let draft = blank(&mut cx, &docs);
    type_into(&mut cx, &docs, "保留未保存内容");
    let first = dir.path().join("中文 报告.FODT");
    let second = dir.path().join("second.fodt");
    let bytes = cx.update(|app| Template::Letter.fodt(app));
    for path in [&first, &second] { std::fs::write(path, &bytes).unwrap(); }
    let window = cx.add_window(|_, _| Host(docs.clone()));
    cx.update(|app| docs.update(app, |docs, _| docs.core.window = Some(window.into())));
    drop_paths(&mut cx, window.into(), &[first.clone(), second.clone(), first.clone()]);
    settle(&cx, |app| docs.read(app).core.tabs.len() == 3 && docs.read(app).core.loading.is_empty());
    cx.update(|app| {
        let docs = docs.read(app);
        let draft = docs.tab(draft).unwrap();
        assert!(draft.dirty(app));
        assert!(draft.session.path().is_none());
        assert_eq!(docs.core.tabs.iter().filter(|tab| tab.session.path() == Some(first.as_path())).count(), 1);
    });
    drop_paths(&mut cx, window.into(), std::slice::from_ref(&first));
    cx.update(|app| {
        let docs = docs.read(app);
        assert_eq!(docs.core.tabs.len(), 3);
        assert_eq!(docs.active_tab().unwrap().session.path(), Some(first.as_path()));
        let mut worker = docs.core.worker.lock().unwrap();
        let doc = &docs.tab(draft).unwrap().doc;
        worker.run(doc, "edit.select_all", &[]).unwrap();
        assert!(doc.selection_text(&mut worker).unwrap().contains("保留未保存内容"));
    });
    for path in [&first, &second] { assert_eq!(std::fs::read(path).unwrap(), bytes.as_bytes()); }
}

#[test]
fn canceled_drop_and_open_dialog_never_open_or_replace_a_document() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = docs(&mut cx, dir.path()).expect("built LOK required");
    initialize(&mut cx);
    let draft = blank(&mut cx, &docs);
    let path = dir.path().join("valid.fodt");
    std::fs::write(&path, cx.update(|app| Template::Blank.fodt(app))).unwrap();
    let window = cx.add_window(|_, _| Host(docs.clone()));
    cx.update(|app| docs.update(app, |docs, _| docs.core.window = Some(window.into())));
    event(&mut cx, window.into(), FileDropEvent::Entered {
        position: gpui::point(gpui::px(600.), gpui::px(400.)),
        paths: ExternalPaths([path.clone()].into_iter().collect()),
    });
    event(&mut cx, window.into(), FileDropEvent::Exited);
    assert_eq!(cx.update(|app| docs.read(app).core.next), draft + 1);
    with_window(&mut cx, &docs, |docs, window, cx| docs.on_new(&ely_ui::commands::New, window, cx));
    drop_paths(&mut cx, window.into(), &[path]);
    cx.update(|app| {
        let docs = docs.read(app);
        assert_eq!(docs.core.tabs.len(), 1);
        assert_eq!(docs.core.next, draft + 1);
        assert!(matches!(docs.dialog, Some(crate::actions::Dialog::Templates)));
    });
}

#[test]
fn unsupported_directories_and_missing_files_do_not_block_a_valid_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = docs(&mut cx, dir.path()).expect("built LOK required");
    initialize(&mut cx);
    let draft = blank(&mut cx, &docs);
    let folder = dir.path().join("folder.docx");
    std::fs::create_dir(&folder).unwrap();
    let executable = dir.path().join("never-run.exe");
    std::fs::write(&executable, b"not a document").unwrap();
    let good = dir.path().join("valid.fodt");
    let bytes = cx.update(|app| Template::Blank.fodt(app));
    std::fs::write(&good, bytes).unwrap();
    let window = cx.add_window(|_, _| Host(docs.clone()));
    cx.update(|app| docs.update(app, |docs, _| docs.core.window = Some(window.into())));
    drop_paths(&mut cx, window.into(), &[executable, folder, dir.path().join("gone.docx"), good.clone()]);
    settle(&cx, |app| docs.read(app).core.tabs.len() == 2 && docs.read(app).core.loading.is_empty());
    cx.update(|app| {
        assert_eq!(docs.read(app).active_tab().unwrap().session.path(), Some(good.as_path()));
        assert!(docs.read(app).tab(draft).is_some());
    });
}
