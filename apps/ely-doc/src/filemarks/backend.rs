use super::*;
use ely_gpui_component::{buttons::Button, forms::{Input, TextInput}};
use gpui::{AnyElement, AppContext as _, IntoElement, ParentElement as _, Styled as _, TaskExt as _, Window, div};
use serde_json::json;

impl FileMarks {
    fn detector_busy(&mut self, busy: bool, cx: &mut Context<Self>) {
        self.busy = busy;
        if let Some((key, payload)) = &self.fields {
            for field in [key, payload] {
                field.update(cx, |field, cx| field.set_disabled(busy, cx));
            }
        }
    }
    pub(super) fn preview_backend(&mut self, cx: &mut Context<Self>) {
        let report = self.report.clone();
        let selected = self.selected.clone();
        let cancelled = self.cancelled.clone();
        self.busy = true;
        self.message = Some(label(cx, "marks.working").to_string());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let chosen = selected.clone();
            let result = cx.background_executor().spawn(async move {
                report.preview_description(&chosen, &cancelled)
            }).await;
            this.update(cx, |panel, cx| {
                panel.busy = false;
                match result {
                    Ok(preview) => { panel.ready = Some((selected, preview)); panel.message = None; }
                    Err(error) => panel.message = Some(failure(&error, cx)),
                }
                cx.notify();
            })
        }).detach_and_log_err(cx);
    }

    fn detect_backend(&mut self, pixels: bool, cx: &mut Context<Self>) {
        if self.busy { return; }
        let Some((key, payload)) = &self.fields else { return; };
        let (family, options) = if pixels {
            ("pixels", json!({"scheme":"dwt-dct", "payload_hex":payload.read(cx).text().to_string()}))
        } else {
            ("text", json!({"scheme":"kgw-simple1-gpt2", "language":"en", "key":key.read(cx).text().to_string()}))
        };
        let report = self.report.clone();
        let cancelled = self.cancelled.clone();
        self.detector_busy(true, cx);
        log::info!("file-marks: local scheme check started, family={family}");
        self.message = Some(label(cx, "marks.working").to_string());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx.background_executor().spawn(async move {
                report.detect(family, options, &cancelled)
            }).await;
            this.update(cx, |panel, cx| {
                panel.detector_busy(false, cx);
                log::info!("file-marks: local scheme check completed, success={}", result.is_ok());
                match result {
                    Ok(answer) => {
                        panel.detections.retain(|old| old.method != answer.method);
                        panel.detections.push(answer);
                        panel.message = None;
                    }
                    Err(error) => panel.message = Some(failure(&error, cx)),
                }
                cx.notify();
            })
        }).detach_and_log_err(cx);
    }

    pub(super) fn backend_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.fields.is_none() {
            let key = cx.new(|cx| TextInput::new(window, cx).label(label(cx, "marks.scheme_key")).masked().max_len(10));
            let payload = cx.new(|cx| TextInput::new(window, cx).label(label(cx, "marks.payload")).max_len(32));
            self.fields = Some((key, payload));
        }
        let (key, payload) = self.fields.as_ref().unwrap();
        let text_panel = cx.entity();
        let pixel_panel = text_panel.clone();
        let mut body = div().flex().flex_col().gap_3()
            .child(label(cx, "marks.detector_scope"))
            .child(Input::new(key))
            .child(Button::new("marks-detect-text", label(cx, "marks.detect_text"))
                .disabled(self.busy).on_click(move |_, _, cx| {
                    text_panel.update(cx, |panel, cx| panel.detect_backend(false, cx))
                }))
            .child(Input::new(payload))
            .child(Button::new("marks-detect-pixels", label(cx, "marks.detect_pixels"))
                .disabled(self.busy || !matches!(self.report.format, "png" | "jpg" | "webp"))
                .on_click(move |_, _, cx| {
                    pixel_panel.update(cx, |panel, cx| panel.detect_backend(true, cx))
                }));
        for detection in &self.detections {
            body = body.child(format!("{} · {}", detection.method, detection.status))
                .child(inspection::visible(&detection.reason, 2048))
                .child(inspection::visible(&detection.metrics.to_string(), 4096))
                .child(inspection::visible(&serde_json::to_string(&detection.details).unwrap_or_default(), 8192));
        }
        body.into_any_element()
    }
}
