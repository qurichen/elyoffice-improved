mod text;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod sync_tests;

use ely_gpui_component::{buttons::Button, forms::Switch, overlays::Dialog, primitives::Severity,
    theme::{ActiveTheme as _, TextSize}};
use ely_office::prelude::*;
use gpui::{App, AppContext as _, ClipboardItem, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, Window, actions, div};

use crate::docs::Docs;
pub(crate) use text::Origin;

actions!(doc, [ShowTraces, ToggleTraceMode]);

pub struct Traces {
    owner: WeakEntity<Docs>,
    source: String,
    scan: text::Scan,
    enabled: bool,
    selected: Vec<usize>,
}

pub(crate) fn preview(text: &str) -> String { text::scan(text).preview }

pub(crate) fn summary(text: &str, cx: &App) -> gpui::SharedString {
    Docs::text(cx, "trace.count", &[("count", &text::scan(text).count.to_string())])
}

impl Docs {
    pub fn on_trace_mode(&mut self, _: &ToggleTraceMode, _: &mut Window, cx: &mut Context<Self>) {
        self.trace_mode = !self.trace_mode;
        let enabled = self.trace_mode;
        match self.dialog.as_ref() {
            Some(crate::actions::Dialog::Translation(panel)) => panel.update(cx, |panel, cx| panel.set_trace_mode(enabled, cx)),
            Some(crate::actions::Dialog::Traces(panel)) => panel.update(cx, |panel, cx| { panel.enabled = enabled; cx.notify(); }),
            _ => {}
        }
        self.toast(Self::text(cx, if self.trace_mode { "trace.on" } else { "trace.off" }, &[]), Severity::Info, cx);
        cx.notify();
    }

    pub fn on_traces(&mut self, _: &ShowTraces, _: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_some() || self.core.dialog.is_some() { return; }
        let Some(id) = self.core.active else { return; };
        self.dialog_asked += 1;
        let asked = self.dialog_asked;
        self.ask_in(id, |worker, doc| doc.selection_text(worker), move |docs, read, _, cx| {
            if docs.dialog_asked != asked || docs.dialog.is_some() || docs.core.dialog.is_some() { return; }
            match read {
                Ok(source) if source.len() <= text::LIMIT => {
                    let owner = cx.weak_entity();
                    let enabled = docs.trace_mode;
                    let panel = cx.new(|_| Traces { owner, scan: text::scan(&source), source, enabled, selected: Vec::new() });
                    docs.dialog = Some(crate::actions::Dialog::Traces(panel));
                    cx.notify();
                }
                Ok(_) => docs.toast(Self::text(cx, "trace.too_long", &[]), Severity::Warning, cx),
                Err(error) => docs.engine_failed(&error.to_string(), cx),
            }
        }, cx);
    }
}

impl Render for Traces {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let owner = self.owner.clone();
        let id = this.entity_id();
        let text = |key| Docs::text(cx, key, &[]);
        let mode = this.clone();
        let toggle = Switch::new("trace-mode", self.enabled).label(text("trace.mode"))
            .on_change(move |on, _, cx| mode.update(cx, |panel, cx| {
                panel.enabled = on;
                let _ = panel.owner.update(cx, |docs, cx| { docs.trace_mode = on; cx.notify(); });
                cx.notify();
            }));
        let shown = if self.enabled { self.scan.preview.clone() }
            else { self.source.chars().take(text::PREVIEW).collect() };
        let count = Docs::text(cx, "trace.count", &[("count", &self.scan.count.to_string())]);
        let mut body = div().flex().flex_col().gap_3()
            .text_color(cx.theme().colors.fg).text_size(cx.theme().text_size(TextSize::Sm))
            .child(div().debug_selector(|| "trace-mode".into()).child(toggle))
            .child(text("trace.disclosure"))
            .child(text("trace.clean_help"))
            .child(count)
            .children(self.scan.marked.then(|| text("trace.marker")))
            .child(div().id("trace-preview").max_h_48().overflow_y_scroll()
                .child(if shown.is_empty() { text("trace.empty").to_string() } else { shown }))
            .children(self.scan.truncated.then(|| text("trace.truncated")));
        if self.enabled {
            let mut positions = div().id("trace-positions").max_h_24().overflow_y_scroll().flex().flex_col().gap_1();
            for (position, code) in &self.scan.positions {
                let label = Docs::text(cx, "trace.position", &[("position", &position.to_string()), ("code", &format!("U+{code:04X}"))]);
                if *position <= text::PREVIEW && matches!(code, 0x200B | 0xFEFF) {
                    let position = *position;
                    let panel = this.clone();
                    positions = positions.child(Switch::new(("trace-clean", position), self.selected.contains(&position))
                        .label(label).on_change(move |on, _, cx| panel.update(cx, |panel, cx| {
                            panel.selected.retain(|item| *item != position);
                            if on { panel.selected.push(position); }
                            cx.notify();
                        })));
                } else { positions = positions.child(label); }
            }
            body = body.child(positions);
            if self.scan.count > self.scan.positions.len() { body = body.child(text("trace.more")); }
            if !self.selected.is_empty() {
                let cleaned = text::cleanup(&self.source, &self.selected);
                let copied = owner.clone();
                body = body.child(Docs::text(cx, "trace.clean_preview", &[("count", &self.selected.len().to_string())]))
                    .child(div().id("trace-clean-preview").max_h_48().overflow_y_scroll().child(preview(&cleaned)))
                    .child(Button::new("trace-clean-copy", text("trace.clean_copy")).on_click(move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(cleaned.clone()));
                        let _ = copied.update(cx, |docs, cx| {
                            docs.toast(Docs::text(cx, "trace.clean_copied", &[]), Severity::Info, cx);
                        });
                    }));
            }
        }
        Dialog::new("trace-dialog", text("trace.title"), move |_, cx: &mut App| {
            let _ = owner.update(cx, |docs, cx| {
                if matches!(docs.dialog.as_ref(), Some(crate::actions::Dialog::Traces(panel)) if panel.entity_id() == id) {
                    docs.dialog = None; cx.notify();
                }
            });
        }).child(body).action({ let close_text = text("translation.close"); move |close| {
            Button::new("trace-close", close_text).on_click(move |_, window, cx| close(window, cx))
        }})
    }
}
