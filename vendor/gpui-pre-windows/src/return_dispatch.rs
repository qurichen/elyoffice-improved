use anyhow::{Context as _, Result};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    System::Threading::GetCurrentThreadId,
    UI::{Input::KeyboardAndMouse::VK_RETURN, WindowsAndMessaging::*},
};

use crate::return_key::{self, Stage};

pub(crate) const WM_RETURN_KEYDOWN: u32 = WM_USER + 10;
pub(crate) const WM_RETURN_SYSKEYDOWN: u32 = WM_USER + 11;

pub(crate) struct ReturnHook(HHOOK);

impl ReturnHook {
    pub(crate) fn install() -> Result<Self> {
        let hook = unsafe {
            SetWindowsHookExW(WH_GETMESSAGE, Some(retrieve), None, GetCurrentThreadId())
        }.context("unable to install UI Return message routing")?;
        Ok(Self(hook))
    }
}

impl Drop for ReturnHook {
    fn drop(&mut self) {
        if let Err(error) = unsafe { UnhookWindowsHookEx(self.0) } {
            log::error!("unable to remove UI Return message routing: {error}");
        }
    }
}

unsafe extern "system" fn retrieve(code: i32, removed: WPARAM, pointer: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && removed.0 == PM_REMOVE.0 as usize && pointer.0 != 0 {
        let message = unsafe { &mut *(pointer.0 as *mut MSG) };
        let routed = match message.message {
            WM_KEYDOWN => Some(WM_RETURN_KEYDOWN),
            WM_SYSKEYDOWN => Some(WM_RETURN_SYSKEYDOWN),
            _ => None,
        };
        if let Some(routed) = routed
            && message.wParam.0 == VK_RETURN.0 as usize
            && is_window(message.hwnd)
        {
            return_key::trace(message.hwnd, message.wParam, Stage::Retrieved(message.message));
            message.message = routed;
        }
    }
    unsafe { CallNextHookEx(None, code, removed, pointer) }
}

fn is_window(handle: HWND) -> bool {
    if handle.0.is_null() { return false; }
    let mut name = [0u16; 64];
    let length = unsafe { GetClassNameW(handle, &mut name) };
    let expected = unsafe { crate::window::WINDOW_CLASS_NAME.as_wide() };
    length > 0 && &name[..length as usize] == expected
}

pub(crate) fn dispatch(
    handle: HWND,
    message: u32,
    key: WPARAM,
    data: LPARAM,
    input: impl FnOnce() -> Option<isize>,
) -> Option<isize> {
    if key.0 != VK_RETURN.0 as usize { return None; }
    let original = match message {
        WM_RETURN_KEYDOWN => WM_KEYDOWN,
        WM_RETURN_SYSKEYDOWN => WM_SYSKEYDOWN,
        _ => return None,
    };
    let position = unsafe { GetMessagePos() };
    let original = MSG {
        hwnd: handle, message: original, wParam: key, lParam: data,
        time: unsafe { GetMessageTime() } as u32,
        pt: POINT { x: position as u16 as i16 as i32, y: (position >> 16) as u16 as i16 as i32 },
        ..MSG::default()
    };
    if input() == Some(0) { return Some(0); }
    unsafe {
        let _ = TranslateMessage(&original);
        Some(DefWindowProcW(handle, original.message, key, data).0)
    }
}
