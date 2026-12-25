//! Chương trình thử ẩn taskbar và bản canh chừng cho Đợt 1.
//! Chỉ chạy các lệnh đụng taskbar thật (`--guard`, `--bar`, `--restore`, `--dock`) sau khi đã báo chủ máy.

use std::env;
use std::io::Write;
use std::mem::size_of;
use std::process::ExitCode;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use pilune_core::msg::{Emit, Event};
use pilune_platform::screens::{self, Screen};
use pilune_platform::taskbar::{self, Hidden};
use windows::Win32::Foundation::{
    CloseHandle, HANDLE, HWND, LPARAM, LRESULT, RECT, WAIT_FAILED, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Shell::{
    ABE_TOP, ABM_GETAUTOHIDEBAREX, ABM_GETSTATE, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS,
    ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows, GetClassNameW,
    GetWindowThreadProcessId, IsWindowVisible, MSG, MsgWaitForMultipleObjects, PM_REMOVE,
    PeekMessageW, QS_ALLINPUT, RegisterClassW, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, WM_APP,
    WM_QUIT, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{BOOL, PWSTR, w};

const BUSY_CODE: u8 = 23;
const DOCK_APPBAR_MSG: u32 = WM_APP + 10;

fn parse_seconds(raw: Option<&str>, default_secs: &str) -> Result<u32, String> {
    let secs = raw
        .unwrap_or(default_secs)
        .parse::<u32>()
        .map_err(|_| "seconds".to_string())?;
    if secs == 0 || secs.checked_mul(1000).is_none() {
        return Err("seconds".into());
    }
    Ok(secs)
}

fn parse_optional_seconds(rest: &[String]) -> Result<Option<u32>, String> {
    match rest {
        [] => Ok(None),
        [flag, value] if flag == "--seconds" => Ok(Some(parse_seconds(Some(value), "20")?)),
        _ => Err("args".into()),
    }
}

fn shell(msg: u32, data: &mut APPBARDATA) -> usize {
    data.cbSize = size_of::<APPBARDATA>() as u32;
    // SAFETY: Cấu trúc APPBARDATA đã gán đủ cbSize hợp lệ trước khi gọi SHAppBarMessage.
    unsafe { SHAppBarMessage(msg, data) }
}

fn is_explorer_tray(h: HWND, primary_only: bool) -> bool {
    let mut class = [0u16; 64];
    let mut pid = 0u32;
    // SAFETY: Các bộ đệm nằm trên stack và handle tiến trình được đóng ngay sau khi truy vấn.
    unsafe {
        let n = GetClassNameW(h, &mut class) as usize;
        let name = String::from_utf16_lossy(&class[..n]);
        if name != "Shell_TrayWnd" && (primary_only || name != "Shell_SecondaryTrayWnd") {
            return false;
        }
        GetWindowThreadProcessId(h, Some(&mut pid));
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(process);
        ok && String::from_utf16_lossy(&buf[..len as usize])
            .rsplit('\\')
            .next()
            .is_some_and(|s| s.eq_ignore_ascii_case("explorer.exe"))
    }
}

fn explorer_taskbars() -> Result<Vec<HWND>, String> {
    unsafe extern "system" fn collect(h: HWND, p: LPARAM) -> BOOL {
        if is_explorer_tray(h, false) {
            // SAFETY: EnumWindows mượn vector đồng bộ trên cùng luồng.
            unsafe { (*(p.0 as *mut Vec<HWND>)).push(h) }
        }
        BOOL(1)
    }
    let mut bars = Vec::new();
    // SAFETY: Con trỏ bars sống suốt lời gọi đồng bộ EnumWindows.
    unsafe { EnumWindows(Some(collect), LPARAM((&raw mut bars) as isize)) }
        .map_err(|e| format!("EnumWindows: {e}"))?;
    Ok(bars)
}

fn rect_of(s: &Screen) -> RECT {
    RECT {
        left: s.info.rect.x,
        top: s.info.rect.y,
        right: s.info.rect.x + s.info.rect.w,
        bottom: s.info.rect.y + s.info.rect.h,
    }
}

fn bar_height(s: &Screen) -> i32 {
    let scale = if s.info.scale.is_finite() && s.info.scale > 0.0 {
        s.info.scale
    } else {
        1.0
    };
    (48.0 * scale).round().max(1.0) as i32
}

fn run_plan() -> ExitCode {
    let Ok(list) = screens::screens() else {
        let _ = writeln!(std::io::stderr(), "ok=0");
        return ExitCode::from(1);
    };
    let Ok(bars) = explorer_taskbars() else {
        let _ = writeln!(std::io::stderr(), "ok=0");
        return ExitCode::from(1);
    };
    let primary = bars.iter().any(|&h| is_explorer_tray(h, true));
    let visible = bars
        .iter()
        .filter(|&&h| {
            // SAFETY: Handle lấy từ EnumWindows trong cùng lượt.
            unsafe { IsWindowVisible(h).as_bool() }
        })
        .count();
    let autohide = shell(ABM_GETSTATE, &mut APPBARDATA::default()) & ABS_AUTOHIDE as usize != 0;
    let other_appbar = list.iter().any(|s| {
        let mut d = APPBARDATA {
            rc: rect_of(s),
            uEdge: ABE_TOP,
            ..Default::default()
        };
        let h = shell(ABM_GETAUTOHIDEBAREX, &mut d);
        let foreign_auto = h != 0 && !bars.iter().any(|b| b.0 as usize == h);
        s.work.y > s.info.rect.y || foreign_auto
    });
    let reserved48 = list
        .iter()
        .filter(|s| s.work.y == s.info.rect.y + bar_height(s))
        .count();
    println!(
        "{}",
        serde_json::json!({
            "primary": primary,
            "taskbars": bars.len(),
            "visible": visible,
            "monitors": list.len(),
            "autohide": autohide,
            "other_appbar": other_appbar,
            "reserved48": reserved48,
        })
    );
    ExitCode::SUCCESS
}

fn run_bar(seconds: Option<u32>) -> ExitCode {
    let Ok(list) = screens::screens() else {
        let _ = writeln!(std::io::stderr(), "ok=0");
        return ExitCode::from(1);
    };
    let emit: Emit = Arc::new(|ev| {
        if let Event::TaskbarBusy(reason) = ev {
            let _ = writeln!(std::io::stderr(), "taskbar_busy=1 {reason}");
        }
    });
    let hidden = match Hidden::start(&list, &[48.0], emit) {
        Ok(h) => h,
        Err(reason) => {
            let _ = writeln!(std::io::stderr(), "other_appbar=1 {reason}");
            return ExitCode::from(BUSY_CODE);
        }
    };
    if let Some(secs) = seconds {
        thread::sleep(Duration::from_secs(u64::from(secs)));
    } else {
        loop {
            thread::park();
        }
    }
    drop(hidden);
    ExitCode::SUCCESS
}

unsafe extern "system" fn dock_wndproc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: Chuyển tiếp nguyên tham số cho DefWindowProcW.
    unsafe { DefWindowProcW(h, msg, w, l) }
}

struct FakeDock(APPBARDATA);

impl Drop for FakeDock {
    fn drop(&mut self) {
        shell(ABM_REMOVE, &mut self.0);
        // SAFETY: Cửa sổ thuộc chính luồng này.
        unsafe {
            let _ = DestroyWindow(self.0.hWnd);
        }
    }
}

fn run_dock(seconds: u32) -> ExitCode {
    let Ok(list) = screens::screens() else {
        return ExitCode::from(1);
    };
    // SAFETY: Đăng ký lớp cửa sổ tĩnh của tiến trình thử nghiệm.
    let class_ok = unsafe {
        let Ok(inst) = GetModuleHandleW(None) else {
            return ExitCode::from(1);
        };
        let class = WNDCLASSW {
            hInstance: inst.into(),
            lpfnWndProc: Some(dock_wndproc),
            lpszClassName: w!("Pilune.Canh.Dock"),
            ..Default::default()
        };
        RegisterClassW(&class) != 0
    };
    if !class_ok {
        return ExitCode::from(1);
    }

    let mut docks = Vec::with_capacity(list.len());
    for s in &list {
        let r = rect_of(s);
        let h_px = bar_height(s);
        // SAFETY: Lớp Pilune.Canh.Dock vừa được đăng ký ở trên.
        let hwnd = unsafe {
            let Ok(inst) = GetModuleHandleW(None) else {
                return ExitCode::from(1);
            };
            match CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("Pilune.Canh.Dock"),
                None,
                WS_POPUP,
                r.left,
                r.top,
                r.right - r.left,
                h_px,
                None,
                None,
                Some(inst.into()),
                None,
            ) {
                Ok(h) => h,
                Err(_) => return ExitCode::from(1),
            }
        };
        let mut data = APPBARDATA {
            hWnd: hwnd,
            uCallbackMessage: DOCK_APPBAR_MSG,
            uEdge: ABE_TOP,
            rc: RECT {
                bottom: r.top + h_px,
                ..r
            },
            ..Default::default()
        };
        if shell(ABM_NEW, &mut data) == 0 {
            // SAFETY: Huỷ cửa sổ vừa tạo nếu đăng ký thất bại.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            return ExitCode::from(1);
        }
        let dock = FakeDock(data);
        let mut q = dock.0;
        shell(ABM_QUERYPOS, &mut q);
        q.rc.bottom = q.rc.top + h_px;
        shell(ABM_SETPOS, &mut q);
        // SAFETY: Cửa sổ thuộc luồng hiện tại và vùng lấy từ Shell.
        unsafe {
            let _ = SetWindowPos(
                q.hWnd,
                None,
                q.rc.left,
                q.rc.top,
                q.rc.right - q.rc.left,
                h_px,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
        docks.push(dock);
    }

    let deadline = Instant::now() + Duration::from_secs(u64::from(seconds));
    let empty: [HANDLE; 0] = [];
    loop {
        let left = deadline
            .saturating_duration_since(Instant::now())
            .as_millis() as u32;
        if left == 0 {
            break;
        }
        // SAFETY: Chờ tin nhắn của luồng này tới khi hết thời gian thử.
        unsafe {
            let wait = MsgWaitForMultipleObjects(Some(&empty), false, left, QS_ALLINPUT);
            if wait == WAIT_FAILED {
                break;
            }
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return ExitCode::SUCCESS;
                }
                DispatchMessageW(&msg);
            }
        }
    }
    drop(docks);
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--guard") => match parse_optional_seconds(&args[1..]) {
            Ok(Some(secs)) => {
                let secs_s = secs.to_string();
                taskbar::guard(&["--bar", "--seconds", &secs_s])
            }
            Ok(None) => taskbar::guard(&["--bar"]),
            Err(_) => ExitCode::from(1),
        },
        Some("--bar") => match parse_optional_seconds(&args[1..]) {
            Ok(secs) => run_bar(secs),
            Err(_) => ExitCode::from(1),
        },
        Some("--restore") if args.len() == 1 => taskbar::restore(),
        Some("--plan") if args.len() == 1 => run_plan(),
        Some("--dock") => match parse_optional_seconds(&args[1..]) {
            Ok(secs) => run_dock(secs.unwrap_or(10)),
            Err(_) => ExitCode::from(1),
        },
        _ => {
            let _ = writeln!(
                std::io::stderr(),
                "Dùng: canh --guard [--seconds N] | --bar [--seconds N] | --restore | --plan | --dock [--seconds N]"
            );
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unbounded_wait() {
        assert_eq!(parse_seconds(None, "20").unwrap(), 20);
        assert_eq!(parse_seconds(Some("30"), "20").unwrap(), 30);
        for bad in ["0", "-1", "4294968", "x"] {
            assert!(parse_seconds(Some(bad), "20").is_err(), "bad={bad}");
        }
    }
}
