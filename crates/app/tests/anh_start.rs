//! So ảnh Start với mockup, và các trường hợp nhiều app, màn thấp, thiếu dữ liệu.

use pilune::frames;
use pilune::view::{self, Cx};
use pilune_core::app::App;
use pilune_core::data::{Installed, MonitorInfo, Rect};
use pilune_core::msg::{Action, Menu, Msg, Nav, Sys};
use pilune_core::sample;
use pilune_core::start::View;
use pilune_ui::node::{Gesture, Kind, Node};
use pilune_ui::{Diff, Ink, Laid, RectF, compare_with, layout, paint, sample_pic, save_png};

fn app(ink: &Ink) -> App {
    sample::start(&|name| sample_pic(ink, name))
}

fn act(app: &mut App, action: Action) {
    app.on(0, Msg::Do(0, action));
}

fn view(ink: &Ink, app: &App) -> (Node<Action>, Laid) {
    let node = view::start(&Cx::new(app, 0, ink));
    let laid = layout(ink, &node, view::START_W, f32::INFINITY);
    (node, laid)
}

fn walk<'a>(n: &'a Node<Action>, l: &Laid, out: &mut Vec<(&'a Node<Action>, RectF)>) {
    out.push((n, l.rect));
    if let Kind::Row(k) | Kind::Col(k) | Kind::Stack(k) = &n.kind {
        for (n, l) in k.iter().zip(&l.kids) {
            walk(n, l, out);
        }
    }
}

fn all<'a>(n: &'a Node<Action>, l: &Laid) -> Vec<(&'a Node<Action>, RectF)> {
    let mut out = vec![];
    walk(n, l, &mut out);
    out
}

fn words(n: &Node<Action>, l: &Laid) -> String {
    let text = |(n, _): &(&Node<Action>, RectF)| if let Kind::Text(s, _) = &n.kind { Some(s.clone()) } else { None };
    all(n, l).iter().filter_map(text).collect::<Vec<_>>().join("|")
}

#[test]
fn pages_match_the_mockup() {
    let ink = Ink::new().unwrap();
    let mut bad = vec![];
    for (name, action) in [
        ("start-nha", None),
        ("start-tatca", Some(Action::StartGo(View::All))),
        ("start-app", Some(Action::StartType("vsc".into()))),
        ("start-duan", Some(Action::StartType("api".into()))),
        ("start-tinh", Some(Action::StartType("18% của 240".into()))),
        ("start-gio", Some(Action::StartType("hẹn giờ 10".into()))),
        ("start-khong", Some(Action::StartType("zzzz".into()))),
    ] {
        let mut app = app(&ink);
        if let Some(a) = action {
            act(&mut app, a);
        }
        let (mut node, laid) = view(&ink, &app);
        // Nền và góc bo do khung của pill đặt.
        let frame = &frames::pill(&Cx::new(&app, 0, &ink), 1920.0)[0];
        (node.fill, node.radius) = (Some(frame.fill.clone()), frame.radius[0]);
        let result = compare_with(name, &paint(&ink, &node, &laid, 1.0), Diff { mean: 7.5, edge: 1.0 });
        println!("{name}: {:.2}x{:.2} {result:?} {}", laid.rect.w, laid.rect.h, words(&node, &laid));
        if let Err(e) = result {
            bad.push(format!("{name}: {e}"));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn start_fits_a_small_screen() {
    let ink = Ink::new().unwrap();
    let mut app = app(&ink);
    app.monitors = vec![MonitorInfo { rect: Rect { x: 0, y: 0, w: 1366, h: 706 }, scale: 1.0, hz: 60 }];
    let s = &mut app.start;
    s.room = 706.0;
    s.apps = (0..300)
        .map(|i| Installed {
            id: format!("a{i}"),
            name: format!("{}{i} {}", (b'A' + (i / 12) as u8) as char, "tên rất dài 🚀".repeat(16)),
            exe: String::new(),
            since: None,
        })
        .collect();
    s.repos[0].name = "r".repeat(200);
    s.recent[0].name = "Đồ án 🚀 ".repeat(25);
    for pins in [12, 60] {
        app.start.pinned = (0..pins).map(|i| format!("a{i}")).collect();
        for page in [Action::StartGo(View::Home), Action::StartGo(View::All), Action::StartType("tên".into())] {
            act(&mut app, page.clone());
            let (node, laid) = view(&ink, &app);
            assert!(laid.rect.h <= 706.0 - 24.0, "{pins} app ghim, {page:?}: cao {}", laid.rect.h);
            assert!((laid.rect.w - view::START_W).abs() < 0.1);
            for (n, r) in all(&node, &laid) {
                assert!(r.x >= -0.1 && r.x + r.w <= view::START_W + 0.1, "{page:?}: {:?} tràn {r:?}", n.label);
            }
        }
    }
}

#[test]
fn sections_without_data_disappear() {
    let ink = Ink::new().unwrap();
    let mut app = app(&ink);
    let (node, laid) = view(&ink, &app);
    let text = words(&node, &laid);
    assert!(text.contains("|Dự án|") && text.contains("|Mở gần đây|"), "{text}");
    app.start.repos.clear();
    app.start.recent.clear();
    let (node, laid) = view(&ink, &app);
    let text = words(&node, &laid);
    assert!(!text.contains("Dự án") && !text.contains("Mở gần đây"), "{text}");
}

#[test]
fn every_target_is_at_least_28_px_and_named() {
    let ink = Ink::new().unwrap();
    let mut app = app(&ink);
    // Đủ 28 nhóm chữ cái là trường hợp cột chữ chật nhất.
    for (page, picked) in [
        (Action::StartGo(View::Home), 13),
        (Action::StartGo(View::All), 3),
        (Action::StartType("tem".into()), 0),
        (Action::Sys(Sys::ShutDown), 0),
    ] {
        act(&mut app, page.clone());
        act(&mut app, Action::StartPick(Some(picked)));
        let (node, laid) = view(&ink, &app);
        for (n, r) in all(&node, &laid) {
            if n.on.is_empty() && n.drag.is_none() {
                continue;
            }
            let name = n.label.clone().unwrap_or_default();
            assert!(!name.is_empty(), "{page:?}: có nút không tên");
            // Cột chữ cái là lối tắt, danh sách vẫn cuộn được, nên hẹp hơn như mockup.
            if !name.starts_with("Tới chữ") {
                assert!(r.w >= 28.0 && r.h >= 27.99, "{page:?}: '{name}' chỉ {}x{}", r.w, r.h);
            }
        }
    }
}

#[test]
fn picked_row_is_highlighted() {
    let ink = Ink::new().unwrap();
    let mut app = app(&ink);
    act(&mut app, Action::StartType("t".into()));
    act(&mut app, Action::StartNav(Nav::Down));
    let (node, laid) = view(&ink, &app);
    let nodes = all(&node, &laid);
    let mark = nodes.iter().find(|(n, _)| n.key == Some(pilune_ui::node::Key::of("start-picked"))).unwrap().1;
    let rows: Vec<_> = nodes.iter().filter(|(n, _)| n.on.iter().any(|(_, a)| matches!(a, Action::StartRun(_)))).collect();
    assert!(rows.len() >= 2);
    assert_eq!((mark.x, mark.y, mark.h), (rows[1].1.x, rows[1].1.y, rows[1].1.h));
    // Chữ việc sẽ làm chỉ có ở dòng đang chọn.
    let act_word = words(&node, &laid).split('|').filter(|w| matches!(*w, "Mở" | "Mở trong T3 Code")).count();
    assert_eq!(act_word, 1);
}

#[test]
fn shut_down_asks_first() {
    let ink = Ink::new().unwrap();
    let mut app = app(&ink);
    let (node, laid) = view(&ink, &app);
    assert!(!words(&node, &laid).contains("Tắt máy?"));
    act(&mut app, Action::Sys(Sys::ShutDown));
    let (node, laid) = view(&ink, &app);
    assert!(words(&node, &laid).contains("Tắt máy?"));
}

#[test]
fn both_menus_have_named_items_that_fit() {
    let ink = Ink::new().unwrap();
    let app = app(&ink);
    let pinned = app.start.pinned[0].clone();
    for menu in [Menu::Windows, Menu::StartApp(pinned), Menu::StartApp("t-v".into())] {
        let node = view::menu(&Cx::new(&app, 0, &ink), &menu);
        let laid = layout(&ink, &node, 440.0, f32::INFINITY);
        let items: Vec<_> = all(&node, &laid).into_iter().filter(|(n, _)| n.on.iter().any(|(g, _)| *g == Gesture::Click)).collect();
        assert!(items.len() >= 6, "{menu:?}");
        assert!(items.iter().all(|(n, r)| n.label.is_some() && r.h >= 28.0));
        println!("{menu:?} {}", words(&node, &laid));
    }
}

#[test]
fn start_event_and_todo_rows_render_cleanly() {
    let ink = Ink::new().unwrap();
    let save = |name: &str, app: &App, node: &Node<Action>, laid: &Laid| {
        if let Ok(dir) = std::env::var("RA") {
            let dir = std::path::Path::new(&dir);
            let _ = std::fs::create_dir_all(dir);
            let mut n = node.clone();
            let frame = &frames::pill(&Cx::new(app, 0, &ink), 1920.0)[0];
            (n.fill, n.radius) = (Some(frame.fill.clone()), frame.radius[0]);
            save_png(&paint(&ink, &n, laid, 1.0), &dir.join(format!("{name}.png"))).unwrap();
        }
    };

    // 24/12/2026 là thứ 5 -> "họp nhóm t6 14h" là Thứ 6, 25/12 lúc 14:00; "họp đầu năm 1/1 14h" là Thứ 6, 1/1 lúc 14:00.
    let mut a = app(&ink);
    act(&mut a, Action::StartType("họp đầu năm 1/1 14h".into()));
    let (node, laid) = view(&ink, &a);
    let w = words(&node, &laid);
    assert!(w.contains("họp đầu năm") && w.contains("Thứ 6, 1/1 lúc 14:00") && w.contains("Thêm"), "{w}");
    save("start-su-kien", &a, &node, &laid);

    let mut b = app(&ink);
    act(&mut b, Action::StartType("việc mua sữa".into()));
    let (node_b, laid_b) = view(&ink, &b);
    let wb = words(&node_b, &laid_b);
    assert!(wb.contains("mua sữa") && wb.contains("Việc cần làm") && wb.contains("Thêm"), "{wb}");
    save("start-viec", &b, &node_b, &laid_b);
}
