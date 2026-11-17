use super::*;
use ely_files::inspection::Kind;
use ely_gpui_component::forms::Switch;
use gpui::{
    AnyElement, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div,
};

impl FileMarks {
    pub(super) fn rows(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = div()
            .id("marks-findings")
            .max_h_64()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3();
        for (index, hit) in self
            .report
            .findings
            .iter()
            .enumerate()
            .skip(self.page * 50)
            .take(50)
        {
            let panel = cx.entity();
            let code = format!("U+{:04X}", hit.code as u32);
            let position = Docs::text(
                cx,
                if hit.node == 0 {
                    "marks.position"
                } else {
                    "marks.xml_position"
                },
                &[
                    ("byte", &hit.byte.to_string()),
                    ("line", &hit.line.to_string()),
                    ("column", &hit.column.to_string()),
                    ("node", &hit.node.to_string()),
                ],
            );
            let kind = match hit.kind {
                Kind::Hidden => "marks.hidden",
                Kind::Bidi => "marks.bidi",
                Kind::Space => "marks.space",
            };
            let choice = Switch::new(("marks-choice", index), self.selected.contains(&index))
                .label(format!("{} · {code} · {position}", label(cx, kind)))
                .disabled(self.busy || !hit.editable)
                .on_change(move |on, _, cx| {
                    panel.update(cx, |panel, cx| {
                        panel.choose(index, on);
                        cx.notify();
                    })
                });
            let effect = match hit.kind {
                Kind::Hidden => "marks.hidden_effect",
                Kind::Bidi => "marks.bidi_effect",
                Kind::Space => "marks.space_effect",
            };
            let action = if !hit.editable {
                "marks.readonly"
            } else if hit.kind == Kind::Space {
                "marks.replace_space"
            } else {
                "marks.remove"
            };
            rows = rows.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .debug_selector(move || format!("marks-choice-{index}"))
                            .child(choice),
                    )
                    .child(hit.location.clone().unwrap_or_default())
                    .child(label(cx, effect))
                    .child(label(cx, action))
                    .child(Docs::text(cx, "marks.basis", &[("code", &code)]))
                    .child(inspection::visible(&hit.context, 16)),
            );
        }
        rows.into_any_element()
    }
}
