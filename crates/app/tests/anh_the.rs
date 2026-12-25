//! So ảnh các thẻ và menu với mockup, và các trạng thái không có trong mockup.

use pilune::view::{self, Cx};
use pilune_core::app::App;
use pilune_core::data::{Bitmap, Detail, MonitorInfo, Quota, QuotaKind, QuotaState, QuotaWindow, Rect, Tool};
use pilune_core::msg::{Action, Card, Menu, Tab};
use pilune_core::sample;
use pilune_ui::node::{Kind, Node};
use pilune_ui::{Diff, Ink, Laid, compare_with, layout, paint, sample_pic};

/// Chữ của Chrome dùng ClearType, nên vùng chữ luôn lệch dù đúng chỗ. Mép lệch quá 1 px chỉ cho phép ở thẻ có
/// số liệu khác mockup: đường biểu đồ 30 điểm thay vì 60, và câu báo hạn mức tính theo tốc độ dùng thật.
fn tolerance(name: &str) -> Diff {
    let edge = match name {
        "the-pc-cpu" => 11.0,
        "the-ai" => 3.0,
        "the-pc-gpu" | "the-pc-ram" => 2.0,
        _ => 1.0,
    };
    Diff { mean: 7.5, edge }
}

fn app(ink: &Ink) -> App {
    let mut app = sample::app(&|name| sample_pic(ink, name));
    app.monitors.push(MonitorInfo { rect: Rect { x: 1920, y: 0, w: 1920, h: 1080 }, scale: 1.0, hz: 60 });
    app
}

fn draw(ink: &Ink, node: &Node<Action>) -> (Laid, Bitmap) {
    let laid = layout(ink, node, 600.0, 2000.0);
    let bmp = paint(ink, node, &laid, 1.0);
    (laid, bmp)
}

fn words(n: &Node<Action>) -> Vec<String> {
    match &n.kind {
        Kind::Row(k) | Kind::Col(k) | Kind::Stack(k) => k.iter().flat_map(words).collect(),
        Kind::Text(s, _) => vec![s.clone()],
        _ => vec![],
    }
}

fn all(n: &Node<Action>) -> String {
    words(n).join("|")
}

fn targets(n: &Node<Action>, l: &Laid, out: &mut Vec<(f32, f32, String)>) {
    if !n.on.is_empty() {
        out.push((l.rect.w, l.rect.h, n.label.clone().unwrap_or_default()));
    }
    if let Kind::Row(k) | Kind::Col(k) | Kind::Stack(k) = &n.kind {
        for (n, l) in k.iter().zip(&l.kids) {
            targets(n, l, out);
        }
    }
}

#[test]
fn cards_match_the_mockup() {
    let ink = Ink::new().unwrap();
    let pic = |name: &str| sample_pic(&ink, name);
    let cases = [
        ("the-ai", None, Ok(Card::Quota)),
        ("the-pc-cpu", None, Ok(Card::Machine(Tab::Cpu))),
        ("the-pc-gpu", Some(sample::detail_gpu(&pic)), Ok(Card::Machine(Tab::Gpu))),
        ("the-pc-ram", Some(sample::detail_ram(&pic)), Ok(Card::Machine(Tab::Ram))),
        ("the-pc-clean", Some(sample::detail_clean()), Ok(Card::Machine(Tab::Clean))),
        ("the-tray", None, Ok(Card::Tray)),
        ("the-cuaso", None, Ok(Card::Windows("vscode".into()))),
        ("the-menuapp", None, Err(Menu::App("vscode".into()))),
        ("the-menupill", None, Err(Menu::Pill)),
    ];
    let mut bad = Vec::new();
    for (name, detail, what) in cases {
        let mut app = app(&ink);
        app.detail = detail.or(app.detail);
        app.config.ung_dung.ghim = Some(vec!["vscode".into()]);
        let cx = Cx::new(&app, 0, &ink);
        let node = match what {
            Ok(card) => view::card(&cx, &card),
            Err(menu) => view::menu(&cx, &menu),
        };
        let (laid, bmp) = draw(&ink, &node);
        let result = compare_with(name, &bmp, tolerance(name));
        println!("{name}: {:.2}x{:.2} {result:?}", laid.rect.w, laid.rect.h);
        if let Err(e) = result {
            bad.push(format!("{name}: {e}"));
        }
        let mut hits = vec![];
        targets(&node, &laid, &mut hits);
        assert!(!hits.is_empty() || name == "the-ai", "{name}: không có vùng bấm");
        for (w, h, label) in hits {
            assert!(w >= 28.0 && h >= 28.0, "{name}: vùng bấm '{label}' nhỏ hơn 28 px: {w}x{h}");
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn machine_without_gpu_or_with_sleeping_gpu() {
    let ink = Ink::new().unwrap();
    let mut app = app(&ink);
    app.sample.gpu = None;
    let text = all(&view::card(&Cx::new(&app, 0, &ink), &Card::Machine(Tab::Cpu)));
    assert!(!text.contains("GPU"), "{text}");

    app.sample.gpu = Some(3);
    let Detail::Gpu { mut gpus, top } = sample::detail_gpu(&|n| sample_pic(&ink, n)) else { unreachable!() };
    gpus[1].percent = None;
    app.detail = Some(Detail::Gpu { gpus, top });
    let text = all(&view::card(&Cx::new(&app, 0, &ink), &Card::Machine(Tab::Gpu)));
    assert!(text.contains("đang ngủ"), "{text}");
}

#[test]
fn card_keeps_its_height_while_numbers_are_loading() {
    let ink = Ink::new().unwrap();
    let mut app = app(&ink);
    let height = |app: &App| draw(&ink, &view::card(&Cx::new(app, 0, &ink), &Card::Machine(Tab::Cpu))).0.rect.h;
    let full = height(&app);
    app.detail = None;
    assert_eq!(full, height(&app));
}

#[test]
fn quota_states_and_many_accounts_fit_a_small_screen() {
    let ink = Ink::new().unwrap();
    let mut app = app(&ink);
    app.monitors[0].rect = Rect { x: 0, y: 0, w: 1366, h: 706 };
    app.quotas[0].state = QuotaState::Stale;
    app.quotas[1].state = QuotaState::Unreadable;
    let one = app.quotas[0].clone();
    app.quotas.retain(|q| q.tool != Tool::Antigravity);
    app.quotas.extend((1..=4).map(|i| Quota {
        tool: Tool::Antigravity,
        account: format!("tai-khoan-{i}"),
        state: if i == 4 { QuotaState::NotSignedIn } else { QuotaState::Ok },
        ..one.clone()
    }));
    let claude_gpt = QuotaWindow { kind: QuotaKind::ClaudeGptWeek, used: 37, resets_at: None };
    app.quotas.iter_mut().filter(|q| q.account != "tai-khoan-4").filter(|q| q.tool == Tool::Antigravity).for_each(|q| q.windows.push(claude_gpt.clone()));
    app.quotas.extend([Quota { tool: Tool::OpenCode, windows: vec![], state: QuotaState::Unreadable, ..one.clone() }]);
    app.quotas.extend([Quota { tool: Tool::Other, ..one }]);
    let node = view::card(&Cx::new(&app, 0, &ink), &Card::Quota);
    let text = all(&node);
    for want in ["số lúc 14:02", "không đọc được, số lúc 14:02", "4 tài khoản", "chưa đăng nhập", "tai-khoan-3", "Claude và GPT|Tuần 37%"] {
        assert!(text.contains(want), "thiếu '{want}': {text}");
    }
    let (laid, _) = draw(&ink, &node);
    assert!(laid.rect.h <= 706.0 - 52.0 - 14.0 + 0.5, "cao {}", laid.rect.h);

    app.quotas[0].state = QuotaState::Ok;
    app.quotas[0].read_at -= 600;
    let text = all(&view::card(&Cx::new(&app, 0, &ink), &Card::Quota));
    assert!(text.contains("Số mới nhất lúc 14:02"), "{text}");

    app.quotas.clear();
    assert!(all(&view::card(&Cx::new(&app, 0, &ink), &Card::Quota)).contains("Chưa thấy công cụ AI"));
}

#[test]
fn empty_tray_and_overflowing_apps() {
    let ink = Ink::new().unwrap();
    let mut app = app(&ink);
    app.tray_hidden.clear();
    let card = view::card(&Cx::new(&app, 0, &ink), &Card::Tray);
    assert!(all(&card).contains("Không có biểu tượng ẩn"));
    assert!(card.accept.is_some(), "ghim hết icon vẫn phải có chỗ thả để ẩn lại");

    let one = app.apps[0].clone();
    app.apps = (0..15).map(|i| { let mut a = one.clone(); a.id = format!("a{i}"); a.name = format!("App {i}"); a }).collect();
    app.config.ung_dung.ghim = Some(vec![]);
    let text = all(&view::card(&Cx::new(&app, 0, &ink), &Card::Windows(String::new())));
    assert_eq!(text, "Ứng dụng khác|App 12|App 13|App 14");
}
