//! Use the system font installer without modifying a document.

use crate::docs::Docs;
use gpui::{AppContext as _, Context, TaskExt as _, Window, actions};

actions!(doc, [ManageFonts]);

impl Docs {
    pub(crate) fn on_fonts(
        &mut self,
        _: &ManageFonts,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use ely_office::prelude::*;
        use ely_gpui_component::primitives::Severity;
        let opening = cx.background_spawn(async move {
            #[cfg(windows)]
            { ely_platform::apps::font_settings() }
            #[cfg(not(windows))]
            { Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported, "Use your system's font manager",
            )) }
        });
        cx.spawn(async move |this, cx| {
            let result = opening.await;
            this.update(cx, |docs, cx| match result {
                Ok(()) => docs.toast(Self::text(cx, "fonts.restart", &[]), Severity::Info, cx),
                Err(error) => docs.toast(
                    Self::text(cx, "fonts.failed", &[("error", &error.to_string())]),
                    Severity::Danger, cx,
                ),
            })
        }).detach_and_log_err(cx);
    }
}

#[cfg(all(test, windows))]
mod tests;
