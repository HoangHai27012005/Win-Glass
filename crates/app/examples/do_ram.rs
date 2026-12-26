//! Đo trong tiến trình riêng, không hiện cửa sổ và không chạy hiệu ứng hệ thống.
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
    println!(
        "{stage} {count} {} {handles} {}",
        mem.PrivateUsage / 1024,
        pics.len()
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

fn main() {
    let start = Instant::now();
    let mut pics = Vec::new();
    println!("Nhóm lượt KiB_riêng handle ảnh_sống");
    measure("đầu", 0, &mut pics);
    let ui = Ui::new().unwrap();
    let win = Win::new(&ui, false, |_| {}).unwrap();
    let fake = |_: &str| image(48, 48, 255);
    let mut app = sample::app(&fake);
    let apps = app.apps.clone();
    let media = app.media.clone().unwrap();
    let notice = app.notices[0].clone();
    let walls = sample::coding(&fake).coding.walls.clone().unwrap();
    let mut now = app.now;
    let mut serial = 0;
    for stage in ["cửa_sổ", "bìa", "bảng", "nền", "máy", "tin"] {
        measure(stage, 0, &mut pics);
        let until = start.elapsed() + Duration::from_secs(7);
        for n in 1..=120 {
            if start.elapsed() >= until || start.elapsed() >= Duration::from_secs(45) {
                measure(stage, n - 1, &mut pics);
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
                    list[0].windows[0].id = serial as isize;
                    app.on(now, Msg::Event(Event::Apps(list)));
                }
                "bìa" => {
                    let mut m = media.clone();
                    m.title = serial.to_string();
                    m.cover = Some(pic(320, 320));
                    app.on(now, Msg::Event(Event::Media(Some(m))));
                }
                "bảng" => {
                    app.on(now, Msg::Do(0, Action::Open(Place::Panel(Page::Home))));
                }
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
                "nền" => {}
                _ => win.set(frames::pill(&cx, 1920.)),
            }
            if matches!(stage, "nền" | "bảng") {
                app.on(now + 1, Msg::Do(0, Action::Dismiss));
                win.set(frames::pill(&Cx::new(&app, 0, ui.ink()), 1920.));
            }
            pump();
            if n % 30 == 0 {
                measure(stage, n, &mut pics);
            }
        }
        win.set(vec![]);
        std::thread::sleep(Duration::from_millis(450));
        pump();
        measure("nghỉ", 0, &mut pics);
    }
    drop((app, win, ui));
    pump();
    measure("cuối", 0, &mut pics);
    println!("{} ms", start.elapsed().as_millis());
}
