//! Ảnh kiểm tra cửa sổ bộ cài ở mọi trạng thái và trang Bắt đầu trong Cài đặt.
//!
//! Đặt biến môi trường `PILUNE_OUT` là một thư mục thì ảnh PNG được ghi vào đó để soi bằng mắt.

#[path = "../../setup/src/view.rs"]
mod setup_view;

use pilune::view::{self, Cx};
use pilune_core::sample;
use pilune_core::settings::{Settings, Tab};
use pilune_ui::node::{Kind, Node};
use pilune_ui::{Ink, Laid, layout, paint, sample_pic, save_png};

fn walk<A>(n: &Node<A>, l: &Laid, f: &mut impl FnMut(&Node<A>, &Laid)) {
    f(n, l);
    if let Kind::Row(k) | Kind::Col(k) | Kind::Stack(k) = &n.kind {
        k.iter().zip(&l.kids).for_each(|(c, l)| walk(c, l, f));
    }
}

fn collect_texts<A>(n: &Node<A>, l: &Laid, out: &mut Vec<String>) {
    walk(n, l, &mut |n, _| {
        if let Kind::Text(s, _) = &n.kind {
            out.push(s.clone());
        }
    });
}

fn look<A>(name: &str, ink: &Ink, n: &Node<A>, check_vertical: bool) -> Laid {
    let laid = layout(ink, n, 1200.0, 3000.0);
    if let Ok(dir) = std::env::var("PILUNE_OUT") {
        let out_dir = std::path::Path::new(&dir);
        std::fs::create_dir_all(out_dir).unwrap();
        save_png(&paint(ink, n, &laid, 1.0), &out_dir.join(format!("{name}.png"))).unwrap();
    }
    walk(n, &laid, &mut |n, l| {
        assert!(
            l.rect.x + l.rect.w <= laid.rect.w + 0.5,
            "{name}: {:?} thò ngang ra ngoài {:?}",
            n.label,
            l.rect
        );
        if check_vertical {
            assert!(
                l.rect.y + l.rect.h <= laid.rect.h + 0.5,
                "{name}: {:?} thò dọc ra ngoài {:?}",
                n.label,
                l.rect
            );
        }
        if !n.on.is_empty() && n.label.is_some() {
            assert!(
                l.rect.w >= 28.0 && l.rect.h >= 28.0,
                "{name}: vùng bấm {:?} nhỏ {:?}",
                n.label,
                l.rect
            );
        }
        if let Kind::Text(s, _) = &n.kind {
            assert!(!s.contains('—'), "{name}: không dùng gạch nối dài trong chữ hiện cho người dùng: {s}");
        }
    });
    laid
}

#[test]
fn setup_window_renders_every_state_cleanly() {
    let ink = Ink::new().unwrap();
    let logo = setup_view::logo();
    assert_eq!((logo.0.w, logo.0.h), (144, 144));
    assert!(logo.0.px.iter().any(|&b| b != 0), "logo không được trống");

    let base_dir = r"C:\Users\ban\AppData\Local\Programs\Pilune";
    let hook = "Chưa cập nhật được hook của Claude Code, Codex. Hãy kiểm tra cấu hình công cụ.";
    let locked = "Không ghi được pilune.exe: file đang được một tiến trình khác giữ.";
    use setup_view::Phase;
    let cases = [
        ("cai-san-sang", Phase::Ready, None, "Cài đặt"),
        ("cai-cap-nhat", Phase::Ready, Some("0.0.9"), "Cập nhật"),
        ("cai-dang-cai", Phase::Installing(1), None, "Đang cài"),
        ("cai-dang-cap-nhat", Phase::Installing(3), Some("0.0.9"), "Đang cập nhật"),
        ("cai-xong", Phase::Done(None), None, "Xong"),
        ("cai-xong-con-nhac", Phase::Done(Some(hook.into())), Some("0.1.0"), "Xong"),
        ("cai-loi", Phase::Error(locked.into()), None, "Thử lại"),
    ]
    .map(|(name, phase, old, button)| {
        let model = setup_view::Model {
            phase,
            old: old.map(String::from),
            autostart: true,
            install_dir: base_dir.into(),
            version: "0.1.0".into(),
        };
        (name, model, button)
    });

    for (name, model, expected_btn) in cases {
        let node = setup_view::view(&model, &logo);
        let laid = look(name, &ink, &node, true);
        assert_eq!((laid.rect.w, laid.rect.h), setup_view::SIZE, "{name}");
        let mut texts = vec![];
        collect_texts(&node, &laid, &mut texts);
        assert!(texts.iter().any(|t| t == expected_btn), "{name}: thiếu nút {expected_btn}: {texts:?}");
        assert!(texts.iter().any(|t| t == "Pilune"), "{name}: thiếu tên Pilune");
    }
}

#[test]
fn about_page_shows_every_update_state() {
    use pilune_core::update::Update;
    let ink = Ink::new().unwrap();
    let mut app = sample::app(&|name| sample_pic(&ink, name));
    let s = Settings { tab: Tab::About, ..Settings::default() };
    for (name, state, button) in [
        ("cap-nhat-cho", Update::Idle, Some("Tìm bản mới")),
        ("cap-nhat-tai", Update::Getting { version: "0.2.0".into(), percent: 45 }, None),
        ("cap-nhat-san-sang", Update::Ready("0.2.0".into()), Some("Cập nhật ngay")),
        ("cap-nhat-chua-cai", Update::NotInstalled, None),
        ("cap-nhat-loi", Update::Failed("Hết hạn kết nối".into()), Some("Tìm bản mới")),
    ] {
        app.update = state;
        let f = pilune::frames::settings(&Cx::new(&app, 0, &ink), &s);
        let node = f.content.fill(f.fill);
        let laid = look(name, &ink, &node, false);
        let mut texts = vec![];
        collect_texts(&node, &laid, &mut texts);
        assert!(texts.contains(&app.update.text()), "{name}: {texts:?}");
        for label in ["Tìm bản mới", "Cập nhật ngay"] {
            assert_eq!(texts.iter().any(|t| t == label), button == Some(label), "{name}: {label}");
        }
    }
}

#[test]
fn hello_settings_tab_renders_with_all_first_run_items() {
    let ink = Ink::new().unwrap();
    let mut app = sample::app(&|name| sample_pic(&ink, name));
    app.autostart = true;
    app.config.thoi_tiet.noi = "Hà Nội".into();

    let s = Settings { tab: Tab::Hello, hello: true, ..Settings::default() };
    let f = pilune::frames::settings(&Cx::new(&app, 0, &ink), &s);
    let node = f.content.fill(f.fill);
    let laid = look("cai-dat-bat-dau", &ink, &node, false);
    assert_eq!((laid.rect.w, laid.rect.h), view::settings::SIZE);

    let mut texts = vec![];
    collect_texts(&node, &laid, &mut texts);
    for must in [
        "Bắt đầu",
        "Vị trí thanh",
        "Dáng của pill",
        "Chạy cùng Windows",
        "Nơi xem thời tiết",
        "Hà Nội",
        "Đã thấy Claude Code, Codex, Antigravity",
        "Trỏ vào pill",
        "Phím Win",
        "Alt+Tab",
        "Bấm phải vào pill",
        "Xong",
    ] {
        assert!(texts.iter().any(|t| t == must), "thiếu `{must}` trong trang Bắt đầu: {texts:?}");
    }

    // Trạng thái chưa chọn thời tiết và chưa có công cụ AI nào.
    app.quotas.clear();
    app.config.thoi_tiet.noi.clear();
    let f2 = pilune::frames::settings(&Cx::new(&app, 0, &ink), &s);
    let node2 = f2.content.fill(f2.fill);
    let laid2 = look("cai-dat-bat-dau-trong", &ink, &node2, false);
    assert_eq!((laid2.rect.w, laid2.rect.h), view::settings::SIZE);

    // Ảnh tham khảo trang Thanh (không có trang Bắt đầu) để đặt cạnh soi bằng mắt.
    let ref_s = Settings { tab: Tab::Bar, hello: false, ..Settings::default() };
    let ref_f = pilune::frames::settings(&Cx::new(&app, 0, &ink), &ref_s);
    let ref_node = ref_f.content.fill(ref_f.fill);
    let ref_laid = look("cai-dat-tham-khao-thanh", &ink, &ref_node, false);
    assert_eq!((ref_laid.rect.w, ref_laid.rect.h), view::settings::SIZE);

    // Trang Start và phím có đủ 3 công tắc mới của bảng [phim].
    let start_s = Settings { tab: Tab::Start, advanced: true, hello: false, ..Settings::default() };
    let start_f = pilune::frames::settings(&Cx::new(&app, 0, &ink), &start_s);
    let start_node = start_f.content.fill(start_f.fill);
    let start_laid = look("cai-dat-start-phim", &ink, &start_node, false);
    assert_eq!((start_laid.rect.w, start_laid.rect.h), view::settings::SIZE);
    let mut start_texts = vec![];
    collect_texts(&start_node, &start_laid, &mut start_texts);
    for must in [
        "Kho tạm",
        "Thông báo",
        "Menu nhanh",
        "Control Center",
        "Khay hệ thống",
        "Quyền quản trị",
        "Tắt phím Win khi chơi game",
        "Phím âm lượng hiện trên pill",
    ] {
        assert!(start_texts.iter().any(|t| t == must), "thiếu `{must}` trong trang Start: {start_texts:?}");
    }
}

#[test]
fn fullscreen_single_window() {
    use pilune_core::msg::{Action, Hot, Msg};
    let ink = Ink::new().unwrap();
    let mut app = sample::app(&|name| sample_pic(&ink, name));
    app.apps.retain(|a| !a.windows.is_empty());
    app.apps.truncate(1);
    app.apps[0].windows.truncate(1);
    app.apps[0].windows[0].active = true;
    app.switch = None;
    app.on(app.now + 1, Msg::Do(0, Action::Hot(Hot::Switch { back: false })));
    let f = pilune::frames::switch(&Cx::new(&app, 0, &ink), 1280.0);
    let node = f.content.fill(f.fill);
    let laid = look("alt-tab", &ink, &node, true);
    let mut texts = vec![];
    collect_texts(&node, &laid, &mut texts);
    assert!(texts.iter().any(|t| t == "Màn hình nền"));
}

#[test]
fn settings_window_fits_high_dpi_and_small_screens() {
    use pilune_core::data::{Bitmap, MonitorInfo, Rect};
    use pilune_ui::RectF;

    let ink = Ink::new().unwrap();
    let mut app = sample::app(&|name| sample_pic(&ink, name));
    let s = Settings { tab: Tab::Look, hello: false, ..Settings::default() };

    let cases = [
        (1366, 768, 1.0_f32, "cai-dat-1366x768-100"),
        (1366, 768, 1.5_f32, "cai-dat-1366x768-150"),
        (1366, 768, 2.0_f32, "cai-dat-1366x768-200"),
        (1280, 720, 1.5_f32, "cai-dat-1280x720-150"),
        (1920, 1080, 1.0_f32, "cai-dat-1920x1080-100"),
        (1920, 1080, 1.5_f32, "cai-dat-1920x1080-150"),
        (1920, 1080, 2.0_f32, "cai-dat-1920x1080-200"),
    ];

    for (sw, sh, dpi_scale, name) in cases {
        let room = Rect { x: 0, y: 0, w: sw, h: sh };
        app.monitors[0] = MonitorInfo { rect: room, scale: dpi_scale, hz: 60 };
        let cx = Cx::new(&app, 0, &ink);
        let f = pilune::frames::settings(&cx, &s);
        let (ox, oy, win_scale) = view::settings::window_placement(room, dpi_scale, (f.rect.w, f.rect.h));
        let pw = (f.rect.w * win_scale).ceil() as i32;
        let ph = (f.rect.h * win_scale).ceil() as i32;

        let node = f.content.fill(f.fill);
        let laid = layout(&ink, &node, f.rect.w, f.rect.h);
        if let Ok(dir) = std::env::var("PILUNE_OUT") {
            let out_dir = std::path::Path::new(&dir);
            std::fs::create_dir_all(out_dir).unwrap();
            let win_bmp = paint(&ink, &node, &laid, win_scale);
            let mut canvas = Bitmap {
                w: sw as u32,
                h: sh as u32,
                px: [0x1c, 0x1a, 0x18, 0xff].repeat((sw * sh) as usize),
            };
            for sy in 0..win_bmp.h {
                let dy = oy + sy as i32;
                if dy < 0 || dy >= sh {
                    continue;
                }
                for sx in 0..win_bmp.w {
                    let dx = ox + sx as i32;
                    if dx < 0 || dx >= sw {
                        continue;
                    }
                    let si = ((sy * win_bmp.w + sx) * 4) as usize;
                    let di = ((dy as u32 * canvas.w + dx as u32) * 4) as usize;
                    let sa = win_bmp.px[si + 3] as u32;
                    let inv = 255 - sa;
                    for c in 0..3 {
                        let v = win_bmp.px[si + c] as u32 + (canvas.px[di + c] as u32 * inv + 127) / 255;
                        canvas.px[di + c] = v.min(255) as u8;
                    }
                    canvas.px[di + 3] = 255;
                }
            }
            save_png(&canvas, &out_dir.join(format!("{name}.png"))).unwrap();
        }

        assert!(
            ox >= room.x && oy >= room.y && ox + pw <= room.x + room.w && oy + ph <= room.y + room.h,
            "{name}: cửa sổ tràn màn hình: origin=({ox},{oy}) size=({pw}x{ph}) scale={win_scale} room={room:?}"
        );

        let mut close_rect: Option<RectF> = None;
        walk(&node, &laid, &mut |n, l| {
            if n.label.as_deref() == Some("Đóng") {
                close_rect = Some(l.rect);
            }
        });
        let btn = close_rect.unwrap_or_else(|| panic!("{name}: không thấy nút Đóng"));
        let bx0 = ox + (btn.x * win_scale).floor() as i32;
        let by0 = oy + (btn.y * win_scale).floor() as i32;
        let bx1 = ox + ((btn.x + btn.w) * win_scale).ceil() as i32;
        let by1 = oy + ((btn.y + btn.h) * win_scale).ceil() as i32;
        assert!(
            bx0 >= room.x && by0 >= room.y && bx1 <= room.x + room.w && by1 <= room.y + room.h,
            "{name}: nút Đóng nằm ngoài màn hình: ({bx0},{by0})..({bx1},{by1}) trong {room:?}"
        );
        // Toạ độ chuột tâm nút Đóng đổi ngược về logic theo cùng tỉ lệ phải rơi đúng vào nút.
        let mx = (bx0 + bx1) / 2;
        let my = (by0 + by1) / 2;
        let lx = (mx - ox) as f32 / win_scale;
        let ly = (my - oy) as f32 / win_scale;
        assert!(
            lx >= btn.x && lx <= btn.x + btn.w && ly >= btn.y && ly <= btn.y + btn.h,
            "{name}: chuột ({mx},{my}) -> ({lx},{ly}) trượt nút Đóng {btn:?}"
        );
    }
}

#[test]
fn wallpaper_page_targets_a_display_and_shows_the_gallery() {
    use pilune_core::data::{MonitorInfo, Rect, WallTab, WallsState};
    use pilune_core::msg::Action;
    use pilune_core::settings::Do;

    let ink = Ink::new().unwrap();
    let mut app = sample::coding(&|name| sample_pic(&ink, name));
    app.monitors.push(MonitorInfo { rect: Rect { x: 1920, y: 0, w: 1920, h: 1280 }, scale: 1.0, hz: 60 });
    app.themes.push(app.themes[0].clone());
    let set = |a: Action| Action::Settings(Do::Wall(Box::new(a)));
    let list = app.coding.walls.as_ref().unwrap().list.clone();
    for (name, wall, on, state) in [
        ("hinh-nen-tranh", WallTab::Art, None, WallsState::Ok),
        ("hinh-nen-cua-toi", WallTab::Mine, Some(1), WallsState::Ok),
        ("hinh-nen-mat-mang", WallTab::Nature, None, WallsState::Offline),
        ("hinh-nen-dang-tai", WallTab::Nature, None, WallsState::Loading),
    ] {
        let s = Settings { tab: Tab::Walls, wall, wall_on: on, ..Settings::default() };
        let walls = app.coding.walls.as_mut().unwrap();
        (walls.ask, walls.state) = (s.wall_ask(), state);
        walls.list = if state == WallsState::Loading { vec![] } else { list.clone() };
        let cx = Cx::new(&app, 0, &ink);
        let f = pilune::frames::settings(&cx, &s);
        let node = f.content.fill(f.fill);
        let laid = look(name, &ink, &node, false);
        let mut actions = vec![];
        walk(&node, &laid, &mut |n, _| actions.extend(n.on.iter().map(|g| format!("{g:?}"))));
        let has = |a: Action| actions.iter().any(|g| g.contains(&format!("{a:?}")));
        assert!(has(set(Action::WallPick)) && has(set(Action::WallUndo)));
        assert!(has(Action::Settings(Do::WallOn(Some(0)))) && has(Action::Settings(Do::WallTab(WallTab::Minimal))));
        assert_eq!(has(set(Action::WallSet("cole".into()))), state == WallsState::Ok, "{name}");
        assert_eq!(has(Action::Settings(Do::WallOn(None))), on.is_some(), "bấm lại màn hình đang chọn thì về tất cả");
    }
}
