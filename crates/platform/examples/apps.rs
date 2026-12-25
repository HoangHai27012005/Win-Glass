//! Chương trình thử theo dõi ứng dụng, cửa sổ, icon và toàn màn hình.
//! Chỉ in số lượng và số đo CPU; không in tên app, tiêu đề cửa sổ hay đường dẫn.

use std::env;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pilune_core::data::AppEntry;
use pilune_core::msg::Event;
use pilune_platform::apps::{Apps, taskbar_pins};
use pilune_platform::screens;
use pilune_platform::worker::Worker;
use windows::Win32::Foundation::{FILETIME, HANDLE, WAIT_FAILED};
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT,
    TranslateMessage, WM_QUIT,
};

fn process_cpu_100ns() -> Option<u64> {
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: GetCurrentProcess trả pseudo-handle hợp lệ; bốn con trỏ FILETIME ghi hợp lệ.
    unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut creation,
            &mut exit,
            &mut kernel,
            &mut user,
        )
        .ok()?;
    }
    let to_u64 = |ft: FILETIME| (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime);
    Some(to_u64(kernel) + to_u64(user))
}

fn pump_wait_until(duration: Duration, stop: Option<&AtomicBool>) {
    let deadline = Instant::now() + duration;
    let empty: [HANDLE; 0] = [];
    loop {
        let mut msg = MSG::default();
        // SAFETY: Bơm hết thông điệp đang chờ trên luồng giao diện hiện tại.
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if stop.is_some_and(|flag| flag.load(Ordering::Acquire)) {
            break;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        let wait_ms = left.as_millis().min(u128::from(u32::MAX - 1)) as u32;
        // SAFETY: Ngủ hoàn toàn không tốn CPU cho tới khi có thông điệp Windows hoặc hết thời gian.
        let rc = unsafe { MsgWaitForMultipleObjects(Some(&empty), false, wait_ms, QS_ALLINPUT) };
        if rc == WAIT_FAILED {
            break;
        }
    }
}

fn parse_seconds() -> Result<u64, ()> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.as_slice() {
        [] => Ok(10),
        [flag, val] if flag == "--seconds" => val
            .parse::<u64>()
            .ok()
            .filter(|&s| (1..=60).contains(&s))
            .ok_or(()),
        _ => Err(()),
    }
}

fn main() -> ExitCode {
    let Ok(secs) = parse_seconds() else {
        eprintln!("Dùng: apps [--seconds 1..60]");
        return ExitCode::from(1);
    };

    let worker = Worker::start();
    let pins = taskbar_pins();
    let list_screens = screens::screens().unwrap_or_default();

    let latest: Arc<Mutex<Vec<AppEntry>>> = Arc::new(Mutex::new(Vec::new()));
    let fullscreen_state: Arc<Mutex<Vec<bool>>> =
        Arc::new(Mutex::new(vec![false; list_screens.len()]));
    let event_count = Arc::new(AtomicUsize::new(0));

    let latest_tx = latest.clone();
    let fs_tx = fullscreen_state.clone();
    let ev_tx = event_count.clone();
    let apps = Apps::start(
        &worker,
        Arc::new(move |ev| match ev {
            Event::Apps(list) => {
                *latest_tx.lock().unwrap() = list;
                ev_tx.fetch_add(1, Ordering::Relaxed);
            }
            Event::Fullscreen(mon, on) => {
                let mut fs = fs_tx.lock().unwrap();
                if mon >= fs.len() {
                    fs.resize(mon + 1, false);
                }
                fs[mon] = on;
            }
            _ => {}
        }),
    );

    apps.screens(&list_screens);
    apps.pinned(&pins);

    // Đợi hàng đợi Worker nạp xong tên và icon ban đầu trước khi đo CPU 10 giây.
    let worker_done = Arc::new(AtomicBool::new(false));
    let done_tx = worker_done.clone();
    worker.run(move || {
        done_tx.store(true, Ordering::Release);
    });
    pump_wait_until(Duration::from_secs(3), Some(&worker_done));
    // Bơm nốt thông điệp WM_META_READY vừa đẩy về sau khi Worker xong.
    pump_wait_until(Duration::from_millis(100), None);

    let events_before = event_count.load(Ordering::Relaxed);
    let cpu_before = process_cpu_100ns().unwrap_or(0);
    pump_wait_until(Duration::from_secs(secs), None);
    let cpu_after = process_cpu_100ns().unwrap_or(cpu_before);
    let cpu_ms = cpu_after.saturating_sub(cpu_before) as f64 / 10_000.0;
    let events_during = event_count
        .load(Ordering::Relaxed)
        .saturating_sub(events_before);

    let snap = latest.lock().unwrap();
    let app_count = snap.len();
    let window_count: usize = snap.iter().map(|a| a.windows.len()).sum();
    let with_icon = snap.iter().filter(|a| a.icon.is_some()).count();
    let open_apps = snap.iter().filter(|a| !a.windows.is_empty()).count();
    let pinned_unopened = snap.iter().filter(|a| a.windows.is_empty()).count();
    let fs_active = fullscreen_state
        .lock()
        .unwrap()
        .iter()
        .filter(|&&on| on)
        .count();

    println!(
        "apps={app_count} open_apps={open_apps} pinned_unopened={pinned_unopened} windows={window_count} with_icon={with_icon} taskbar_pins={} screens={} fullscreen={fs_active} events={events_during} seconds={secs} cpu_ms={cpu_ms:.2}",
        pins.len(),
        list_screens.len(),
    );

    drop(apps);
    ExitCode::SUCCESS
}
