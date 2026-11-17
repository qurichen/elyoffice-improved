use super::*;
use ely_gpui_component::primitives::Severity;
use ely_office::prelude::*;
use gpui::{AppContext as _, PathPromptOptions, TaskExt as _, Window};
use std::{io, path::PathBuf};

impl Docs {
    pub fn on_file_marks(&mut self, _: &InspectFileMarks, _: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_some() || self.core.dialog.is_some() {
            return;
        }
        self.dialog_asked += 1;
        let asked = self.dialog_asked;
        self.marks_read = None;
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let picked = picked
                .await
                .map_err(|error| io::Error::other(error.to_string()))
                .and_then(|result| result.map_err(|error| io::Error::other(error.to_string())));
            this.update(cx, |docs, cx| match picked {
                Ok(Some(paths)) if docs.dialog_asked == asked => {
                    if let Some(path) = paths.into_iter().next() {
                        docs.read_marks(path, None, cx);
                    }
                }
                Err(error) => docs.mark_result(asked, Err(error), cx),
                _ => {}
            })
        })
        .detach_and_log_err(cx);
    }

    fn read_marks(
        &mut self,
        path: PathBuf,
        expected: Option<ely_files::Fingerprint>,
        cx: &mut Context<Self>,
    ) {
        self.dialog_asked += 1;
        let asked = self.dialog_asked;
        let cancelled = Arc::new(AtomicBool::new(false));
        self.marks_read = Some(ReadJob(cancelled.clone()));
        log::info!("file-marks: local inspection started");
        cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    let check = || -> io::Result<()> {
                        if let Some(expected) = expected
                            && ely_files::Fingerprint::of(&path)? != expected
                        {
                            return Err(io::Error::other("marks.changed"));
                        }
                        Ok(())
                    };
                    check()?;
                    let report = inspection::inspect_cancellable(&path, &cancelled)?;
                    check()?;
                    Ok(report)
                })
                .await;
            this.update(cx, |docs, cx| docs.mark_result(asked, read, cx))
        })
        .detach_and_log_err(cx);
    }

    pub fn on_current_marks(
        &mut self,
        _: &InspectCurrentMarks,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dialog.is_some() || self.core.dialog.is_some() {
            return;
        }
        let Some(tab) = self.active_tab() else {
            return;
        };
        let path = (!tab.dirty(cx)
            && tab.view.read(cx).settled()
            && tab.session.state() == ely_files::SaveState::Saved)
            .then(|| {
                tab.session
                    .path()
                    .map(PathBuf::from)
                    .zip(tab.session.fingerprint())
            })
            .flatten();
        if let Some((path, expected)) = path.filter(|(path, _)| {
            path.extension().is_some_and(|ext| {
                ["txt", "fodt", "docx", "odt", "pdf", "png", "jpg", "jpeg", "webp"]
                    .iter().any(|supported| ext.eq_ignore_ascii_case(supported))
            })
        }) {
            self.read_marks(path, Some(expected), cx);
            return;
        }
        let id = tab.id;
        self.dialog_asked += 1;
        let asked = self.dialog_asked;
        self.ask_in(
            id,
            |worker, doc| {
                let mut report = inspection::text(doc.selection_text(worker)?)?;
                let properties = worker.metadata(doc)?;
                report.metadata = ely_lok::metadata::FIELDS
                    .iter()
                    .zip(properties.values)
                    .map(|(key, value)| (key.to_string(), value))
                    .collect();
                report
                    .metadata
                    .push(("Generator".into(), properties.generator));
                Ok(report)
            },
            move |docs, read, _, cx| docs.mark_result(asked, read, cx),
            cx,
        );
    }

    fn mark_result(&mut self, asked: u64, read: io::Result<Report>, cx: &mut Context<Self>) {
        if self.dialog_asked != asked || self.dialog.is_some() || self.core.dialog.is_some() {
            return;
        }
        self.marks_read = None;
        log::info!("file-marks: local inspection completed, success={}", read.is_ok());
        match read {
            Ok(report) => {
                let owner = cx.weak_entity();
                self.dialog = Some(Dialog::FileMarks(cx.new(|_| FileMarks::new(owner, report))));
                cx.notify();
            }
            Err(error) => self.toast(failure(&error, cx).into(), Severity::Danger, cx),
        }
    }
}
