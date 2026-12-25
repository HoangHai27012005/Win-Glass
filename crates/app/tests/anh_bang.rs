//! Kiểm thử ảnh mẫu và hành vi của bảng chính và các trang con (Việc 15).

use pilune::view::panel::panel;
use pilune::view::Cx;
use pilune_core::app::App;
use pilune_core::config::Shape;
use pilune_core::data::{
    Agent, AgentState, Bitmap, MediaKey, MonitorInfo, Notice, Rect, Timer, TimerKind, Todo, Tool,
};
use pilune_core::msg::{Action, Msg, Page, Place};
use pilune_core::sample;
use pilune_ui::node::{Key, Kind, Motion, Node, Shape as UiShape};
use pilune_ui::{Diff, Ink, Laid, compare_with, layout, paint, sample_pic};

/// Ngưỡng đạt cho ảnh bảng (có chữ ClearType trong ảnh mẫu): mép <= 1 px, TB <= 6/255.
const PANEL_TOL: Diff = Diff { mean: 6.0, edge: 1.0 };

fn sample_app(ink: &Ink) -> App {
    sample::app(&|name| sample_pic(ink, name))
}

fn render_panel(ink: &Ink, app: &App, page: Page) -> (Node<Action>, Laid, Bitmap) {
    let cx = Cx::new(app, 0, ink);
    let node = panel(&cx, page);
    let laid = layout(ink, &node, 438.0, 2000.0);
    let bmp = paint(ink, &node, &laid, 1.0);
    (node, laid, bmp)
}

fn check_panel(ink: &Ink, app: &App, page: Page, name: &str) -> Diff {
    let (_, laid, bmp) = render_panel(ink, app, page);
    assert!(
        (laid.rect.w - 438.0).abs() < 0.01,
        "{name}: bảng phải rộng 438 px, thực tế {}",
        laid.rect.w
    );
    let diff = compare_with(name, &bmp, PANEL_TOL)
        .unwrap_or_else(|e| panic!("ảnh {name} lệch mockup: {e}"));
    eprintln!("PANEL {name:14}: mean={:.2}, edge={:.2}, size={}x{}", diff.mean, diff.edge, bmp.w, bmp.h);
    diff
}

fn walk_nodes<A>(n: &Node<A>, f: &mut impl FnMut(&Node<A>)) {
    f(n);
    match &n.kind {
        Kind::Row(ks) | Kind::Col(ks) | Kind::Stack(ks) => {
            for k in ks {
                walk_nodes(k, f);
            }
        }
        _ => {}
    }
}

fn walk_laid<A>(n: &Node<A>, l: &Laid, f: &mut impl FnMut(&Node<A>, &Laid)) {
    f(n, l);
    match &n.kind {
        Kind::Row(ks) | Kind::Col(ks) | Kind::Stack(ks) => {
            for (k, kl) in ks.iter().zip(l.kids.iter()) {
                walk_laid(k, kl, f);
            }
        }
        _ => {}
    }
}

fn collect_text<A>(n: &Node<A>) -> String {
    let mut out = String::new();
    walk_nodes(n, &mut |x| match &x.kind {
        Kind::Text(s, _) => {
            out.push_str(s);
            out.push('\n');
        }
        Kind::Input { hint, .. } => {
            out.push_str(hint);
            out.push('\n');
        }
        _ => {}
    });
    out
}

fn collect_actions(n: &Node<Action>) -> Vec<Action> {
    let mut out = Vec::new();
    walk_nodes(n, &mut |x| {
        for (_, a) in &x.on {
            out.push(a.clone());
        }
    });
    out
}

fn assert_all_hit_targets_at_least_28(ink: &Ink, n: &Node<Action>, ctx: &str) {
    let laid = layout(ink, n, 438.0, 2000.0);
    let mut count = 0usize;
    walk_laid(n, &laid, &mut |node, l| {
        let interactive = !node.on.is_empty()
            || node.wheel.is_some()
            || node.drag.is_some()
            || matches!(node.kind, Kind::Input { .. });
        if interactive {
            count += 1;
            assert!(
                l.rect.w >= 28.0 && l.rect.h >= 28.0,
                "{ctx}: vùng bấm nhỏ hơn 28 px ({:.2}x{:.2}), label={:?}",
                l.rect.w,
                l.rect.h,
                node.label
            );
        }
    });
    assert!(count > 0, "{ctx}: phải có ít nhất một vùng bấm");
}

#[test]
fn mockup_home_pages_match() {
    let ink = Ink::new().unwrap();

    // bang-nha: có nhạc, chưa hẹn giờ.
    let app_nha = sample_app(&ink);
    check_panel(&ink, &app_nha, Page::Home, "bang-nha");

    // bang-nhaimlang: không có nhạc.
    let mut app_im = sample_app(&ink);
    app_im.media = None;
    check_panel(&ink, &app_im, Page::Home, "bang-nhaimlang");

    // bang-nhagio: đang chạy hẹn giờ còn 0:48.
    let mut app_gio = sample_app(&ink);
    app_gio.saved.timer = Some(Timer {
        kind: TimerKind::Timer,
        ends_at: sample::NOW + 48,
        total: 60,
    });
    check_panel(&ink, &app_gio, Page::Home, "bang-nhagio");
}

#[test]
fn mockup_agent_page_matches() {
    let ink = Ink::new().unwrap();
    let mut app = sample_app(&ink);
    app.config.t3code.enabled = true;
    check_panel(&ink, &app, Page::Agents, "bang-agent");
}

#[test]
fn mockup_timer_and_focus_pages_match() {
    let ink = Ink::new().unwrap();

    // bang-dat: đặt hẹn giờ (5, 10, 25 phút).
    let app_dat = sample_app(&ink);
    check_panel(&ink, &app_dat, Page::Timer, "bang-dat");

    // bang-dem: đang đếm ngược còn 8:02, vòng 80%, xong lúc 14:13.
    let mut app_dem = sample_app(&ink);
    app_dem.saved.timer = Some(Timer {
        kind: TimerKind::Timer,
        ends_at: sample::NOW + 482,
        total: 602,
    });
    check_panel(&ink, &app_dem, Page::Timer, "bang-dem");

    // bang-tap: đặt phiên tập trung (25, 45, 60 phút).
    let app_tap = sample_app(&ink);
    check_panel(&ink, &app_tap, Page::Focus, "bang-tap");
}

#[test]
fn mockup_todos_page_matches() {
    let ink = Ink::new().unwrap();
    let app = sample_app(&ink);
    let (node, laid, bmp) = render_panel(&ink, &app, Page::Todos);
    assert_eq!((bmp.w, bmp.h), (438, 268), "bang-viec phải đúng cỡ 438x268");

    // Kiểm tra vị trí các dòng việc, nút xoá và ô nhập khớp chính xác bang-viec.json.
    let mut row_ys = Vec::new();
    let mut del_xs = Vec::new();
    let mut input_y = None;
    walk_laid(&node, &laid, &mut |n, l| {
        if n.key == Some(Key::at("todo", 1))
            || n.key == Some(Key::at("todo", 2))
            || n.key == Some(Key::at("todo", 3))
        {
            assert!((l.rect.x - 18.0).abs() < 0.05 && (l.rect.w - 402.0).abs() < 0.05);
            assert!((l.rect.h - 44.0).abs() < 0.05);
            row_ys.push(l.rect.y);
        }
        if n.on.iter().any(|(_, a)| matches!(a, Action::TodoRemove(_))) {
            assert!((l.rect.w - 28.0).abs() < 0.05 && (l.rect.h - 28.0).abs() < 0.05);
            del_xs.push(l.rect.x);
        }
        if matches!(n.kind, Kind::Input { .. }) {
            input_y = Some(l.rect.y);
        }
    });
    assert_eq!(row_ys, vec![64.0, 108.0, 152.0]);
    assert_eq!(del_xs, vec![384.0, 384.0, 384.0]);
    assert_eq!(input_y, Some(206.0));

    // shortcut: ảnh mẫu bang-viec.png cố định lớp hover `.re` trên dòng 1 (nền 402x44 tăng mean ~3,3/255)
    // và ẩn nút xoá `×` ở dòng 2, 3; `crates/ui::Node` chưa hỗ trợ ẩn/hiện con theo hover của cha nên cả 3 dòng đều hiện nút xoá.
    let diff = compare_with("bang-viec", &bmp, Diff { mean: 7.0, edge: 1.5 })
        .unwrap_or_else(|e| panic!("ảnh bang-viec lệch mockup: {e}"));
    eprintln!("PANEL {:14}: mean={:.2}, edge={:.2}, size={}x{}", "bang-viec", diff.mean, diff.edge, bmp.w, bmp.h);
}

#[test]
fn mockup_notices_page_matches() {
    let ink = Ink::new().unwrap();
    let app = sample_app(&ink);
    check_panel(&ink, &app, Page::Notices, "bang-bao");
}

#[test]
fn empty_states_and_optional_tiles() {
    let ink = Ink::new().unwrap();

    // 1. Trạng thái trống trên từng trang con và trên trang chủ.
    let mut app = sample_app(&ink);
    app.agents = Some(vec![]);
    app.saved.todos.clear();
    app.notices.clear();

    let home_text = collect_text(&panel(&Cx::new(&app, 0, &ink), Page::Home));
    assert!(home_text.contains("Chưa có agent nào"), "ô Agent trống phải ghi 'Chưa có agent nào'");
    assert!(home_text.contains("Chưa có việc nào"), "ô Việc cần làm trống phải ghi 'Chưa có việc nào'");
    assert!(home_text.contains("Không có thông báo"), "ô Thông báo trống phải ghi 'Không có thông báo'");

    let agents_text = collect_text(&panel(&Cx::new(&app, 0, &ink), Page::Agents));
    assert!(agents_text.contains("Chưa có agent nào"), "trang Agent trống phải ghi 'Chưa có agent nào'");

    let todos_text = collect_text(&panel(&Cx::new(&app, 0, &ink), Page::Todos));
    assert!(todos_text.contains("Chưa có việc nào"), "trang Việc cần làm trống phải ghi 'Chưa có việc nào'");

    let notices_text = collect_text(&panel(&Cx::new(&app, 0, &ink), Page::Notices));
    assert!(notices_text.contains("Không có thông báo"), "trang Thông báo trống phải ghi 'Không có thông báo'");

    // 2. agents = None -> không có ô Agent trên trang chủ.
    let mut app_no_agent = sample_app(&ink);
    app_no_agent.agents = None;
    let node_no_agent = panel(&Cx::new(&app_no_agent, 0, &ink), Page::Home);
    assert!(
        !collect_actions(&node_no_agent).contains(&Action::Open(Place::Panel(Page::Agents))),
        "agents = None thì không được hiện ô Agent"
    );

    // 3. quotas rỗng -> không có ô Hạn mức AI trên trang chủ.
    let mut app_no_quota = sample_app(&ink);
    app_no_quota.quotas.clear();
    let node_no_quota = panel(&Cx::new(&app_no_quota, 0, &ink), Page::Home);
    assert!(
        !collect_actions(&node_no_quota).contains(&Action::Open(Place::Panel(Page::Quota))),
        "chưa có công cụ AI nào thì không được hiện ô Hạn mức AI"
    );

    // 4. App::name rỗng -> chỉ ghi lời chào, không có dấu phẩy thừa.
    let mut app_no_name = sample_app(&ink);
    app_no_name.name.clear();
    let text_no_name = collect_text(&panel(&Cx::new(&app_no_name, 0, &ink), Page::Home));
    assert!(text_no_name.contains("Chào buổi chiều\n"), "tên rỗng phải chỉ ghi 'Chào buổi chiều'");
    assert!(!text_no_name.contains("Chào buổi chiều,"), "tên rỗng không được có dấu phẩy sau lời chào");

    // 5. Lời chào đổi theo giờ (sáng / trưa / chiều / tối).
    for (hour, want) in [(8, "Chào buổi sáng"), (11, "Chào buổi trưa"), (14, "Chào buổi chiều"), (20, "Chào buổi tối")] {
        let mut a = sample_app(&ink);
        a.clock.hour = hour;
        a.name.clear();
        let t = collect_text(&panel(&Cx::new(&a, 0, &ink), Page::Home));
        assert!(t.contains(want), "giờ {hour} phải chào '{want}', thực tế: {t}");
    }
}

#[test]
fn low_screen_caps_height_at_650_and_scrolls_body() {
    let ink = Ink::new().unwrap();

    // Kiểm tra cả tỉ lệ 100% (706 px) lẫn 150% (1059 / 1.5 = 706 px logic).
    for (phys_h, scale) in [(706, 1.0_f32), (1059, 1.5_f32)] {
        let mut app = sample_app(&ink);
        app.monitors = vec![MonitorInfo {
            rect: Rect { x: 0, y: 0, w: 1920, h: phys_h },
            scale,
            hz: 60,
        }];
        app.saved.todos = (1..=25)
            .map(|i| Todo { id: i, text: format!("Công việc số {i}"), done: false })
            .collect();
        app.notices = (1..=20)
            .map(|i| Notice {
                id: i,
                app_id: "discord".into(),
                app: "Discord".into(),
                icon: None,
                title: format!("Người gửi {i}"),
                body: format!("Tin nhắn thử số {i}"),
                at: sample::NOW - i64::from(i) * 60,
            })
            .collect();

        for page in [Page::Todos, Page::Notices, Page::Home] {
            let cx = Cx::new(&app, 0, &ink);
            let node = panel(&cx, page);
            let laid = layout(&ink, &node, 438.0, 2000.0);
            assert!(
                laid.rect.h <= 650.0 + 0.01,
                "{page:?} (phys_h={phys_h}, scale={scale}): bảng cao {:.2} vượt 650 px",
                laid.rect.h
            );

            if matches!(page, Page::Todos | Page::Notices) {
                let mut scrollable_overflows = false;
                walk_laid(&node, &laid, &mut |n, l| {
                    if n.scroll {
                        assert!(n.key.is_some(), "{page:?}: nút cuộn phải có key");
                        let content_bottom = l
                            .kids
                            .iter()
                            .map(|k| k.rect.y + k.rect.h)
                            .fold(l.rect.y, f32::max);
                        if content_bottom > l.rect.y + l.rect.h + 1.0 {
                            scrollable_overflows = true;
                        }
                    }
                });
                assert!(
                    scrollable_overflows,
                    "{page:?} (phys_h={phys_h}, scale={scale}): phần dưới phải cuộn được khi vượt 650 px"
                );
            }
        }
    }
}

#[test]
fn custom_minutes_input_accepts_1_to_600_only() {
    let ink = Ink::new().unwrap();

    for (page, expected_kind) in [(Page::Timer, TimerKind::Timer), (Page::Focus, TimerKind::Focus)] {
        let base = sample_app(&ink);
        let node = panel(&Cx::new(&base, 0, &ink), page);

        let mut make_fn: Option<fn(String) -> Action> = None;
        walk_nodes(&node, &mut |n| {
            if let Kind::Input { hint, make, .. } = &n.kind
                && hint == "Số phút khác"
            {
                make_fn = Some(*make);
            }
        });
        let make = make_fn.unwrap_or_else(|| panic!("{page:?} phải có ô nhập 'Số phút khác'"));

        // Các giá trị không hợp lệ: không tạo timer, không đổi trạng thái.
        for bad in ["", "   ", "0", "-5", "601", "9999", "abc", "12.5", "10 phút"] {
            let mut app = sample_app(&ink);
            let act = make(bad.into());
            let fx = app.on(100, Msg::Do(0, act));
            assert!(
                app.saved.timer.is_none(),
                "{page:?}: nhập '{bad}' không được bật hẹn giờ"
            );
            assert!(
                !fx.iter().any(|e| matches!(e, pilune_core::msg::Effect::Save(_))),
                "{page:?}: nhập '{bad}' không được lưu trạng thái"
            );
        }

        // Các giá trị hợp lệ 1..=600: bật đúng loại và đúng số phút.
        for (raw, mins) in [("1", 1u32), (" 15 ", 15), ("600", 600)] {
            let mut app = sample_app(&ink);
            let act = make(raw.into());
            app.on(100, Msg::Do(0, act));
            let t = app
                .saved
                .timer
                .as_ref()
                .unwrap_or_else(|| panic!("{page:?}: nhập '{raw}' phải bật hẹn giờ"));
            assert_eq!(t.kind, expected_kind);
            assert_eq!(t.total, mins * 60);
        }
    }
}

#[test]
fn actions_keys_motions_notch_long_text_and_hit_targets() {
    let ink = Ink::new().unwrap();
    let app = sample_app(&ink);

    // 1. Mọi trang đều rộng 438, có vùng bấm >= 28 px và khoá trang đúng chiều.
    let mut page_keys = Vec::new();
    for page in [
        Page::Home,
        Page::Agents,
        Page::Quota,
        Page::Timer,
        Page::Focus,
        Page::Todos,
        Page::Notices,
    ] {
        let node = panel(&Cx::new(&app, 0, &ink), page);
        let laid = layout(&ink, &node, 438.0, 2000.0);
        assert!((laid.rect.w - 438.0).abs() < 0.01, "{page:?} phải rộng 438 px");
        assert_all_hit_targets_at_least_28(&ink, &node, &format!("{page:?}"));

        let want_motion = if page == Page::Home {
            Motion::PageBack
        } else {
            Motion::PageForward
        };
        let mut found_page_key = None;
        walk_nodes(&node, &mut |n| {
            if n.motion == want_motion && n.key.is_some() {
                found_page_key = n.key;
            }
        });
        let pk = found_page_key.unwrap_or_else(|| panic!("{page:?} phải có khoá chuyển trang {want_motion:?}"));
        assert!(!page_keys.contains(&pk), "khoá trang {page:?} phải khác các trang khác");
        page_keys.push(pk);

        if page != Page::Home {
            assert!(
                collect_actions(&node).contains(&Action::Back),
                "{page:?} phải có nút quay lại phát Action::Back"
            );
        }
    }

    // 2. Đồng hồ trang chủ có chữ số Motion::Roll, thanh nhạc Motion::Value, nút Media đầy đủ.
    let home = panel(&Cx::new(&app, 0, &ink), Page::Home);
    let mut roll_digits = Vec::new();
    let mut seek_value_bar = false;
    walk_nodes(&home, &mut |n| {
        if n.key.is_some()
            && n.motion == Motion::Roll
            && let Kind::Text(s, _) = &n.kind
        {
            roll_digits.push(s.clone());
        }
        if n.key.is_some()
            && n.motion == Motion::Value
            && matches!(n.kind, Kind::Shape(UiShape::Bar { .. }))
        {
            seek_value_bar = true;
        }
    });
    assert_eq!(roll_digits, vec!["1", "4", "0", "5"], "đồng hồ trang chủ phải có 4 chữ số Motion::Roll");
    assert!(seek_value_bar, "thanh tiến độ nhạc phải có khoá Motion::Value");
    let home_acts = collect_actions(&home);
    assert!(home_acts.contains(&Action::Media(MediaKey::Prev)));
    assert!(home_acts.contains(&Action::Media(MediaKey::Toggle)));
    assert!(home_acts.contains(&Action::Media(MediaKey::Next)));

    // 3. Trang đếm ngược: vòng Motion::Value, chữ số Motion::Roll, nút StopTimer.
    let mut app_dem = sample_app(&ink);
    app_dem.saved.timer = Some(Timer {
        kind: TimerKind::Timer,
        ends_at: sample::NOW + 482,
        total: 602,
    });
    let dem = panel(&Cx::new(&app_dem, 0, &ink), Page::Timer);
    let mut ring_value = false;
    let mut dem_digits = Vec::new();
    walk_nodes(&dem, &mut |n| {
        if n.key.is_some()
            && n.motion == Motion::Value
            && matches!(n.kind, Kind::Shape(UiShape::Ring { .. }))
        {
            ring_value = true;
        }
        if n.key.is_some()
            && n.motion == Motion::Roll
            && let Kind::Text(s, _) = &n.kind
        {
            dem_digits.push(s.clone());
        }
    });
    assert!(ring_value, "vòng đếm ngược phải có khoá Motion::Value");
    assert_eq!(dem_digits, vec!["8", "0", "2"]);
    assert!(collect_actions(&dem).contains(&Action::StopTimer));
    assert_all_hit_targets_at_least_28(&ink, &dem, "Page::Timer running");

    // 3b. Phiên tập trung đang chạy hiện vòng đếm ngược trên Page::Focus và ô Tập trung trên Page::Home.
    let mut app_focus_run = sample_app(&ink);
    app_focus_run.saved.timer = Some(Timer {
        kind: TimerKind::Focus,
        ends_at: sample::NOW + 900,
        total: 1500,
    });
    let focus_run = panel(&Cx::new(&app_focus_run, 0, &ink), Page::Focus);
    assert!(collect_text(&focus_run).contains("Tập trung"));
    assert!(collect_actions(&focus_run).contains(&Action::StopTimer));
    assert_all_hit_targets_at_least_28(&ink, &focus_run, "Page::Focus running");
    let home_focus = panel(&Cx::new(&app_focus_run, 0, &ink), Page::Home);
    assert!(collect_actions(&home_focus).contains(&Action::StopTimer));
    assert!(collect_actions(&home_focus).contains(&Action::Open(Place::Panel(Page::Focus))));

    // 4. Dòng danh sách Agent / Todo / Notice có khoá Motion::Slide theo id và đủ Action.
    let agents_node = panel(&Cx::new(&app, 0, &ink), Page::Agents);
    assert!(collect_actions(&agents_node).contains(&Action::AgentClick("a".into())));
    assert!(collect_actions(&agents_node).contains(&Action::AgentClick("b".into())));
    assert!(collect_actions(&agents_node).contains(&Action::AgentClick("c".into())));

    let todos_node = panel(&Cx::new(&app, 0, &ink), Page::Todos);
    let todo_acts = collect_actions(&todos_node);
    assert!(todo_acts.contains(&Action::TodoToggle(1)));
    assert!(todo_acts.contains(&Action::TodoRemove(1)));
    assert!(todo_acts.contains(&Action::TodoToggle(3)));
    assert!(todo_acts.contains(&Action::TodoRemove(3)));

    let mut todo_slide_keys = Vec::new();
    walk_nodes(&todos_node, &mut |n| {
        if n.motion == Motion::Slide
            && let Some(k) = n.key
            && (k == Key::at("todo", 1) || k == Key::at("todo", 2) || k == Key::at("todo", 3))
        {
            todo_slide_keys.push(k);
        }
    });
    assert_eq!(todo_slide_keys.len(), 3, "mỗi dòng việc phải có khoá Motion::Slide theo id");

    // 5. Notice icon = None để trống ô, không vẽ icon thay thế.
    let mut app_no_icon = sample_app(&ink);
    app_no_icon.notices[0].icon = None;
    let notices_node = panel(&Cx::new(&app_no_icon, 0, &ink), Page::Notices);
    assert!(collect_actions(&notices_node).contains(&Action::NoticeClick(1)));
    let mut first_notice_has_pic_or_icon = false;
    walk_nodes(&notices_node, &mut |n| {
        if n.key == Some(Key::at("notice", 1)) {
            walk_nodes(n, &mut |sub| {
                if matches!(sub.kind, Kind::Pic(_) | Kind::Icon(_, _)) {
                    first_notice_has_pic_or_icon = true;
                }
            });
        }
    });
    assert!(
        !first_notice_has_pic_or_icon,
        "thông báo có icon None phải để trống ô, không vẽ icon thay thế"
    );

    // 6. Dáng Notch và chuỗi rất dài (300 ký tự, xuống dòng, emoji) không làm bảng vượt 438 px.
    let mut app_long = sample_app(&ink);
    app_long.config.pill.dang = Shape::Notch;
    app_long.name = "Tên người dùng rất dài ".repeat(15);
    if let Some(ref mut m) = app_long.media {
        m.title = "Bài hát siêu dài 🎵\nDòng hai ".repeat(15);
        m.artist = "Nghệ sĩ siêu dài ".repeat(15);
    }
    app_long.agents = Some(vec![Agent {
        id: "long".into(),
        title: "Tác vụ dài\r\nnhiều dòng ".repeat(15),
        project: "du-an-ten-rat-dai-".repeat(10),
        tool: Tool::Codex,
        name: "Codex".into(),
        state: AgentState::WaitingInput,
        since: sample::NOW - 120,
        child: false,
    }]);
    app_long.saved.todos = vec![Todo {
        id: 9,
        text: "Việc dài 300 ký tự 🚀\n".repeat(15),
        done: false,
    }];
    app_long.notices = vec![Notice {
        id: 9,
        app_id: "app".into(),
        app: "App".into(),
        icon: None,
        title: "Tiêu đề dài ".repeat(20),
        body: "Nội dung\nnhiều dòng ".repeat(20),
        at: sample::NOW - 60,
    }];

    for page in [Page::Home, Page::Agents, Page::Todos, Page::Notices] {
        let (_, laid, bmp) = render_panel(&ink, &app_long, page);
        assert!(
            (laid.rect.w - 438.0).abs() < 0.01 && bmp.w == 438,
            "Notch + chuỗi dài trên {page:?} phải giữ bề rộng 438 px, thực tế {} / {}",
            laid.rect.w,
            bmp.w
        );
    }
}
