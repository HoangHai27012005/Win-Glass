//! Ví dụ đo hiệu năng bộ phát bìa động ngoài tiến trình (`--bia-dong` + `IMFMediaEngineEx`
//! windowless swap chain + `ICompositorInterop::CreateCompositionSurfaceForHandle`).
//!
//! Cửa sổ nhỏ, tắt tiếng, tự thoát, kiểm tra RAM tiến trình chính (< 3 MB), RAM/CPU tiến trình phụ,
//! độ trễ tới khung hình đầu (< 400 ms), kiểm tiến trình video chạy thật và không hiện trong SMTC.

use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use pilune_core::color::{BLACK, WHITE};
use pilune_platform::artwork::{ArtPlayer, WORKER_ARG, run_worker};
use pilune_ui::node::{Fill, Key, Kind, Len, Motion, Node, stack, surface};
use pilune_ui::{Frame, RectF, Shadow, Surface, Ui, Win};
use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as SessionManager;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, TranslateMessage,
};

#[derive(Clone, Copy)]
struct Mem {
    private: usize,
    ws: usize,
}

fn memory_now() -> Mem {
    let mut pmc = PROCESS_MEMORY_COUNTERS_EX {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    // SAFETY: đọc số liệu bộ nhớ của chính tiến trình hiện tại.
    let _ = unsafe {
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX as *mut _,
            pmc.cb,
        )
    };
    Mem { private: pmc.PrivateUsage, ws: pmc.WorkingSetSize }
}

fn mb(bytes: usize) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

fn cpu_ms_now() -> f64 {
    let (mut c, mut e, mut k, mut u) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: đọc thời gian CPU của chính tiến trình hiện tại.
    let _ = unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u) };
    let to_u64 = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    (to_u64(k) + to_u64(u)) as f64 / 10_000.0
}

fn pump_messages(ms: u64) {
    let until = Instant::now() + Duration::from_millis(ms);
    let mut msg = MSG::default();
    while Instant::now() < until {
        // SAFETY: bơm thông điệp Windows trên luồng hiện tại để Composition xử lý sự kiện.
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        std::thread::sleep(Duration::from_millis(8));
    }
}

fn has_self_smtc_session() -> bool {
    let Ok(op) = SessionManager::RequestAsync() else {
        return false;
    };
    let Ok(mgr) = op.join() else {
        return false;
    };
    let Ok(sessions) = mgr.GetSessions() else {
        return false;
    };
    let exe_stem = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase()))
        .unwrap_or_default();
    let count = sessions.Size().unwrap_or(0);
    for i in 0..count {
        if let Ok(s) = sessions.GetAt(i)
            && let Ok(id) = s.SourceAppUserModelId()
        {
            let lower = id.to_string_lossy().to_lowercase();
            if lower.contains("pilune") || (!exe_stem.is_empty() && lower.contains(&exe_stem)) {
                return true;
            }
        }
    }
    false
}

fn build_frame(art: Option<&Surface>) -> Vec<Frame<()>> {
    let mut layers = vec![Node::new(Kind::Space).size(442.0, 140.0).bg(BLACK).radius(20.0)];
    if let Some(s) = art {
        layers.push(
            surface(Surface::backdrop(s.id, s.brush.clone()), 442.0, 140.0)
                .radius(20.0)
                .key(Key::of("bench-bg"), Motion::Slide),
        );
        layers.push(
            surface(Surface::cover(s.id, s.brush.clone()), 65.0, 65.0)
                .radius(14.0)
                .key(Key::of("bench-cover"), Motion::Slide),
        );
    } else {
        layers.push(
            Node::new(Kind::Space)
                .size(65.0, 65.0)
                .bg(WHITE.alpha(0.15))
                .radius(14.0),
        );
    }
    let root = stack(layers).w(Len::Px(442.0)).h(Len::Px(140.0)).radius(20.0);
    vec![Frame {
        id: Key::of("bench-root"),
        rect: RectF { x: 0.0, y: 0.0, w: 442.0, h: 140.0 },
        radius: [20.0; 4],
        fill: Fill::Color(BLACK),
        shadow: Shadow::None,
        opacity: 1.0,
        from: None,
        into: None,
        content: root,
        enter: None,
        leave: None,
    }]
}

fn run_bench(mp4: &Path, secs: u64, cycles: usize) -> Result<(), String> {
    let ui = Rc::new(Ui::new().map_err(|e| format!("Ui::new: {e}"))?);
    let win = Win::<()>::new(&ui, false, |_| {}).map_err(|e| format!("Win::new: {e}"))?;
    win.origin(40, 40, 1.0);
    win.set(build_frame(None));
    win.visible(true);
    pump_messages(500);

    // Làm ấm WinRT SMTC query trước khi lấy mốc RAM nền để không lẫn RAM của chính phép kiểm SMTC.
    let _ = has_self_smtc_session();
    pump_messages(200);
    let parent_base = memory_now();
    println!(
        "[out-of-proc] BASE parent private={:.2} MB ws={:.2} MB",
        mb(parent_base.private),
        mb(parent_base.ws)
    );

    for c in 1..=cycles {
        let p_before = memory_now();
        let p_cpu_before = cpu_ms_now();
        let ping = Arc::new((Mutex::new(false), Condvar::new()));
        let ping_cb = ping.clone();
        let t_open = Instant::now();
        let mut player = ArtPlayer::open(mp4, 130.0, true, move || {
            let (lock, cv) = &*ping_cb;
            if let Ok(mut g) = lock.lock() {
                *g = true;
                cv.notify_one();
            }
        })
        .map_err(|e| format!("ArtPlayer::open: {e}"))?;

        // Chờ tới khung hình đầu (tối đa 5 giây), đánh thức tức thì bằng Condvar giống `PostMessageW`.
        let mut first_frame_ms = None;
        while t_open.elapsed() < Duration::from_secs(5) {
            if player.poll_ready(ui.compositor()) {
                first_frame_ms = Some(t_open.elapsed().as_secs_f64() * 1000.0);
                break;
            }
            if player.failed() {
                return Err(format!(
                    "worker lỗi ở lượt {c}: {}",
                    player.last_error().unwrap_or_else(|| "unknown".into())
                ));
            }
            let (lock, cv) = &*ping;
            let guard = lock.lock().unwrap();
            if !*guard {
                let _ = cv.wait_timeout(guard, Duration::from_millis(50));
            } else {
                drop(guard);
                if let Ok(mut g) = lock.lock() {
                    *g = false;
                }
            }
        }
        let Some(ff_ms) = first_frame_ms else {
            return Err(format!(
                "hết giờ chờ khung đầu ở lượt {c} (failed={}, err={:?})",
                player.failed(),
                player.last_error()
            ));
        };
        let surf = Surface::cover(c as u64, player.brush().cloned());
        win.set(build_frame(Some(&surf)));

        let w_cpu_start = player.worker_stats().map_or(0.0, |s| s.cpu_ms);
        let t_play = Instant::now();
        let target = Duration::from_secs(secs);
        let mut peak_parent_priv = 0usize;
        let mut peak_worker_priv = 0usize;
        let mut peak_worker_ws = 0usize;
        while t_play.elapsed() < target {
            pump_messages(50);
            if player.failed() {
                return Err(format!("worker dừng bất thường: {:?}", player.last_error()));
            }
            let pm = memory_now();
            peak_parent_priv = peak_parent_priv.max(pm.private);
            if let Some(ws) = player.worker_stats() {
                peak_worker_priv = peak_worker_priv.max(ws.private_bytes);
                peak_worker_ws = peak_worker_ws.max(ws.working_set_bytes);
            }
        }

        // Hỏi thời điểm phát hiện tại trước khi tạm dừng.
        player.request_stat();
        pump_messages(120);
        let stat_playing = player.last_stat().unwrap_or_else(|| "none".into());

        // Kiểm tạm dừng: thời điểm không tăng thêm.
        player.set_playing(false);
        pump_messages(400);
        player.request_stat();
        pump_messages(120);
        let stat_paused_1 = player.last_stat().unwrap_or_else(|| "none".into());
        pump_messages(500);
        player.request_stat();
        pump_messages(120);
        let stat_paused_2 = player.last_stat().unwrap_or_else(|| "none".into());

        // Đo thêm thời gian chuyển bài ngay trên cùng tiến trình phụ đang sống ở lượt cuối.
        let mut switch_ms = None;
        if c == cycles {
            let t_sw = Instant::now();
            if player.switch(mp4, 130.0, true) {
                while t_sw.elapsed() < Duration::from_secs(3) {
                    if player.poll_ready(ui.compositor()) {
                        switch_ms = Some(t_sw.elapsed().as_secs_f64() * 1000.0);
                        break;
                    }
                    if player.failed() {
                        break;
                    }
                    let (lock, cv) = &*ping;
                    let guard = lock.lock().unwrap();
                    if !*guard {
                        let _ = cv.wait_timeout(guard, Duration::from_millis(50));
                    } else {
                        drop(guard);
                        if let Ok(mut g) = lock.lock() {
                            *g = false;
                        }
                    }
                }
            }
        }

        let w_end = player.worker_stats().unwrap_or_default();
        let w_cpu_delta = (w_end.cpu_ms - w_cpu_start).max(0.0);
        let play_wall_ms = t_play.elapsed().as_secs_f64() * 1000.0;
        let p_playing = memory_now();
        let p_cpu_delta = (cpu_ms_now() - p_cpu_before).max(0.0);
        let smtc_self = has_self_smtc_session();

        // Tách visual trước khi bỏ tiến trình phụ (đúng thứ tự `Shell::render`).
        win.set(build_frame(None));
        drop(player);
        pump_messages(400);
        let p_after = memory_now();

        let sw_txt = switch_ms.map_or_else(|| "-".into(), |v| format!("{v:.1}ms"));
        println!(
            "[out-of-proc] cycle={c} first_frame={ff_ms:.1}ms switch={sw_txt} \
             parent_base={:.2}MB parent_play={:.2}MB(peak={:.2}MB, delta={:+.2}MB) parent_after={:.2}MB(delta_from_base={:+.2}MB) \
             parent_cpu={p_cpu_delta:.2}ms({:.2}%) \
             worker_pid={} worker_priv={:.2}MB worker_ws={:.2}MB worker_cpu={w_cpu_delta:.2}ms({:.2}%) \
             smtc_self={smtc_self} stat_play=[{stat_playing}] stat_pause=[{stat_paused_1} -> {stat_paused_2}]",
            mb(p_before.private),
            mb(p_playing.private),
            mb(peak_parent_priv),
            mb(p_playing.private) - mb(parent_base.private),
            mb(p_after.private),
            mb(p_after.private) - mb(parent_base.private),
            (p_cpu_delta / play_wall_ms.max(1.0)) * 100.0,
            w_end.pid,
            mb(peak_worker_priv),
            mb(peak_worker_ws),
            (w_cpu_delta / play_wall_ms.max(1.0)) * 100.0,
        );
    }

    win.visible(false);
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == WORKER_ARG) {
        return run_worker();
    }
    let mut secs = 5u64;
    let mut cycles = 2usize;
    let mut file: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--secs" if i + 1 < args.len() => {
                secs = args[i + 1].parse().unwrap_or(5);
                i += 2;
            }
            "--cycles" if i + 1 < args.len() => {
                cycles = args[i + 1].parse().unwrap_or(2);
                i += 2;
            }
            other => {
                file = Some(PathBuf::from(other));
                i += 1;
            }
        }
    }
    let Some(mp4) = file else {
        eprintln!("Dùng: bia_dong_ngoai [--secs 5] [--cycles 2] <file.mp4>");
        return ExitCode::FAILURE;
    };
    match run_bench(&mp4, secs, cycles) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Lỗi: {e}");
            ExitCode::FAILURE
        }
    }
}
