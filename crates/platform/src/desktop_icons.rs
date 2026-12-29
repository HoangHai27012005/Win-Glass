//! Hide and restore the real Explorer desktop icon ListView (`SysListView32`).

use std::ffi::c_void;

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetClassNameW, IsWindow, IsWindowVisible, SW_HIDE,
    SW_SHOW, ShowWindow,
};
use windows::core::{BOOL, PCWSTR, w};

/// RAII guard that hides Explorer desktop icons and restores them on drop if this guard hid them.
#[derive(Default)]
pub struct DesktopIcons {
    hidden_hwnd: Option<isize>,
}

impl DesktopIcons {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_hidden(&mut self, hide: bool) {
        if hide {
            if let Some(lv) = find_desktop_listview() {
                // SAFETY: `lv` is a live Explorer desktop ListView handle returned by `find_desktop_listview`.
                unsafe {
                    if IsWindowVisible(lv).as_bool() {
                        let _ = ShowWindow(lv, SW_HIDE);
                        self.hidden_hwnd = Some(lv.0 as isize);
                    }
                }
            }
        } else {
            let target = self
                .hidden_hwnd
                .take()
                .map(|raw| HWND(raw as *mut c_void))
                .filter(|&h| {
                    // SAFETY: Verify the stored window handle is still valid before reusing it.
                    unsafe { IsWindow(Some(h)).as_bool() }
                })
                .or_else(find_desktop_listview);
            if let Some(lv) = target {
                // SAFETY: `lv` is a valid Explorer desktop ListView handle; only show if hidden.
                unsafe {
                    if !IsWindowVisible(lv).as_bool() {
                        let _ = ShowWindow(lv, SW_SHOW);
                    }
                }
            }
        }
    }
}

impl Drop for DesktopIcons {
    fn drop(&mut self) {
        if self.hidden_hwnd.is_some() {
            self.set_hidden(false);
        }
    }
}

/// Restores Explorer desktop icons if they were hidden. Safe to call from `--restore` or guard recovery.
pub fn restore() {
    if let Some(lv) = find_desktop_listview() {
        // SAFETY: `lv` is a live Explorer desktop ListView handle returned by `find_desktop_listview`.
        unsafe {
            if !IsWindowVisible(lv).as_bool() {
                let _ = ShowWindow(lv, SW_SHOW);
            }
        }
    }
}

fn find_def_view_under(parent: HWND) -> Option<HWND> {
    // SAFETY: `parent` is a valid top-level window handle and class name is a static NUL-terminated string.
    unsafe { FindWindowExW(Some(parent), None, w!("SHELLDLL_DefView"), PCWSTR::null()).ok() }
        .filter(|h| !h.0.is_null())
}

fn find_desktop_listview() -> Option<HWND> {
    // SAFETY: Class name is a static NUL-terminated UTF-16 string.
    let mut def_view = unsafe { FindWindowW(w!("Progman"), PCWSTR::null()).ok() }
        .filter(|h| !h.0.is_null())
        .and_then(find_def_view_under);

    if def_view.is_none() {
        unsafe extern "system" fn search_worker(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let mut class = [0u16; 32];
            // SAFETY: `class` is a valid stack buffer and `hwnd` is supplied by `EnumWindows`.
            let len = unsafe { GetClassNameW(hwnd, &mut class) as usize };
            if len == 7 && class[..len] == [b'W' as u16, b'o' as u16, b'r' as u16, b'k' as u16, b'e' as u16, b'r' as u16, b'W' as u16]
                && let Some(dv) = find_def_view_under(hwnd)
            {
                // SAFETY: `lparam` points to the live `Option<HWND>` on `find_desktop_listview`'s stack.
                unsafe {
                    *(lparam.0 as *mut Option<HWND>) = Some(dv);
                }
                return BOOL(0);
            }
            BOOL(1)
        }

        // SAFETY: `def_view` lives on the stack for the duration of the synchronous `EnumWindows` call.
        let _ = unsafe { EnumWindows(Some(search_worker), LPARAM((&raw mut def_view) as isize)) };
    }

    let dv = def_view?;
    // SAFETY: `dv` is a live `SHELLDLL_DefView` handle and class name is a static NUL-terminated string.
    unsafe { FindWindowExW(Some(dv), None, w!("SysListView32"), PCWSTR::null()).ok() }
        .filter(|h| !h.0.is_null())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_desktop_listview_does_not_panic() {
        let _ = find_desktop_listview();
    }

    #[test]
    fn default_drop_does_not_modify_icons() {
        let before = find_desktop_listview().map(|lv| {
            // SAFETY: `lv` is a live handle returned by `find_desktop_listview`.
            unsafe { IsWindowVisible(lv).as_bool() }
        });
        let guard = DesktopIcons::default();
        assert!(guard.hidden_hwnd.is_none());
        drop(guard);
        let after = find_desktop_listview().map(|lv| {
            // SAFETY: `lv` is a live handle returned by `find_desktop_listview`.
            unsafe { IsWindowVisible(lv).as_bool() }
        });
        assert_eq!(before, after);
    }
}
