//! Chương trình kiểm tra khay hệ thống trên desktop cô lập (`--check`, mặc định).
//! Chế độ `--live <giây>` chỉ dùng khi Claude kiểm tra trên desktop thật sau khi báo chủ dự án.

use std::env;
use std::io::Write;
use std::process::ExitCode;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use pilune_core::data::{Rect, TrayClick, TrayIcon};
use pilune_core::msg::Event;
use pilune_platform::tray::{ARROW, Tray, default_pins};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS, DESKTOP_CREATEMENU, DESKTOP_CREATEWINDOW,
    DESKTOP_ENUMERATE, DESKTOP_READOBJECTS, DESKTOP_WRITEOBJECTS, GetThreadDesktop,
    GetUserObjectInformationW, UOI_NAME,
};
use windows::Win32::System::Threading::{
    CreateProcessW, GetCurrentThreadId, GetExitCodeProcess, PROCESS_CREATION_FLAGS,
    PROCESS_INFORMATION, STARTUPINFOW, TerminateProcess, WaitForSingleObject,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::Shell::{
    NIF_GUID, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION,
    NIN_SELECT, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, GetMessageW,
    GetPropW, GetWindowThreadProcessId, HWND_TOP, IDI_APPLICATION, IDI_INFORMATION, ISMEX_NOSEND,
    InSendMessageEx, IsWindow, LoadIconW, MSG, PM_REMOVE, PeekMessageW, PostMessageW,
    PostQuitMessage, RegisterClassW, RegisterWindowMessageW, RemovePropW, SMTO_ABORTIFHUNG,
    SMTO_BLOCK, SMTO_ERRORONEXIT, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SendMessageTimeoutW,
    SetPropW, SetWindowPos, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_COMMAND, WM_COPYDATA,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WM_USER, WNDCLASSW, WNDPROC, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{GUID, PCWSTR, PWSTR, w};

const CLASS: PCWSTR = w!("Shell_TrayWnd");
const CTRL_CLASS: PCWSTR = w!("Pilune.Khay.Ctrl");
const DIRECT: u32 = WM_USER + 17;
const POSTED: u32 = WM_APP + 101;
const CALLBACK: u32 = WM_APP + 9;
const GUID_HIDDEN_TEST: u128 = 0x11223344_5566_7788_99aa_bbccddeeff00;
const GUID_NETWORK_FILTER: u128 = 0x7820ae74_23e3_4229_82c1_e41cb67d5b9c;

const CMD_COUNT: u32 = WM_APP + 1;
const CMD_EVENTS: u32 = WM_APP + 2;
const CMD_PLACE: u32 = WM_APP + 3;
const CMD_CLICK: u32 = WM_APP + 4;
const CMD_CHECK_TIP_PIC: u32 = WM_APP + 5;
const CMD_REUSED_PIC: u32 = WM_APP + 6;

static LOG: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static FORWARDED: Mutex<Vec<(u32, usize, isize, bool)>> = Mutex::new(Vec::new());
static NAMED: AtomicU32 = AtomicU32::new(0);
static MODE: AtomicU32 = AtomicU32::new(0);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn use_physical_pixels() {
    // SAFETY: Chỉ đặt chế độ DPI cho luồng thử hiện tại.
    unsafe {
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

fn pid_of(h: HWND) -> u32 {
    let mut id = 0u32;
    // SAFETY: Đọc PID của cửa sổ vào biến cục bộ.
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut id));
    }
    id
}

fn first_tray() -> Option<HWND> {
    // SAFETY: Tên lớp tĩnh, tìm trên desktop của luồng hiện tại.
    unsafe { FindWindowW(CLASS, None).ok() }
}

fn send_sync(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> isize {
    let mut out = 0usize;
    // SAFETY: Tham số hợp lệ suốt lời gọi đồng bộ với giới hạn chờ 2 giây.
    unsafe {
        if SendMessageTimeoutW(
            h,
            m,
            w,
            l,
            SMTO_BLOCK | SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT,
            2_000,
            Some(&mut out),
        )
        .0 == 0
        {
            0
        } else {
            out as isize
        }
    }
}

fn isolated(name: &str) -> bool {
    let mut buf = [0u16; 128];
    // SAFETY: Đọc tên desktop của luồng hiện tại vào bộ đệm cố định.
    unsafe {
        let Ok(d) = GetThreadDesktop(GetCurrentThreadId()) else {
            return false;
        };
        name.starts_with("PiluneCheck")
            && GetUserObjectInformationW(HANDLE(d.0), UOI_NAME, Some(buf.as_mut_ptr().cast()), 256, None)
                .is_ok()
            && buf
                .iter()
                .position(|&v| v == 0)
                .is_some_and(|end| buf[..end].iter().copied().eq(name.encode_utf16()))
    }
}

fn create_window(class: PCWSTR, proc: WNDPROC, style: WINDOW_EX_STYLE) -> Option<HWND> {
    // SAFETY: Tên lớp tĩnh, callback sống suốt tiến trình thử.
    unsafe {
        let instance = HINSTANCE(GetModuleHandleW(None).ok()?.0);
        let wc = WNDCLASSW { lpfnWndProc: proc, lpszClassName: class, hInstance: instance, ..Default::default() };
        let _ = RegisterClassW(&wc);
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | style,
            class,
            None,
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
        .ok()
    }
}

fn pump(h: HWND) -> Option<()> {
    // SAFETY: Chạy vòng lặp tin của cửa sổ thuộc luồng này và huỷ cửa sổ khi xong.
    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            DispatchMessageW(&msg);
        }
        if IsWindow(Some(h)).as_bool() {
            DestroyWindow(h).ok()?;
        }
        Some(())
    }
}

struct Child(HANDLE, u32);

impl Child {
    fn start(name: &str, role: &str) -> Option<Self> {
        use std::os::windows::ffi::OsStrExt;
        let exe: Vec<u16> = env::current_exe().ok()?.as_os_str().encode_wide().chain([0]).collect();
        let mut cmd = wide(&format!("khay {role} {name}"));
        let mut desktop = wide(name);
        let si = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            lpDesktop: PWSTR(desktop.as_mut_ptr()),
            ..Default::default()
        };
        let mut pi = PROCESS_INFORMATION::default();
        // SAFETY: Chuỗi UTF-16 có NUL sống suốt lời gọi, tạo tiến trình con trên desktop cô lập.
        unsafe {
            CreateProcessW(
                PCWSTR(exe.as_ptr()),
                Some(PWSTR(cmd.as_mut_ptr())),
                None,
                None,
                false,
                PROCESS_CREATION_FLAGS(0),
                None,
                None,
                &si,
                &mut pi,
            )
            .ok()?;
            let _ = CloseHandle(pi.hThread);
        }
        Some(Self(pi.hProcess, pi.dwProcessId))
    }

    fn wait(&self, ms: u32) -> Option<u32> {
        let mut code = 0u32;
        // SAFETY: Handle tiến trình con thuộc sở hữu của `Child`.
        unsafe {
            if WaitForSingleObject(self.0, ms) != WAIT_OBJECT_0 {
                return None;
            }
            GetExitCodeProcess(self.0, &mut code).ok()?;
        }
        Some(code)
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        // SAFETY: Chỉ kết thúc tiến trình thử do chính lần kiểm tra này tạo.
        unsafe {
            if self.wait(0).is_none() {
                let _ = TerminateProcess(self.0, 1);
                let _ = self.wait(2_000);
            }
            let _ = CloseHandle(self.0);
        }
    }
}

fn check() -> bool {
    let name = format!(
        "PiluneCheck{}x{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let buf = wide(&name);
    // SAFETY: Tạo desktop cô lập chỉ phục vụ tự kiểm tra, không gọi `SwitchDesktop`.
    let Ok(d) = (unsafe {
        CreateDesktopW(
            PCWSTR(buf.as_ptr()),
            None,
            None,
            DESKTOP_CONTROL_FLAGS(0),
            DESKTOP_CREATEWINDOW.0
                | DESKTOP_READOBJECTS.0
                | DESKTOP_WRITEOBJECTS.0
                | DESKTOP_ENUMERATE.0
                | DESKTOP_CREATEMENU.0,
            None,
        )
    }) else {
        return false;
    };
    let ok = Child::start(&name, "--probe").is_some_and(|c| c.wait(20_000) == Some(0));
    // SAFETY: Tiến trình con đã thoát, đóng handle desktop cô lập.
    unsafe {
        let _ = CloseDesktop(d);
    }
    ok
}

// ---- Tiến trình `--host`: chạy `pilune_platform::tray::Tray` thật trên desktop cô lập ----

struct HostCtrl {
    tray: Tray,
    latest: Arc<Mutex<Vec<TrayIcon>>>,
    events: Arc<AtomicUsize>,
    first_pic: Mutex<Option<pilune_core::data::Pic>>,
}

static CTRL: Mutex<Option<HostCtrl>> = Mutex::new(None);

unsafe extern "system" fn ctrl_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        CMD_COUNT => {
            let n = CTRL
                .lock()
                .ok()
                .and_then(|g| g.as_ref().and_then(|c| c.latest.lock().ok().map(|v| v.len())))
                .unwrap_or(0);
            LRESULT(n as isize)
        }
        CMD_EVENTS => {
            let n = CTRL
                .lock()
                .ok()
                .and_then(|g| g.as_ref().map(|c| c.events.load(Ordering::SeqCst)))
                .unwrap_or(0);
            LRESULT(n as isize)
        }
        CMD_PLACE => {
            let ok = CTRL
                .lock()
                .ok()
                .and_then(|g| {
                    let c = g.as_ref()?;
                    let list = c.latest.lock().ok()?;
                    let visible = list.iter().find(|i| i.key.ends_with(":42"))?;
                    c.tray.place(vec![
                        (visible.id, Rect { x: 1800, y: 10, w: 28, h: 34 }),
                        (ARROW, Rect { x: 1760, y: 10, w: 28, h: 34 }),
                    ]);
                    Some(1)
                })
                .unwrap_or(0);
            LRESULT(ok)
        }
        CMD_CLICK => {
            let click = match w.0 {
                0 => TrayClick::Left,
                1 => TrayClick::Right,
                2 => TrayClick::Middle,
                _ => return LRESULT(0),
            };
            let ok = CTRL
                .lock()
                .ok()
                .and_then(|g| {
                    let c = g.as_ref()?;
                    let list = c.latest.lock().ok()?;
                    let item = list.iter().find(|i| i.key.ends_with(":42"))?;
                    c.tray.click(item.id, click, Rect { x: 1800, y: 10, w: 28, h: 34 });
                    Some(1)
                })
                .unwrap_or(0);
            LRESULT(ok)
        }
        CMD_CHECK_TIP_PIC => {
            // w.0 == 1 kiểm tra tip "A" và lưu Pic đầu tiên; w.0 == 2 kiểm tra tip "B" và Pic đổi khác.
            let ok = CTRL
                .lock()
                .ok()
                .and_then(|g| {
                    let c = g.as_ref()?;
                    let list = c.latest.lock().ok()?;
                    let item = list.iter().find(|i| i.key.ends_with(":42"))?;
                    let pic = item.icon.as_ref()?;
                    if pic.0.w < 20 || pic.0.w != pic.0.h || pic.0.px.len() != (pic.0.w * pic.0.h * 4) as usize {
                        return Some(0);
                    }
                    if w.0 == 1 {
                        if item.tip != "A" {
                            return Some(0);
                        }
                        *c.first_pic.lock().ok()? = Some(pic.clone());
                        Some(1)
                    } else if w.0 == 2 {
                        let prev = c.first_pic.lock().ok()?.clone()?;
                        if item.tip == "B" && *pic != prev {
                            *c.first_pic.lock().ok()? = Some(pic.clone());
                            Some(1)
                        } else {
                            Some(0)
                        }
                    } else {
                        Some(0)
                    }
                })
                .unwrap_or(0);
            LRESULT(ok)
        }
        CMD_REUSED_PIC => {
            let ok = CTRL
                .lock()
                .ok()
                .and_then(|g| {
                    let c = g.as_ref()?;
                    let list = c.latest.lock().ok()?;
                    let item = list.iter().find(|i| i.key.ends_with(":42"))?;
                    let pic = item.icon.as_ref()?;
                    let prev = c.first_pic.lock().ok()?.clone()?;
                    Some(isize::from(*pic == prev))
                })
                .unwrap_or(0);
            LRESULT(ok)
        }
        WM_CLOSE => {
            // SAFETY: Thoát vòng lặp điều khiển host thử.
            unsafe {
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => {
            // SAFETY: Chuyển tiếp tin mặc định của cửa sổ điều khiển.
            unsafe { DefWindowProcW(h, m, w, l) }
        }
    }
}

fn run_host_child(fake_pid: u32) -> bool {
    use_physical_pixels();
    let latest = Arc::new(Mutex::new(Vec::new()));
    let events = Arc::new(AtomicUsize::new(0));
    let l_clone = latest.clone();
    let e_clone = events.clone();
    let emit = Arc::new(move |ev: Event| {
        if let Event::Tray(list) = ev {
            if let Ok(mut guard) = l_clone.lock() {
                *guard = list;
            }
            e_clone.fetch_add(1, Ordering::SeqCst);
        }
    });
    let Ok(tray) = Tray::start_for_test(emit, fake_pid) else {
        return false;
    };
    if let Ok(mut guard) = CTRL.lock() {
        *guard = Some(HostCtrl { tray, latest, events, first_pic: Mutex::new(None) });
    }
    let Some(h) = create_window(CTRL_CLASS, Some(ctrl_proc), WINDOW_EX_STYLE(0)) else {
        return false;
    };
    let ok = pump(h).is_some();
    if let Ok(mut guard) = CTRL.lock() {
        *guard = None;
    }
    ok
}

// ---- Tiến trình `--probe`: tạo Explorer giả, chạy đủ 5/5 ca trên desktop cô lập ----

fn decode_fake_op(l: LPARAM) -> Option<u32> {
    // SAFETY: Windows giữ `COPYDATASTRUCT` và vùng đệm hợp lệ trong callback `WM_COPYDATA`.
    unsafe {
        let c = (l.0 as *const COPYDATASTRUCT).as_ref()?;
        if c.dwData != 1 || c.lpData.is_null() || c.cbData < 16 {
            return None;
        }
        let b = std::slice::from_raw_parts(c.lpData.cast::<u8>(), (c.cbData as usize).min(1024));
        if u32::from_le_bytes(b[0..4].try_into().ok()?) != 0x3475_3423 {
            return None;
        }
        let op = u32::from_le_bytes(b[4..8].try_into().ok()?);
        let tip0 = b.get(32..34).map(|s| u16::from_le_bytes([s[0], s[1]])).unwrap_or(0);
        Some(match op {
            0 if tip0 == u16::from(b'A') => 1,
            1 if tip0 == u16::from(b'B') => 2,
            4 => 3,
            2 => 4,
            _ => 0,
        })
    }
}

unsafe extern "system" fn fake_explorer(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if matches!(m, DIRECT | WM_COMMAND | POSTED) || (m != 0 && m == NAMED.load(Ordering::Relaxed)) {
        // SAFETY: Tham số dự phòng bắt buộc NULL.
        let posted = unsafe { InSendMessageEx(None) == ISMEX_NOSEND };
        if let Ok(mut evs) = FORWARDED.lock() {
            evs.push((m, w.0, l.0, posted));
        }
        return LRESULT(if m == DIRECT { 71 } else { 83 });
    }
    if m == WM_COPYDATA {
        // SAFETY: Kiểm tra gói lạ 3 byte giữ nguyên khi chuyển tiếp.
        unsafe {
            if let Some(c) = (l.0 as *const COPYDATASTRUCT).as_ref()
                && c.dwData == 77
                && c.cbData == 3
                && !c.lpData.is_null()
                && std::slice::from_raw_parts(c.lpData.cast::<u8>(), 3) == [9, 4, 7]
            {
                return LRESULT(37);
            }
        }
        if let Some(step) = decode_fake_op(l)
            && let Ok(mut log) = LOG.lock()
        {
            log.push(step);
        }
        match MODE.load(Ordering::SeqCst) {
            1 => return LRESULT(0),
            2 => thread::sleep(Duration::from_millis(1_700)),
            _ => {}
        }
        return LRESULT(1);
    }
    if m == WM_CLOSE {
        // SAFETY: Thoát vòng lặp của Explorer giả.
        unsafe {
            PostQuitMessage(0);
        }
        return LRESULT(0);
    }
    // SAFETY: Chuyển tiếp tin mặc định.
    unsafe { DefWindowProcW(h, m, w, l) }
}

unsafe extern "system" fn receiver(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: Chuyển tiếp tin của cửa sổ nhận callback.
    unsafe { DefWindowProcW(h, m, w, l) }
}

fn received(h: HWND, expected: &[(usize, isize)]) -> bool {
    let deadline = Instant::now() + Duration::from_millis(500);
    let mut got = Vec::new();
    // SAFETY: Đọc hàng đợi tin của cửa sổ nhận callback thuộc luồng này.
    unsafe {
        let mut msg = MSG::default();
        while got.len() < expected.len() && Instant::now() < deadline {
            if PeekMessageW(&mut msg, Some(h), CALLBACK, CALLBACK, PM_REMOVE).as_bool() {
                got.push((msg.wParam.0, msg.lParam.0));
            } else {
                thread::sleep(Duration::from_millis(5));
            }
        }
        if PeekMessageW(&mut msg, Some(h), CALLBACK, CALLBACK, PM_REMOVE).as_bool() {
            return false;
        }
    }
    got == expected
}

fn wait_until(ms: u64, mut cond: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(ms) {
        if cond() {
            return true;
        }
        thread::sleep(Duration::from_millis(10));
    }
    cond()
}

fn check_proxy(shell: HWND, host: HWND, recv_win: HWND) -> Option<()> {
    // SAFETY: Cả ba cửa sổ đều nằm trên desktop cô lập, chỉ gửi đích danh.
    unsafe {
        let prop = w!("TaskbandHWND");
        let initial = GetPropW(host, prop) == HANDLE(shell.0);
        SetPropW(shell, prop, Some(HANDLE(recv_win.0))).ok()?;
        let created = RegisterWindowMessageW(w!("TaskbarCreated"));
        let named = RegisterWindowMessageW(w!("Pilune.Khay.Probe"));
        if created == 0 || named == 0 {
            return None;
        }
        NAMED.store(named, Ordering::Relaxed);
        send_sync(host, created, WPARAM(0), LPARAM(0));
        let refreshed = GetPropW(host, prop) == HANDLE(recv_win.0);
        RemovePropW(shell, prop).ok()?;
        send_sync(host, created, WPARAM(0), LPARAM(0));
        if !GetPropW(host, prop).is_invalid() {
            return None;
        }
        SetPropW(shell, prop, Some(HANDLE(shell.0))).ok()?;
        if !wait_until(3_000, || GetPropW(host, prop) == HANDLE(shell.0)) {
            return None;
        }
        send_sync(host, named, WPARAM(1), LPARAM(2));
        let a = send_sync(host, DIRECT, WPARAM(7), LPARAM(-11));
        let b = send_sync(host, WM_COMMAND, WPARAM(9), LPARAM(13));
        PostMessageW(Some(host), POSTED, WPARAM(17), LPARAM(19)).ok()?;
        if !wait_until(1_000, || FORWARDED.lock().is_ok_and(|v| v.len() >= 3)) {
            return None;
        }
        let events = FORWARDED.lock().ok()?;
        let exact = events.as_slice()
            == [(DIRECT, 7, -11, false), (WM_COMMAND, 9, 13, false), (POSTED, 17, 19, true)];
        let passed = [initial, refreshed, a == 71, b == 83, exact].into_iter().filter(|&ok| ok).count();
        let _ = writeln!(std::io::stdout(), "{passed}/5");
        (passed == 5).then_some(())
    }
}

fn probe(name: &str) -> Option<()> {
    use_physical_pixels();
    if first_tray().is_some() {
        return None;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = thread::spawn(move || {
        if let Some(h) = create_window(CLASS, Some(fake_explorer), WS_EX_TOPMOST) {
            let _ = tx.send(h.0 as usize);
            let _ = pump(h);
        }
    });
    let shell = HWND(rx.recv_timeout(Duration::from_secs(2)).ok()? as _);
    if first_tray() != Some(shell) {
        return None;
    }
    // SAFETY: Đặt thuộc tính `TaskbandHWND` giả trên cửa sổ Explorer giả trong desktop cô lập.
    unsafe {
        SetPropW(shell, w!("TaskbandHWND"), Some(HANDLE(shell.0))).ok()?;
    }

    let child = Child::start(name, &format!("--host {}", std::process::id()))?;
    let mut ctrl = HWND::default();
    let mut host = HWND::default();
    if !wait_until(4_000, || {
        let Some(h) = first_tray() else { return false };
        // SAFETY: Tìm cửa sổ điều khiển của tiến trình `--host` trên desktop cô lập.
        let Ok(c) = (unsafe { FindWindowW(CTRL_CLASS, None) }) else { return false };
        if pid_of(h) == child.1 && pid_of(c) == child.1 {
            host = h;
            ctrl = c;
            true
        } else {
            false
        }
    }) {
        return None;
    }

    let recv_win = create_window(w!("Pilune.Khay.Recv"), Some(receiver), WINDOW_EX_STYLE(0))?;
    check_proxy(shell, host, recv_win)?;

    // Kiểm tra khôi phục thứ tự khi Explorer giả vượt lên trước.
    // SAFETY: Chỉ đổi thứ tự z trên desktop cô lập, không kích hoạt cửa sổ.
    unsafe {
        SetWindowPos(shell, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE).ok()?;
    }
    if first_tray() != Some(shell) {
        return None;
    }
    let jump = Instant::now();
    if !wait_until(1_500, || first_tray() == Some(host)) {
        return None;
    }
    let _ = writeln!(std::io::stdout(), "Trở lại trước sau {} ms", jump.elapsed().as_millis());

    let notify = |op, n: &NOTIFYICONDATAW| {
        // SAFETY: Gọi `Shell_NotifyIconW` trên desktop cô lập tới host thử và Explorer giả.
        unsafe { Shell_NotifyIconW(op, n).as_bool() }
    };

    // Ca 1: thêm 2 icon thật + 1 icon mạng Windows (bị lọc) dồn liên tiếp -> gộp 30 ms thành 1 lần phát.
    // SAFETY: Icon hệ thống dùng chung, không huỷ.
    let app_icon = unsafe { LoadIconW(None, IDI_APPLICATION).ok()? };
    // SAFETY: Icon hệ thống dùng chung, không huỷ.
    let info_icon = unsafe { LoadIconW(None, IDI_INFORMATION).ok()? };

    let mut n1 = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: recv_win,
        uID: 42,
        uFlags: NIF_MESSAGE | NIF_TIP | NIF_ICON,
        uCallbackMessage: CALLBACK,
        hIcon: app_icon,
        ..Default::default()
    };
    n1.szTip[0] = u16::from(b'A');

    let n_hidden = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: recv_win,
        uID: 43,
        uFlags: NIF_MESSAGE | NIF_TIP | NIF_ICON | NIF_GUID,
        uCallbackMessage: CALLBACK,
        hIcon: app_icon,
        guidItem: GUID::from_u128(GUID_HIDDEN_TEST),
        ..Default::default()
    };
    let n_net = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: recv_win,
        uID: 44,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_GUID,
        uCallbackMessage: CALLBACK,
        hIcon: app_icon,
        guidItem: GUID::from_u128(GUID_NETWORK_FILTER),
        ..Default::default()
    };

    if !notify(NIM_ADD, &n1) || !notify(NIM_ADD, &n_hidden) || !notify(NIM_ADD, &n_net) {
        return None;
    }
    if !wait_until(500, || send_sync(ctrl, CMD_COUNT, WPARAM(0), LPARAM(0)) == 2) {
        return None;
    }
    let ev_after_burst = send_sync(ctrl, CMD_EVENTS, WPARAM(0), LPARAM(0));
    if ev_after_burst != 1 || send_sync(ctrl, CMD_CHECK_TIP_PIC, WPARAM(1), LPARAM(0)) != 1 {
        return None;
    }
    let _ = writeln!(std::io::stdout(), "1 đạt");

    // Ca 2: chuyển gói lạ, Shell_NotifyIconGetRect (ô đã place và ô mũi tên), bấm v0/v4, tái dùng Pic, xoá.
    let mut raw_bytes = [9u8, 4, 7];
    let copy = COPYDATASTRUCT { dwData: 77, cbData: 3, lpData: raw_bytes.as_mut_ptr().cast() };
    if send_sync(host, WM_COPYDATA, WPARAM(0), LPARAM(std::ptr::from_ref(&copy) as isize)) != 37 {
        return None;
    }
    if send_sync(ctrl, CMD_PLACE, WPARAM(0), LPARAM(0)) != 1 {
        return None;
    }
    // Kiểm tra Shell_NotifyIconGetRect thật từ Windows.
    let id_vis = NOTIFYICONIDENTIFIER {
        cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: recv_win,
        uID: 42,
        guidItem: GUID::zeroed(),
    };
    // SAFETY: Truyền `NOTIFYICONIDENTIFIER` đúng kích thước trên desktop cô lập.
    let rc_vis = unsafe { Shell_NotifyIconGetRect(&id_vis).ok()? };
    if (rc_vis.left, rc_vis.top, rc_vis.right, rc_vis.bottom) != (1800, 10, 1828, 44) {
        return None;
    }
    let id_hid = NOTIFYICONIDENTIFIER {
        cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: HWND::default(),
        uID: 0,
        guidItem: GUID::from_u128(GUID_HIDDEN_TEST),
    };
    // SAFETY: Truyền `NOTIFYICONIDENTIFIER` đúng kích thước trên desktop cô lập.
    let rc_hid = unsafe { Shell_NotifyIconGetRect(&id_hid).ok()? };
    if (rc_hid.left, rc_hid.top, rc_hid.right, rc_hid.bottom) != (1760, 10, 1788, 44) {
        return None;
    }

    if send_sync(ctrl, CMD_CLICK, WPARAM(0), LPARAM(0)) != 1
        || !received(recv_win, &[(42, WM_LBUTTONDOWN as isize), (42, WM_LBUTTONUP as isize)])
    {
        return None;
    }
    if send_sync(ctrl, CMD_CLICK, WPARAM(1), LPARAM(0)) != 1
        || !received(recv_win, &[(42, WM_RBUTTONDOWN as isize), (42, WM_RBUTTONUP as isize)])
    {
        return None;
    }

    // Đổi tip thành "B" và đổi icon sang IDI_INFORMATION.
    n1.szTip[0] = u16::from(b'B');
    n1.uFlags = NIF_TIP | NIF_ICON;
    n1.hIcon = info_icon;
    if !notify(NIM_MODIFY, &n1) {
        return None;
    }
    if !wait_until(500, || send_sync(ctrl, CMD_CHECK_TIP_PIC, WPARAM(2), LPARAM(0)) == 1) {
        return None;
    }
    let ev_before_dup = send_sync(ctrl, CMD_EVENTS, WPARAM(0), LPARAM(0));
    // Gửi lại y nguyên cùng icon và tip -> dùng lại Pic cũ, không phát thêm Event::Tray.
    if !notify(NIM_MODIFY, &n1) {
        return None;
    }
    thread::sleep(Duration::from_millis(80));
    if send_sync(ctrl, CMD_EVENTS, WPARAM(0), LPARAM(0)) != ev_before_dup
        || send_sync(ctrl, CMD_REUSED_PIC, WPARAM(0), LPARAM(0)) != 1
    {
        return None;
    }

    // Đặt phiên bản 4 rồi bấm trái và giữa -> kiểm tra toạ độ tâm (1814, 27).
    n1.Anonymous.uVersion = 4;
    if !notify(NIM_SETVERSION, &n1) {
        return None;
    }
    let packed_pt = (1814usize) | (27usize << 16);
    if send_sync(ctrl, CMD_CLICK, WPARAM(0), LPARAM(0)) != 1
        || !received(
            recv_win,
            &[
                (packed_pt, (42 << 16) | WM_LBUTTONDOWN as isize),
                (packed_pt, (42 << 16) | WM_LBUTTONUP as isize),
                (packed_pt, (42 << 16) | NIN_SELECT as isize),
            ],
        )
    {
        return None;
    }
    if send_sync(ctrl, CMD_CLICK, WPARAM(2), LPARAM(0)) != 1
        || !received(
            recv_win,
            &[
                (packed_pt, (42 << 16) | WM_MBUTTONDOWN as isize),
                (packed_pt, (42 << 16) | WM_MBUTTONUP as isize),
            ],
        )
    {
        return None;
    }

    if !notify(NIM_DELETE, &n1) || !notify(NIM_DELETE, &n_hidden) || !notify(NIM_DELETE, &n_net) {
        return None;
    }
    if !wait_until(500, || send_sync(ctrl, CMD_COUNT, WPARAM(0), LPARAM(0)) == 0) {
        return None;
    }
    let _ = writeln!(std::io::stdout(), "2 đạt");

    // Ca 3: Explorer giả trả 0 -> Shell_NotifyIconW báo thất bại.
    let log_before = LOG.lock().ok()?.len();
    MODE.store(1, Ordering::SeqCst);
    if notify(NIM_ADD, &n1) || LOG.lock().ok()?.len() != log_before + 1 {
        return None;
    }
    let _ = writeln!(std::io::stdout(), "3 đạt");

    // Ca 4: Explorer giả treo 1.700 ms -> host hết giờ sau ~1.000 ms rồi vẫn hoạt động tiếp.
    MODE.store(2, Ordering::SeqCst);
    let t0 = Instant::now();
    let res = notify(NIM_ADD, &n1);
    let ms = t0.elapsed().as_millis();
    let _ = writeln!(std::io::stdout(), "ms {ms}");
    if res || !(900..1_500).contains(&ms) {
        return None;
    }
    thread::sleep(Duration::from_millis(850));
    MODE.store(0, Ordering::SeqCst);
    if !notify(NIM_DELETE, &n1) {
        return None;
    }
    let _ = writeln!(std::io::stdout(), "4 đạt");

    // Ca 5: tắt cưỡng bức tiến trình host -> Explorer giả trở lại đứng đầu và nhận tin bình thường.
    let log_before_kill = LOG.lock().ok()?.len();
    // SAFETY: Chỉ tắt tiến trình host thử do chính `probe` vừa tạo.
    unsafe {
        TerminateProcess(child.0, 17).ok()?;
    }
    if child.wait(2_000) != Some(17) {
        return None;
    }
    drop(child);
    if first_tray() != Some(shell)
        || !notify(NIM_ADD, &n1)
        || LOG.lock().ok()?.len() != log_before_kill + 1
    {
        return None;
    }

    // SAFETY: Đóng các cửa sổ thử trên đúng luồng sở hữu.
    unsafe {
        DestroyWindow(recv_win).ok()?;
        PostMessageW(Some(shell), WM_CLOSE, WPARAM(0), LPARAM(0)).ok()?;
    }
    worker.join().ok()?;
    let _ = writeln!(std::io::stdout(), "5 đạt");
    Some(())
}

/// Chạy thật trên desktop hiện tại (chỉ in số lượng, không in tên app hay tooltip).
fn run_live(seconds: u64) -> bool {
    let pins = default_pins();
    let _ = writeln!(std::io::stdout(), "Ghim mặc định: {} mục", pins.len());
    let start = Instant::now();
    let emit = Arc::new(move |ev: Event| {
        if let Event::Tray(list) = ev {
            let with_pic = list.iter().filter(|i| i.icon.is_some()).count();
            let _ = writeln!(
                std::io::stdout(),
                "ms {}: {} icon ({} có ảnh)",
                start.elapsed().as_millis(),
                list.len(),
                with_pic
            );
        }
    });
    let Ok(tray) = Tray::start(emit) else {
        let _ = writeln!(std::io::stderr(), "Không khởi động được khay");
        return false;
    };
    thread::sleep(Duration::from_secs(seconds.clamp(1, 300)));
    drop(tray);
    true
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let ok = match args.as_slice() {
        [] => check(),
        [a] if a == "--check" => check(),
        [a, n] if a == "--probe" && isolated(n) => probe(n).is_some(),
        [a, id, n] if a == "--host" && isolated(n) => {
            id.parse::<u32>().ok().is_some_and(run_host_child)
        }
        [a, s] if a == "--live" => s.parse::<u64>().ok().is_some_and(run_live),
        _ => false,
    };
    if ok {
        ExitCode::SUCCESS
    } else {
        let _ = writeln!(std::io::stderr(), "Không đạt");
        ExitCode::FAILURE
    }
}
