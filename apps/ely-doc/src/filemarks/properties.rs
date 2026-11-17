use super::*;
use ely_gpui_component::forms::Switch;
use gpui::{AnyElement, IntoElement, ParentElement as _, Styled as _, div};

impl FileMarks {
    pub(super) fn property_rows(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut body = div().flex().flex_col().gap_3().child(label(cx, "marks.metadata"));
        for (name, value) in &self.report.metadata {
            body = body.child(format!("{}: {}", inspection::visible(name, 128), inspection::visible(value, 1024)));
        }
        for (offset, property) in self.report.properties().iter().enumerate() {
            let index = self.report.findings.len() + offset;
            let panel = cx.entity();
            body = body.child(Switch::new(("marks-property", index), self.selected.contains(&index))
                .label(inspection::visible(&property.name, 256))
                .disabled(self.busy || !self.report.can_clean(index))
                .on_change(move |on, _, cx| panel.update(cx, |panel, cx| {
                    panel.choose(index, on); cx.notify();
                })))
                .child(inspection::visible(&property.value, 2048))
                .child(inspection::visible(&property.position, 1024))
                .child(property.basis.clone()).child(property.impact.clone());
        }
        body.into_any_element()
    }
}
