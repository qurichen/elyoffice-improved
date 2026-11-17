use super::*;
use ely_gpui_component::{buttons::Button, overlays::Dialog as Card, theme::{ActiveTheme as _, TextSize}};
use gpui::{
    InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Window, div,
};

impl FileMarks {
    fn navigation(&self, body: gpui::Div, cx: &mut Context<Self>) -> gpui::Div {
        let previous = cx.entity();
        let next = previous.clone();
        let page = Docs::text(
            cx,
            "marks.page",
            &[
                ("page", &(self.page + 1).to_string()),
                (
                    "pages",
                    &self.report.findings.len().div_ceil(50).max(1).to_string(),
                ),
            ],
        );
        body.child(
            div()
                .flex()
                .gap_2()
                .child(page)
                .child(
                    Button::new("marks-previous", label(cx, "marks.previous"))
                        .disabled(self.page == 0 || self.busy)
                        .on_click(move |_, _, cx| {
                            previous.update(cx, |panel, cx| {
                                panel.page = panel.page.saturating_sub(1);
                                cx.notify();
                            })
                        }),
                )
                .child(
                    Button::new("marks-next", label(cx, "marks.next"))
                        .disabled((self.page + 1) * 50 >= self.report.findings.len() || self.busy)
                        .on_click(move |_, _, cx| {
                            next.update(cx, |panel, cx| {
                                panel.page += 1;
                                cx.notify();
                            })
                        }),
                ),
        )
    }
}

impl Render for FileMarks {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let owner = self.owner.clone();
        let id = this.entity_id();
        let cancelled = self.cancelled.clone();
        let scope = match self.report.format {
            "txt" => "marks.txt_scope",
            "fodt" => "marks.fodt_scope",
            "docx" | "odt" | "pdf" | "png" | "jpg" | "webp" => "marks.binary_scope",
            _ => "marks.selection_only",
        };
        let stats = Docs::text(
            cx,
            "marks.stats",
            &[
                ("count", &self.report.findings.len().to_string()),
                ("total", &self.report.total.to_string()),
                ("percent", &format!("{:.2}", self.report.percentage())),
            ],
        );
        let mut body = div()
            .flex()
            .flex_col()
            .gap_3()
            .text_color(cx.theme().colors.fg)
            .text_size(cx.theme().text_size(TextSize::Sm))
            .child(label(cx, "marks.disclosure"))
            .child(stats);
        if let Some(path) = &self.report.path {
            body = body.child(inspection::visible(&path.file_name().unwrap_or_default().to_string_lossy(), 256));
        }
        if let Some(reason) = self.report.blocked {
            body = body.child(label(cx, reason));
        }
        let mut tabs = div().flex().gap_2();
        for (section, key) in ["marks.characters", "marks.metadata_tab", "marks.detectors", "marks.scope"].iter().enumerate() {
            let panel = this.clone();
            tabs = tabs.child(Button::new(("marks-section", section), label(cx, key))
                .disabled(self.busy || self.section == section)
                .on_click(move |_, _, cx| panel.update(cx, |panel, cx| {
                    panel.section = section; cx.notify();
                })));
        }
        body = body.child(tabs);
        body = match self.section {
            1 => body.child(self.property_rows(cx)),
            2 => body.child(self.backend_rows(window, cx)),
            3 => {
                let mut details = div().flex().flex_col().gap_3().child(label(cx, scope)).child(label(cx, "marks.unverified"));
                if let Some(path) = &self.report.path { details = details.child(inspection::visible(&path.to_string_lossy(), 2048)); }
                for note in self.report.coverage().iter().chain(self.report.notes()) { details = details.child(inspection::visible(note, 2048)); }
                body.child(details)
            },
            _ => self.navigation(body.child(self.rows(cx)), cx),
        };
        body = body.child(label(cx, "marks.before")).child(
            div()
                .id("marks-before")
                .max_h_32()
                .overflow_y_scroll()
                .child(self.report.source_preview()),
        );
        if let Some((chosen, preview)) = &self.ready {
            body = body
                .child(Docs::text(
                    cx,
                    "marks.after",
                    &[("count", &chosen.len().to_string())],
                ))
                .child(
                    div()
                        .id("marks-after")
                        .max_h_32()
                        .overflow_y_scroll()
                        .child(preview.clone()),
                );
        }
        let status = self.message.clone();
        let preview = this.clone();
        let save = this.clone();
        let preview_disabled = self.busy || self.selected.is_empty();
        let save_disabled = preview_disabled || self.ready.is_none();
        let preview_label = label(cx, "marks.preview_short");
        let save_label = label(cx, "marks.export_short");
        Card::new("file-marks", label(cx, "marks.title"), move |_, cx: &mut App| {
            cancelled.store(true, Ordering::Release);
            let _ = owner.update(cx, |docs, cx| {
                if matches!(docs.dialog.as_ref(), Some(Dialog::FileMarks(panel)) if panel.entity_id() == id) {
                    docs.dialog = None; cx.notify();
                }
            });
        }).child(div().id("marks-body").max_h_96().overflow_y_scroll().child(body))
        .children(status.map(|message| div().text_color(cx.theme().colors.fg).text_size(cx.theme().text_size(TextSize::Sm)).child(message)))
        .action(move |_| Button::new("marks-preview", preview_label).disabled(preview_disabled)
            .on_click(move |_, _, cx| preview.update(cx, |panel, cx| panel.preview(cx))))
        .action(move |_| Button::new("marks-save", save_label).disabled(save_disabled)
            .on_click(move |_, window, cx| save.update(cx, |panel, cx| panel.save(window, cx))))
        .action({ let text = label(cx, "translation.close"); move |close| {
            Button::new("marks-close", text).on_click(move |_, window, cx| close(window, cx))
        }})
    }
}
