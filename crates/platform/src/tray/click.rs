//! Tạo và gửi chuỗi tin bấm chuột / phím về cửa sổ sở hữu icon khay.

use pilune_core::data::{Rect, TrayClick};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Shell::{
    NIN_POPUPCLOSE, NIN_POPUPOPEN, NIN_SELECT, NINF_KEY, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, EnumWindows, GW_OWNER, GetWindow, GetWindowThreadProcessId,
    IsIconic, IsWindow, IsWindowVisible, PostMessageW, SW_RESTORE, SW_SHOWNORMAL,
    SetForegroundWindow, ShowWindow, WM_CONTEXTMENU, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_USER,
};
use windows::core::{BOOL, PCWSTR, w};

/// Dựng danh sách `(wParam, lParam)` theo phiên bản giao thức khay của ứng dụng (0, 3 hoặc 4).
pub fn click_messages(
    version: u32,
    click: TrayClick,
    uid: u32,
    x: i16,
    y: i16,
) -> Vec<(usize, isize)> {
    use TrayClick::*;
    let events: &[u32] = match click {
        Left if version >= 3 => &[WM_LBUTTONDOWN, WM_LBUTTONUP, NIN_SELECT],
        Left | KeySelect if version < 3 => &[WM_LBUTTONDOWN, WM_LBUTTONUP],
        Right if version >= 3 => &[WM_RBUTTONDOWN, WM_RBUTTONUP, WM_CONTEXTMENU],
        Right | KeyMenu if version < 3 => &[WM_RBUTTONDOWN, WM_RBUTTONUP],
        Middle => &[WM_MBUTTONDOWN, WM_MBUTTONUP],
        Double => &[WM_LBUTTONDOWN, WM_LBUTTONUP, WM_LBUTTONDBLCLK, WM_LBUTTONUP],
        KeySelect => &[NIN_SELECT | NINF_KEY],
        KeyMenu => &[WM_CONTEXTMENU],
        HoverIn if version == 4 => &[NIN_POPUPOPEN],
        HoverOut if version == 4 => &[NIN_POPUPCLOSE],
        _ => &[],
    };
    events
        .iter()
        .map(|&e| {
            if version == 4 {
                (x as u16 as usize | ((y as u16 as usize) << 16), ((uid << 16) | e) as isize)
            } else {
                (uid as usize, e as isize)
            }
        })
        .collect()
}

/// Tâm của ô icon tính theo toạ độ màn hình.
pub fn click_point(at: Rect) -> (i16, i16) {
    let cx = at.x.saturating_add(at.w / 2).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
    let cy = at.y.saturating_add(at.h / 2).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
    (cx, cy)
}

/// Cấp quyền lên trước ngay trước khi gửi tin bấm cho icon thật, để menu của app đóng đúng khi bấm ra ngoài.
pub fn send_live_click(
    hwnd_raw: isize,
    callback: u32,
    version: u32,
    uid: u32,
    click: TrayClick,
    at: Rect,
) -> bool {
    if callback < WM_USER || hwnd_raw == 0 {
        return false;
    }
    let hwnd = HWND(hwnd_raw as _);
    // SAFETY: Kiểm tra HWND còn hợp lệ, lấy PID sở hữu, cấp quyền lên trước rồi gửi mã callback nguyên vẹn.
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            return false;
        }
        let mut owner = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut owner));
        if owner == 0 {
            return false;
        }
        let (x, y) = click_point(at);
        let messages = click_messages(version, click, uid, x, y);
        if messages.is_empty() {
            return false;
        }
        if !matches!(click, TrayClick::HoverIn | TrayClick::HoverOut) {
            let _ = AllowSetForegroundWindow(owner);
        }
        messages
            .into_iter()
            .all(|(a, b)| PostMessageW(Some(hwnd), callback, WPARAM(a), LPARAM(b)).is_ok())
    }
}

/// Chỉ kích hoạt app fallback khi người dùng bấm chọn thật, bỏ qua sự kiện rê chuột.
pub fn should_open_fallback(click: TrayClick) -> bool {
    matches!(
        click,
        TrayClick::Left
            | TrayClick::Double
            | TrayClick::Right
            | TrayClick::KeySelect
            | TrayClick::KeyMenu
    )
}

struct FindWin {
    pid: u32,
    found: Option<HWND>,
}

unsafe extern "system" fn enum_pid_window(h: HWND, l: LPARAM) -> BOOL {
    // SAFETY: Con trỏ tới `FindWin` nằm trên ngăn xếp trong suốt lời gọi đồng bộ `EnumWindows`.
    let ctx = unsafe { &mut *(l.0 as *mut FindWin) };
    let mut wpid = 0u32;
    // SAFETY: Chỉ đọc PID, trạng thái hiện và chủ sở hữu của cửa sổ do Windows truyền vào.
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut wpid));
        if wpid == ctx.pid
            && IsWindowVisible(h).as_bool()
            && GetWindow(h, GW_OWNER).unwrap_or_default().0.is_null()
        {
            ctx.found = Some(h);
            return BOOL(0);
        }
    }
    BOOL(1)
}

/// Đưa cửa sổ đang mở của app chạy quyền quản trị lên trước; trả `false` nếu cần mở lại file chạy.
pub fn focus_pid_window(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let mut ctx = FindWin { pid, found: None };
    // SAFETY: Truyền con trỏ hợp lệ tới `ctx` sống hết thời gian `EnumWindows`.
    unsafe {
        let _ = AllowSetForegroundWindow(pid);
        let _ = EnumWindows(Some(enum_pid_window), LPARAM(std::ptr::from_mut(&mut ctx) as isize));
        if let Some(h) = ctx.found {
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            }
            let _ = SetForegroundWindow(h);
            return true;
        }
    }
    false
}

/// Mở app theo đường dẫn file chạy đã lưu trong registry (chạy trên luồng khay để không chặn giao diện).
pub fn launch_fallback_path(path: &str) {
    if path.is_empty() {
        return;
    }
    let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
    // SAFETY: Chuỗi đường dẫn UTF-16 kết thúc NUL sống suốt lời gọi `ShellExecuteW`.
    unsafe {
        let _ = ShellExecuteW(None, w!("open"), PCWSTR(wide.as_ptr()), None, None, SW_SHOWNORMAL);
    }
}
