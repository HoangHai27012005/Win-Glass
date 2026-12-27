//! Đo trong tiến trình riêng, không hiện cửa sổ và không chạy hiệu ứng hệ thống.
//! `lau [lượt]` đo nhiều nhóm nối tiếp. `tim <thư mục kho Git thử>` đo bộ đệm tìm file.
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use pilune::{frames, view::Cx};
use pilune_core::data::{Bitmap, Pic, WallTab};
use pilune_core::msg::{Action, Card, Event, Msg, Page, Place};
use pilune_core::sample;
use pilune_ui::{Ui, Win};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessHandleCount};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, TranslateMessage,
};

/// Đếm riêng phần Rust cấp phát, phần còn lại của heap thuộc Direct2D, DirectWrite, Composition và driver.
struct Count;
static RUST: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
// SAFETY: Chuyển nguyên lời gọi cho bộ cấp phát của hệ thống, chỉ cộng trừ một bộ đếm.
unsafe impl std::alloc::GlobalAlloc for Count {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 {
        RUST.fetch_add(l.size(), std::sync::atomic::Ordering::Relaxed);
        // SAFETY: Bố cục do người gọi bảo đảm, chuyển nguyên cho hệ thống.
        unsafe { std::alloc::System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) {
        RUST.fetch_sub(l.size(), std::sync::atomic::Ordering::Relaxed);
        // SAFETY: Con trỏ do chính bộ cấp phát này trả về với cùng bố cục.
        unsafe { std::alloc::System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOC: Count = Count;

fn measure(stage: &str, count: usize, pics: &mut Vec<Weak<Bitmap>>) {
    pics.retain(|p| p.strong_count() > 0);
    let mut mem = PROCESS_MEMORY_COUNTERS_EX {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    let mut handles = 0;
    // SAFETY: Chỉ đọc chính tiến trình này, hai biến đích còn sống suốt lời gọi.
    unsafe {
        let h = GetCurrentProcess();
        GetProcessMemoryInfo(h, (&raw mut mem).cast::<PROCESS_MEMORY_COUNTERS>(), mem.cb).unwrap();
        GetProcessHandleCount(h, &mut handles).unwrap();
    }
    let [used, committed, reserved] = pilune::ram::heap().map(|v| v / 1024);
    println!(
        "{stage} {count} {} {handles} {} {used} {committed} {reserved} rust {}",
        mem.PrivateUsage / 1024,
        pics.len(),
        RUST.load(std::sync::atomic::Ordering::Relaxed) / 1024
    );
}

fn pump() {
    let mut msg = MSG::default();
    // SAFETY: Chỉ phát tin thuộc luồng thử.
    unsafe {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn image(w: u32, h: u32, value: u8) -> Pic {
    Pic(Arc::new(Bitmap {
        w,
        h,
        px: vec![value; (w * h * 4) as usize],
    }))
}

#[path = "do_ram/cycles.rs"]
mod cycles;

fn main() {
    use pilune_core::{
        data::{Clip, ClipKind},
        lyrics,
        msg::{ControlPage, Hot, Menu, Tab},
        settings, taskmgr,
    };
    use windows::{
        Win32::System::StationsAndDesktops::{CreateDesktopW, SetThreadDesktop},
        core::HSTRING,
    };
    let name = HSTRING::from(format!("PiluneRam{}", std::process::id()));
    // SAFETY: Desktop riêng tồn tại đến khi tiến trình thử thoát, chưa tạo HWND trên luồng này.
    unsafe {
        let desk = CreateDesktopW(&name, None, None, Default::default(), 0x1ff, None).unwrap();
        SetThreadDesktop(desk).unwrap();
    }
    let start = Instant::now();
    let mut pics = Vec::new();
    println!("Nhóm lượt KiB_riêng handle ảnh_sống heap_dùng_KiB heap_commit_KiB heap_dự_trữ_KiB");
    measure("đầu", 0, &mut pics);
    if std::env::args().nth(1).as_deref() == Some("tim") {
        return cycles::find();
    }
    if std::env::args().nth(1).as_deref() == Some("luong") {
        return cycles::workers();
    }
    let ui = Ui::new().unwrap();
    let win = Win::new(&ui, false, |_| {}).unwrap();
    let fake = |_: &str| image(48, 48, 255);
    let mut app = sample::app(&fake);
    if std::env::args().nth(1).as_deref() == Some("lau") {
        // Giữ các cửa sổ mẫu của Alt+Tab khi nạp danh mục Start.
        app.start.apps = sample::start(&fake).start.apps;
        return cycles::long_run(&ui, app, win);
    }

    let media = app.media.clone().unwrap();
    let notice = app.notices[0].clone();
    let walls = sample::coding(&fake).coding.walls.clone().unwrap();
    let mut now = app.now;
    let mut serial = 0;
    let source = Win::<Action>::new(&ui, false, |_| {}).unwrap();
    source.set(frames::pill(&Cx::new(&app, 0, ui.ink()), 1920.));
    source.visible(true);
    let mut apps = app.apps.clone();
    for a in &mut apps {
        for w in &mut a.windows {
            w.id = source.hwnd().0 as isize;
        }
    }
    let installed = sample::start(&fake).start.apps;
    app.on(now, Msg::Event(Event::Installed(installed.clone())));
    pump();
    let mut places = vec![
        Place::Start,
        Place::Chat,
        Place::Menu(Menu::Tray(app.tray_pinned[0].id)),
    ];
    use Page::*;
    places.extend(
        [
            Home, Agents, Quota, Timer, Focus, Todos, Notices, Project, Ports, Sites, Sweep, Clips,
            Code, Hooks, Shelf, Layouts, Sort,
        ]
        .map(Place::Panel),
    );
    places.extend(
        [
            Card::Tray,
            Card::Quota,
            Card::GitHub,
            Card::Project,
            Card::Windows(apps[1].id.clone()),
        ]
        .map(Place::Card),
    );
    places.extend(
        [Tab::Cpu, Tab::Gpu, Tab::Ram, Tab::Procs, Tab::Clean]
            .map(|t| Place::Card(Card::Machine(t))),
    );
    use ControlPage::*;
    places.extend(
        [Main, Wifi, Bluetooth, Sound, Display, Power, Awake]
            .map(|t| Place::Card(Card::Control(t))),
    );
    places.extend(
        pilune_core::widget::ALL
            .iter()
            .map(|i| pilune_core::widget::place(i.id)),
    );
    let mut tm = taskmgr::TaskMgrState::default();
    let mut cfg = settings::Settings::default();
    let only = std::env::args().nth(1);
    if let Some(mode @ ("vong" | "nen" | "ve" | "task" | "settings" | "start" | "term" | "pill" | "loi" | "alt")) = only.as_deref() {
        // Thu nhỏ đúng cửa sổ nguồn trên desktop đo, không dùng HWND giả của mẫu.
        app.apps = apps;
        return cycles::run(&ui, app, mode);
    }
    if let Some(page @ ("Bar" | "Look")) = only.as_deref() {
        cfg.tab = if page == "Bar" { settings::Tab::Bar } else { settings::Tab::Look };
        measure(page, 0, &mut pics);
        win.set(vec![frames::settings(&Cx::new(&app, 0, ui.ink()), &cfg)]);
        pump();
        std::thread::sleep(Duration::from_millis(450));
        pump();
        measure(page, 1, &mut pics);
        let initial = win.layer_bytes();
        println!("layer {page} {initial}");
        // Đi hết trang trên desktop ẩn, không phát phím hoặc sự kiện chuột.
        use pilune_ui::node::{Kind, Reveal};
        let mut frame = frames::settings(&Cx::new(&app, 0, ui.ink()), &cfg);
        let Kind::Row(cols) = &frame.content.kind else { unreachable!() };
        let Kind::Col(main) = &cols[1].kind else { unreachable!() };
        let body = main.last().unwrap();
        assert!(body.scroll);
        let Kind::Col(groups) = &body.kind else { unreachable!() };
        let keys: Vec<_> = groups.iter().filter_map(|g| g.key).collect();
        assert!(keys.len() > 1);
        let mut peak = initial;
        for (turn, &key) in keys.iter().chain(keys.iter().rev()).enumerate() {
            let Kind::Row(cols) = &mut frame.content.kind else { unreachable!() };
            let Kind::Col(main) = &mut cols[1].kind else { unreachable!() };
            main.last_mut().unwrap().reveal = Some(Reveal {
                key, turn: turn as u32, top: true, follow_end: false,
            });
            win.set(vec![frame.clone()]);
            pump();
            peak = peak.max(win.layer_bytes());
        }
        println!("scroll {page} {} {peak} {}", keys.len() * 2, win.layer_bytes());
        return;
    }
    if only.as_deref() == Some("thay") {
        let bar = |app: &pilune_core::app::App, ui: &Ui| frames::bar(&Cx::new(app, 0, ui.ink()), 1920.).0;
        let wait = |ms: u64| {
            let end = Instant::now() + Duration::from_millis(ms);
            while Instant::now() < end {
                pump();
                std::thread::sleep(Duration::from_millis(15));
            }
        };
        source.set(bar(&app, &ui));
        win.visible(true);
        wait(1500);
        measure("mới_mở", 0, &mut pics);
        for turn in 1..=2 {
            for tab in settings::Tab::ALL {
                cfg.tab = tab;
                win.set(vec![frames::settings(&Cx::new(&app, 0, ui.ink()), &cfg)]);
                wait(250);
            }
            for place in &places {
                if let Some(f) = frames::pop(&Cx::new(&app, 0, ui.ink()), place, 1920., pilune_ui::RectF::default()) {
                    win.set(vec![f]);
                    wait(120);
                }
            }
            measure("đang_mở", turn, &mut pics);
            win.set(vec![]);
            wait(17_000);
            measure("đã_đóng", turn, &mut pics);
        }
        drop(win);
        drop(source);
        drop(ui);
        wait(1500);
        measure("bỏ_thiết_bị", 0, &mut pics);
        let ui = Ui::new().unwrap();
        let win = Win::<Action>::new(&ui, false, |_| {}).unwrap();
        win.set(bar(&app, &ui));
        win.visible(true);
        wait(1500);
        measure("thiết_bị_mới", 0, &mut pics);
        return;
    }
    for stage in [
        "cửa_sổ",
        "bìa",
        "tin",
        "kho",
        "Start",
        "bảng",
        "cài",
        "AltTab",
        "khay",
        "TaskMgr",
        "DWM",
        "WinRT",
        "DPI",
        "nền",
        "máy",
        "WGC",
    ] {
        if only.as_deref().is_some_and(|only| only != stage) {
            continue;
        }
        measure(stage, 0, &mut pics);
        let until = start.elapsed()
            + Duration::from_secs(if only.is_some() {
                51
            } else if stage == "WGC" {
                5
            } else {
                3
            });
        let mut ok = 0;
        for n in 1..=240 {
            if start.elapsed() >= until || start.elapsed() >= Duration::from_secs(52) {
                break;
            }
            now += 2000;
            serial += 1_u32;
            let mut pic = |w, h| {
                let x = image(w, h, serial as u8);
                pics.push(Arc::downgrade(&x.0));
                x
            };
            match stage {
                "cửa_sổ" => {
                    let mut list = apps.clone();
                    list[0].id = serial.to_string();
                    list[0].icon = Some(pic(48, 48));

                    app.on(now, Msg::Event(Event::Apps(list)));
                }
                "bìa" => {
                    let mut m = media.clone();
                    m.title = serial.to_string();
                    m.cover = Some(pic(320, 320));
                    let key = lyrics::track_key(&m).unwrap();
                    app.on(now, Msg::Event(Event::Media(Some(m))));
                    app.on(
                        now,
                        Msg::Event(Event::Lyrics(key, Some(lyrics::parse_lrc("[00:01]123")))),
                    );
                }
                "kho" => {
                    let clip = Clip {
                        id: serial,
                        kind: ClipKind::Image(320, 180),
                        line: String::new(),
                        thumb: Some(pic(320, 180)),
                        at: 0,
                        pinned: false,
                    };
                    app.on(now, Msg::Event(Event::Clips(vec![clip])));
                    app.on(now, Msg::Do(0, Action::Open(Place::Panel(Page::Clips))));
                }
                "Start" => {
                    app.on(now, Msg::Do(0, Action::Open(Place::Start)));
                    let item = &installed[(n - 1) % installed.len()];
                    app.on(now, Msg::Do(0, Action::StartType(item.name.clone())));
                    app.on(
                        now,
                        Msg::Event(Event::Icons(vec![(item.id.clone(), pic(48, 48))])),
                    );
                }
                "bảng" | "khay" => {
                    let place = if stage == "khay" {
                        places[2].clone()
                    } else {
                        places[(n - 1) % places.len()].clone()
                    };
                    app.on(now, Msg::Do(0, Action::Open(place.clone())));
                    let cx = Cx::new(&app, 0, ui.ink());
                    if matches!(place, Place::Card(_) | Place::Menu(_)) {
                        win.set(
                            frames::pop(&cx, &place, 1920., Default::default())
                                .into_iter()
                                .collect(),
                        );
                    } else {
                        win.set(frames::pill(&cx, 1920.));
                    }
                }
                "AltTab" => {
                    app.on(now, Msg::Do(0, Action::Hot(Hot::Switch { back: false })));
                    win.set(vec![frames::switch(&Cx::new(&app, 0, ui.ink()), 1920.)]);
                }
                "TaskMgr" => {
                    tm.page = taskmgr::Page::ALL[(n - 1) % taskmgr::Page::ALL.len()];
                    win.set(vec![frames::taskmgr(&Cx::new(&app, 0, ui.ink()), &tm)]);
                }
                "cài" => {
                    cfg.tab = settings::Tab::ALL_WITH_HELLO
                        [(n - 1) % settings::Tab::ALL_WITH_HELLO.len()];
                    win.set(vec![frames::settings(&Cx::new(&app, 0, ui.ink()), &cfg)]);
                }
                "DPI" => {
                    let (x, scale, width) = if n % 2 == 0 {
                        (0, 1., 1920.)
                    } else {
                        (1920, 1.25, 1536.)
                    };
                    win.origin(x, 0, scale);
                    win.rescale(scale, frames::bar(&Cx::new(&app, 0, ui.ink()), width).0);
                }
                "DWM" => {
                    use windows::Win32::Graphics::Dwm::{
                        DwmRegisterThumbnail, DwmUnregisterThumbnail,
                    };
                    // SAFETY: Hai HWND thuộc phép thử, mỗi đăng ký thành công được huỷ đúng một lần.
                    unsafe {
                        if let Ok(id) = DwmRegisterThumbnail(win.hwnd(), source.hwnd()) {
                            DwmUnregisterThumbnail(id).unwrap();
                            ok += 1;
                        }
                    }
                }
                "WinRT" => {
                    use windows::{
                        Foundation::TypedEventHandler, UI::Composition::CompositionBatchTypes,
                    };
                    let batch = ui
                        .compositor()
                        .CreateScopedBatch(CompositionBatchTypes::Animation)
                        .unwrap();
                    let token = batch
                        .Completed(&TypedEventHandler::new(|_, _| Ok(())))
                        .unwrap();
                    batch.RemoveCompleted(token).unwrap();
                    batch.End().unwrap();
                    ok += 1;
                }
                "WGC" => match pilune_platform::snap::capture_window_wgc(source.hwnd()) {
                    Ok(_) => ok += 1,
                    Err(e) if n == 1 => println!("HRESULT {}", e.code().0),
                    Err(_) => {}
                },
                "nền" => {
                    let place = Place::Card(Card::Walls(WallTab::Art));
                    app.on(now, Msg::Do(0, Action::Open(place.clone())));
                    let mut list = walls.clone();
                    for w in &mut list.list {
                        w.thumb = Some(pic(340, 192));
                    }
                    app.on(now, Msg::Event(Event::Walls(list)));
                    let cx = Cx::new(&app, 0, ui.ink());
                    win.set(
                        frames::pop(&cx, &place, 1920., Default::default())
                            .into_iter()
                            .collect(),
                    );
                }
                "máy" => {
                    let mut s = app.sample;
                    s.cpu = (serial % 100) as u8;
                    app.on(now, Msg::Event(Event::Sample(s)));
                }
                _ => {
                    let mut item = notice.clone();
                    item.id = serial;
                    item.at += i64::from(serial);
                    item.icon = Some(pic(48, 48));
                    app.on(now, Msg::Event(Event::Notice(item.clone())));
                    app.on(now, Msg::Event(Event::Notices(vec![item])));
                }
            }
            let cx = Cx::new(&app, 0, ui.ink());
            match stage {
                "cửa_sổ" | "máy" => win.set(frames::bar(&cx, 1920.).0),
                "nền" | "DPI" | "DWM" | "WGC" | "WinRT" | "TaskMgr" | "cài" | "AltTab" | "bảng"
                | "khay" => {}
                _ => win.set(frames::pill(&cx, 1920.)),
            }
            if matches!(
                stage,
                "nền" | "bảng" | "kho" | "Start" | "khay" | "AltTab" | "TaskMgr" | "cài"
            ) {
                app.on(now + 1, Msg::Do(0, Action::Dismiss));
                win.set(frames::pill(&Cx::new(&app, 0, ui.ink()), 1920.));
            }
            pump();
            measure(stage, n, &mut pics);
        }
        if matches!(stage, "DWM" | "WGC" | "WinRT") {
            println!("ok {stage} {ok}");
        }
        println!(
            "layer {stage} {} {}",
            win.layer_bytes(),
            pilune_ui::text::cache_bytes()
        );
        now += 16000;
        app.on(now, Msg::Event(Event::Wake));
        win.set(vec![]);
        std::thread::sleep(Duration::from_millis(450));
        pump();
        measure("nghỉ", 0, &mut pics);
    }
    drop((app, source, win, ui));
    pump();
    measure("cuối", 0, &mut pics);
    println!("{} ms", start.elapsed().as_millis());
}
