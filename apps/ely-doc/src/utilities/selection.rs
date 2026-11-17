use crate::{actions::Dialog, docs::Docs};
use ely_gpui_component::primitives::Severity;
use ely_lok::RequestRead;
use ely_office::prelude::*;
use gpui::{AppContext as _, Context};

#[derive(Clone, Copy)]
pub(crate) enum Action { Translate, Transcribe }

impl Docs {
    pub(crate) fn selection_menu_action(&mut self, tab: u64, at: &RequestRead, action: Action, cx: &mut Context<Self>) {
        if self.core.active != Some(tab) || self.active_tab().is_none_or(|tab| {
            let view = tab.view.read(cx);
            view.checked_request_read(at).is_err()
        }) {
            let text = Self::text(cx, "utilities.changed", &[]);
            return self.toast(text, Severity::Warning, cx);
        }
        self.open_selection(action, cx);
    }

    pub(crate) fn open_selection(&mut self, action: Action, cx: &mut Context<Self>) {
        if self.dialog.is_some() || self.core.dialog.is_some() { return; }
        let Some(tab) = self.core.active else { return; };
        if self.active_tab().is_none_or(|tab| !tab.view.read(cx).settled()) {
            let text = Self::text(cx, "utilities.changed", &[]);
            return self.toast(text, Severity::Warning, cx);
        }
        self.dialog_asked += 1;
        let asked = self.dialog_asked;
        self.ask_in(tab, |worker, doc| {
            let at = worker.now(doc)?;
            if at != *doc { return Err(std::io::Error::other("the selection changed")); }
            Ok((at, doc.selection_text(worker)?))
        }, move |docs, read, window, cx| {
            if docs.dialog_asked != asked || docs.dialog.is_some() || docs.core.dialog.is_some() { return; }
            match read {
                Ok((at, source)) => {
                    if docs.active_tab().is_none_or(|tab| {
                        let view = tab.view.read(cx);
                        !view.settled() || view.read_at() != at
                    }) {
                        let text = Self::text(cx, "utilities.changed", &[]);
                        return docs.toast(text, Severity::Warning, cx);
                    }
                    if source.is_empty() {
                        let text = Self::text(cx, "selection.empty", &[]);
                        return docs.toast(text, Severity::Warning, cx);
                    }
                    match action {
                        Action::Translate => docs.translate_text(source, window, cx),
                        Action::Transcribe => {
                            let owner = cx.weak_entity();
                            let panel = cx.new(|cx| super::transcribe::Transcribe::from_selection(owner, tab, at, source, window, cx));
                            docs.dialog = Some(Dialog::Transcribe(panel));
                            cx.notify();
                        }
                    }
                }
                Err(error) => docs.engine_failed(&error.to_string(), cx),
            }
        }, cx);
    }
}

#[cfg(test)]
mod tests;
