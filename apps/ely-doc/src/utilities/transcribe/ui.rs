use super::*;
use ely_gpui_component::buttons::ButtonVariant;
use gpui::Role;
#[cfg(test)]
mod tests;

impl Render for Transcribe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let id = this.entity_id();
        let owner = self.owner.clone();
        let cancel = self.cancelled.clone();
        let text = |key| Docs::text(cx, key, &[]);
        let mut mode = div().flex().gap_2();
        for (variable,key) in [(false,"transcribe.fixed"),(true,"transcribe.variable")] {
            let panel = this.clone();
            let selector=if variable {"transcribe-variable"} else {"transcribe-fixed"};
            mode = mode.child(div().debug_selector(move || selector.into()).child(Button::new(selector,text(key))
                .variant(if variable == self.variable {ButtonVariant::Primary} else {ButtonVariant::Secondary})
                .disabled(self.invalidated)
                .on_click(move |_,_,cx| panel.update(cx,|p,cx| {p.variable=variable;cx.notify();}))));
        }
        let mut form = div().id("transcribe-body").flex().flex_col().gap_2().max_h_96().overflow_y_scroll()
            .child(text("transcribe.hint"))
            .child(text("transcribe.source")).child(Input::new(&self.source))
            .child(mode)
            .child(text(if self.variable {"transcribe.minimum"} else {"transcribe.speed"}))
            .child(Input::new(&self.speed));
        if self.variable {
            form = form.child(text("transcribe.maximum")).child(Input::new(&self.max_speed))
                .child(text("transcribe.variable_hint"));
        }
        let speed_panel=this.clone();
        let apply = div().debug_selector(|| "transcribe-apply-speed".into()).child(
            Button::new("transcribe-apply-speed",text("transcribe.apply_speed")).disabled(self.invalidated)
                .on_click(move |_,_,cx| speed_panel.update(cx,|p,cx|p.apply_speed(cx))));
        let mut controls = div().flex().gap_2().flex_wrap();
        for (id,key,disabled,action) in [
            ("transcribe-start","transcribe.start",self.running||self.paused||self.inflight||self.invalidated,0),
            ("transcribe-pause","transcribe.pause",!self.running,1),
            ("transcribe-resume","transcribe.resume",!self.paused||self.inflight||self.invalidated,2),
            ("transcribe-stop","transcribe.stop",!self.running&&!self.paused,3),
        ] {
            let panel=this.clone();
            controls=controls.child(div().debug_selector(move || id.into()).child(Button::new(id,text(key))
                .disabled(disabled).on_click(move |_,_,cx|panel.update(cx,|p,cx|match action {
                    0=>p.start(cx),1=>p.pause(cx),2=>p.resume(cx),_=>p.stop("transcribe.stopped",cx),
                }))));
        }
        let preview=self.parts[..self.position].iter().rev().take(100).rev().cloned().collect::<String>();
        let failed=matches!(self.message,"transcribe.invalid"|"transcribe.invalid_speed"|"transcribe.failed"|"utilities.changed");
        let feedback=div().id("transcribe-feedback").debug_selector(|| "transcribe-feedback".into())
            .role(if failed {Role::Alert} else {Role::Status}).aria_label(text(self.message))
            .child(text(self.message));
        let mut body=div().flex().flex_col().gap_2().text_color(cx.theme().colors.fg)
            .text_size(cx.theme().text_size(TextSize::Sm)).child(form).child(apply).child(controls).child(feedback)
            .child(Docs::text(cx,"transcribe.progress",&[("done",&self.position.to_string()),("total",&self.parts.len().to_string())]));
        if self.running || self.paused {
            body=body.child(Docs::text(cx,"transcribe.current_speed",&[("speed",&self.pace.rate(self.position).to_string())]));
        }
        body=body.child(preview);
        let close=text("translation.close");
        Dialog::new("transcribe-dialog",text("transcribe.title"),move |_,cx:&mut App| {
            cancel.store(true,Ordering::SeqCst);
            let _=owner.update(cx,|docs,cx| {
                if matches!(docs.dialog.as_ref(),Some(crate::actions::Dialog::Transcribe(p)) if p.entity_id()==id) {
                    docs.dialog=None;cx.notify();
                }
            });
        }).child(body).action(move |done|Button::new("transcribe-close",close).on_click(move |_,w,cx|done(w,cx)))
    }
}
