use std::ffi::c_void;

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetClassNameW, IsWindow, IsWindowVisible, SW_HIDE,
    SW_SHOW, ShowWindow,
};
use windows::core::{BOOL, PCWSTR, w};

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
                unsafe {
                    if IsWindowVisible(lv).as_bool() {
                        let _ = ShowWindow(lv, SW_HIDE);
                        self.hidden_hwnd = Some(lv.0 as isize);
                    }
                }
            }
        } else if let Some(raw) = self.hidden_hwnd.take() {
            let lv = HWND(raw as *mut c_void);
            unsafe {
                if IsWindow(Some(lv)).as_bool() && !IsWindowVisible(lv).as_bool() {
                    let _ = ShowWindow(lv, SW_SHOW);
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

pub fn restore() {
    if let Some(lv) = find_desktop_listview() {
        unsafe {
            if !IsWindowVisible(lv).as_bool() {
                let _ = ShowWindow(lv, SW_SHOW);
            }
        }
    }
}

fn find_def_view_under(parent: HWND) -> Option<HWND> {
    unsafe { FindWindowExW(Some(parent), None, w!("SHELLDLL_DefView"), PCWSTR::null()).ok() }
        .filter(|h| !h.0.is_null())
}

fn find_desktop_listview() -> Option<HWND> {
    let mut def_view = unsafe { FindWindowW(w!("Progman"), PCWSTR::null()).ok() }
        .filter(|h| !h.0.is_null())
        .and_then(find_def_view_under);

    if def_view.is_none() {
        unsafe extern "system" fn search_worker(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let mut class = [0u16; 32];
            let len = unsafe { GetClassNameW(hwnd, &mut class) as usize };
            if len == 7 && class[..len] == [b'W' as u16, b'o' as u16, b'r' as u16, b'k' as u16, b'e' as u16, b'r' as u16, b'W' as u16]
                && let Some(dv) = find_def_view_under(hwnd)
            {
                unsafe {
                    *(lparam.0 as *mut Option<HWND>) = Some(dv);
                }
                return BOOL(0);
            }
            BOOL(1)
        }

        let _ = unsafe { EnumWindows(Some(search_worker), LPARAM((&raw mut def_view) as isize)) };
    }

    let dv = def_view?;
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
            unsafe { IsWindowVisible(lv).as_bool() }
        });
        let guard = DesktopIcons::default();
        assert!(guard.hidden_hwnd.is_none());
        drop(guard);
        let after = find_desktop_listview().map(|lv| {
            unsafe { IsWindowVisible(lv).as_bool() }
        });
        assert_eq!(before, after);
    }
}
