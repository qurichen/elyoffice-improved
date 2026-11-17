#![cfg(target_os = "windows")]

use std::{cell::{Cell, RefCell}, sync::OnceLock};
use windows::{core::w, Win32::{
    Foundation::*, System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::WindowsAndMessaging::*,
}};

mod window {
    use windows::core::{PCWSTR, w};
    pub(crate) const WINDOW_CLASS_NAME: PCWSTR = w!("Zed::Window");
}

#[allow(dead_code)]
#[path = "../../vendor/gpui-pre-windows/src/return_key.rs"]
mod return_key;
#[path = "../../vendor/gpui-pre-windows/src/return_dispatch.rs"]
mod return_dispatch;

fn current_modifiers() {}

thread_local! {
    static CALLS: Cell<usize> = const { Cell::new(0) };
    static CONSUMED: Cell<bool> = const { Cell::new(true) };
    static CHARACTERS: RefCell<Vec<(u32, usize)>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "system" fn procedure(handle: HWND, message: u32, key: WPARAM, data: LPARAM) -> LRESULT {
    if let Some(result) = return_dispatch::dispatch(handle, message, key, data, || {
        CALLS.set(CALLS.get() + 1);
        Some(if CONSUMED.get() { 0 } else { 1 })
    }) {
        return LRESULT(result);
    }
    if matches!(message, WM_CHAR | WM_SYSCHAR) {
        CHARACTERS.with_borrow_mut(|characters| characters.push((message, key.0)));
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(handle, message, key, data) }
}

struct OwnedWindow(HWND);
impl OwnedWindow {
    fn new(native: bool) -> Self {
        static CLASS: OnceLock<u16> = OnceLock::new();
        let module = HINSTANCE(unsafe { GetModuleHandleW(None).unwrap() }.0);
        CLASS.get_or_init(|| {
            let atom = unsafe { RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(procedure), hInstance: module,
                lpszClassName: window::WINDOW_CLASS_NAME, ..WNDCLASSW::default()
            }) };
            assert_ne!(atom, 0);
            atom
        });
        let class = if native { w!("STATIC") } else { window::WINDOW_CLASS_NAME };
        let handle = unsafe { CreateWindowExW(
            WINDOW_EX_STYLE(0), class, None, WINDOW_STYLE(0), 0, 0, 0, 0,
            Some(HWND_MESSAGE), None, Some(module), None,
        ) }.unwrap();
        CALLS.set(0);
        CONSUMED.set(true);
        CHARACTERS.with_borrow_mut(Vec::clear);
        Self(handle)
    }
}
impl Drop for OwnedWindow {
    fn drop(&mut self) { let _ = unsafe { DestroyWindow(self.0) }; }
}

fn post(window: &OwnedWindow, message: u32, key: usize) {
    unsafe { PostMessageW(Some(window.0), message, WPARAM(key), LPARAM(0x001c0001)) }.unwrap();
}

fn peek(handle: HWND, flags: PEEK_MESSAGE_REMOVE_TYPE) -> Option<MSG> {
    let mut message = MSG::default();
    unsafe { PeekMessageW(&mut message, Some(handle), WM_KEYFIRST, WM_KEYLAST, flags) }
        .as_bool().then_some(message)
}

fn pump(window: &OwnedWindow) {
    for _ in 0..8 {
        let Some(message) = peek(window.0, PM_REMOVE) else { return; };
        unsafe { let _ = TranslateMessage(&message); DispatchMessageW(&message); }
    }
    panic!("Unexpected extra keyboard messages");
}

#[cfg(test)]
mod tests {
use super::*;

#[test]
fn get_message_routes_return_to_one_input_dispatch() {
    let window = OwnedWindow::new(false);
    let _hook = return_dispatch::ReturnHook::install().unwrap();
    post(&window, WM_KEYDOWN, 13);
    let mut message = MSG::default();
    assert!(unsafe { GetMessageW(&mut message, Some(window.0), WM_KEYFIRST, WM_KEYLAST) }.as_bool());
    assert_eq!(message.message, return_dispatch::WM_RETURN_KEYDOWN);
    unsafe { let _ = TranslateMessage(&message); DispatchMessageW(&message); }
    assert_eq!(CALLS.get(), 1);
    assert!(peek(window.0, PM_REMOVE).is_none());
}

#[test]
fn a_nested_standard_peek_loop_delivers_return_once() {
    let window = OwnedWindow::new(false);
    let _hook = return_dispatch::ReturnHook::install().unwrap();
    post(&window, WM_KEYDOWN, 13);
    pump(&window);
    assert_eq!(CALLS.get(), 1);
    assert!(CHARACTERS.with_borrow(Vec::is_empty));
}

#[test]
fn peeking_without_removal_never_rewrites_or_duplicates_the_message() {
    let window = OwnedWindow::new(false);
    let _hook = return_dispatch::ReturnHook::install().unwrap();
    post(&window, WM_KEYDOWN, 13);
    let first = peek(window.0, PM_NOREMOVE).unwrap();
    let again = peek(window.0, PM_NOREMOVE).unwrap();
    assert_eq!(first.message, WM_KEYDOWN);
    assert_eq!(again.message, WM_KEYDOWN);
    let removed = peek(window.0, PM_REMOVE).unwrap();
    assert_eq!(removed.message, return_dispatch::WM_RETURN_KEYDOWN);
    assert_eq!((removed.hwnd, removed.wParam, removed.lParam, removed.time, removed.pt.x, removed.pt.y),
        (first.hwnd, first.wParam, first.lParam, first.time, first.pt.x, first.pt.y));
    assert!(peek(window.0, PM_REMOVE).is_none());
}

#[test]
fn ordinary_keys_stay_native() {
    let window = OwnedWindow::new(false);
    let _hook = return_dispatch::ReturnHook::install().unwrap();
    post(&window, WM_KEYDOWN, 65);
    assert_eq!(peek(window.0, PM_REMOVE).unwrap().message, WM_KEYDOWN);
    assert_eq!(CALLS.get(), 0);
}

#[test]
fn native_control_windows_keep_return() {
    let window = OwnedWindow::new(true);
    let _hook = return_dispatch::ReturnHook::install().unwrap();
    post(&window, WM_KEYDOWN, 13);
    assert_eq!(peek(window.0, PM_REMOVE).unwrap().message, WM_KEYDOWN);
}

#[test]
fn thread_messages_without_a_window_stay_native() {
    let _hook = return_dispatch::ReturnHook::install().unwrap();
    let mut ignored = MSG::default();
    unsafe { let _ = PeekMessageW(&mut ignored, None, 0, 0, PM_NOREMOVE); }
    unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_KEYDOWN, WPARAM(13), LPARAM(1)) }.unwrap();
    let message = peek(HWND(-1isize as *mut _), PM_REMOVE).unwrap();
    assert_eq!(message.message, WM_KEYDOWN);
    assert!(message.hwnd.0.is_null());
}

#[test]
fn character_messages_are_not_keydown_messages() {
    let window = OwnedWindow::new(false);
    let _hook = return_dispatch::ReturnHook::install().unwrap();
    post(&window, WM_CHAR, '汉' as usize);
    let message = peek(window.0, PM_REMOVE).unwrap();
    assert_eq!((message.message, message.wParam.0), (WM_CHAR, '汉' as usize));
    assert_eq!(CALLS.get(), 0);
}

#[test]
fn an_unconsumed_return_retains_exactly_one_character_translation() {
    let window = OwnedWindow::new(false);
    let _hook = return_dispatch::ReturnHook::install().unwrap();
    CONSUMED.set(false);
    post(&window, WM_KEYDOWN, 13);
    pump(&window);
    assert_eq!(CALLS.get(), 1);
    assert_eq!(CHARACTERS.with_borrow(Clone::clone), [(WM_CHAR, 13)]);
}

#[test]
fn system_return_retains_its_system_character_when_unconsumed() {
    let window = OwnedWindow::new(false);
    let _hook = return_dispatch::ReturnHook::install().unwrap();
    CONSUMED.set(false);
    post(&window, WM_SYSKEYDOWN, 13);
    pump(&window);
    assert_eq!(CALLS.get(), 1);
    assert_eq!(CHARACTERS.with_borrow(Clone::clone), [(WM_SYSCHAR, 13)]);
}

#[test]
fn dropping_the_registration_restores_native_retrieval() {
    let window = OwnedWindow::new(false);
    let hook = return_dispatch::ReturnHook::install().unwrap();
    drop(hook);
    post(&window, WM_KEYDOWN, 13);
    assert_eq!(peek(window.0, PM_REMOVE).unwrap().message, WM_KEYDOWN);
}

#[test]
fn overlapping_registrations_rewrite_once_and_release_independently() {
    let window = OwnedWindow::new(false);
    let first = return_dispatch::ReturnHook::install().unwrap();
    let second = return_dispatch::ReturnHook::install().unwrap();
    post(&window, WM_KEYDOWN, 13);
    pump(&window);
    assert_eq!(CALLS.get(), 1);
    drop(first);
    post(&window, WM_KEYDOWN, 13);
    pump(&window);
    assert_eq!(CALLS.get(), 2);
    drop(second);
    post(&window, WM_KEYDOWN, 13);
    assert_eq!(peek(window.0, PM_REMOVE).unwrap().message, WM_KEYDOWN);
}

#[test]
fn a_private_message_cannot_turn_another_key_into_return() {
    let window = OwnedWindow::new(false);
    unsafe { DispatchMessageW(&MSG { hwnd: window.0, message: return_dispatch::WM_RETURN_KEYDOWN, wParam: WPARAM(65), ..MSG::default() }); }
    assert_eq!(CALLS.get(), 0);
    assert!(CHARACTERS.with_borrow(Vec::is_empty));
}
}
