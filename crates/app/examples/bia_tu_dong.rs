//! Đo riêng một bảng nhạc mẫu ngoài màn hình. Không khởi động shell hay nguồn dữ liệu cá nhân.
//! Các chế độ ảnh và cách đo GPU được mô tả trong docs/do-hieu-nang.md.

use std::path::Path;
use std::process::ExitCode;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use pilune::{frames, view::Cx};
use pilune_core::{artwork::ArtKey, config::CoverQuality, lyrics, msg::{Action, Event, Msg, Page, Place}, sample};
use pilune_platform::{artwork::{ArtPlayer, ArtworkSource, WORKER_ARG, run_worker}, snap};
use pilune_ui::{Surface, Ui, Win, sample_pic, save_png};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE,
    PeekMessageW, QS_ALLINPUT, TranslateMessage,
};

fn pump(until: Instant) {
    let mut msg = MSG::default();
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        // SAFETY: Chỉ lấy tin của luồng hiện tại, không giữ con trỏ sau khi trả về.
        unsafe {
            MsgWaitForMultipleObjectsEx(None, left.as_millis() as u32 + 1, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

fn cpu_ms() -> f64 {
    let [mut start, mut end, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: Các đầu ra FILETIME còn sống, đọc chính tiến trình thử.
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut start, &mut end, &mut kernel, &mut user).unwrap() };
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    (ticks(kernel) + ticks(user)) as f64 / 10_000.
}

fn video(ui: &Ui, cache: &Path) -> ArtPlayer {
    let (tx, rx) = mpsc::channel();
    let source = ArtworkSource::start(cache.to_owned(), Arc::new(move |event| {
        if let Event::Artwork(_, path) = event { let _ = tx.send(path); }
    }));
    source.fetch(Some(ArtKey {
        artist: "The Weeknd".into(), album: "Dawn FM".into(),
        title: "Sacrifice".into(), quality: CoverQuality::Vua,
    }));
    let path = rx.recv_timeout(Duration::from_secs(60)).unwrap().expect("thiếu video mẫu");
    let mut player = ArtPlayer::open(Path::new(&path), true, || {}).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !player.poll_ready(ui.compositor()) {
        assert!(!player.failed() && Instant::now() < deadline, "{:?}", player.last_error());
        pump(Instant::now() + Duration::from_millis(25));
    }
    player
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.iter().any(|s| s == WORKER_ARG) { return run_worker(); }
    let mode = args[0].as_str();
    let dir = Path::new(&args[1]);
    std::fs::create_dir_all(dir).unwrap();
    let ui = Ui::new().unwrap();
    let ink = ui.ink();
    let win = Win::new(&ui, false, |_| {}).unwrap();
    win.compact_overlay(true);
    win.origin(-24000, -24000, 1.);
    let player = matches!(mode, "video" | "anh").then(|| video(&ui, Path::new(&args[2])));
    let art = player.as_ref().map(|p| {
        println!("portrait={}", p.portrait());
        Surface::cover(1, p.brush().cloned()).with_portrait(p.portrait())
    });
    let show = |page: &str, tone: &str| {
        let mut app = sample::app(&|name| sample_pic(ink, name));
        app.monitors[0].rect.h = 902;
        app.config.nhac.bia_dong = mode != "tinh";
        app.config.giao_dien.kinh = false;
        app.config.pill.o = if page == "ngan" {
            vec!["nhac", "hen_gio", "tap_trung"]
        } else {
            vec!["nhac", "agent", "du_an", "han_muc", "hen_gio", "tap_trung", "viec",
                "thong_bao", "may_tinh", "github", "bo_cuc", "thoi_gian_code", "lich"]
        }.into_iter().map(String::from).collect();
        let m = app.media.as_mut().unwrap();
        m.cover = Some(sample_pic(ink, if tone == "toi" { "bierstadt-nho" } else { "cover" }));
        m.backdrop = m.cover.clone();
        m.position = if mode == "loi" { 10_000 } else { 11_500 };
        app.lyrics.insert(lyrics::track_key(m).unwrap(), Some(lyrics::parse_lrc(
            "[00:01]Gió về trên bến\n[00:05]Lá nghiêng theo nắng\n[00:10]Mây trôi qua thềm\n[00:16]Dòng sông xanh biếc\n[00:20]Ngày mới lên rồi"
        )));
        let place = if page == "loi" { Page::Lyrics } else { Page::Home };
        app.on(0, Msg::Do(0, Action::Open(Place::Panel(place))));
        let mut cx = Cx::new(&app, 0, ink);
        if tone == "video" { cx.art = art.as_ref(); }
        let frames = frames::pill(&cx, 1920.);
        println!("{page} {tone} {}x{}", frames[0].rect.w, frames[0].rect.h);
        win.set(frames);
        win.visible(true);
    };
    let save = |name: &str| {
        // Ngoài màn hình, mẫu WGC đầu tiên có thể vẫn là cảnh trước.
        let _ = snap::capture_window_wgc(win.hwnd());
        pump(Instant::now() + Duration::from_millis(160));
        let bmp = snap::capture_window_wgc(win.hwnd()).unwrap();
        assert!(bmp.px.iter().any(|&b| b != 0));
        save_png(&bmp, &dir.join(format!("{name}.png"))).unwrap();
    };
    if mode == "anh" {
        // Chụp lại bảng ngắn cuối cùng vì WGC có thể chỉ thấy bìa tĩnh lúc bộ giải mã vừa mở.
        for page in ["ngan", "loi", "cao", "ngan"] {
            for tone in ["video", "sang", "toi"] {
                win.visible(false);
                win.set(vec![]);
                show(page, tone);
                pump(Instant::now() + Duration::from_millis(if tone == "video" { 2500 } else { 950 }));
                save(&format!("{page}-{tone}"));
            }
        }
    } else if mode == "loi" {
        // Một câu chỉ có mốc đầu câu, xem chữ sáng dần và nảy.
        show("loi", "sang");
        for i in 0..8 {
            save(&format!("cau-{i}"));
            pump(Instant::now() + Duration::from_millis(80));
        }
    } else if mode == "khung" {
        show("cao", "sang");
        let start = Instant::now() + Duration::from_secs(1);
        for i in 0..6 {
            pump(start + Duration::from_secs(i * 4));
            save(&format!("khung-{:02}", i * 4));
        }
    } else {
        show("cao", mode);
        pump(Instant::now() + Duration::from_secs(2));
        let stats = || player.as_ref().map(|p| p.worker_stats().unwrap()).unwrap_or_default();
        let before = stats();
        println!("READY {} {}", std::process::id(), before.pid);
        let start = Instant::now();
        let cpu = cpu_ms();
        pump(start + Duration::from_secs(30));
        let delta = cpu_ms() - cpu;
        let after = stats();
        let mib = |n: usize| n as f64 / 1048576.;
        let (private, ws) = snap::process_memory_bytes();
        println!("s={:.3} cores={} cpu_ms={delta:.3}+{:.3} private={:.3}+{:.3} ws={:.3}+{:.3} layers={:.3}",
            start.elapsed().as_secs_f64(), std::thread::available_parallelism().unwrap(),
            after.cpu_ms - before.cpu_ms, mib(private as usize), mib(after.private_bytes),
            mib(ws as usize), mib(after.working_set_bytes), mib(win.layer_bytes()));
        if let Some(mut player) = player {
            player.request_stat();
            pump(Instant::now() + Duration::from_millis(250));
            println!("{:?}", player.last_stat());
        }
    }
    win.visible(false);
    ExitCode::SUCCESS
}
