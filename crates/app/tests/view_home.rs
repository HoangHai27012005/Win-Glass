//! Comprehensive unit, layout, interaction, bilingual, and preview tests for Desktop Home & App Drawer.
//!
//! Set `PILUNE_HOME_OUT=<dir>` to render composited PNG previews onto a dark gradient wallpaper backdrop.

use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex};

static LANG_LOCK: Mutex<()> = Mutex::new(());

use pilune::frames;
use pilune::view::Cx;
use pilune_core::app::{App, Open};
use pilune_core::config::{self, Edge, Edit};
use pilune_core::data::{
    Bitmap, BtDevice, Clip, ClipKind, DeviceKind, Installed, MonitorInfo, Net, Pic, Rect, Timer,
    TimerKind, Volume,
};
use pilune_core::home::{
    AppCategory, ColorBucket, Do, DrawerBg, FolderStyle, HomeConfig, HomeItem, HomeMenuTarget,
    HomePage, HomeWidgetKind, TransitionEffect, WidgetCategory,
};
use pilune_core::lang;
use pilune_core::msg::{Action, Event, Msg, Place};
use pilune_core::sample;
use pilune_core::widget::machine::{BinInfo, Drive, NetSample};
use pilune_core::widget::online::{AirQuality, DayWeather, Forecast, HourWeather, WeatherReport};
use pilune_ui::node::{Key, Kind, Node};
use pilune_ui::{Frame, Ink, Laid, RectF, layout, paint, sample_pic, save_png};

fn make_solid_pic(w: u32, h: u32, r: u8, g: u8, b: u8) -> Pic {
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for _ in 0..(w * h) {
        px.extend_from_slice(&[b, g, r, 255]);
    }
    Pic(Arc::new(Bitmap { w, h, px }))
}

fn make_installed(id: &str, name: &str, exe: &str) -> Installed {
    Installed { id: id.into(), name: name.into(), exe: exe.into(), since: None, loose: false }
}

/// Builds a deterministic sample App with installed apps covering all `AppCategory` variants,
/// pins, icons, weather+AQI, media, todos, timer, AI quotas, and CPU/RAM/GPU metrics.
/// Feeds `Event::Monitors` and `Event::Installed` so `ensure_seeded` runs naturally.
fn make_home_app(ink: &Ink, w: i32, h: i32) -> App {
    let pic = |name: &str| sample_pic(ink, name);
    let mut app = sample::app(&pic);
    app.waiting = false;
    app.config.home = HomeConfig::default();

    // Populate weather + air quality report for Hero header and Weather widget.
    app.config.weather.place = "Hà Nội".into();
    let now = sample::NOW;
    app.widgets.online.weather = Some(WeatherReport {
        lat: 21.0285,
        lon: 105.8542,
        utc_offset: 7 * 3600,
        read_at: now - 120,
        stale: false,
        forecast: Some(Forecast {
            temp: 26.4,
            feels_like: 27.1,
            humidity: 68,
            code: 2,
            is_day: true,
            wind_speed: 11.2,
            wind_dir: 140,
            wind_gusts: 18.0,
            pressure: 1014.0,
            visibility_m: 10_000.0,
            cloud_cover: 42,
            uv: 5.0,
            rain_prob: 20,
            hourly: (0..6)
                .map(|i| HourWeather {
                    time: now + i * 3600,
                    temp: 26.0 - i as f32 * 0.5,
                    code: 2,
                    is_day: i < 4,
                    rain_prob: 15,
                })
                .collect(),
            daily: vec![DayWeather {
                time: now,
                code: 2,
                temp_min: 21.0,
                temp_max: 29.0,
                rain_prob: 25,
                sunrise: now - 25_000,
                sunset: now + 12_000,
                uv_max: 6.5,
            }],
        }),
        air: Some(AirQuality {
            us_aqi: 42,
            pm2_5: 10.2,
            pm10: 18.4,
            ozone: 48.0,
            no2: 14.0,
            so2: 4.0,
            co: 280.0,
            hourly: vec![(now, 42), (now + 3600, 44)],
        }),
    });

    // Active focus timer.
    app.saved.timer = Some(Timer {
        kind: TimerKind::Focus,
        ends_at: now + 15 * 60 + 30,
        total: 25 * 60,
    });

    // Installed apps covering Social, Entertainment, Productivity, Tools.
    let apps = vec![
        // Social
        make_installed("zalo", "Zalo", "Zalo.exe"),
        make_installed("discord", "Discord", "Discord.exe"),
        make_installed("telegram", "Telegram", "Telegram.exe"),
        make_installed("outlook", "Outlook", "OUTLOOK.EXE"),
        // Entertainment
        make_installed("spotify", "Spotify", "Spotify.exe"),
        make_installed("steam:570", "Steam", "steam.exe"),
        make_installed("vlc", "VLC Media Player", "vlc.exe"),
        make_installed("netflix", "Netflix", "Netflix.exe"),
        // Productivity
        make_installed("vscode", "Visual Studio Code", "Code.exe"),
        make_installed("cursor", "Cursor", "Cursor.exe"),
        make_installed("word", "Microsoft Word", "WINWORD.EXE"),
        make_installed("chrome", "Google Chrome", "chrome.exe"),
        make_installed("coccoc", "Cốc Cốc", "browser.exe"),
        make_installed("notion", "Notion", "Notion.exe"),
        make_installed("figma", "Figma", "Figma.exe"),
        // Tools
        make_installed("wt", "Windows Terminal", "wt.exe"),
        make_installed("explorer", "File Explorer", "explorer.exe"),
        make_installed("settings", "Settings", "SystemSettings.exe"),
        make_installed("calc", "Calculator", "calc.exe"),
        make_installed("taskmgr", "Quản lý tác vụ", "Taskmgr.exe"),
        make_installed("7zip", "7-Zip", "7zFM.exe"),
        make_installed("notepad", "Notepad", "notepad.exe"),
    ];

    // Preload deterministic icons (sample_pic + distinct solid hues for color grouping).
    let mut icons: HashMap<String, Pic> = HashMap::new();
    icons.insert("vscode".into(), pic("i-app-vscode"));
    icons.insert("discord".into(), pic("i-app-discord"));
    icons.insert("spotify".into(), pic("i-app-spotify"));
    icons.insert("wt".into(), pic("i-app-terminal"));
    icons.insert("chrome".into(), pic("i-app-edge"));
    icons.insert("steam:570".into(), pic("t-steam"));
    icons.insert("explorer".into(), pic("t-folder"));
    icons.insert("settings".into(), pic("k-settings"));
    icons.insert("cursor".into(), pic("m-cursor"));
    icons.insert("notepad".into(), pic("k-document-text"));
    icons.insert("zalo".into(), make_solid_pic(32, 32, 30, 120, 245)); // Blue
    icons.insert("telegram".into(), make_solid_pic(32, 32, 42, 171, 238)); // Blue
    icons.insert("netflix".into(), make_solid_pic(32, 32, 235, 32, 32)); // Red
    icons.insert("coccoc".into(), make_solid_pic(32, 32, 42, 200, 75)); // Green
    icons.insert("vlc".into(), make_solid_pic(32, 32, 245, 130, 32)); // Orange
    icons.insert("figma".into(), make_solid_pic(32, 32, 165, 70, 240)); // Purple
    icons.insert("word".into(), make_solid_pic(32, 32, 40, 95, 210)); // Blue
    icons.insert("notion".into(), make_solid_pic(32, 32, 120, 120, 128)); // Neutral
    icons.insert("calc".into(), make_solid_pic(32, 32, 130, 135, 145)); // Neutral
    icons.insert("taskmgr".into(), make_solid_pic(32, 32, 24, 180, 110)); // Green
    icons.insert("7zip".into(), make_solid_pic(32, 32, 230, 200, 40)); // Yellow
    icons.insert("outlook".into(), make_solid_pic(32, 32, 20, 115, 225)); // Blue

    app.start.pinned = vec![
        "vscode".into(),
        "chrome".into(),
        "zalo".into(),
        "discord".into(),
        "spotify".into(),
        "wt".into(),
    ];
    app.start.icons = icons;

    // Also include Wi-Fi, Bluetooth, Volume, Drives, Bin, Network, Clipboard & Night light sample data.
    app.net = Net::Wifi(3);
    app.control.radios.wifi = Some(true);
    app.control.radios.bluetooth = Some(true);
    app.control.devices = vec![BtDevice {
        id: "bt-wh1000xm5".into(),
        name: "Sony WH-1000XM5".into(),
        kind: DeviceKind::Headphones,
        connected: true,
        battery: Some(82),
    }];
    app.control.power.night = Some(false);
    app.volume = Volume { level: 65, muted: false };

    const GIB: u64 = 1_073_741_824;
    app.widgets.machine.drives = vec![
        Drive {
            letter: "C:".into(),
            label: "Windows".into(),
            free: 148 * GIB,
            total: 512 * GIB,
            system: true,
        },
        Drive {
            letter: "D:".into(),
            label: "Data".into(),
            free: 618 * GIB,
            total: 1000 * GIB,
            system: false,
        },
    ];
    app.widgets.machine.bin = Some(BinInfo {
        snapshot: Arc::new(Vec::new()),
        items: 14,
        bytes: 1_450_000_000,
    });
    app.widgets.machine.net = Some(NetSample {
        down: 4_850_000,
        up: 620_000,
        rx_total: 12_500_000_000,
        tx_total: 2_300_000_000,
        adapter: "Wi-Fi 6".into(),
        ip: Some("192.168.1.42".into()),
        gateway: Some("192.168.1.1".into()),
        dns: vec!["1.1.1.1".into()],
    });
    app.widgets.machine.down_history = VecDeque::from([
        1_200_000, 1_850_000, 2_400_000, 1_900_000, 3_600_000, 4_200_000, 3_950_000, 5_100_000,
        4_600_000, 4_850_000,
    ]);
    app.coding.clips = vec![
        Clip {
            id: 1,
            kind: ClipKind::Text,
            line: "https://pilune.app/docs".into(),
            thumb: None,
            at: now - 45,
            pinned: true,
        },
        Clip {
            id: 2,
            kind: ClipKind::Text,
            line: "cargo test -p pilune --test view_home".into(),
            thumb: None,
            at: now - 180,
            pinned: false,
        },
        Clip {
            id: 3,
            kind: ClipKind::Text,
            line: "Họp nhóm thiết kế lúc 15:00".into(),
            thumb: None,
            at: now - 600,
            pinned: false,
        },
    ];

    // Fire Monitors and Installed so home_sync_startup and ensure_seeded execute naturally.
    app.on(
        0,
        Msg::Event(Event::Monitors(vec![MonitorInfo {
            rect: Rect { x: 0, y: 0, w, h },
            scale: 1.0,
            hz: 60,
        }])),
    );
    app.on(10, Msg::Event(Event::Installed(apps)));
    app.home.toast = None;
    app
}

fn walk<A>(n: &Node<A>, l: &Laid, f: &mut impl FnMut(&Node<A>, &Laid)) {
    f(n, l);
    if let Kind::Row(k) | Kind::Col(k) | Kind::Stack(k) = &n.kind {
        for (c, cl) in k.iter().zip(&l.kids) {
            walk(c, cl, f);
        }
    }
}

fn collect_texts(frames_list: &[Frame<Action>], ink: &Ink) -> Vec<String> {
    let mut out = Vec::new();
    for f in frames_list {
        let laid = layout(ink, &f.content, f.rect.w, f.rect.h);
        walk(&f.content, &laid, &mut |n, _| {
            if let Kind::Text(s, _) = &n.kind {
                out.push(s.clone());
            }
        });
    }
    out
}

fn walk_ctx<A>(n: &Node<A>, l: &Laid, in_scroll: bool, f: &mut impl FnMut(&Node<A>, &Laid, bool)) {
    f(n, l, in_scroll);
    let next_scroll = in_scroll || n.scroll;
    if let Kind::Row(k) | Kind::Col(k) | Kind::Stack(k) = &n.kind {
        for (c, cl) in k.iter().zip(&l.kids) {
            walk_ctx(c, cl, next_scroll, f);
        }
    }
}

fn is_backdrop_frame(f: &Frame<Action>) -> bool {
    matches!(
        f.id,
        id if id == Key::of("home-backdrop")
            || id == Key::of("folder-backdrop")
            || id == Key::of("widget-picker-backdrop")
            || id == Key::of("home-settings-backdrop")
            || id == Key::of("home-menu-backdrop")
            || id == Key::of("home-quota-backdrop")
            || id == Key::of("drawer-menu-backdrop")
    )
}

fn assert_no_frame_overlaps(frames_list: &[Frame<Action>], scene: &str) {
    let visible: Vec<&Frame<Action>> = frames_list.iter().filter(|f| !is_backdrop_frame(f)).collect();
    for i in 0..visible.len() {
        let a = visible[i];
        let (ax0, ay0, ax1, ay1) = (a.rect.x, a.rect.y, a.rect.x + a.rect.w, a.rect.y + a.rect.h);
        for b in &visible[i + 1..] {
            let (bx0, by0, bx1, by1) = (b.rect.x, b.rect.y, b.rect.x + b.rect.w, b.rect.y + b.rect.h);
            assert!(
                !(ax1 > bx0 + 0.5 && bx1 > ax0 + 0.5 && ay1 > by0 + 0.5 && by1 > ay0 + 0.5),
                "{scene}: frames {:?} ({:?}) and {:?} ({:?}) overlap by >0.5px",
                a.id,
                a.rect,
                b.id,
                b.rect
            );
        }
    }
}

fn check_frames_geometry(ink: &Ink, frames_list: &[Frame<Action>], sw: f32, sh: f32, scene: &str) {
    assert!(!frames_list.is_empty(), "{scene}: must emit at least one frame");
    for f in frames_list {
        assert!(
            f.rect.x >= -0.5 && f.rect.x + f.rect.w <= sw + 0.5,
            "{scene}: frame {:?} overflows horizontally: {:?} vs screen {sw}",
            f.id,
            f.rect
        );
        assert!(
            f.rect.y >= -0.5 && f.rect.y + f.rect.h <= sh + 0.5,
            "{scene}: frame {:?} overflows vertically: {:?} vs screen {sh}",
            f.id,
            f.rect
        );

        let laid = layout(ink, &f.content, f.rect.w, f.rect.h);
        walk_ctx(&f.content, &laid, false, &mut |n, l, in_scroll| {
            assert!(
                l.rect.x + l.rect.w <= laid.rect.w + 0.5,
                "{scene} ({:?}): node {:?} overflows horizontally: {:?} > {:.1}",
                f.id,
                n.label,
                l.rect,
                laid.rect.w
            );
            if !in_scroll {
                assert!(
                    l.rect.y + l.rect.h <= laid.rect.h + 0.5,
                    "{scene} ({:?}): node {:?} overflows vertically: {:?} > {:.1}",
                    f.id,
                    n.label,
                    l.rect,
                    laid.rect.h
                );
            }
            if !n.on.is_empty() && n.label.is_some() {
                assert!(
                    l.rect.w >= 27.99 && l.rect.h >= 27.99,
                    "{scene} ({:?}): interactive target {:?} smaller than 28x28 ({:.2}x{:.2})",
                    f.id,
                    n.label,
                    l.rect.w,
                    l.rect.h
                );
            }
            if let Kind::Text(s, _) = &n.kind {
                assert!(
                    !s.contains('—'),
                    "{scene} ({:?}): em-dash forbidden in UI text: {s}",
                    f.id
                );
            }
        });
    }
}

fn check_frames(ink: &Ink, frames_list: &[Frame<Action>], sw: f32, sh: f32, scene: &str) {
    check_frames_geometry(ink, frames_list, sw, sh, scene);
    assert_no_frame_overlaps(frames_list, scene);
}

fn blit_over(dst: &mut Bitmap, src: &Bitmap, ox: i32, oy: i32) {
    let pw = dst.w as i32;
    let ph = dst.h as i32;
    for sy in 0..src.h {
        let dy = oy + sy as i32;
        if dy < 0 || dy >= ph {
            continue;
        }
        for sx in 0..src.w {
            let dx = ox + sx as i32;
            if dx < 0 || dx >= pw {
                continue;
            }
            let si = ((sy * src.w + sx) * 4) as usize;
            let di = ((dy as u32 * dst.w + dx as u32) * 4) as usize;
            let sa = src.px[si + 3] as u32;
            let inv = 255 - sa;
            for c in 0..3 {
                let v = src.px[si + c] as u32 + (dst.px[di + c] as u32 * inv + 127) / 255;
                dst.px[di + c] = v.min(255) as u8;
            }
            dst.px[di + 3] = 255;
        }
    }
}

fn paint_frame(ink: &Ink, f: &Frame<Action>) -> Bitmap {
    let mut node = f.content.clone();
    if node.fill.is_none() && !frames::is_clear(&f.fill) {
        node.fill = Some(f.fill.clone());
    }
    if node.radius == 0.0 {
        node.radius = f.radius[0].max(f.radius[2]);
    }
    let laid = layout(ink, &node, f.rect.w, f.rect.h);
    paint(ink, &node, &laid, 1.0)
}

fn make_wallpaper_canvas(w: u32, h: u32) -> Bitmap {
    let mut px = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let ty = y as f32 / h.max(1) as f32;
        for x in 0..w {
            let tx = x as f32 / w.max(1) as f32;
            // Smooth deep indigo -> slate -> subtle warm horizon glow.
            let r = (14.0 + 36.0 * tx + 22.0 * (1.0 - ty) * tx).clamp(0.0, 255.0) as u8;
            let g = (18.0 + 28.0 * ty + 18.0 * (1.0 - tx)).clamp(0.0, 255.0) as u8;
            let b = (34.0 + 54.0 * (1.0 - ty) + 20.0 * tx).clamp(0.0, 255.0) as u8;
            let i = ((y * w + x) * 4) as usize;
            px[i] = b;
            px[i + 1] = g;
            px[i + 2] = r;
            px[i + 3] = 255;
        }
    }
    Bitmap { w, h, px }
}

fn maybe_save_scene(ink: &Ink, name: &str, sw: f32, sh: f32, layers: &[&[Frame<Action>]]) {
    let Ok(dir) = std::env::var("PILUNE_HOME_OUT") else {
        return;
    };
    let out = Path::new(&dir);
    std::fs::create_dir_all(out).unwrap();
    let mut canvas = make_wallpaper_canvas(sw.round() as u32, sh.round() as u32);
    for list in layers {
        for f in *list {
            let bmp = paint_frame(ink, f);
            blit_over(&mut canvas, &bmp, f.rect.x.round() as i32, f.rect.y.round() as i32);
        }
    }
    save_png(&canvas, &out.join(format!("{name}.png"))).unwrap();
}

#[test]
fn home_screen_layout_1920_and_1366() {
    let _guard = LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    lang::set_english(false);
    let ink = Ink::new().unwrap();

    for (sw, sh, tag) in [(1920.0_f32, 1080.0_f32, "1920"), (1366.0_f32, 768.0_f32, "1366")] {
        let mut app = make_home_app(&ink, sw as i32, sh as i32);
        assert!(app.home.seeded && app.home.seeded_apps, "{tag}: ensure_seeded must run");
        assert!(app.config.home.pages.len() >= 2, "{tag}: rich app list should seed page 2");

        // 1. Page 0 normal mode
        let cx = Cx::new(&app, 0, &ink);
        let p0 = frames::home_screen(&cx, sw, sh);
        check_frames(&ink, &p0, sw, sh, &format!("home-p0-{tag}"));
        let has_id = |list: &[Frame<Action>], k: Key| list.iter().any(|f| f.id == k);
        assert!(has_id(&p0, Key::of("home-hero")), "{tag}: missing hero header");
        assert!(has_id(&p0, Key::of("home-search-pill")), "{tag}: missing search pill");
        assert!(has_id(&p0, Key::of("home-page-dots")), "{tag}: missing page dots");
        assert!(has_id(&p0, Key::of("home-dock")), "{tag}: missing dock");
        let p0_items = &app.config.home.pages[0].items;
        let has_folder_p0 = p0_items.iter().any(|it| match it {
            HomeItem::Folder { id, .. } => has_id(&p0, Key::at("home-folder", id.as_str())),
            _ => false,
        });
        let has_widget_p0 = p0_items.iter().any(|it| match it {
            HomeItem::Widget { id, .. } => has_id(&p0, Key::at("home-widget", id.as_str())),
            _ => false,
        });
        assert!(has_folder_p0, "{tag}: missing large folder on p0");
        assert!(has_widget_p0, "{tag}: missing widgets on p0");

        let p0_text = collect_texts(&p0, &ink).join("|");
        assert!(p0_text.contains("14:05"), "{tag}: Hero clock missing: {p0_text}");
        assert!(p0_text.contains("AQI 42") || p0_text.contains("26°"), "{tag}: Hero weather missing: {p0_text}");

        if tag == "1920" {
            let (bar_frames, _) = frames::bar(&cx, sw);
            maybe_save_scene(&ink, "home_p1_1920", sw, sh, &[&p0, &bar_frames]);
        } else {
            let (bar_frames, _) = frames::bar(&cx, sw);
            maybe_save_scene(&ink, "home_1366", sw, sh, &[&p0, &bar_frames]);
        }

        // 2. Page 1 (Large category folders)
        app.on(20, Msg::Do(0, Action::Home(Do::Page(1))));
        let p1 = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
        check_frames(&ink, &p1, sw, sh, &format!("home-p1-{tag}"));
        let has_folder_p1 = app.config.home.pages[1].items.iter().any(|it| match it {
            HomeItem::Folder { id, .. } => has_id(&p1, Key::at("home-folder", id.as_str())),
            _ => false,
        });
        assert!(has_folder_p1, "{tag}: page 1 should have large folders");
        if tag == "1920" {
            let (bar_frames, _) = frames::bar(&Cx::new(&app, 0, &ink), sw);
            maybe_save_scene(&ink, "home_p2_1920", sw, sh, &[&p1, &bar_frames]);
        }

        // 3. Bottom bar mode: Dock hidden, Search Pill clears bottom bar
        app.on(30, Msg::Do(0, Action::Home(Do::Page(0))));
        app.config.bar.position = Edge::Bottom;
        let bar_h = frames::bar_strip(&app.config).abs();
        let bottom_frames = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
        check_frames(&ink, &bottom_frames, sw, sh, &format!("home-bottom-{tag}"));
        assert!(!has_id(&bottom_frames, Key::of("home-dock")), "{tag}: dock must be hidden when bar is bottom");
        let sp = bottom_frames.iter().find(|f| f.id == Key::of("home-search-pill")).unwrap();
        assert!(
            sp.rect.y + sp.rect.h <= sh - bar_h + 0.5,
            "{tag}: search pill {:?} overlaps bottom bar height {bar_h}",
            sp.rect
        );
        if tag == "1920" {
            let (bar_frames, _) = frames::bar(&Cx::new(&app, 0, &ink), sw);
            maybe_save_scene(&ink, "home_bottom_1920", sw, sh, &[&bottom_frames, &bar_frames]);
        }
        app.config.bar.position = Edge::Top;

        // 4. Edit mode + 2 selected apps
        app.on(40, Msg::Do(0, Action::Home(Do::ToggleEdit(true))));
        assert!(app.home.editing, "{tag}: edit mode should be on");
        let edit_frames = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
        check_frames(&ink, &edit_frames, sw, sh, &format!("home-edit-{tag}"));
        let edit_text = collect_texts(&edit_frames, &ink);
        for must in ["Trang", "Hoàn tất", "Hình nền", "Thêm app", "Tiện ích", "Cài đặt"] {
            assert!(edit_text.iter().any(|t| t == must), "{tag}: edit mode missing '{must}': {edit_text:?}");
        }

        let two_apps: Vec<String> = app.config.home.pages[0]
            .items
            .iter()
            .filter_map(|it| match it {
                HomeItem::App { id } => Some(id.clone()),
                _ => None,
            })
            .take(2)
            .collect();
        assert_eq!(two_apps.len(), 2, "{tag}: need 2 seeded apps on page 0");
        app.on(45, Msg::Do(0, Action::Home(Do::ToggleSelect(two_apps[0].clone()))));
        app.on(46, Msg::Do(0, Action::Home(Do::ToggleSelect(two_apps[1].clone()))));
        let sel_frames = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
        check_frames(&ink, &sel_frames, sw, sh, &format!("home-edit-sel-{tag}"));
        assert!(has_id(&sel_frames, Key::of("home-select-bar")), "{tag}: missing selection bar");
        let sel_text = collect_texts(&sel_frames, &ink).join("|");
        assert!(sel_text.contains("Gộp thư mục") && sel_text.contains("Xóa"), "{tag}: selection bar missing buttons: {sel_text}");
        if tag == "1920" {
            let (bar_frames, _) = frames::bar(&Cx::new(&app, 0, &ink), sw);
            maybe_save_scene(&ink, "home_edit_1920", sw, sh, &[&sel_frames, &bar_frames]);
        }

        // 5. hide_labels = true
        app.on(50, Msg::Do(0, Action::Home(Do::ToggleEdit(false))));
        app.on(51, Msg::Do(0, Action::Home(Do::ToggleHideLabels(true))));
        let nl_frames = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
        check_frames(&ink, &nl_frames, sw, sh, &format!("home-hide-labels-{tag}"));
        let p0_items = &app.config.home.pages[0].items;
        for it in p0_items {
            if let HomeItem::Folder { id, .. } = it {
                assert!(
                    !has_id(&nl_frames, Key::at("home-folder-lbl", id.as_str())),
                    "{tag}: folder label frame should be hidden for {id}"
                );
            }
            if let HomeItem::App { id } = it
                && let Some(f) = nl_frames.iter().find(|f| f.id == Key::at("home-app", id.as_str()))
            {
                let t = collect_texts(std::slice::from_ref(f), &ink);
                // App icon falls back to 1-char initial only if icon missing; no app name pill should exist.
                assert!(
                    t.iter().all(|s| s.chars().count() <= 1),
                    "{tag}: app label should be hidden when hide_labels=true, got {t:?}"
                );
            }
        }
    }
}

#[test]
fn home_overlays_and_folder_interactions() {
    let _guard = LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    lang::set_english(false);
    let ink = Ink::new().unwrap();
    let (sw, sh) = (1920.0_f32, 1080.0_f32);
    let anchor = RectF::default();
    let mut app = make_home_app(&ink, sw as i32, sh as i32);

    // 1. Folder overlay: open, rename, add picker (search -> stage -> confirm), remove down to 0
    let fid = app.config.home.pages[0]
        .items
        .iter()
        .find_map(|it| match it {
            HomeItem::Folder { id, .. } => Some(id.clone()),
            _ => None,
        })
        .expect("seeded folder on page 0");

    app.on(10, Msg::Do(0, Action::Home(Do::OpenFolder(fid.clone()))));
    assert_eq!(app.open.as_ref().map(|o| &o.place), Some(&Place::Folder(fid.clone())));
    let home_bg = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
    let f_open = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::Folder(fid.clone()), sw, anchor);
    check_frames(&ink, &f_open, sw, sh, "folder-open");
    maybe_save_scene(&ink, "folder_overlay", sw, sh, &[&home_bg, &f_open]);

    // Rename start -> type -> save
    app.on(20, Msg::Do(0, Action::Home(Do::FolderRenameStart)));
    assert!(app.home.folder_renaming);
    let f_ren = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::Folder(fid.clone()), sw, anchor);
    check_frames(&ink, &f_ren, sw, sh, "folder-renaming");
    app.on(21, Msg::Do(0, Action::Home(Do::FolderRenameType("Ứng dụng hay".into()))));
    app.on(22, Msg::Do(0, Action::Home(Do::FolderRenameSave)));
    assert!(!app.home.folder_renaming);
    let (_, name, _, _) = pilune_core::home::HomeState::find_folder(&app.config.home, &fid).unwrap();
    assert_eq!(name, "Ứng dụng hay");

    // Add-app picker: toggle -> search -> stage -> confirm
    app.on(30, Msg::Do(0, Action::Home(Do::FolderAddToggle)));
    assert!(app.home.folder_adding);
    app.on(31, Msg::Do(0, Action::Home(Do::FolderAddSearch("".into()))));
    let existing: Vec<String> = pilune_core::home::HomeState::find_folder(&app.config.home, &fid).unwrap().3.to_vec();
    let candidate = app
        .start
        .apps
        .iter()
        .find(|a| !existing.contains(&a.id))
        .expect("at least one candidate app not in folder")
        .id
        .clone();
    let cand_query = app.start.apps.iter().find(|a| a.id == candidate).unwrap().name.clone();
    app.on(32, Msg::Do(0, Action::Home(Do::FolderAddSearch(cand_query))));
    let f_pick = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::Folder(fid.clone()), sw, anchor);
    check_frames(&ink, &f_pick, sw, sh, "folder-add-picker");
    app.on(33, Msg::Do(0, Action::Home(Do::FolderAddStage(candidate.clone()))));
    assert!(app.home.folder_pick_staged.contains(&candidate));
    app.on(34, Msg::Do(0, Action::Home(Do::FolderAddConfirm(fid.clone()))));
    assert!(!app.home.folder_adding);
    let after_add = pilune_core::home::HomeState::find_folder(&app.config.home, &fid).unwrap().3.to_vec();
    assert!(after_add.contains(&candidate), "confirmed app must be inside folder");

    // Remove apps until 0 remain -> verify auto-close / unwrap behavior!
    let all_in_folder = after_add.clone();
    for (i, aid) in all_in_folder.iter().enumerate() {
        app.on(40 + i as u64, Msg::Do(0, Action::Home(Do::FolderRemoveApp(fid.clone(), aid.clone()))));
    }
    let remaining_after = pilune_core::home::HomeState::find_folder(&app.config.home, &fid)
        .map(|(_, _, _, a)| a.len())
        .unwrap_or(0);
    assert_eq!(remaining_after, 0, "all apps should be removed from folder");
    let f_empty = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::Folder(fid.clone()), sw, anchor);
    check_frames(&ink, &f_empty, sw, sh, "folder-empty");
    // NOTE: check whether core auto-closes or unwraps empty folders (reported if still open).
    let still_open_empty = matches!(&app.open, Some(Open { place: Place::Folder(open_id), .. }) if open_id == &fid);
    assert!(
        !still_open_empty,
        "FolderRemoveApp removed the last app (0 remaining) but Place::Folder({fid}) stayed open without auto-closing or removing empty folder"
    );

    // 2. WidgetPicker: all 6 categories / 12 widgets, AddWidget increases item count
    app.on(100, Msg::Do(0, Action::Open(Place::WidgetPicker)));
    let wp = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::WidgetPicker, sw, anchor);
    check_frames(&ink, &wp, sw, sh, "widget-picker");
    let wp_texts = collect_texts(&wp, &ink);
    for cat in WidgetCategory::ALL {
        assert!(wp_texts.iter().any(|t| t == cat.name()), "WidgetPicker missing category {}", cat.name());
    }
    for kind in HomeWidgetKind::ALL {
        assert!(wp_texts.iter().any(|t| t == kind.name()), "WidgetPicker missing widget {}", kind.name());
    }
    maybe_save_scene(&ink, "widget_picker", sw, sh, &[&home_bg, &wp]);

    let before_count = app.config.home.pages[0].items.len();
    app.on(105, Msg::Do(0, Action::Home(Do::AddWidget(HomeWidgetKind::WeatherCard))));
    assert_eq!(app.config.home.pages[0].items.len(), before_count + 1);

    // Duplicate AddWidget on same page must be blocked and show Remove button in WidgetPicker.
    let wp_dup = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::WidgetPicker, sw, anchor);
    check_frames(&ink, &wp_dup, sw, sh, "widget-picker-dup");
    let wp_dup_texts = collect_texts(&wp_dup, &ink);
    assert!(wp_dup_texts.iter().any(|t| t == "Gỡ"), "WidgetPicker must show Remove button for widget already on page");
    app.on(106, Msg::Do(0, Action::Home(Do::AddWidget(HomeWidgetKind::WeatherCard))));
    assert_eq!(app.config.home.pages[0].items.len(), before_count + 1, "duplicate widget on same page must be blocked");
    assert!(app.home.toast.is_some(), "blocked duplicate widget should show toast");
    app.on(107, Msg::Do(0, Action::Home(Do::RemoveWidgetKindOnPage(HomeWidgetKind::WeatherCard))));
    assert_eq!(app.config.home.pages[0].items.len(), before_count);

    // 3. HomeSettings: render, toggle all settings, verify lock_layout guard
    app.on(110, Msg::Do(0, Action::Open(Place::HomeSettings)));
    let hs = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::HomeSettings, sw, anchor);
    check_frames(&ink, &hs, sw, sh, "home-settings");
    maybe_save_scene(&ink, "home_settings", sw, sh, &[&home_bg, &hs]);

    app.on(111, Msg::Do(0, Action::Home(Do::ToggleSearch(false))));
    assert!(!app.config.home.show_search);
    app.on(112, Msg::Do(0, Action::Home(Do::ToggleHideLabels(true))));
    assert!(app.config.home.hide_labels);
    app.on(113, Msg::Do(0, Action::Home(Do::ToggleAutoFill(false))));
    assert!(!app.config.home.auto_fill);
    app.on(114, Msg::Do(0, Action::Home(Do::ToggleHideDesktopIcons(false))));
    assert!(!app.config.home.hide_desktop_icons);
    let tr0 = app.config.home.transition;
    app.on(115, Msg::Do(0, Action::Home(Do::CycleTransition)));
    assert_eq!(app.config.home.transition, tr0.next());

    // Lock layout -> RemoveItem & AddPage blocked, unlock still allowed
    app.on(120, Msg::Do(0, Action::Home(Do::ToggleLockLayout(true))));
    assert!(app.config.home.lock_layout);
    let pages_before = app.config.home.pages.len();
    let items_before = app.config.home.pages[0].items.len();
    let some_item_id = app.config.home.pages[0].items[0].item_id().to_string();
    app.on(121, Msg::Do(0, Action::Home(Do::AddPage)));
    assert_eq!(app.config.home.pages.len(), pages_before, "lock_layout must block AddPage");
    app.on(122, Msg::Do(0, Action::Home(Do::RemoveItem(some_item_id))));
    assert_eq!(app.config.home.pages[0].items.len(), items_before, "lock_layout must block RemoveItem");
    app.on(123, Msg::Do(0, Action::Home(Do::ToggleLockLayout(false))));
    assert!(!app.config.home.lock_layout, "must allow unlocking lock_layout");
}

#[test]
fn drawer_overlay_and_interactions() {
    let _guard = LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    lang::set_english(false);
    let ink = Ink::new().unwrap();
    let (sw, sh) = (1920.0_f32, 1080.0_f32);
    let anchor = RectF::default();
    let mut app = make_home_app(&ink, sw as i32, sh as i32);
    let home_bg = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);

    app.on(10, Msg::Do(0, Action::Open(Place::Drawer)));

    // Home bottom chrome must be hidden while Drawer is open on the same monitor.
    let home_under_drawer = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
    check_frames(&ink, &home_under_drawer, sw, sh, "home-under-drawer");
    for hidden in ["home-dock", "home-page-dots", "home-search-pill"] {
        assert!(
            !home_under_drawer.iter().any(|f| f.id == Key::of(hidden)),
            "Home chrome '{hidden}' must be hidden while Drawer is open"
        );
    }

    // Render in Auto, Dark, Light
    for (bg, save_name) in [
        (DrawerBg::Auto, None),
        (DrawerBg::Dark, Some("drawer_dark")),
        (DrawerBg::Light, Some("drawer_light")),
    ] {
        app.on(15, Msg::Do(0, Action::Home(Do::DrawerBg(bg))));
        let dr = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::Drawer, sw, anchor);
        check_frames(&ink, &dr, sw, sh, &format!("drawer-{bg:?}"));
        if bg == DrawerBg::Dark {
            // Verify continuous grid (no per-letter section header rows) while keeping Key::at("drawer-letter", ...) anchors.
            let mut has_letter_anchor = false;
            let mut letter_headers = Vec::new();
            let root = &dr[0];
            let laid = layout(&ink, &root.content, root.rect.w, root.rect.h);
            walk(&root.content, &laid, &mut |n, _| {
                if n.key == Some(Key::at("drawer-letter", 'Z')) {
                    has_letter_anchor = true;
                }
                if let Kind::Text(s, ts) = &n.kind
                    && s.len() == 1
                    && s.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                    && n.label.is_none()
                    && ts.size >= 14.5
                {
                    // A-Z rail letters are interactive buttons inside rows/cols with labels on the parent button,
                    // whereas section header rows have standalone non-interactive letter text of size >= 15.
                    letter_headers.push(s.clone());
                }
            });
            assert!(has_letter_anchor, "Drawer continuous grid must keep Key::at(\"drawer-letter\", 'Z') anchor");
            assert!(letter_headers.is_empty(), "Drawer should not emit per-letter section headers: {letter_headers:?}");
        }
        if let Some(name) = save_name {
            maybe_save_scene(&ink, name, sw, sh, &[&home_bg, &dr]);
        }
    }
    app.on(20, Msg::Do(0, Action::Home(Do::DrawerBg(DrawerBg::Dark))));

    // Switch all category tabs
    for cat in AppCategory::ALL {
        app.on(25, Msg::Do(0, Action::Home(Do::DrawerTab(cat))));
        let dr = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::Drawer, sw, anchor);
        check_frames(&ink, &dr, sw, sh, &format!("drawer-tab-{cat:?}"));
    }
    app.on(26, Msg::Do(0, Action::Home(Do::DrawerTab(AppCategory::All))));

    // Search Vietnamese without accents
    for (q, want) in [("coc coc", "Cốc Cốc"), ("quan ly", "Quản lý tác vụ")] {
        app.on(30, Msg::Do(0, Action::Home(Do::DrawerType(q.into()))));
        let dr = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::Drawer, sw, anchor);
        check_frames(&ink, &dr, sw, sh, &format!("drawer-search-{q}"));
        let texts = collect_texts(&dr, &ink);
        assert!(texts.iter().any(|t| t == want), "search '{q}' should match '{want}', got {texts:?}");
    }
    app.on(31, Msg::Do(0, Action::Home(Do::DrawerType(String::new()))));

    // A-Z jump
    app.on(35, Msg::Do(0, Action::Home(Do::DrawerLetter('Z'))));
    assert_eq!(app.home.drawer_letter, Some('Z'));
    let dr_az = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::Drawer, sw, anchor);
    check_frames(&ink, &dr_az, sw, sh, "drawer-az-Z");

    // Color grouping & filter
    app.on(40, Msg::Do(0, Action::Home(Do::DrawerGroupColor(true))));
    app.on(41, Msg::Do(0, Action::Home(Do::DrawerColorFilter(Some(ColorBucket::Blue)))));
    let dr_col = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::Drawer, sw, anchor);
    check_frames(&ink, &dr_col, sw, sh, "drawer-color-blue");
    let blue_texts = collect_texts(&dr_col, &ink);
    assert!(blue_texts.iter().any(|t| t == "Zalo"), "Blue filter should include Zalo: {blue_texts:?}");
    app.on(42, Msg::Do(0, Action::Home(Do::DrawerColorFilter(None))));
    app.on(43, Msg::Do(0, Action::Home(Do::DrawerGroupColor(false))));

    // Context menu open/close
    app.on(50, Msg::Do(0, Action::Home(Do::DrawerMenu(Some("vscode".into())))));
    let dr_menu = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::Drawer, sw, anchor);
    check_frames_geometry(&ink, &dr_menu, sw, sh, "drawer-menu");
    if let Some(sep) = dr_menu.iter().position(|f| f.id == Key::of("drawer-menu-backdrop")) {
        assert_no_frame_overlaps(&dr_menu[..sep], "drawer-menu-below");
        assert_no_frame_overlaps(&dr_menu[sep + 1..], "drawer-menu-above");
    } else {
        assert_no_frame_overlaps(&dr_menu, "drawer-menu");
    }
    assert!(dr_menu.iter().any(|f| f.id == Key::at("drawer-menu-card", "vscode")));
    app.on(51, Msg::Do(0, Action::Home(Do::DrawerMenu(None))));
    assert!(app.home.drawer_menu.is_none());

    // Drawer settings open/close
    app.on(60, Msg::Do(0, Action::Home(Do::DrawerSettings(true))));
    let dr_set = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::Drawer, sw, anchor);
    check_frames(&ink, &dr_set, sw, sh, "drawer-settings");
    let set_texts = collect_texts(&dr_set, &ink);
    assert!(set_texts.iter().any(|t| t == "Cài đặt ngăn ứng dụng"));
    app.on(61, Msg::Do(0, Action::Home(Do::DrawerSettings(false))));
    assert!(!app.home.drawer_settings);
}

#[test]
fn home_bilingual_vi_en() {
    let _guard = LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let ink = Ink::new().unwrap();
    let (sw, sh) = (1920.0_f32, 1080.0_f32);
    let anchor = RectF::default();

    for english in [false, true] {
        lang::set_english(english);
        let mut app = make_home_app(&ink, sw as i32, sh as i32);
        let tag = if english { "en" } else { "vi" };

        // Home normal
        let h_frames = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
        check_frames(&ink, &h_frames, sw, sh, &format!("i18n-home-{tag}"));
        let h_text = collect_texts(&h_frames, &ink);
        assert!(h_text.iter().any(|t| t == if english { "Search..." } else { "Tìm kiếm..." }));

        // Edit mode
        app.on(10, Msg::Do(0, Action::Home(Do::ToggleEdit(true))));
        let e_frames = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
        check_frames(&ink, &e_frames, sw, sh, &format!("i18n-edit-{tag}"));
        let e_text = collect_texts(&e_frames, &ink);
        assert!(e_text.iter().any(|t| t == if english { "Done" } else { "Hoàn tất" }));
        app.on(11, Msg::Do(0, Action::Home(Do::ToggleEdit(false))));

        // Folder
        let fid = app.config.home.pages[0]
            .items
            .iter()
            .find_map(|it| match it {
                HomeItem::Folder { id, .. } => Some(id.clone()),
                _ => None,
            })
            .unwrap();
        let f_frames = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::Folder(fid), sw, anchor);
        check_frames(&ink, &f_frames, sw, sh, &format!("i18n-folder-{tag}"));

        // WidgetPicker
        let wp = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::WidgetPicker, sw, anchor);
        check_frames(&ink, &wp, sw, sh, &format!("i18n-widgets-{tag}"));
        let wp_text = collect_texts(&wp, &ink);
        assert!(wp_text.iter().any(|t| t == if english { "Add widgets" } else { "Thêm tiện ích" }));

        // HomeSettings
        let hs = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::HomeSettings, sw, anchor);
        check_frames(&ink, &hs, sw, sh, &format!("i18n-settings-{tag}"));
        let hs_text = collect_texts(&hs, &ink);
        assert!(hs_text.iter().any(|t| t == if english { "Home settings" } else { "Cài đặt Màn hình chính" }));

        // Drawer
        let dr = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::Drawer, sw, anchor);
        check_frames(&ink, &dr, sw, sh, &format!("i18n-drawer-{tag}"));
        let dr_text = collect_texts(&dr, &ink);
        assert!(dr_text.iter().any(|t| t == if english { "All" } else { "Tất cả" }));

        // New 7 widgets showcase page bilingual check
        app.config.home.pages.push(HomePage {
            id: "p-new-widgets".into(),
            items: vec![
                HomeItem::Widget { id: "nw-sug".into(), kind: HomeWidgetKind::SuggestedApps },
                HomeItem::Widget { id: "nw-sto".into(), kind: HomeWidgetKind::StorageCard },
                HomeItem::Widget { id: "nw-net".into(), kind: HomeWidgetKind::NetworkCard },
                HomeItem::Widget { id: "nw-vol".into(), kind: HomeWidgetKind::VolumeCard },
                HomeItem::Widget { id: "nw-clip".into(), kind: HomeWidgetKind::ClipboardCard },
                HomeItem::Widget { id: "nw-snap".into(), kind: HomeWidgetKind::QuickSnap },
                HomeItem::Widget { id: "nw-bt".into(), kind: HomeWidgetKind::QuickBluetooth },
            ],
            ..Default::default()
        });
        let last_pg = app.config.home.pages.len() - 1;
        app.on(20, Msg::Do(0, Action::Home(Do::Page(last_pg))));
        let nw_frames = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
        check_frames(&ink, &nw_frames, sw, sh, &format!("i18n-new-widgets-{tag}"));
        let nw_text = collect_texts(&nw_frames, &ink);
        for want in if english {
            ["Drives", "Network", "Volume", "Clipboard", "Bluetooth"]
        } else {
            ["Ổ đĩa", "Mạng", "Âm lượng", "Kho tạm", "Bluetooth"]
        } {
            assert!(
                nw_text.iter().any(|t| t.contains(want)),
                "{tag}: new widgets missing '{want}': {nw_text:?}"
            );
        }

        // HomeMenu bilingual check (Empty, App, Folder, Widget)
        let menu_targets = [
            HomeMenuTarget::Empty,
            HomeMenuTarget::App("vscode".into()),
            HomeMenuTarget::Folder(
                app.config.home.pages[0]
                    .items
                    .iter()
                    .find_map(|it| match it {
                        HomeItem::Folder { id, .. } => Some(id.clone()),
                        _ => None,
                    })
                    .unwrap(),
            ),
            HomeMenuTarget::Widget { id: "nw-sto".into(), kind: HomeWidgetKind::StorageCard },
        ];
        for (idx, target) in menu_targets.into_iter().enumerate() {
            app.on(30 + idx as u64, Msg::Do(0, Action::Home(Do::OpenContextMenu(target.clone()))));
            let hm = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::HomeMenu, sw, anchor);
            check_frames(&ink, &hm, sw, sh, &format!("i18n-home-menu-{idx}-{tag}"));
            let hm_text = collect_texts(&hm, &ink);
            if matches!(target, HomeMenuTarget::Empty) {
                assert!(
                    hm_text.iter().any(|t| t == if english { "Add widgets" } else { "Thêm tiện ích" }),
                    "{tag}: HomeMenu Empty missing add widgets item: {hm_text:?}"
                );
            }
        }
    }

    lang::set_english(false);
}

#[test]
fn home_all_19_widgets_and_new_showcase() {
    let _guard = LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    lang::set_english(false);
    let ink = Ink::new().unwrap();
    let (sw, sh) = (1920.0_f32, 1080.0_f32);
    let mut app = make_home_app(&ink, sw as i32, sh as i32);

    // Showcase page with all 7 new widgets
    let new_kinds = [
        HomeWidgetKind::SuggestedApps,
        HomeWidgetKind::StorageCard,
        HomeWidgetKind::NetworkCard,
        HomeWidgetKind::VolumeCard,
        HomeWidgetKind::ClipboardCard,
        HomeWidgetKind::QuickSnap,
        HomeWidgetKind::QuickBluetooth,
    ];
    app.config.home.pages = vec![HomePage {
        id: "p-new-showcase".into(),
        items: new_kinds
            .iter()
            .enumerate()
            .map(|(i, k)| HomeItem::Widget { id: format!("new-w-{i}"), kind: *k })
            .collect(),
        ..Default::default()
    }];
    app.home.page = 0;
    let cx = Cx::new(&app, 0, &ink);
    let showcase = frames::home_screen(&cx, sw, sh);
    check_frames(&ink, &showcase, sw, sh, "home-widgets-new");
    let text = collect_texts(&showcase, &ink).join("|");
    assert!(text.contains("C:") && text.contains("D:"), "StorageCard should show sample drives: {text}");
    assert!(text.contains("14"), "StorageCard should show bin item count: {text}");
    assert!(text.contains("Wi-Fi 6") || text.contains("↓"), "NetworkCard should show live network sample: {text}");
    assert!(text.contains("65%"), "VolumeCard should show volume 65%: {text}");
    assert!(text.contains("pilune.app") || text.contains("Họp nhóm"), "ClipboardCard should show sample clips: {text}");
    assert!(text.contains("Bluetooth"), "QuickBluetooth should show Bluetooth label: {text}");
    let (bar_frames, _) = frames::bar(&cx, sw);
    maybe_save_scene(&ink, "home_widgets_new", sw, sh, &[&showcase, &bar_frames]);

    // Verify all 19 widgets individually render cleanly with no overlap, overflow, em-dash, or tiny targets.
    assert_eq!(HomeWidgetKind::ALL.len(), 19);
    for kind in HomeWidgetKind::ALL {
        app.config.home.pages = vec![HomePage {
            id: "p-single".into(),
            items: vec![HomeItem::Widget { id: format!("solo-{}", kind.key_name()), kind }],
            ..Default::default()
        }];
        app.home.page = 0;
        let frames_one = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
        check_frames(&ink, &frames_one, sw, sh, &format!("widget-solo-{kind:?}"));
        assert!(
            frames_one.iter().any(|f| f.id == Key::at("home-widget", format!("solo-{}", kind.key_name()))),
            "widget {kind:?} failed to render on page"
        );
    }
}

#[test]
fn home_context_menu_all_targets() {
    let _guard = LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    lang::set_english(false);
    let ink = Ink::new().unwrap();
    let (sw, sh) = (1920.0_f32, 1080.0_f32);
    let anchor = RectF::default();
    let mut app = make_home_app(&ink, sw as i32, sh as i32);
    let fid = app.config.home.pages[0]
        .items
        .iter()
        .find_map(|it| match it {
            HomeItem::Folder { id, .. } => Some(id.clone()),
            _ => None,
        })
        .expect("folder on page 0");

    let home_bg = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
    let (bar_frames, _) = frames::bar(&Cx::new(&app, 0, &ink), sw);

    for (name, target) in [
        ("empty", HomeMenuTarget::Empty),
        ("app", HomeMenuTarget::App("vscode".into())),
        ("folder", HomeMenuTarget::Folder(fid)),
        ("widget", HomeMenuTarget::Widget { id: "w-demo".into(), kind: HomeWidgetKind::StorageCard }),
    ] {
        app.on(10, Msg::Do(0, Action::Home(Do::OpenContextMenu(target.clone()))));
        assert_eq!(app.open.as_ref().map(|o| &o.place), Some(&Place::HomeMenu));
        assert_eq!(app.home.context_menu, Some(target.clone()));
        app.home.menu_at = Some((760.0, 260.0));
        let menu = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::HomeMenu, sw, anchor);
        check_frames(&ink, &menu, sw, sh, &format!("home-menu-{name}"));
        assert!(menu.iter().any(|f| f.id == Key::of("home-menu-card")));
        if name == "empty" {
            maybe_save_scene(&ink, "home_context_menu", sw, sh, &[&home_bg, &bar_frames, &menu]);
        }
    }
}

#[test]
fn home_hero_visibility_rules() {
    let _guard = LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    lang::set_english(false);
    let ink = Ink::new().unwrap();
    let (sw, sh) = (1920.0_f32, 1080.0_f32);
    let mut app = make_home_app(&ink, sw as i32, sh as i32);

    // 1. Default page 0 (no WeatherCard, no ClockLarge): hero visible WITH weather pill.
    app.config.home.pages = vec![HomePage {
        id: "p-hero-default".into(),
        items: vec![HomeItem::App { id: "vscode".into() }],
        ..Default::default()
    }];
    let f0 = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
    check_frames(&ink, &f0, sw, sh, "hero-default");
    let hero0 = f0.iter().find(|f| f.id == Key::of("home-hero")).expect("hero must be visible");
    let hero0_text = collect_texts(std::slice::from_ref(hero0), &ink).join("|");
    assert!(hero0_text.contains("26°") || hero0_text.contains("AQI 42"), "hero should show weather pill: {hero0_text}");

    // 2. Page 0 WITH WeatherCard: hero visible, weather pill hidden.
    app.config.home.pages[0].items.push(HomeItem::Widget {
        id: "w-weather".into(),
        kind: HomeWidgetKind::WeatherCard,
    });
    let f1 = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
    check_frames(&ink, &f1, sw, sh, "hero-no-weather");
    let hero1 = f1.iter().find(|f| f.id == Key::of("home-hero")).expect("hero must remain visible with WeatherCard");
    let hero1_text = collect_texts(std::slice::from_ref(hero1), &ink).join("|");
    assert!(
        !hero1_text.contains("26°") && !hero1_text.contains("AQI"),
        "hero must hide weather pill when WeatherCard is on page 0: {hero1_text}"
    );

    // 3. Page 0 WITH ClockLarge: home-hero completely hidden.
    app.config.home.pages[0].items.push(HomeItem::Widget {
        id: "w-clock".into(),
        kind: HomeWidgetKind::ClockLarge,
    });
    let f2 = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
    check_frames(&ink, &f2, sw, sh, "hero-hidden-by-clock");
    assert!(
        !f2.iter().any(|f| f.id == Key::of("home-hero")),
        "home-hero must be completely hidden when ClockLarge is on page 0"
    );
}

#[test]
fn home_auto_fill_false_places_apps_below() {
    let _guard = LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    lang::set_english(false);
    let ink = Ink::new().unwrap();
    let (sw, sh) = (1920.0_f32, 1080.0_f32);
    let mut app = make_home_app(&ink, sw as i32, sh as i32);
    app.config.home.auto_fill = false;
    app.config.home.pages = vec![HomePage {
        id: "p-autofill".into(),
        items: vec![
            HomeItem::App { id: "vscode".into() },
            HomeItem::App { id: "wt".into() },
            HomeItem::Widget { id: "w-sys".into(), kind: HomeWidgetKind::SystemCard },
            HomeItem::Folder {
                id: "f-dev".into(),
                name: "Dev".into(),
                style: FolderStyle::Large,
                apps: vec!["cursor".into(), "notion".into()],
            },
        ],
        ..Default::default()
    }];
    app.home.page = 0;

    let frames_list = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
    check_frames(&ink, &frames_list, sw, sh, "auto-fill-false");

    let max_big_bottom = frames_list
        .iter()
        .filter(|f| {
            f.id == Key::at("home-widget", "w-sys")
                || f.id == Key::at("home-folder", "f-dev")
                || f.id == Key::at("home-folder-lbl", "f-dev")
        })
        .map(|f| f.rect.y + f.rect.h)
        .fold(0.0_f32, f32::max);
    assert!(max_big_bottom > 0.0, "expected widget/folder on page");

    let app_frames: Vec<&Frame<Action>> = frames_list
        .iter()
        .filter(|f| f.id == Key::at("home-app", "vscode") || f.id == Key::at("home-app", "wt"))
        .collect();
    assert_eq!(app_frames.len(), 2, "both apps should be placed");
    for af in app_frames {
        assert!(
            af.rect.y >= max_big_bottom - 0.5,
            "auto_fill=false: app {:?} ({:?}) must be placed below widgets/folders bottom {max_big_bottom}",
            af.id,
            af.rect
        );
    }
}

#[test]
fn home_config_roundtrip() {
    // Backward compatibility: config without [home] parses with defaults
    let legacy = config::parse("[bar]\nposition = \"bottom\"\n").unwrap();
    assert_eq!(legacy.home, HomeConfig::default());
    assert_eq!(legacy.bar.position, Edge::Bottom);

    // Full Edit::Home -> config::parse round-trip
    let custom = HomeConfig {
        show_search: false,
        hide_labels: true,
        auto_fill: false,
        lock_layout: false,
        hide_desktop_icons: false,
        default_page: 1,
        transition: TransitionEffect::Fade,
        drawer_bg: DrawerBg::Light,
        drawer_suggestions: false,
        drawer_az: false,
        drawer_auto_place: true,
        drawer_auto_search: true,
        drawer_group_color: true,
        pages: vec![
            HomePage {
                id: "p-main".into(),
                items: vec![
                    HomeItem::Widget { id: "w-1".into(), kind: HomeWidgetKind::WeatherCard },
                    HomeItem::App { id: "vscode".into() },
                    HomeItem::Folder {
                        id: "f-dev".into(),
                        name: "Dev".into(),
                        style: FolderStyle::Compact,
                        apps: vec!["cursor".into(), "wt".into()],
                    },
                ],
                ..Default::default()
            },
            HomePage {
                id: "p-extra".into(),
                items: vec![
                    HomeItem::Widget { id: "w-2".into(), kind: HomeWidgetKind::QuotaCard },
                    HomeItem::Widget { id: "w-sug".into(), kind: HomeWidgetKind::SuggestedApps },
                    HomeItem::Widget { id: "w-sto".into(), kind: HomeWidgetKind::StorageCard },
                    HomeItem::Widget { id: "w-net".into(), kind: HomeWidgetKind::NetworkCard },
                    HomeItem::Widget { id: "w-vol".into(), kind: HomeWidgetKind::VolumeCard },
                    HomeItem::Widget { id: "w-clip".into(), kind: HomeWidgetKind::ClipboardCard },
                    HomeItem::Widget { id: "w-snap".into(), kind: HomeWidgetKind::QuickSnap },
                    HomeItem::Widget { id: "w-bt".into(), kind: HomeWidgetKind::QuickBluetooth },
                ],
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    let src = format!("# home roundtrip\n{}", config::DEFAULT);
    let edited = config::edit(&src, &Edit::Home(custom.clone())).unwrap();
    assert!(edited.contains("# home roundtrip"));
    let parsed = config::parse(&edited).unwrap();
    assert_eq!(parsed.home, custom);
}

#[test]
fn quota_card_single_provider_switcher_and_dual_windows() {
    use pilune_core::data::{Quota, QuotaKind, QuotaSource, QuotaState, QuotaWindow, Tool};

    let _guard = LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let ink = Ink::new().unwrap();
    let mut app = make_home_app(&ink, 1920, 1080);
    app.config.home.pages[0].items = vec![
        HomeItem::Widget { id: "w-quota".into(), kind: HomeWidgetKind::QuotaCard },
    ];
    app.quotas = vec![
        Quota {
            tool: Tool::Antigravity,
            account: "alice@example.com".into(),
            plan: Some("Pro".into()),
            windows: vec![
                QuotaWindow { kind: QuotaKind::FiveHours, used: 43, resets_at: Some(sample::NOW + 3_600) },
                QuotaWindow { kind: QuotaKind::Week, used: 11, resets_at: Some(sample::NOW + 86_400) },
            ],
            source: QuotaSource::Tool,
            state: QuotaState::Ok,
            read_at: sample::NOW,
        },
        Quota {
            tool: Tool::Antigravity,
            account: "bob@example.com".into(),
            plan: Some("Ultra".into()),
            windows: vec![
                QuotaWindow { kind: QuotaKind::FiveHours, used: 72, resets_at: Some(sample::NOW + 7_200) },
                QuotaWindow { kind: QuotaKind::Week, used: 55, resets_at: Some(sample::NOW + 172_800) },
            ],
            source: QuotaSource::Tool,
            state: QuotaState::Stale,
            read_at: sample::NOW - 1_200,
        },
        Quota {
            tool: Tool::Claude,
            account: "claude-main".into(),
            plan: Some("Max".into()),
            windows: vec![
                QuotaWindow { kind: QuotaKind::FiveHours, used: 15, resets_at: Some(sample::NOW + 3_600) },
            ],
            source: QuotaSource::Tool,
            state: QuotaState::Ok,
            read_at: sample::NOW,
        },
    ];

    // Mặc định chỉ hiện Antigravity (không lẫn Claude) với chi tiết 5h & Tuần.
    for (sw, sh) in [(1366.0, 768.0), (1920.0, 1080.0)] {
        app.monitors[0].rect = Rect { x: 0, y: 0, w: sw as i32, h: sh as i32 };
        let hs = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
        check_frames_geometry(&ink, &hs, sw, sh, "quota_card");
        let qf = hs
            .iter()
            .find(|f| f.id == Key::at("home-widget", "w-quota"))
            .expect("missing quota widget frame");
        let txt = collect_texts(std::slice::from_ref(qf), &ink).join(" | ");
        assert!(txt.contains("Antigravity"), "{sw}x{sh}: {txt}");
        assert!(!txt.contains("claude-main"), "{sw}x{sh} must show one provider at a time: {txt}");
        assert!(txt.contains("alice@example.com") && txt.contains("43%") && txt.contains("11%"), "{txt}");
        assert!(txt.contains("bob@example.com") && txt.contains("72%") && txt.contains("55%"), "{txt}");
    }

    // Bấm › chuyển sang Cursor -> không còn tài khoản Antigravity.
    app.on(100, Msg::Do(0, Action::Home(Do::QuotaToolStep(1))));
    assert_eq!(app.saved.quota_tool, Some(Tool::Cursor));
    let hs = frames::home_screen(&Cx::new(&app, 0, &ink), 1920.0, 1080.0);
    let qf = hs.iter().find(|f| f.id == Key::at("home-widget", "w-quota")).unwrap();
    let txt = collect_texts(std::slice::from_ref(qf), &ink).join(" | ");
    assert!(txt.contains("Cursor") && !txt.contains("alice@example.com"), "{txt}");

    // Bấm › lần nữa chuyển sang Claude -> chỉ hiện claude-main.
    app.on(110, Msg::Do(0, Action::Home(Do::QuotaToolStep(1))));
    assert_eq!(app.saved.quota_tool, Some(Tool::Claude));
    let hs = frames::home_screen(&Cx::new(&app, 0, &ink), 1920.0, 1080.0);
    let qf = hs.iter().find(|f| f.id == Key::at("home-widget", "w-quota")).unwrap();
    let txt = collect_texts(std::slice::from_ref(qf), &ink).join(" | ");
    assert!(txt.contains("Claude") && txt.contains("claude-main"), "{txt}");
    assert!(!txt.contains("alice@example.com"), "{txt}");
}

#[test]
fn home_quota_overlay_manages_accounts_and_bilingual() {
    use pilune_core::data::{Quota, QuotaKind, QuotaSource, QuotaState, QuotaWindow, Tool};
    use pilune_core::msg::Why;

    let _guard = LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let ink = Ink::new().unwrap();
    let mut app = make_home_app(&ink, 1366, 768);
    app.quotas = vec![Quota {
        tool: Tool::Antigravity,
        account: "alice@example.com".into(),
        plan: Some("Pro".into()),
        windows: vec![
            QuotaWindow { kind: QuotaKind::FiveHours, used: 30, resets_at: Some(sample::NOW + 3_600) },
            QuotaWindow { kind: QuotaKind::Week, used: 20, resets_at: Some(sample::NOW + 86_400) },
            QuotaWindow { kind: QuotaKind::ClaudeGptWeek, used: 88, resets_at: Some(sample::NOW + 86_400) },
        ],
        source: QuotaSource::Tool,
        state: QuotaState::Ok,
        read_at: sample::NOW,
    }];

    // Mở overlay Place::HomeQuota -> tạo RefreshQuota(CardOpened)
    let fx = app.on(100, Msg::Do(0, Action::Open(Place::HomeQuota)));
    assert_eq!(app.open.as_ref().map(|o| &o.place), Some(&Place::HomeQuota));
    assert!(fx.iter().any(|e| matches!(e, pilune_core::msg::Effect::RefreshQuota(Why::CardOpened))));

    // Nút Làm mới -> RefreshQuota(Manual)
    let fx = app.on(110, Msg::Do(0, Action::Home(Do::QuotaRefresh)));
    assert!(fx.iter().any(|e| matches!(e, pilune_core::msg::Effect::RefreshQuota(Why::Manual))));

    // Thêm slot mới -> lưu vào quotas & active_quota_account
    app.on(120, Msg::Do(0, Action::Home(Do::QuotaStartLabel("+new".into()))));
    app.on(121, Msg::Do(0, Action::Home(Do::QuotaType("Cong viec".into()))));
    app.on(122, Msg::Do(0, Action::Home(Do::QuotaCommitLabel)));
    assert_eq!(app.quotas.len(), 2);
    assert_eq!(app.saved.active_quota_account.get("antigravity").map(String::as_str), Some("Cong viec"));

    // Kiểm tra hit target & song ngữ VI/EN
    let anchor = RectF { x: 0.0, y: 0.0, w: 100.0, h: 34.0 };
    for is_en in [false, true] {
        lang::set_english(is_en);
        let fs = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::HomeQuota, 1366.0, anchor);
        assert!(fs.len() >= 2);
        check_frames_geometry(&ink, &fs, 1366.0, 768.0, "home_quota_sheet");
        let txt = collect_texts(&fs[1..], &ink).join(" | ");
        assert!(txt.contains("Antigravity") && txt.contains("Cursor") && txt.contains("Claude"), "{txt}");
        assert!(txt.contains("alice@example.com") && txt.contains("Cong viec"), "{txt}");
    }
    lang::set_english(false);

    // Xóa slot
    app.on(130, Msg::Do(0, Action::Home(Do::QuotaRemoveAccount(Tool::Antigravity, "Cong viec".into()))));
    assert_eq!(app.quotas.len(), 1);
    assert!(!app.saved.active_quota_account.contains_key("antigravity"));
}

#[test]
fn home_edit_mode_grid_and_widget_drag_placement() {
    let _guard = LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    lang::set_english(false);
    let ink = Ink::new().unwrap();
    let (sw, sh) = (1920.0_f32, 1080.0_f32);
    let mut app = make_home_app(&ink, sw as i32, sh as i32);
    app.config.home.pages = vec![HomePage {
        id: "p-drag".into(),
        items: vec![
            HomeItem::Widget { id: "w-sys".into(), kind: HomeWidgetKind::SystemCard },
            HomeItem::Widget { id: "w-note".into(), kind: HomeWidgetKind::NotesCard },
        ],
        ..Default::default()
    }];
    app.home.page = 0;
    app.on(10, Msg::Do(0, Action::Home(Do::ToggleEdit(true))));

    // Edit mode renders drop grid inside backdrop and keeps frames non-overlapping & draggable.
    let edit_fs = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
    check_frames(&ink, &edit_fs, sw, sh, "home-edit-drag-grid");
    let ws_before = edit_fs.iter().find(|f| f.id == Key::at("home-widget", "w-sys")).unwrap();
    assert!(ws_before.content.sort.is_some(), "widget root must carry sort_in in edit mode");
    let before_rect = ws_before.rect;

    // Drag w-sys to bottom-right area (col=10, row=4 on 12x6 grid -> top-left [9, 3]).
    let wid = pilune_core::home::item_sort_id("w-sys");
    app.on(20, Msg::Do(0, Action::Home(Do::DragItem(wid, pilune_core::msg::Sorted::Start))));
    app.on(
        21,
        Msg::Do(
            0,
            Action::Home(Do::DragItem(
                wid,
                pilune_core::msg::Sorted::Near(pilune_core::home::encode_grid_cell(10, 4, 12, 6), false),
            )),
        ),
    );
    // Preview renders cleanly while dragging.
    let drag_fs = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
    check_frames(&ink, &drag_fs, sw, sh, "home-edit-drag-preview");

    app.on(22, Msg::Do(0, Action::Home(Do::DragItem(wid, pilune_core::msg::Sorted::Drop))));
    let after_fs = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
    check_frames(&ink, &after_fs, sw, sh, "home-edit-after-drop");
    assert_no_frame_overlaps(&after_fs, "home-edit-after-drop");

    let ws_after = after_fs.iter().find(|f| f.id == Key::at("home-widget", "w-sys")).unwrap();
    assert!(
        ws_after.rect.x > before_rect.x + 200.0 && ws_after.rect.y > before_rect.y + 150.0,
        "w-sys must move right/down after drop: before={before_rect:?} after={:?}",
        ws_after.rect
    );
}

#[test]
fn edit_toolbar_buttons_hit_and_edit_page_bar_geometry() {
    let _guard = LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    lang::set_english(false);
    let ink = Ink::new().unwrap();

    for (sw, sh) in [(1920.0_f32, 1080.0_f32), (1280.0_f32, 720.0_f32)] {
        let mut app = make_home_app(&ink, sw as i32, sh as i32);
        app.config.home.pages.push(HomePage {
            id: "p-extra".into(),
            items: vec![HomeItem::Widget { id: "w-extra".into(), kind: HomeWidgetKind::NotesCard }],
            ..Default::default()
        });
        app.on(10, Msg::Do(0, Action::Home(Do::ToggleEdit(true))));
        let edit_fs = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
        check_frames(&ink, &edit_fs, sw, sh, &format!("edit-page-bar-{sw}x{sh}"));
        assert!(
            edit_fs.iter().any(|f| f.id == Key::of("home-edit-pages")),
            "edit mode at {sw}x{sh} must render home-edit-pages"
        );
        assert!(edit_fs.iter().any(|f| f.id == Key::of("home-edit-toolbar")));

        // Verify clicking the inner 56x56 icon inside each edit toolbar button resolves to its button action.
        let tb = edit_fs.iter().find(|f| f.id == Key::of("home-edit-toolbar")).unwrap();
        let laid = layout(&ink, &tb.content, tb.rect.w, tb.rect.h);
        let hit = pilune_ui::hit::build(&tb.content, &laid, (tb.rect.x, tb.rect.y), &HashMap::new());
        let mut expected_actions = Vec::new();
        walk(&tb.content, &laid, &mut |n, l| {
            if let Some((_, a)) = n.on.first() {
                expected_actions.push((l.rect, a.clone()));
            }
        });
        assert_eq!(expected_actions.len(), 4, "toolbar must expose 4 buttons");
        for (btn_rect, action) in expected_actions {
            let cx_pt = tb.rect.x + btn_rect.x + btn_rect.w * 0.5;
            let cy_pt = tb.rect.y + btn_rect.y + 28.0; // Center of the inner 56x56 hover circle
            let ancestor = pilune_ui::hit::holding(&hit, cx_pt, cy_pt, |t| {
                t.gesture(pilune_ui::node::Gesture::Click).is_some()
            })
            .expect("inner hover circle must have enclosing clickable button");
            assert_eq!(ancestor.gesture(pilune_ui::node::Gesture::Click), Some(&action));
        }

        // Verify drag highlight over Next and Page(1) renders cleanly with zero overlaps.
        let first_id = app.config.home.pages[0].items[0].item_id().to_string();
        let sort_id = pilune_core::home::item_sort_id(&first_id);
        app.on(20, Msg::Do(0, Action::Home(Do::DragItem(sort_id, pilune_core::msg::Sorted::Start))));
        app.on(
            21,
            Msg::Do(
                0,
                Action::Home(Do::DragItem(
                    sort_id,
                    pilune_core::msg::Sorted::Near(
                        pilune_core::home::encode_page_drop(pilune_core::home::PageDropTarget::Next),
                        false,
                    ),
                )),
            ),
        );
        let drag_next_fs = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
        check_frames(&ink, &drag_next_fs, sw, sh, &format!("edit-drag-next-{sw}x{sh}"));

        app.on(
            22,
            Msg::Do(
                0,
                Action::Home(Do::DragItem(
                    sort_id,
                    pilune_core::msg::Sorted::Near(
                        pilune_core::home::encode_page_drop(pilune_core::home::PageDropTarget::Page(1)),
                        false,
                    ),
                )),
            ),
        );
        let drag_p1_fs = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
        check_frames(&ink, &drag_p1_fs, sw, sh, &format!("edit-drag-p1-{sw}x{sh}"));
    }
}

#[test]
fn add_widget_on_full_page_auto_places_and_renders_visibly() {
    let _guard = LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    lang::set_english(false);
    let ink = Ink::new().unwrap();
    let (sw, sh) = (1920.0_f32, 1080.0_f32);
    let mut app = make_home_app(&ink, sw as i32, sh as i32);

    // Fill 12x6 page 0 completely (8 hero cells + 64 app cells).
    let full_items: Vec<HomeItem> = (0..64).map(|i| HomeItem::App { id: format!("app-{i}") }).collect();
    app.config.home.pages = vec![HomePage {
        id: "p-full".into(),
        items: full_items,
        ..Default::default()
    }];
    app.home.page = 0;

    app.on(10, Msg::Do(0, Action::Home(Do::AddWidget(HomeWidgetKind::WeatherCard))));
    assert_eq!(app.config.home.pages.len(), 2);
    assert_eq!(app.home.page, 1);

    let wid = app.config.home.pages[1]
        .items
        .iter()
        .find_map(|it| match it {
            HomeItem::Widget { id, kind: HomeWidgetKind::WeatherCard } => Some(id.clone()),
            _ => None,
        })
        .expect("WeatherCard must be placed on page 1");

    let fs = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
    check_frames(&ink, &fs, sw, sh, "full-page-added-widget");
    assert!(
        fs.iter().any(|f| f.id == Key::at("home-widget", &wid)),
        "auto-placed WeatherCard must render visibly in home_screen"
    );
}

#[test]
fn move_widget_between_pages_via_drag_and_context_menu() {
    let _guard = LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    lang::set_english(false);
    let ink = Ink::new().unwrap();
    let (sw, sh) = (1920.0_f32, 1080.0_f32);
    let mut app = make_home_app(&ink, sw as i32, sh as i32);
    app.config.home.pages = vec![
        HomePage {
            id: "p0".into(),
            items: vec![HomeItem::Widget { id: "w-sys".into(), kind: HomeWidgetKind::SystemCard }],
            ..Default::default()
        },
        HomePage {
            id: "p1".into(),
            items: vec![HomeItem::Widget { id: "w-note".into(), kind: HomeWidgetKind::NotesCard }],
            ..Default::default()
        },
    ];
    app.home.page = 0;
    app.on(10, Msg::Do(0, Action::Home(Do::ToggleEdit(true))));

    // Drag w-sys to Next (page 1).
    let wid = pilune_core::home::item_sort_id("w-sys");
    app.on(20, Msg::Do(0, Action::Home(Do::DragItem(wid, pilune_core::msg::Sorted::Start))));
    app.on(
        21,
        Msg::Do(
            0,
            Action::Home(Do::DragItem(
                wid,
                pilune_core::msg::Sorted::Near(
                    pilune_core::home::encode_page_drop(pilune_core::home::PageDropTarget::Next),
                    false,
                ),
            )),
        ),
    );
    app.on(22, Msg::Do(0, Action::Home(Do::DragItem(wid, pilune_core::msg::Sorted::Drop))));
    assert_eq!(app.home.page, 1);
    let p1_fs = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
    check_frames(&ink, &p1_fs, sw, sh, "move-widget-p1");
    assert!(p1_fs.iter().any(|f| f.id == Key::at("home-widget", "w-sys")));

    // Context menu on page 1 offers Move to previous page.
    app.home.context_menu = Some(HomeMenuTarget::Widget {
        id: "w-sys".into(),
        kind: HomeWidgetKind::SystemCard,
    });
    let menu_fs = frames::pop_frames(&Cx::new(&app, 0, &ink), &Place::HomeMenu, sw, RectF::default());
    let menu_texts = collect_texts(&menu_fs, &ink);
    assert!(
        menu_texts.iter().any(|s| s.contains("Chuyển trang trước")),
        "widget menu on page > 0 must offer Move to previous page: {menu_texts:?}"
    );

    // Move back via Do::MoveItemPage(-1) and confirm it renders on page 0.
    app.on(30, Msg::Do(0, Action::Home(Do::MoveItemPage("w-sys".into(), -1))));
    assert_eq!(app.home.page, 0);
    let p0_fs = frames::home_screen(&Cx::new(&app, 0, &ink), sw, sh);
    check_frames(&ink, &p0_fs, sw, sh, "move-widget-back-p0");
    assert!(p0_fs.iter().any(|f| f.id == Key::at("home-widget", "w-sys")));

    // Drag w-sys back to page 1 via DragItem(Prev) from page 2 check omitted; drag via Page(1).
    app.on(40, Msg::Do(0, Action::Home(Do::DragItem(wid, pilune_core::msg::Sorted::Start))));
    app.on(
        41,
        Msg::Do(
            0,
            Action::Home(Do::DragItem(
                wid,
                pilune_core::msg::Sorted::Near(
                    pilune_core::home::encode_page_drop(pilune_core::home::PageDropTarget::Page(1)),
                    false,
                ),
            )),
        ),
    );
    app.on(42, Msg::Do(0, Action::Home(Do::DragItem(wid, pilune_core::msg::Sorted::Drop))));
    assert_eq!(app.home.page, 1);
    assert!(app.config.home.pages[1].items.iter().any(|it| it.item_id() == "w-sys"));
}
