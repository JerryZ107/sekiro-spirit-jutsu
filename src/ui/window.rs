//! Forward only native editor input. Install on the first menu update,
//! when the game window exists, without hooking the graphics device.
use std::{
    mem,
    sync::atomic::{AtomicIsize, Ordering},
};
use windows::Win32::{
    Foundation::{BOOL, HWND, LPARAM, LRESULT, WPARAM},
    System::Threading::GetCurrentProcessId,
    UI::WindowsAndMessaging::{
        CallWindowProcW, DefWindowProcW, EnumWindows, GWLP_WNDPROC, GetClassNameW, GetWindowThreadProcessId,
        IsWindowVisible, SetWindowLongPtrW, WNDPROC,
    },
};
static ORIGINAL_WNDPROC: AtomicIsize = AtomicIsize::new(0);
unsafe extern "system" fn enum_windows(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid != unsafe { GetCurrentProcessId() } || !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return BOOL(1);
    }
    let mut class = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut class) };
    if len > 0 && String::from_utf16_lossy(&class[..len as usize]) == "CSclass" {
        unsafe { *(lparam.0 as *mut HWND) = hwnd };
        return BOOL(0);
    }
    BOOL(1)
}

fn find_game_window() -> HWND {
    let mut hwnd = HWND::default();
    let _ = unsafe { EnumWindows(Some(enum_windows), LPARAM(&mut hwnd as *mut HWND as isize)) };
    hwnd
}

pub(super) fn install() {
    if ORIGINAL_WNDPROC.load(Ordering::Acquire) != 0 {
        return;
    }
    let hwnd = find_game_window();
    if hwnd.0.is_null() {
        return;
    }
    let old = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, game_wndproc as *const () as isize) };
    if old == 0 {
        log::error!("ui: SetWindowLongPtrW(GWLP_WNDPROC) failed");
        return;
    }
    ORIGINAL_WNDPROC.store(old, Ordering::Release);
}
unsafe extern "system" fn game_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if super::native::enabled() && super::native::input(hwnd, msg, wparam, lparam) {
        return LRESULT(0);
    }
    let old = ORIGINAL_WNDPROC.load(Ordering::Acquire);
    if old == 0 {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let proc: WNDPROC = unsafe { mem::transmute(old) };
    unsafe { CallWindowProcW(proc, hwnd, msg, wparam, lparam) }
}
