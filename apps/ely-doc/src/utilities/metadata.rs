use crate::docs::Docs;
use ely_gpui_component::theme::{ActiveTheme as _, TextSize};
use ely_gpui_component::{
    buttons::Button,
    forms::{Input, TextInput},
    overlays::Dialog,
};
use ely_lok::{
    Doc,
    metadata::{FIELDS, Metadata},
};
use ely_office::prelude::*;
use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, TaskExt as _,
    WeakEntity, Window, div,
};
use gpui::{InteractiveElement as _, StatefulInteractiveElement as _};
mod dates;
#[cfg(test)]
mod ui_tests;
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
#[cfg(test)]
mod recovery_tests;
#[cfg(test)]
mod tests;

pub struct Properties {
    owner: WeakEntity<Docs>,
    tab: u64,
    at: Doc,
    data: Metadata,
    fields: [Entity<TextInput>; 10],
    busy: bool,
    message: Option<String>,
    message_error: bool,
    save_after: bool,
    cancelled: Arc<AtomicBool>,
}

impl Drop for Properties {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }
}

impl Properties {
    pub fn new(
        owner: WeakEntity<Docs>,
        tab: u64,
        at: Doc,
        data: Metadata,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&owner.upgrade().expect("the dialog owner"),|panel,docs,cx| {
            if docs.read(cx).core.active!=Some(panel.tab) || docs.read(cx).core.dialog.is_some()
                || !matches!(docs.read(cx).dialog.as_ref(),Some(crate::actions::Dialog::Metadata(p)) if p.entity_id()==cx.entity().entity_id()) {
                panel.cancelled.store(true,Ordering::SeqCst);
                panel.message=Some(Docs::text(cx,"utilities.changed",&[]).to_string());cx.notify();
            }
        }).detach();
        let fields = std::array::from_fn(|index| {
            cx.new(|cx| {
                let mut field = TextInput::new(window, cx).label(Docs::text(
                    cx,
                    &format!("metadata.{}", FIELDS[index]),
                    &[],
                ));
                field.set_text(data.values[index].clone(), cx);
                field
            })
        });
        Self {
            owner,
            tab,
            at,
            data,
            fields,
            busy: false,
            message: None,
            message_error: false,
            save_after: false,
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub(super) fn apply(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.cancelled.load(Ordering::SeqCst) {
            return;
        }
        self.message = None;
        self.message_error = false;
        let values: [String; 10] =
            std::array::from_fn(|i| self.fields[i].read(cx).text().to_string());
        let mut changes: Vec<_> = FIELDS
            .iter()
            .enumerate()
            .filter(|(i, _)| values[*i] != self.data.values[*i])
            .map(|(i, name)| (*name, values[i].clone()))
            .collect();
        for (name, value) in &mut changes {
            match dates::value(name, value) {
                Ok(normalized) => *value = normalized,
                Err(_) => {
                self.message_error = true;
                self.message = Some(
                    Docs::text(
                        cx,
                        "metadata.invalid",
                        &[("field", &Docs::text(cx, &format!("metadata.{name}"), &[]))],
                    )
                    .to_string(),
                );
                cx.notify();
                return;
                }
            }
        }
        if changes.is_empty() {
            self.message = Some(Docs::text(cx, "metadata.unchanged", &[]).to_string());
            if self.save_after { self.save_file(cx); }
            cx.notify();
            return;
        }
        let target = self
            .owner
            .update(cx, |docs, cx| {
                let tab = docs.tab(self.tab)?;
                (docs.core.active == Some(self.tab)
                    && docs.core.dialog.is_none()
                    && tab.view.read(cx).settled())
                .then(|| (Arc::clone(&docs.core.worker), tab.view.clone()))
            })
            .ok()
            .flatten();
        let Some((worker, view)) = target else {
            self.message = Some(Docs::text(cx, "utilities.changed", &[]).to_string());
            cx.notify();
            return;
        };
        if view
            .update(cx, |view, cx| view.begin_utility_edit(cx))
            .is_err()
        {
            self.message = Some(Docs::text(cx, "utilities.changed", &[]).to_string());
            cx.notify();
            return;
        }
        self.busy = true;
        self.message = Some(Docs::text(cx, "metadata.applying", &[]).to_string());
        for field in &self.fields {
            field.update(cx, |field, cx| field.set_disabled(true, cx));
        }
        let at = self.at.clone();
        let cancelled = self.cancelled.clone();
        log::info!("doc: metadata edit started, fields={}", changes.len());
        let task = cx.background_executor().spawn(async move {
            let mut worker = worker.lock().expect("the worker lock");
            if cancelled.load(Ordering::SeqCst) {
                return Err(io::Error::other("metadata edit cancelled"));
            }
            let args: Vec<_> = changes
                .iter()
                .map(|(name, value)| [*name, value.as_str()])
                .collect();
            let commands: Vec<_> = args
                .iter()
                .map(|args| ("doc.metadata", args.as_slice()))
                .collect();
            worker.run_all_at(&at, &commands)?;
            let data = worker.metadata(&at)?;
            Ok((worker.now(&at)?, data))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = view.update(cx, |view, cx| {
                view.finish_utility_edit(result.as_ref().ok().map(|(at, _)| at), cx)
            });
            let _ = this.update(cx, |panel, cx| {
                panel.busy = false;
                let cancelled = panel.cancelled.load(Ordering::SeqCst);
                for field in &panel.fields {
                    field.update(cx, |field, cx| field.set_disabled(cancelled, cx));
                }
                if cancelled {
                    panel.message = Some(Docs::text(cx, "utilities.changed", &[]).to_string());
                    panel.message_error = true;
                    return cx.notify();
                }
                log::info!("doc: metadata edit completed, success={}", result.is_ok());
                match result {
                    Ok((at, data)) => {
                        panel.at = at;
                        panel.data = data;
                        for (i, field) in panel.fields.iter().enumerate() {
                            field.update(cx, |field, cx| {
                                field.set_text(panel.data.values[i].clone(), cx)
                            });
                        }
                        panel.message = Some(Docs::text(cx, "metadata.applied", &[]).to_string());
                        if panel.save_after && !panel.cancelled.load(Ordering::SeqCst) {
                            panel.save_file(cx);
                        }
                    }
                    Err(_) => {
                        panel.message_error = true;
                        panel.message = Some(Docs::text(cx, "metadata.failed", &[]).to_string())
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn save_file(&self, cx: &mut Context<Self>) {
        let (owner, tab, panel) = (self.owner.clone(), self.tab, cx.entity().entity_id());
        cx.spawn(async move |_, cx| {
            ely_office::in_window(&owner, cx, |docs, window, cx| {
                if docs.core.active != Some(tab)
                    || !matches!(docs.dialog.as_ref(), Some(crate::actions::Dialog::Metadata(p)) if p.entity_id() == panel) {
                    return;
                }
                docs.dialog = None;
                docs.save(tab, None, window, cx);
                cx.notify();
            })
        }).detach_and_log_err(cx);
    }
}

impl Render for Properties {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let id = this.entity_id();
        let owner = self.owner.clone();
        let cancel = self.cancelled.clone();
        let mut body = div()
            .id("metadata-body")
            .debug_selector(|| "metadata-body".into())
            .text_color(cx.theme().colors.fg)
            .text_size(cx.theme().text_size(TextSize::Sm))
            .max_h_96()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .child(Docs::text(cx, "metadata.hint", &[]))
            .child(Docs::text(
                cx,
                "metadata.generator",
                &[("value", &self.data.generator)],
            ));
        for (i, name) in FIELDS.iter().enumerate() {
            body = body
                .child(Docs::text(cx, &format!("metadata.{name}"), &[]))
                .child(Input::new(&self.fields[i]));
        }
        let feedback = div()
            .id("metadata-feedback")
            .debug_selector(|| "metadata-feedback".into())
            .role(if self.message_error { gpui::Role::Alert } else { gpui::Role::Status })
            .text_color(cx.theme().colors.fg)
            .children(self.message.clone());
        let apply = Docs::text(cx, "metadata.apply", &[]);
        let save = Docs::text(cx, "metadata.save", &[]);
        let saving = this.clone();
        let close = Docs::text(cx, "translation.close", &[]);
        let busy = self.busy || self.cancelled.load(Ordering::SeqCst);
        Dialog::new("metadata-dialog",Docs::text(cx,"metadata.title",&[]),move |_,cx:&mut App| {
            cancel.store(true, Ordering::SeqCst);
            let _=owner.update(cx,|docs,cx| { if matches!(docs.dialog.as_ref(),Some(crate::actions::Dialog::Metadata(p)) if p.entity_id()==id) { docs.dialog=None;cx.notify(); } });
        }).child(div().flex().flex_col().gap_2().child(body).child(feedback)).action(move |_| div().debug_selector(|| "metadata-apply".into()).child(Button::new("metadata-apply",apply).disabled(busy).on_click(move |_,_,cx|this.update(cx,|panel,cx|{panel.save_after=false;panel.apply(cx)}))))
            .action(move |_| div().debug_selector(|| "metadata-save".into()).child(Button::new("metadata-save",save).disabled(busy).on_click(move |_,_,cx|saving.update(cx,|panel,cx|{panel.save_after=true;panel.apply(cx)}))))
            .action(move |done|Button::new("metadata-close",close).on_click(move |_,w,cx|done(w,cx)))
    }
}
