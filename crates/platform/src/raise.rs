use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use pilune_core::data::WindowId;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_MOUSE, SendInput};
use windows::Win32::UI::WindowsAndMessaging::*;

const RECENT: Duration = Duration::from_millis(1_500);
const PATIENCE: Duration = Duration::from_millis(1_500);
const ASK_MS: u32 = 40;
const STEP: Duration = Duration::from_millis(8);
const REFUSED: Duration = Duration::from_millis(600);

struct Wish {
    window: WindowId,
    show: bool,
    since: Instant,
    sent: Option<Instant>,
}

#[derive(Default)]
struct Queue {
    pending: Vec<Wish>,
    running: bool,
}

type Shared = Arc<(Mutex<Queue>, Condvar)>;

pub fn ask(window: WindowId, show: bool) {
    static WISHES: OnceLock<Shared> = OnceLock::new();
    let shared = WISHES.get_or_init(Shared::default);
    let mut queue = shared.0.lock().unwrap_or_else(|e| e.into_inner());
    put(&mut queue.pending, window, show);
    if queue.running {
        shared.1.notify_one();
    } else {
        let own = shared.clone();
        queue.running = thread::Builder::new().name("raise-window".into()).spawn(move || run(&own, bring)).is_ok();
    }
}

fn put(all: &mut Vec<Wish>, window: WindowId, show: bool) {
    all.retain(|w| w.window != window);
    all.push(Wish { window, show, since: Instant::now(), sent: None });
}

fn run(shared: &Shared, bring: fn(HWND)) {
    let mut told: HashMap<WindowId, Instant> = HashMap::new();
    loop {
        let mut wish = {
            let all = shared.0.lock().unwrap_or_else(|e| e.into_inner());
            let (mut all, _) = shared.1.wait_timeout_while(all, RECENT, |q| q.pending.is_empty())
                .unwrap_or_else(|e| e.into_inner());
            if all.pending.is_empty() {
                all.running = false;
                return;
            }
            all.pending.remove(0)
        };
        told.retain(|_, at| at.elapsed() < RECENT);
        if !step(&mut wish, &mut told, bring) {
            let mut all = shared.0.lock().unwrap_or_else(|e| e.into_inner());
            if all.pending.iter().all(|w| w.window != wish.window) {
                all.pending.push(wish);
            }
        }
    }
}

fn minimize(started: bool, fallback: impl FnOnce() -> bool) -> bool {
    started || fallback()
}

fn step(wish: &mut Wish, told: &mut HashMap<WindowId, Instant>, bring: fn(HWND)) -> bool {
    let hwnd = HWND(wish.window as *mut c_void);
    unsafe {
        if hwnd.0.is_null() || !IsWindow(Some(hwnd)).as_bool() {
            return true;
        }
        if told.contains_key(&wish.window) && wish.since.elapsed() < PATIENCE && !idle(hwnd) {
            return false;
        }
        let small = IsIconic(hwnd).as_bool();
        if !wish.show {
            if !small && minimize(ShowWindowAsync(hwnd, SW_MINIMIZE).as_bool(), || {
                PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0)).is_ok()
            }) {
                told.insert(wish.window, Instant::now());
            }
            return true;
        }
        if small {
            let refused = match wish.sent {
                None => {
                    wish.sent = Some(Instant::now());
                    told.insert(wish.window, Instant::now());
                    !ShowWindowAsync(hwnd, SW_RESTORE).as_bool()
                }
                Some(at) => at.elapsed() > REFUSED,
            };
            if refused {
                SwitchToThisWindow(hwnd, true);
                return true;
            }
            thread::sleep(STEP);
            return false;
        }
        told.insert(wish.window, Instant::now());
        bring(hwnd);
    }
    true
}

fn idle(hwnd: HWND) -> bool {
    let asked = Instant::now();
    let answered = unsafe { SendMessageTimeoutW(hwnd, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, ASK_MS, None) };
    answered.0 != 0 || asked.elapsed() < Duration::from_millis(u64::from(ASK_MS) / 2)
}

fn bring(hwnd: HWND) {
    unsafe {
        let disabled = (GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_DISABLED.0) != 0;
        let popup = GetLastActivePopup(hwnd);
        let target = if disabled && !popup.0.is_null() && IsWindowVisible(popup).as_bool() { popup } else { hwnd };
        if GetForegroundWindow() == target {
            return;
        }
        let nudge = INPUT { r#type: INPUT_MOUSE, ..Default::default() };
        SendInput(&[nudge], size_of::<INPUT>() as i32);
        if !SetForegroundWindow(target).as_bool() && !IsIconic(target).as_bool() {
            SwitchToThisWindow(target, true);
            crate::apps::stop_flash(target);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn minimize_fallback_only_on_refusal() {
        assert!(minimize(true, || panic!()));
        assert!(minimize(false, || true));
        assert!(!minimize(false, || false));
    }

    use super::*;
    use std::cell::Cell;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::mpsc;
    use windows::Win32::Foundation::{GENERIC_ALL, LRESULT};
    use windows::Win32::System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, HDESK, SetThreadDesktop};
    use windows::core::{PCWSTR, w};

    static RESIZED: AtomicU32 = AtomicU32::new(0);
    thread_local! { static SLOW: Cell<u64> = const { Cell::new(0) }; }

    unsafe extern "system" fn slow_proc(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
        if m == WM_SIZE {
            RESIZED.fetch_add(1, Ordering::Relaxed);
            thread::sleep(Duration::from_millis(SLOW.get()));
        }
        unsafe { DefWindowProcW(h, m, wp, l) }
    }

    #[derive(Clone, Copy)]
    struct Desk(HDESK);
    unsafe impl Send for Desk {}

    fn state(w: WindowId) -> (bool, bool) {
        let h = HWND(w as *mut c_void);
        unsafe { (IsIconic(h).as_bool(), IsZoomed(h).as_bool()) }
    }

    #[test]
    fn a_burst_of_clicks_ends_where_the_user_wants_and_stays_maximized() {
        let desk = Desk(unsafe {
            CreateDesktopW(w!("PiluneThuCuaSo"), PCWSTR::null(), None, DESKTOP_CONTROL_FLAGS(0), GENERIC_ALL.0, None).unwrap()
        });
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let desk = desk;
            SLOW.set(70);
            unsafe {
                SetThreadDesktop(desk.0).unwrap();
                let class = WNDCLASSW { lpfnWndProc: Some(slow_proc), lpszClassName: w!("Pilune.Slow"), ..Default::default() };
                RegisterClassW(&class);
                let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE | WS_MAXIMIZE;
                let h = CreateWindowExW(WINDOW_EX_STYLE(0), class.lpszClassName, w!(""), style, 0, 0, 300, 200, None, None, None, None).unwrap();
                let _ = ShowWindow(h, SW_SHOWMAXIMIZED);
                tx.send(h.0 as WindowId).unwrap();
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    DispatchMessageW(&msg);
                }
            }
        });
        let window = rx.recv_timeout(Duration::from_secs(15)).unwrap();
        assert_eq!(state(window), (false, true));

        let shared = Shared::default();
        let own = shared.clone();
        thread::spawn(move || {
            let desk = desk;
            unsafe { SetThreadDesktop(desk.0).unwrap() };
            run(&own, |_| {});
        });
        let put = |shared: &Shared, window, show| {
            put(&mut shared.0.lock().unwrap().pending, window, show);
            shared.1.notify_one();
        };
        let settle = |want: (bool, bool)| {
            let end = Instant::now() + Duration::from_secs(10);
            while state(window) != want && Instant::now() < end {
                thread::sleep(Duration::from_millis(10));
            }
            thread::sleep(Duration::from_millis(400));
            assert_eq!(state(window), want);
        };
        for clicks in [15, 16, 21] {
            RESIZED.store(0, Ordering::Relaxed);
            let from = state(window).0;
            for i in 0..clicks {
                put(&shared, window, if i % 2 == 0 { from } else { !from });
                if i == 0 {
                    let end = Instant::now() + Duration::from_secs(10);
                    while RESIZED.load(Ordering::Relaxed) == 0 {
                        assert!(Instant::now() < end, "chưa nhận WM_SIZE");
                        thread::sleep(Duration::from_millis(1));
                    }
                }
            }
            let small = if clicks % 2 == 1 { !from } else { from };
            settle((small, !small));
            assert!(RESIZED.load(Ordering::Relaxed) < clicks, "app chậm không phải làm hết từng cú bấm");
        }
        put(&shared, window, true);
        settle((false, true));
    }
}

#[test]
fn idle_thread_releases_queue() {
    let shared = Shared::default();
    shared.0.lock().unwrap().running = true;
    let own = shared.clone();
    let t = thread::spawn(move || run(&own, |_| {}));
    let end = Instant::now() + RECENT + Duration::from_secs(4);
    while !t.is_finished() {
        assert!(Instant::now() < end);
        thread::sleep(Duration::from_millis(20));
    }
    t.join().unwrap();
    assert!(!shared.0.lock().unwrap().running);
}
