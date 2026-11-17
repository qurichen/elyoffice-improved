use super::*;
use gpui::{TaskExt as _, Window};

pub(super) fn picker_directory(parent: &std::path::Path) -> Option<&std::path::Path> {
    if !parent.is_absolute() { return None; }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt as _;
        parent.ancestors().find(|path| path.as_os_str().encode_wide().count() <= 240)
    }
    #[cfg(not(windows))]
    Some(parent)
}

impl FileMarks {
    pub(super) fn save(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.busy
            || self
                .ready
                .as_ref()
                .is_none_or(|(chosen, _)| *chosen != self.selected)
        {
            return;
        }
        let Some(source) = self.report.path.clone() else {
            return;
        };
        let Some(parent) = source.parent() else {
            return;
        };
        let Some(initial) = picker_directory(parent) else {
            self.message = Some(label(cx, "marks.unsupported").to_string());
            cx.notify();
            return;
        };
        let long_folder = initial != parent;
        let stem = source.file_stem().unwrap_or_default().to_string_lossy();
        let suggested = format!("{stem}-checked.{}", self.report.format);
        let chosen = cx.prompt_for_new_path(initial, Some(&suggested));
        let report = self.report.clone();
        let selected = self.selected.clone();
        let cancelled = self.cancelled.clone();
        let owner = self.owner.clone();
        let panel_id = cx.entity().entity_id();
        self.busy = true;
        log::info!("file-marks: copy selection started");
        self.message = Some(label(cx, if long_folder { "marks.long_folder" } else { "marks.saving" }).to_string());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let picked = chosen.await.map_err(|error| std::io::Error::other(error.to_string()))
                .and_then(|result| result.map_err(|error| std::io::Error::other(error.to_string())));
            let active = ely_office::in_window(&owner, cx, |docs, _, _| {
                matches!(docs.dialog.as_ref(), Some(Dialog::FileMarks(panel)) if panel.entity_id() == panel_id)
            })?;
            if !active { return Ok(()); }
            let result = match picked {
                Ok(Some(path)) => Some(cx.background_executor().spawn(async move {
                    report.export_copy_cancellable(&path, &selected, &cancelled)
                }).await),
                Ok(None) => None,
                Err(error) => Some(Err(error)),
            };
            this.update(cx, |panel, cx| {
                panel.busy = false;
                log::info!("file-marks: copy completed, success={}", matches!(result, Some(Ok(()))));
                panel.message = Some(match result {
                    Some(Ok(())) => label(cx, "marks.saved").to_string(),
                    Some(Err(error)) => failure(&error, cx),
                    None => label(cx, "marks.cancelled").to_string(),
                });
                cx.notify();
            })
        }).detach_and_log_err(cx);
    }
}
