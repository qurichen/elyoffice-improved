//! Local file evidence and explicit copy export.
mod entry;
mod render;
mod rows;
mod save;
mod backend;
mod properties;
#[cfg(test)]
mod tests;

use crate::{actions::Dialog, docs::Docs};
use ely_files::inspection::{self, Report};
use gpui::{App, Context, WeakEntity, actions};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

actions!(doc, [InspectFileMarks, InspectCurrentMarks]);

pub struct FileMarks {
    owner: WeakEntity<Docs>,
    report: Arc<Report>,
    selected: Vec<usize>,
    ready: Option<(Vec<usize>, String)>,
    page: usize,
    busy: bool,
    message: Option<String>,
    cancelled: Arc<AtomicBool>,
    section: usize,
    fields: Option<(gpui::Entity<ely_gpui_component::forms::TextInput>, gpui::Entity<ely_gpui_component::forms::TextInput>)>,
    detections: Vec<inspection::Detection>,
}

pub(crate) struct ReadJob(pub Arc<AtomicBool>);
impl Drop for ReadJob {
    fn drop(&mut self) { self.0.store(true, Ordering::Release); }
}

impl Drop for FileMarks {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

impl FileMarks {
    fn new(owner: WeakEntity<Docs>, report: Report) -> Self {
        let detections = report.detections().to_vec();
        Self {
            owner,
            report: Arc::new(report),
            selected: Vec::new(),
            ready: None,
            page: 0,
            busy: false,
            message: None,
            cancelled: Arc::new(AtomicBool::new(false)),
            section: 0,
            fields: None,
            detections,
        }
    }
    fn choose(&mut self, index: usize, on: bool) {
        if self.busy || !self.report.can_clean(index) {
            return;
        }
        self.selected.retain(|chosen| *chosen != index);
        if on {
            self.selected.push(index);
        }
        self.ready = None;
        self.message = None;
    }
    fn preview(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.selected.is_empty() {
            self.ready = None;
            return;
        }
        if !matches!(self.report.format, "txt" | "fodt" | "selection") {
            self.preview_backend(cx);
            return;
        }
        match self.report.preview(&self.selected) {
            Ok(bytes) => match std::str::from_utf8(&bytes) {
                Ok(text) => {
                    self.ready = Some((self.selected.clone(), inspection::visible(text, 8192)))
                }
                Err(_) => self.message = Some(label(cx, "marks.encoding").to_string()),
            },
            Err(error) => self.message = Some(failure(&error, cx)),
        }
        cx.notify();
    }
}

fn label(cx: &App, key: &str) -> gpui::SharedString {
    Docs::text(cx, key, &[])
}

fn failure(error: &std::io::Error, cx: &App) -> String {
    if error.kind() == std::io::ErrorKind::AlreadyExists {
        return label(cx, "marks.exists").to_string();
    }
    let key = error.to_string();
    if key.starts_with("marks.") {
        return label(cx, &key).to_string();
    }
    Docs::text(
        cx,
        "marks.io",
        &[("error", &inspection::visible(&key, 512))],
    )
    .to_string()
}
