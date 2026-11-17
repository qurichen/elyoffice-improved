//! External documents open in their own tabs.

use crate::docs::Docs;
use ely_gpui_component::primitives::Severity;
use ely_office::prelude::*;
use gpui::{Context, ExternalPaths, Window};

impl Docs {
    pub(crate) fn on_files_drop(
        &mut self,
        paths: &ExternalPaths,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dialog.is_some() || self.core.dialog.is_some() {
            self.toast(Self::text(cx, "drop.close_dialog", &[]), Severity::Warning, cx);
            return;
        }
        for path in paths.paths() {
            match std::fs::metadata(path) {
                Ok(metadata) if metadata.is_file() => {}
                Ok(_) => {
                    let name = ely_office::files::file_name(path);
                    self.toast(Self::text(cx, "drop.unsupported", &[("name", &name)]), Severity::Warning, cx);
                    continue;
                }
                Err(error) => {
                    self.failed_open(&path.display().to_string(), &error, cx);
                    continue;
                }
            }
            let extension = path.extension().and_then(|value| value.to_str());
            let supported = extension.is_some_and(|extension| {
                Self::KIND.kept.iter().chain(Self::KIND.macros.unwrap_or(&[]))
                    .any(|known| extension.eq_ignore_ascii_case(known))
            });
            if !supported {
                let name = ely_office::files::file_name(path);
                self.toast(Self::text(cx, "drop.unsupported", &[("name", &name)]), Severity::Warning, cx);
                continue;
            }
            self.open_file(path.clone(), cx);
        }
    }
}

#[cfg(test)]
mod tests;
