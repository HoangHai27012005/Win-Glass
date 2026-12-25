//! Ảnh kiểm tra cửa sổ bộ cài ở bốn trạng thái và trang Bắt đầu trong Cài đặt.
//!
//! Đặt biến môi trường `RA` là một thư mục thì ảnh PNG được ghi vào đó để soi bằng mắt.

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
    if let Ok(dir) = std::env::var("RA") {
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
fn setup_window_renders_all_four_states_cleanly() {
    let ink = Ink::new().unwrap();
    let logo = setup_view::logo();
    assert_eq!((logo.0.w, logo.0.h), (144, 144));
    assert!(logo.0.px.iter().any(|&b| b != 0), "logo không được trống");

    let base_dir = r"C:\Users\ban\AppData\Local\Programs\Pilune";
    let cases = [
        (
            "cai-san-sang",
            setup_view::Model {
                phase: setup_view::Phase::Ready,
                updating: false,
                autostart: true,
                install_dir: base_dir.into(),
                version: "0.1.0".into(),
            },
            "Cài đặt",
        ),
        (
            "cai-cap-nhat",
            setup_view::Model {
                phase: setup_view::Phase::Ready,
                updating: true,
                autostart: false,
                install_dir: base_dir.into(),
                version: "0.1.0".into(),
            },
            "Cập nhật",
        ),
        (
            "cai-dang-cai",
            setup_view::Model {
                phase: setup_view::Phase::Installing,
                updating: false,
                autostart: true,
                install_dir: base_dir.into(),
                version: "0.1.0".into(),
            },
            "Đang cài",
        ),
        (
            "cai-xong",
            setup_view::Model {
                phase: setup_view::Phase::Done,
                updating: false,
                autostart: true,
                install_dir: base_dir.into(),
                version: "0.1.0".into(),
            },
            "Xong",
        ),
        (
            "cai-loi",
            setup_view::Model {
                phase: setup_view::Phase::Error(
                    "Không ghi được pilune.exe: file đang được một tiến trình khác giữ.".into(),
                ),
                updating: false,
                autostart: true,
                install_dir: base_dir.into(),
                version: "0.1.0".into(),
            },
            "Thử lại",
        ),
    ];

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
    let start_s = Settings { tab: Tab::Start, hello: false, ..Settings::default() };
    let start_f = pilune::frames::settings(&Cx::new(&app, 0, &ink), &start_s);
    let start_node = start_f.content.fill(start_f.fill);
    let start_laid = look("cai-dat-start-phim", &ink, &start_node, false);
    assert_eq!((start_laid.rect.w, start_laid.rect.h), view::settings::SIZE);
    let mut start_texts = vec![];
    collect_texts(&start_node, &start_laid, &mut start_texts);
    for must in [
        "Phím Win mở Start của Pilune",
        "Alt+Tab của Pilune",
        "Win+A mở Control Center",
        "Win+B mở khay hệ thống",
        "Phím âm lượng hiện trên pill",
    ] {
        assert!(start_texts.iter().any(|t| t == must), "thiếu `{must}` trong trang Start: {start_texts:?}");
    }
}
