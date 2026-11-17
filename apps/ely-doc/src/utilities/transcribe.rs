use crate::docs::Docs;
use ely_gpui_component::theme::{ActiveTheme as _, TextSize};
use ely_gpui_component::{
    buttons::Button,
    forms::{Input, TextInput},
    overlays::Dialog,
};
use ely_lok::Doc;
use ely_office::prelude::*;
use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    WeakEntity, Window, div,
};
use gpui::{InteractiveElement as _, StatefulInteractiveElement as _};
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use unicode_segmentation::UnicodeSegmentation as _;
#[cfg(test)]
mod tests;
mod pace;
mod ui;
use pace::Pace;

pub(super) fn plan(text: &str, speed: &str) -> io::Result<(Vec<String>, Duration)> {
    let pace = Pace::read(speed, None)?;
    if text.is_empty()
        || text.len() > 65536
        || text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t'))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid timed transcription",
        ));
    }
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    Ok((
        text.graphemes(true).map(str::to_owned).collect(),
        pace.interval(0),
    ))
}

pub struct Transcribe {
    owner: WeakEntity<Docs>,
    source: Entity<TextInput>,
    speed: Entity<TextInput>,
    max_speed: Entity<TextInput>,
    variable: bool,
    pace: Pace,
    bound: Option<Doc>,
    parts: Vec<String>,
    position: usize,
    at: Option<Doc>,
    tab: u64,
    sent: u64,
    running: bool,
    paused: bool,
    inflight: bool,
    generation: u64,
    cancelled: Arc<AtomicBool>,
    message: &'static str,
    invalidated: bool,
}

impl Drop for Transcribe {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }
}

impl Transcribe {
    pub fn new(owner: WeakEntity<Docs>, tab: u64, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let docs = owner.upgrade().expect("the dialog owner");
        cx.observe(&docs,|panel,docs,cx| {
            if docs.read(cx).core.active!=Some(panel.tab) || docs.read(cx).core.dialog.is_some()
                || !matches!(docs.read(cx).dialog.as_ref(),Some(crate::actions::Dialog::Transcribe(p)) if p.entity_id()==cx.entity().entity_id()) {
                panel.invalidated=true;panel.stop("utilities.changed",cx);
            }
        }).detach();
        let source = cx.new(|cx| {
            TextInput::new(window, cx)
                .multi_line(4, 8)
                .label(Docs::text(cx, "transcribe.source", &[]))
        });
        let speed = cx.new(|cx| {
            let mut field =
                TextInput::new(window, cx).label(Docs::text(cx, "transcribe.speed", &[]));
            field.set_text("240", cx);
            field
        });
        let max_speed = cx.new(|cx| {
            let mut field = TextInput::new(window, cx).label(Docs::text(cx, "transcribe.maximum", &[]));
            field.set_text("360", cx);
            field
        });
        Self {
            owner,
            source,
            speed,
            max_speed,
            variable: false,
            pace: Pace::read("240", None).expect("the initial speed"),
            bound: None,
            parts: Vec::new(),
            position: 0,
            at: None,
            tab,
            sent: 0,
            running: false,
            paused: false,
            inflight: false,
            generation: 0,
            cancelled: Arc::new(AtomicBool::new(false)),
            message: "transcribe.ready",
            invalidated: false,
        }
    }

    pub(super) fn from_selection(owner: WeakEntity<Docs>, tab: u64, at: Doc, source: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut panel = Self::new(owner, tab, window, cx);
        panel.source.update(cx, |f,cx| f.set_text(source,cx));
        panel.bound = Some(at);
        panel
    }

    fn read_pace(&self, cx: &Context<Self>) -> io::Result<Pace> {
        Pace::read(self.speed.read(cx).text(), self.variable.then(|| self.max_speed.read(cx).text()))
    }

    fn apply_speed(&mut self, cx: &mut Context<Self>) {
        if self.invalidated { return; }
        let Ok(pace) = self.read_pace(cx) else {
            self.message = "transcribe.invalid_speed"; cx.notify(); return;
        };
        self.pace = pace;
        self.message = "transcribe.speed_applied";
        if self.running && !self.inflight { self.launch(cx); }
        cx.notify();
    }

    pub(super) fn start(&mut self, cx: &mut Context<Self>) {
        if self.running || self.paused || self.inflight || self.invalidated {
            return;
        }
        let Ok((parts, _)) = plan(self.source.read(cx).text(), self.speed.read(cx).text())
        else {
            self.message = "transcribe.invalid";
            cx.notify();
            return;
        };
        let Ok(pace) = self.read_pace(cx) else {
            self.message = "transcribe.invalid_speed"; cx.notify(); return;
        };
        let target = self
            .owner
            .update(cx, |docs, cx| {
                let id = self.tab;
                let tab = docs.tab(id)?;
                let view = tab.view.read(cx);
                (docs.core.active == Some(id) && docs.core.dialog.is_none() && view.settled()
                    && self.bound.as_ref().is_none_or(|at| *at == view.read_at()))
                    .then(|| (id, view.read_at(), view.sent()))
            })
            .ok()
            .flatten();
        let Some((tab, at, sent)) = target else {
            self.message = "utilities.changed";
            cx.notify();
            return;
        };
        self.parts = parts;
        self.pace = pace;
        self.position = 0;
        self.at = Some(at);
        self.tab = tab;
        self.sent = sent;
        self.cancelled = Arc::new(AtomicBool::new(false));
        self.running = true;
        self.message = "transcribe.running";
        self.source.update(cx, |f, cx| f.set_disabled(true, cx));
        log::info!(
            "doc: transcription started, characters={}",
            self.parts.len()
        );
        self.launch(cx);
        cx.notify();
    }

    pub(super) fn pause(&mut self, cx: &mut Context<Self>) {
        if !self.running {
            return;
        }
        self.running = false;
        self.paused = true;
        self.generation += 1;
        self.message = "transcribe.paused";
        cx.notify();
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub(super) fn resume(&mut self, cx: &mut Context<Self>) {
        if !self.paused || self.inflight || self.invalidated {
            return;
        }
        self.cancelled = Arc::new(AtomicBool::new(false));
        self.paused = false;
        self.running = true;
        self.message = "transcribe.running";
        self.launch(cx);
        cx.notify();
    }

    pub(super) fn stop(&mut self, key: &'static str, cx: &mut Context<Self>) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.running = false;
        self.paused = false;
        self.generation += 1;
        self.message = key;
        if !self.inflight {
            self.unlock(cx);
        }
        log::info!("doc: transcription stopped, inserted={}", self.position);
        cx.notify();
    }

    fn unlock(&self, cx: &mut Context<Self>) {
        self.source.update(cx, |f, cx| f.set_disabled(false, cx));
    }

    fn launch(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        let generation = self.generation;
        let panel_id = cx.entity().entity_id();
        cx.spawn(async move |this,cx| { loop {
            let interval = this.update(cx, |panel,_| {
                (panel.running && panel.generation == generation).then(|| panel.pace.interval(panel.position))
            }).ok().flatten();
            let Some(interval) = interval else { break; };
            cx.background_executor().timer(interval).await;
            let next=this.update(cx,|panel,cx| {
                if !panel.running || panel.generation!=generation { return None; }
                let worker=panel.owner.update(cx,|docs,cx| {
                    let tab=docs.tab(panel.tab)?;let view=tab.view.read(cx);
                    (docs.core.active==Some(panel.tab) && docs.core.dialog.is_none() && view.sent()==panel.sent && view.settled()
                        && matches!(docs.dialog.as_ref(),Some(crate::actions::Dialog::Transcribe(p)) if p.entity_id()==panel_id))
                        .then(||(Arc::clone(&docs.core.worker),tab.view.clone()))
                }).ok().flatten();
                let Some((worker,view))=worker else {panel.stop("utilities.changed",cx);return None;};
                if panel.position==panel.parts.len() {panel.stop("transcribe.done",cx);return None;}
                if view.update(cx,|view,cx|view.begin_utility_edit(cx)).is_err() {panel.stop("utilities.changed",cx);return None;}
                panel.inflight=true;
                let at=panel.at.clone().expect("a started target");let text=panel.parts[panel.position].clone();let cancel=panel.cancelled.clone();
                Some((view,cx.background_executor().spawn(async move {
                    let mut worker=worker.lock().expect("the worker lock");
                    if cancel.load(Ordering::SeqCst) {return Ok(None);}
                    worker.type_at(&at,&text).map(Some)
                })))
            }).ok().flatten();
            let Some((view,next))=next else { break; };
            let result=next.await;
            let _=view.update(cx,|view,cx|view.finish_utility_edit(result.as_ref().ok().and_then(|at|at.as_ref()),cx));
            let again=this.update(cx,|panel,cx| {
                panel.inflight=false;
                match result {
                    Ok(Some(at))=> {panel.at=Some(at);panel.position+=1;},
                    Ok(None)=> {},
                    Err(_) if panel.running || panel.paused => panel.stop("transcribe.failed",cx),
                    Err(_) => {},
                }
                if !panel.invalidated && (panel.running || panel.paused) && panel.position==panel.parts.len() {panel.stop("transcribe.done",cx);}
                if !panel.running && !panel.paused {panel.unlock(cx);}
                cx.notify();panel.running && panel.generation==generation
            }).unwrap_or(false);
            if !again {break;}
        }}).detach();
    }
}

