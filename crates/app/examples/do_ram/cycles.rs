//! Đo sau khi đóng trên desktop ẩn, không thực thi lệnh hay hiệu ứng của App.
use super::*;
use pilune_core::{
    app::App,
    config::PillPage,
    lyrics,
    msg::Hot,
    settings::Settings,
    taskmgr::{self, TaskMgrState, WatchMode},
    term::Tabs,
};
use pilune_platform::{
    taskmgr::TaskMgr,
    term::{Screen, Size},
    worker::Worker,
};
use windows::Win32::{
    Foundation::CloseHandle,
    System::{Diagnostics::ToolHelp::*, Threading::*},
};

fn sample(turn: usize, layers: usize) {
    let mut threads = 0;
    // SAFETY: Chụp danh sách luồng, chỉ đếm luồng của mình và đóng snapshot tại đây.
    let (gdi, user) = unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0).unwrap();
        let mut entry = THREADENTRY32 {
            dwSize: size_of::<THREADENTRY32>() as u32,
            ..Default::default()
        };
        Thread32First(snap, &mut entry).unwrap();
        loop {
            threads += usize::from(entry.th32OwnerProcessID == std::process::id());
            if Thread32Next(snap, &mut entry).is_err() {
                break;
            }
        }
        CloseHandle(snap).unwrap();
        let h = GetCurrentProcess();
        (
            GetGuiResources(h, GR_GDIOBJECTS),
            GetGuiResources(h, GR_USEROBJECTS),
        )
    };
    measure("đóng", turn, &mut vec![]);
    println!(
        "GDI {gdi} USER {user} luồng {threads} lớp {layers} chữ {}",
        pilune_ui::text::cache_bytes()
    );
}

// Không có UI: kiểm tra lúc bỏ chủ cuối cùng và lúc huỷ nguồn khi đang khoá máy.
pub(super) fn workers() {
    let shared = Worker::start();
    let (tx, rx) = std::sync::mpsc::channel();
    shared.pause(true);
    let mut held = Vec::new();
    for turn in 0..=50 {
        let w = Worker::start();
        let done = tx.clone();
        w.run(move || done.send(()).unwrap());
        rx.recv_timeout(Duration::from_secs(10)).unwrap();
        drop(w);
        if turn % 10 == 0 {
            wait(300);
            sample(turn, 0);
        }
    }
    let mut handles = vec![];
    for _ in 0..50 {
        let pic = image(32, 32, 255);
        held.push(Arc::downgrade(&pic.0));
        handles.push(shared.every(1, move || {
            std::hint::black_box(&pic);
        }));
    }
    shared.run(move || tx.send(()).unwrap());
    rx.recv_timeout(Duration::from_secs(10)).unwrap();
    wait(100);
    drop(handles);
    wait(500);
    measure("ảnh chưa trả", 50, &mut held);
}

fn wait(ms: u64) {
    let until = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < until {
        pump();
        std::thread::sleep(Duration::from_millis(10));
    }
    pump();
}

pub(super) fn run(ui: &std::rc::Rc<Ui>, mut app: App, mode: &str) {
    let (tx, rx) = std::sync::mpsc::channel();
    let task = TaskMgr::start(
        &Worker::start(),
        std::env::temp_dir().join(format!("pilune-{}", std::process::id())),
        false,
        Arc::new(move |e| {
            if let Event::TaskMgr(data) = e {
                let _ = tx.send(data);
            }
        }),
    );
    app.config.pill.trang = vec![PillPage {
        id: "loi".into(),
        ..Default::default()
    }];
    app.config.start.alt_tre = 0;
    let key = lyrics::track_key(app.media.as_ref().unwrap()).unwrap();
    let win = Win::new(ui, false, |_| {}).unwrap();
    let start = Instant::now();
    let show = |what| mode == what || matches!(mode, "vong" | "ve");
    println!("trước làm nóng");
    sample(0, 0);
    for turn in 0..=50 {
        let now = app.now + 2000;
        let mut tm = TaskMgrState::new(0);
        if matches!(mode, "vong" | "task" | "nen") {
            task.watch(WatchMode::Active {
                page: taskmgr::Page::Processes,
            });
            let data = rx.recv_timeout(Duration::from_secs(15)).unwrap();
            task.watch(WatchMode::Off);
            tm.on_data(now, data, &mut vec![]);
        }
        {
            let cx = Cx::new(&app, 0, ui.ink());
            for frame in [
                show("task").then(|| frames::taskmgr(&cx, &tm)),
                show("settings").then(|| frames::settings(&cx, &Settings::default())),
            ]
            .into_iter()
            .flatten()
            {
                let dialog = Win::window(ui, "Đo", |_| {}).unwrap();
                dialog.set(vec![frame]);
                dialog.visible(true);
                pump();
            }
            if show("term") {
                let mut tabs = Tabs::default();
                tabs.add(String::new());
                let mut screen = Screen::new(Size(80, 24));
                screen.feed(b"Pilune");
                let mut rows = Vec::new();
                pilune::view::term::update(
                    &mut rows,
                    &mut screen,
                    &app.config.terminal.chu,
                    14.,
                    true,
                );
                let term = Win::new(ui, false, |_| {}).unwrap();
                let r = pilune_ui::RectF {
                    w: 800.,
                    h: 500.,
                    ..Default::default()
                };
                term.set(vec![pilune::view::term::frame(
                    &tabs,
                    &rows,
                    cx.theme(),
                    r,
                    18.,
                    now,
                )]);
                term.visible(true);
                pump();
            }
            for (name, place) in [
                ("start", Place::Start),
                ("pill", Place::Panel(Page::Home)),
                ("loi", Place::Panel(Page::Lyrics)),
            ] {
                if !show(name) {
                    continue;
                }
                let home = place == Place::Panel(Page::Home);
                app.on(now, Msg::Do(0, Action::Open(place)));
                app.on(
                    now,
                    Msg::Event(Event::Lyrics(
                        key.clone(),
                        Some(lyrics::parse_lrc("[00:01]Một\n[00:03]Hai")),
                    )),
                );
                win.paging(0, if home { 2 } else { 0 }, |n| {
                    Action::Settings(pilune_core::settings::Do::PillPage(n))
                });
                win.set(frames::pill(&Cx::new(&app, 0, ui.ink()), 1920.));
                win.visible(true);
                pump();
                if home {
                    let (trees, _, _) = win.measure_swipe(10, |page| {
                        app.pill_page = page;
                        frames::pill(&Cx::new(&app, 0, ui.ink()), 1920.).remove(0)
                    });
                    assert_eq!(trees, 1);
                    win.paging(1, 2, |n| {
                        Action::Settings(pilune_core::settings::Do::PillPage(n))
                    });
                    win.set(frames::pill(&Cx::new(&app, 0, ui.ink()), 1920.));
                    app.pill_page = 0;
                    win.paging(0, 0, |_| Action::Dismiss);
                }
                app.on(now, Msg::Do(0, Action::Dismiss));
            }
            if show("alt") {
                app.on(now, Msg::Do(0, Action::Hot(Hot::Switch { back: false })));
                assert!(app.visible_switch().is_some());
                win.set(vec![frames::switch(&Cx::new(&app, 0, ui.ink()), 1920.)]);
                win.visible(true);
                pump();
                app.on(now, Msg::Do(0, Action::Hot(Hot::Cancel)));
                assert!(app.switch.is_none());
            }
            win.set(vec![]);
        }
        drop(tm);
        wait(if turn % 10 == 0 { 600 } else { 40 });
        if turn % 10 == 0 {
            sample(turn, win.layer_bytes());
            assert_eq!(win.layer_bytes(), 0);
        }
    }
    wait(16000);
    sample(51, win.layer_bytes());
    wait(15000);
    sample(52, win.layer_bytes());
    println!("{} ms", start.elapsed().as_millis());
}
