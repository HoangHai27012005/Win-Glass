//! Chương trình thử cửa sổ, lớp và chuyển động lò xo của `pilune-ui`.
//!
//! Chạy kiểm chứng tự động (tự thoát trong dưới 20 giây):
//! `cargo run --release -p pilune-ui --example dong -- --check`

use std::mem::size_of;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use pilune_core::color::{BLACK, Color, OK, WARN, WHITE};
use pilune_ui::node::*;
use pilune_ui::{Frame, RectF, Shadow, Ui, Win};
use windows::Win32::Foundation::{FILETIME, RECT};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetForegroundWindow, GetWindowRect, MSG, PM_REMOVE, PeekMessageW,
    TranslateMessage,
};

const PILL_W: f32 = 288.0;
const PILL_H: f32 = 34.0;
const PANEL_W: f32 = 438.0;
const PANEL_H: f32 = 486.0;

fn pump_messages() {
    let mut msg = MSG::default();
    // SAFETY: Bơm các thông điệp Win32 chờ xử lý trên luồng UI hiện tại.
    unsafe {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn pump_for(dur: Duration) {
    let end = Instant::now() + dur;
    while Instant::now() < end {
        pump_messages();
        std::thread::sleep(Duration::from_millis(4));
    }
}

fn wait_settled<A: Clone + PartialEq + 'static>(win: &Win<A>, max_wait: Duration) -> bool {
    let end = Instant::now() + max_wait;
    while Instant::now() < end {
        pump_messages();
        if win.settled() {
            // Đợi DWM hoàn tất khung cuối.
            for _ in 0..3 {
                pump_messages();
                // SAFETY: Chờ DWM ghép xong khung hình mới nhất.
                unsafe {
                    let _ = DwmFlush();
                }
            }
            return true;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    win.settled()
}

fn private_memory_bytes() -> Result<usize, String> {
    let mut mem = PROCESS_MEMORY_COUNTERS_EX {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    // SAFETY: `GetCurrentProcess` trả pseudo-handle hợp lệ; `PROCESS_MEMORY_COUNTERS_EX` tương thích `PROCESS_MEMORY_COUNTERS`.
    unsafe {
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&raw mut mem) as *mut PROCESS_MEMORY_COUNTERS,
            mem.cb,
        )
        .map_err(|e| format!("GetProcessMemoryInfo lỗi: {e}"))?;
    }
    Ok(mem.PrivateUsage)
}

fn filetime_to_100ns(ft: FILETIME) -> u64 {
    (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime)
}

fn process_cpu_ms() -> Result<f64, String> {
    let mut create = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: Đọc thời gian CPU của tiến trình hiện tại vào bốn biến cục bộ hợp lệ.
    unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut create,
            &mut exit,
            &mut kernel,
            &mut user,
        )
        .map_err(|e| format!("GetProcessTimes lỗi: {e}"))?;
    }
    let total_100ns = filetime_to_100ns(kernel) + filetime_to_100ns(user);
    Ok(total_100ns as f64 / 10_000.0)
}

fn pill_frame(id: Key, tick: usize) -> Frame<()> {
    let top = Color::rgb(0x2d1c12);
    let accent = Color::rgb(0xdd9f7e);
    let bars: Vec<Node<()>> = [8.0, 14.0, 10.0, 12.0]
        .into_iter()
        .map(|h| Node::new(Kind::Space).size(2.5, h).bg(accent).radius(2.0))
        .collect();
    let content = row([
        Node::new(Kind::Space).size(23.0, 23.0).bg(accent).radius(6.5),
        text(format!("Nhạc đang phát · {:02}", tick % 60), 14.5, 600)
            .color(WHITE)
            .grow()
            .key(Key::of("pill-title"), Motion::Roll),
        row(bars).gap(2.5).h(Len::Px(14.0)),
    ])
    .size(PILL_W, PILL_H)
    .pad(6.0, 0.0, 14.0, 0.0)
    .gap(9.0);

    Frame {
        id,
        rect: RectF {
            x: (PANEL_W - PILL_W) * 0.5,
            y: 10.0,
            w: PILL_W,
            h: PILL_H,
        },
        radius: [17.0; 4],
        fill: Fill::Down(vec![(0.0, top), (210.0, BLACK)]),
        shadow: Shadow::Small,
        opacity: 1.0,
        from: None,
        into: None,
        content,
        enter: None,
        leave: None,
    }
}

fn panel_frame(id: Key, tab: usize) -> Frame<()> {
    let top = Color::rgb(0x2d1c12);
    let tile = WHITE.alpha(0.085);
    let accent = Color::rgb(0xdd9f7e);
    let sub = WHITE.alpha(0.7);

    let tabs: Vec<Node<()>> = ["CPU", "GPU", "RAM"]
        .into_iter()
        .enumerate()
        .map(|(i, name)| {
            let active = i == tab % 3;
            row([text(name, 13.0, 600).color(if active { WHITE } else { sub })])
                .center()
                .grow()
                .h(Len::Px(34.0))
                .radius(10.0)
        })
        .collect();

    let header = row([
        col([
            text("Chào buổi chiều, Hào", 20.0, 650).color(WHITE),
            text("Thứ năm, 24 tháng 12", 14.0, 500).color(sub),
        ])
        .gap(2.0),
        space(),
        text(format!("14:{:02}", (tab + 5) % 60), 27.0, 700)
            .color(WHITE)
            .key(Key::of("clock"), Motion::Roll),
    ])
    .h(Len::Px(74.0));

    let tile_box = |title: &str, val: &str, pct: f32, col_accent: Color, k: &'static str| {
        col([
            text(title, 14.0, 600).color(sub),
            text(val, 16.0, 600).color(WHITE),
            shape(
                Shape::Bar {
                    value: pct,
                    color: col_accent,
                    track: WHITE.alpha(0.14),
                },
                Len::Fill(1.0),
                Len::Px(6.0),
            )
            .key(Key::of(k), Motion::Value),
        ])
        .gap(6.0)
        .pad(14.0, 11.0, 14.0, 11.0)
        .h(Len::Px(82.0))
        .grow()
        .bg(tile)
        .radius(17.0)
    };

    let content = col([
        header,
        row(tabs)
            .gap(4.0)
            .pad(3.0, 3.0, 3.0, 3.0)
            .bg(BLACK.alpha(0.28))
            .radius(12.0)
            .key(Key::of("tabs"), Motion::Slide),
        row([
            tile_box("Agent", "2 đang chạy", 0.65, accent, "bar-agent"),
            tile_box("Hạn mức", "42% còn lại", 0.42, OK, "bar-quota"),
        ])
        .gap(10.0),
        row([
            tile_box("Hẹn giờ", "12:30", 0.78, WARN, "bar-timer"),
            tile_box("Tập trung", "25 phút", 0.30, accent, "bar-focus"),
        ])
        .gap(10.0),
        row([
            shape(
                Shape::Ring {
                    radius: 26.0,
                    width: 6.0,
                    value: 0.68,
                    color: accent,
                    track: WHITE.alpha(0.15),
                },
                Len::Px(64.0),
                Len::Px(64.0),
            )
            .key(Key::of("ring-ram"), Motion::Value),
            col([
                text("Bộ nhớ đang dùng", 14.0, 600).color(sub),
                text("9,4 / 16 GB", 16.0, 600).color(WHITE),
                text("Không có tiến trình bất thường", 13.0, 500).color(sub),
            ])
            .gap(4.0)
            .grow(),
        ])
        .gap(14.0)
        .pad(14.0, 14.0, 14.0, 14.0)
        .bg(tile)
        .radius(17.0),
    ])
    .size(PANEL_W, PANEL_H)
    .pad(18.0, 0.0, 18.0, 14.0)
    .gap(10.0);

    Frame {
        id,
        rect: RectF {
            x: 0.0,
            y: 10.0,
            w: PANEL_W,
            h: PANEL_H,
        },
        radius: [30.0; 4],
        fill: Fill::Down(vec![(0.0, top), (210.0, BLACK)]),
        shadow: Shadow::Large,
        opacity: 1.0,
        from: Some(RectF {
            x: (PANEL_W - PILL_W) * 0.5,
            y: 10.0,
            w: PILL_W,
            h: PILL_H,
        }),
        into: Some(RectF {
            x: (PANEL_W - PILL_W) * 0.5,
            y: 10.0,
            w: PILL_W,
            h: PILL_H,
        }),
        content,
        enter: None,
        leave: None,
    }
}

fn run_check() -> Result<(), String> {
    let started = Instant::now();
    let ui = Ui::new().map_err(|e| format!("Ui::new lỗi: {e}"))?;
    // SAFETY: Đọc cửa sổ foreground trước khi tạo cửa sổ `takes_keys = false`.
    let fg_before = unsafe { GetForegroundWindow() };

    let win: Win<()> = Win::new(&ui, false, |_| {}).map_err(|e| format!("Win::new lỗi: {e}"))?;
    win.origin(120, 20, 1.0);
    let fid = Key::of("pill");

    win.set(vec![pill_frame(fid, 0)]);
    win.visible(true);
    wait_settled(&win, Duration::from_secs(1));

    // SAFETY: Kiểm tra `GetForegroundWindow` không đổi với cửa sổ `takes_keys = false`.
    let fg_after = unsafe { GetForegroundWindow() };
    if fg_before != fg_after {
        return Err(format!(
            "GetForegroundWindow bị đổi với takes_keys=false: trước={fg_before:?}, sau={fg_after:?}"
        ));
    }

    // 0. Đo thời gian dựng lại bố cục cả bảng khi chữ không đổi (yêu cầu <= 2 ms bản release).
    let bench_node = panel_frame(fid, 0).content;
    let _ = pilune_ui::layout(ui.ink(), &bench_node, PANEL_W, PANEL_H);
    let t_lay = Instant::now();
    const RUNS: u32 = 50;
    for _ in 0..RUNS {
        let _ = pilune_ui::layout(ui.ink(), &bench_node, PANEL_W, PANEL_H);
    }
    let avg_layout_ms = t_lay.elapsed().as_secs_f64() * 1000.0 / f64::from(RUNS);
    println!("Bố cục lại cả bảng (chữ không đổi): {avg_layout_ms:.3} ms/lần");
    #[cfg(not(debug_assertions))]
    if avg_layout_ms > 2.0 {
        return Err(format!("bố cục lại bảng quá 2 ms: {avg_layout_ms:.3} ms"));
    }

    // 1. 50 lần đổi khung giữa 288×34 và 438×486 cách nhau 60 ms, kích thước cuối lệch 0 px.
    let mut open = false;
    for step in 0..50 {
        open = !open;
        if open {
            win.set(vec![panel_frame(fid, step)]);
        } else {
            win.set(vec![pill_frame(fid, step)]);
        }
        pump_for(Duration::from_millis(60));
    }
    if !wait_settled(&win, Duration::from_millis(1200)) {
        return Err("cửa sổ chưa đứng yên sau 50 lần đổi khung".into());
    }
    let want_w = if open { PANEL_W } else { PILL_W };
    let want_h = if open { PANEL_H } else { PILL_H };
    let got_rect = win
        .rect_of(fid)
        .ok_or_else(|| "rect_of không tìm thấy khung".to_string())?;
    let mut hwnd_rect = RECT::default();
    // SAFETY: `win.hwnd()` đang sống.
    unsafe {
        GetWindowRect(win.hwnd(), &mut hwnd_rect)
            .map_err(|e| format!("GetWindowRect lỗi: {e}"))?;
    }
    // Shadow::Small có vùng bóng đệm [20, 14, 20, 22], Shadow::Large có [64, 38, 64, 90].
    let (pad_w, pad_h) = if open { (128.0, 128.0) } else { (40.0, 36.0) };
    let actual_w = (hwnd_rect.right - hwnd_rect.left) as f32 - pad_w;
    let actual_h = (hwnd_rect.bottom - hwnd_rect.top) as f32 - pad_h;
    let dw = (actual_w - want_w).abs().max((got_rect.w - want_w).abs());
    let dh = (actual_h - want_h).abs().max((got_rect.h - want_h).abs());
    println!(
        "50 lần đổi khung (60 ms): đích=({want_w:.0}x{want_h:.0}), thực=({actual_w:.0}x{actual_h:.0}), lệch=({dw:.2},{dh:.2}) px"
    );
    if dw > 0.01 || dh > 0.01 {
        return Err(format!("kích thước cuối lệch ({dw:.2}, {dh:.2}) px (yêu cầu 0 px)"));
    }

    // 2. 40 lần mở, đóng thực sự (mở bảng lớn rồi đóng hẳn khung) không làm RAM tăng quá 1 MB.
    // Làm ấm một vòng đầy đủ để loại bỏ cấp phát ban đầu của WARP và bộ đệm chữ.
    for i in 0..4 {
        win.set(vec![panel_frame(fid, i % 3)]);
        pump_for(Duration::from_millis(30));
        win.set(vec![]);
        pump_for(Duration::from_millis(30));
    }
    wait_settled(&win, Duration::from_millis(900));
    let ram_before = private_memory_bytes()?;
    for i in 0..40 {
        win.set(vec![panel_frame(fid, i % 3)]);
        pump_for(Duration::from_millis(25));
        win.set(vec![]);
        pump_for(Duration::from_millis(25));
    }
    if !wait_settled(&win, Duration::from_millis(1200)) {
        return Err("cửa sổ chưa đứng yên sau 40 lần mở, đóng".into());
    }
    let ram_after = private_memory_bytes()?;
    let ram_delta_mb = (ram_after as f64 - ram_before as f64) / (1024.0 * 1024.0);
    println!(
        "40 lần mở, đóng: RAM trước={:.2} MB, sau={:.2} MB, chênh={:+.2} MB",
        ram_before as f64 / (1024.0 * 1024.0),
        ram_after as f64 / (1024.0 * 1024.0),
        ram_delta_mb
    );
    if ram_delta_mb > 1.0 {
        return Err(format!("RAM tăng quá 1 MB sau 40 lần mở đóng: {ram_delta_mb:+.2} MB"));
    }

    // Đặt lại pill thu nhỏ rồi đứng yên 2 giây kiểm tra CPU = 0 ms.
    win.set(vec![pill_frame(fid, 0)]);
    wait_settled(&win, Duration::from_millis(900));

    // 3. Đứng yên 2 giây tốn 0 ms CPU.
    pump_messages();
    let cpu_before = process_cpu_ms()?;
    std::thread::sleep(Duration::from_secs(2));
    pump_messages();
    let cpu_after = process_cpu_ms()?;
    let cpu_delta_ms = cpu_after - cpu_before;
    println!("Đứng yên 2 giây: CPU tiêu thụ = {cpu_delta_ms:.2} ms");
    if cpu_delta_ms > 1.0 {
        return Err(format!("đứng yên 2 giây tốn {cpu_delta_ms:.2} ms CPU (yêu cầu 0 ms)"));
    }

    // Kiểm tra lại `GetForegroundWindow` cuối cùng.
    // SAFETY: Đọc cửa sổ foreground hiện tại.
    let fg_end = unsafe { GetForegroundWindow() };
    if fg_before != fg_end {
        return Err(format!(
            "GetForegroundWindow bị đổi trong quá trình chạy: trước={fg_before:?}, cuối={fg_end:?}"
        ));
    }

    win.visible(false);
    let total_secs = started.elapsed().as_secs_f64();
    println!("dong --check: ĐẠT toàn bộ trong {total_secs:.2} giây");
    if total_secs > 20.0 {
        return Err(format!("thời gian chạy quá 20 giây: {total_secs:.2}s"));
    }
    Ok(())
}

fn main() -> ExitCode {
    let check = std::env::args().any(|a| a == "--check");
    if check {
        match run_check() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("dong --check LỖI: {e}");
                ExitCode::FAILURE
            }
        }
    } else {
        // Chạy minh hoạ ngắn 3 giây rồi tự thoát.
        let Ok(ui) = Ui::new() else {
            return ExitCode::FAILURE;
        };
        let Ok(win) = Win::<()>::new(&ui, false, |_| {}) else {
            return ExitCode::FAILURE;
        };
        win.origin(120, 20, 1.0);
        let fid = Key::of("pill");
        win.set(vec![pill_frame(fid, 0)]);
        win.visible(true);
        pump_for(Duration::from_millis(600));
        win.set(vec![panel_frame(fid, 1)]);
        pump_for(Duration::from_millis(1200));
        win.set(vec![pill_frame(fid, 2)]);
        wait_settled(&win, Duration::from_millis(1000));
        win.visible(false);
        ExitCode::SUCCESS
    }
}
