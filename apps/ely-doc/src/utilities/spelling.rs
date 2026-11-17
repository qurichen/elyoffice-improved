use crate::docs::Docs;
use ely_office::prelude::*;
use gpui::{Context, Window, actions};
use ely_gpui_component::shell::StatusBarItem;

actions!(doc, [EnableSpelling, DisableSpelling]);

impl Docs {
    pub(crate) fn spelling_status(&self, cx: &mut Context<Self>) -> Option<StatusBarItem> {
        let tab = self.core.active?;
        let view = self.active_tab()?.view.read(cx);
        let label = match view.state(".uno:SpellOnline") {
            Some("true") => "spelling.on",
            Some("false") => "spelling.off",
            _ => "spelling.close",
        };
        let this = cx.entity();
        Some(StatusBarItem::new("doc-spelling")
            .label(Self::text(cx, label, &[]))
            .tooltip(Self::text(cx, "spelling.hint", &[]))
            .on_click(move |_, _, cx| this.update(cx, |docs, cx| {
                if docs.core.active != Some(tab) { return; }
                let enable = docs.active_tab()
                    .and_then(|tab| tab.view.read(cx).state(".uno:SpellOnline")) == Some("false");
                docs.set_spelling(enable, cx);
            })))
    }

    fn set_spelling(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.dialog.is_none() && self.core.dialog.is_none() {
            self.run_active("spell.online", &[if on { "true" } else { "false" }], cx);
        }
    }

    pub fn on_spelling_enable(&mut self, _: &EnableSpelling, _: &mut Window, cx: &mut Context<Self>) {
        self.set_spelling(true, cx);
    }

    pub fn on_spelling_disable(&mut self, _: &DisableSpelling, _: &mut Window, cx: &mut Context<Self>) {
        self.set_spelling(false, cx);
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod ui_tests;
#[cfg(test)]
mod script_tests;
