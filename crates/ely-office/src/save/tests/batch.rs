use std::{io, path::{Path, PathBuf}, sync::{Arc, Mutex}};
use gpui::{App, AppContext as _, Context, Entity, FocusHandle, Render, TestAppContext, Window, div};
use crate::{After, Core, Engine, Host, Kind, Load, Saving, Tab};

mod closeout;

struct Draft { content: String, focus: FocusHandle }
struct MemoryEngine;
struct Trial { core: Core<Self>, cancelled: usize }

impl Host for Trial {
    type Extra = ();
    type Engine = MemoryEngine;
    const KIND: Kind = Kind { app: ely_platform::AppId::Doc, kept: &["docx"], save_as: &["docx"], macros: None };
    fn core(&self) -> &Core<Self> { &self.core }
    fn core_mut(&mut self) -> &mut Core<Self> { &mut self.core }
    fn observed(&mut self, _: u64, _: &Entity<Draft>, _: &mut Context<Self>) {}
    fn close_cancelled(&mut self, _: &mut Context<Self>) { self.cancelled += 1; }
}
impl Render for Trial {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui::IntoElement { div() }
}
impl Engine for MemoryEngine {
    type Worker = ();
    type Doc = String;
    type View = Draft;
    type Loaded = ();
    type Import = ();
    fn load(_: &mut (), _: Load<()>) -> io::Result<()> { unreachable!("this test starts loaded") }
    fn open(_: &Arc<Mutex<()>>, _: (), _: &mut Window, _: &mut App) -> io::Result<(String, Entity<Draft>, String)> { unreachable!("this test starts loaded") }
    fn history(_: &mut (), doc: &String) -> io::Result<String> { Ok(doc.clone()) }
    fn write(_: &mut (), doc: &String, path: &Path, _: &str) -> io::Result<()> { std::fs::write(path, doc) }
    fn close(_: &mut (), _: String) -> io::Result<()> { Ok(()) }
    fn retire(_: &Entity<Draft>, _: &mut App) -> ely_gpui_component::primitives::Retired { Default::default() }
    fn settled(_: &Draft) -> bool { true }
    fn edited(_: &Draft) -> u64 { 1 }
    fn edit_pending(_: &Draft) -> bool { false }
    fn focus(view: &Draft) -> FocusHandle { view.focus.clone() }
    fn saved(_: &Entity<Draft>, _: &str, _: &mut App) {}
    fn watch<H: Host<Engine=Self>>(_: &Entity<Draft>, _: &mut Context<H>,
        _: impl Fn(&mut H, &Entity<Draft>, bool, &mut Context<H>) + 'static,
        _: impl Fn(&mut H, &str, &mut Context<H>) + 'static) {}
}

fn window(cx: &mut TestAppContext, root: &Path) -> (gpui::WindowHandle<Trial>, PathBuf) {
    cx.update(|cx| {
        ely_gpui_component::init_for_tests(cx);
        ely_ui::i18n::install_as("en-US", cx);
    });
    let source = root.join("source.docx");
    std::fs::write(&source, b"original").expect("source fixture");
    let source_for_window = source.clone();
    let scratch = root.join("scratch");
    std::fs::create_dir(&scratch).expect("scratch fixture");
    let window = cx.add_window(move |window, cx| {
        let mut core = Core::new(Arc::new(Mutex::new(())), scratch.clone(), cx);
        core.window = Some(window.window_handle());
        let view = cx.new(|cx| Draft { content: "edited draft".into(), focus: cx.focus_handle() });
        let mut session = ely_files::Session::load(source_for_window).expect("loaded fixture");
        session.edit();
        core.tabs.push(Tab { id: 0, view, doc: "edited draft".into(), session, registry: None,
            name: "source.docx".into(), modified: true, risk: None, mark: "original".into(),
            work: scratch, exporting: false, reopen: false, extra: () });
        core.active = Some(0);
        Trial { core, cancelled: 0 }
    });
    (window, source)
}

#[gpui::test]
fn save_as_collision_keeps_edits_and_stops_close(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("fixture directory");
    let (window, source) = window(cx, dir.path());
    let target = dir.path().join("competing.docx");
    let selected = gpui::WindowsSaveSelection { path: target.clone(), existed: Some(false) };
    std::fs::write(&target, b"another process").expect("racing target");
    window.update(cx, |host, window, cx| {
        host.write_as_selected(0, selected, Some(After::Window), window, cx);
    }).expect("start Save As");
    cx.run_until_parked();
    assert_eq!(std::fs::read(&target).expect("read target"), b"another process",
        "competing target was overwritten");
    window.update(cx, |host, _, cx| {
        let tab = &host.core.tabs[0];
        assert_eq!(tab.view.read(cx).content, "edited draft");
        assert!(tab.dirty(cx));
        assert_eq!(tab.session.path(), Some(source.as_path()));
        assert_eq!(tab.session.state(), ely_files::SaveState::SaveFailed);
        assert_eq!(host.cancelled, 1, "the waiting close must stop");
    }).expect("the document window must stay open");
}

#[gpui::test]
fn selector_return_value_with_unknown_presence_keeps_legacy_behavior(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("fixture directory");
    let (window, _) = window(cx, dir.path());
    let target = dir.path().join("legacy.docx");
    let result = cx.update(|cx| cx.prompt_for_new_file(dir.path(), Some("legacy.docx"), "docx", None));
    cx.simulate_new_path_selection(|_| Some(target.clone()));
    cx.run_until_parked();
    let selected = gpui::block_on(result).expect("receiver")
        .expect("picker result").expect("selection");
    assert_eq!(selected.path, target);
    assert_eq!(selected.existed, None);
    std::fs::write(&target, b"existing").expect("racing target");
    window.update(cx, |host, window, cx| {
        host.write_as_selected(0, selected, None, window, cx);
    }).expect("consume the same picker value");
    cx.run_until_parked();
    assert_eq!(std::fs::read(&target).expect("saved target"), b"edited draft");
    window.update(cx, |host, _, _| {
        assert_eq!(host.core.tabs[0].session.state(), ely_files::SaveState::Saved);
    }).expect("window remains");
}

#[gpui::test]
fn save_as_collision_notice_is_localized(cx: &mut TestAppContext) {
    for (locale, expected) in [
        ("en-US", "A file appeared at the selected location. Not saved. Choose another name."),
        ("zh-CN", "所选位置已出现同名文件，未保存。请另选文件名。"),
    ] {
        cx.update(|cx| {
            ely_ui::i18n::install_as(locale, cx);
            assert_eq!(crate::text(cx, "office.error.save_target_exists", &[]).as_ref(), expected);
        });
    }
}
