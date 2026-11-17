use std::fmt;

use windows::Win32::{Foundation::{HWND, WPARAM}, UI::Input::KeyboardAndMouse::VK_RETURN};

pub(crate) enum Stage {
    Retrieved(u32),
    Received(u32),
    LoopResult(isize),
    Unmapped,
    CallbackUnavailable,
    Delivered(bool),
}

impl fmt::Display for Stage {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Retrieved(message) => write!(out, "retrieved/{message:#x}"),
            Self::Received(message) => write!(out, "received/{message:#x}"),
            Self::LoopResult(result) => write!(out, "loop-result/{result}"),
            Self::Unmapped => out.write_str("unmapped"),
            Self::CallbackUnavailable => out.write_str("callback-unavailable"),
            Self::Delivered(propagate) => write!(out, "delivered/propagate={propagate}"),
        }
    }
}

pub(crate) fn trace(handle: HWND, key: WPARAM, stage: Stage) {
    if key.0 == VK_RETURN.0 as usize && log::log_enabled!(target: "gpui_windows::return_key", log::Level::Trace) {
        log::trace!(target: "gpui_windows::return_key", "return key: window={handle:?} stage={stage} modifiers={:?}", crate::current_modifiers());
    }
}
