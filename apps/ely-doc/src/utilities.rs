//! Local document utilities.

pub mod metadata;
pub(crate) mod selection;
pub mod spelling;
#[cfg(test)]
mod tests;
pub mod transcribe;

use crate::{actions::Dialog, docs::Docs};
use ely_office::prelude::*;
use gpui::{App, AppContext as _, Context, Menu, MenuItem, Window, actions};

actions!(doc, [DocumentProperties, TranscribeText]);

pub fn menu(cx: &App) -> Menu {
    let mut menu=crate::merge::menu(cx);
    menu.items.push(MenuItem::separator());
    menu.items.extend([
        MenuItem::action(Docs::text(cx, "marks.title", &[]), crate::filemarks::InspectFileMarks),
        MenuItem::action(Docs::text(cx, "marks.current", &[]), crate::filemarks::InspectCurrentMarks),
        MenuItem::action(Docs::text(cx, "metadata.title", &[]), DocumentProperties),
        MenuItem::action(Docs::text(cx, "transcribe.title", &[]), TranscribeText),
    ]);
    #[cfg(windows)]
    menu.items.push(MenuItem::action(
        Docs::text(cx, "fonts.manage", &[]), crate::fonts::ManageFonts,
    ));
    menu
}

impl Docs {
    pub fn on_properties(
        &mut self,
        _: &DocumentProperties,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dialog.is_some() || self.core.dialog.is_some() {
            return;
        }
        let Some(tab) = self.core.active else {
            return;
        };
        self.dialog_asked += 1;
        let asked = self.dialog_asked;
        self.ask_in(
            tab,
            |worker, doc| {
                let at = worker.now(doc)?;
                Ok((worker.metadata(&at)?, at))
            },
            move |docs, read, window, cx| {
                if docs.dialog_asked != asked || docs.dialog.is_some() || docs.core.dialog.is_some()
                {
                    return;
                }
                match read {
                    Ok((data, at)) => {
                        let owner = cx.weak_entity();
                        let panel = cx
                            .new(|cx| metadata::Properties::new(owner, tab, at, data, window, cx));
                        docs.dialog = Some(Dialog::Metadata(panel));
                        cx.notify();
                    }
                    Err(error) => docs.engine_failed(&error.to_string(), cx),
                }
            },
            cx,
        );
    }

    pub fn on_transcribe(
        &mut self,
        _: &TranscribeText,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dialog.is_some() || self.core.dialog.is_some() || self.core.active.is_none() {
            return;
        }
        let owner = cx.weak_entity();
        let tab = self.core.active.expect("the transcription tab");
        let panel = cx.new(|cx| transcribe::Transcribe::new(owner, tab, window, cx));
        self.dialog = Some(Dialog::Transcribe(panel));
        cx.notify();
    }
}
