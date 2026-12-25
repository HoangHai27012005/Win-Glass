//! Start: ô tìm, app ghim, dự án, file gần đây, tất cả ứng dụng và kết quả tìm.

use pilune_core::color::{BLACK, Color, MUTED, TILE, WARN, WHITE};
use pilune_core::data::{FileHit, FileKind, Installed, Pic, Repo};
use pilune_core::fmt;
use pilune_core::msg::{Action, RepoIn, Sys};
use pilune_core::search::{Found, SETTINGS, Setting};
use pilune_core::settings;
use pilune_core::start::{Cell, View, cells, home_counts, is_new, letter};
use pilune_core::widget::{self, Glyph};
use pilune_ui::layout;
use pilune_ui::node::{
    Align, Gesture, Key, Kind, Len, Live, Motion, Node, TextStyle, col, icon, pic, row, space, stack, text,
};

use super::{Cx, ellipsis};

pub const START_W: f32 = 646.0;
const PAD: f32 = 20.0;
const INNER: f32 = START_W - 2.0 * PAD;
/// Lưới app ghim rộng hơn phần còn lại 8 px mỗi bên, để icon thẳng lề với chữ.
const GRID: f32 = INNER + 16.0;
/// Dòng kết quả thò ra ngoài lề từng này mỗi bên, để nền của dòng đang chọn ôm lấy icon thẳng lề.
const OUT: f32 = 9.0;
const COLUMN: f32 = (INNER - 8.0) / 2.0;
const LIST_W: f32 = 578.0;
const LIST_H: f32 = 452.0;
const HOT: Color = WHITE.alpha(0.11);
const CHIP: Color = WHITE.alpha(0.12);

/// Nội dung Start, rộng [`START_W`]. Trang nào đang hiện thì đọc trong `cx.app.start`.
pub fn start(cx: &Cx) -> Node<Action> {
    let s = &cx.app.start;
    let motion = if s.view == View::All { Motion::PageForward } else { Motion::PageBack };
    let (name, body, foot) = if !s.found.is_empty() {
        ("start/found", found(cx), 14.0)
    } else if s.view == View::All {
        ("start/all", every_app(cx), 0.0)
    } else {
        ("start/home", home(cx), 0.0)
    };
    // Đang gõ thì danh sách đổi liên tục: mờ chéo, không trượt.
    let motion = if foot > 0.0 { Motion::Slide } else { motion };
    let mut kids = vec![search_box(cx), col([body]).w(Len::Px(START_W)).key(Key::of(name), motion)];
    if foot > 0.0 {
        kids.push(blank(1.0, foot));
    } else {
        kids.push(footer(cx));
    }
    let page = col(kids).w(Len::Px(START_W));
    // Menu của một app nằm ở cửa sổ khác, nên bấm vào chỗ trống của Start phải tự đóng nó.
    if s.menu.is_none() {
        return page;
    }
    Node { label: Some("Đóng menu".into()), ..page.on(Gesture::Click, Action::StartMenu(None)) }
}

fn blank(w: f32, h: f32) -> Node<Action> {
    Node::new(Kind::Space).size(w, h)
}

fn search_box(cx: &Cx) -> Node<Action> {
    let field = Node::new(Kind::Input {
        hint: "Tìm app, dự án, file, hoặc gõ lệnh".into(),
        style: TextStyle::new(15.0, 500),
        make: Action::StartType,
        live: Some(Live {
            value: cx.app.start.query.clone(),
            turn: cx.app.start.refill,
            typed: Action::StartType,
            nav: |n| Some(Action::StartNav(n)),
        }),
        secret: false,
    })
    .key(Key::of("start-input"), Motion::Slide)
    .grow()
    .h(Len::Px(44.0))
    .align(Align::Center);
    row([icon("f-search", 17.0).color(MUTED), field, kbd("esc")]).h(Len::Px(54.0)).gap(11.0).pad(PAD, 0.0, PAD, 0.0)
}

fn kbd(s: &str) -> Node<Action> {
    row([text(s, 12.0, 600).color(MUTED)]).h(Len::Px(23.0)).pad(8.0, 0.0, 8.0, 0.0).bg(CHIP).radius(7.0)
}

fn app_icon(cx: &Cx, id: &str, size: f32) -> Node<Action> {
    let running = || cx.app.apps.iter().find(|a| a.id == id).and_then(|a| a.icon.as_ref());
    picture(cx.app.start.icons.get(id).or_else(running), size)
}

fn picture(p: Option<&Pic>, size: f32) -> Node<Action> {
    p.map_or_else(|| blank(size, size), |p| pic(p, size, size))
}

fn app_name<'a>(cx: &Cx<'a>, id: &'a str) -> &'a str {
    cx.app.start.apps.iter().find(|a| a.id == id).map_or(id, |a| &a.name)
}

fn heading(s: &str) -> Node<Action> {
    row([text(s, 13.0, 600).color(MUTED)]).h(Len::Px(16.25)).pad(2.0, 0.0, 2.0, 0.0)
}

// ---- Trang chính ----

fn home(cx: &Cx) -> Node<Action> {
    let s = &cx.app.start;
    let (repos, files) = home_counts(s);
    let cells = cells(s);
    let at = |cell: &Cell| cells.iter().position(|c| c.2 == *cell);
    let hot = |i: Option<usize>| i.is_some() && i == s.picked;

    let all = row([text("Tất cả ứng dụng", 13.0, 600), icon("f-chevron-right", 13.0).color(MUTED)])
        .h(Len::Px(32.0))
        .gap(3.0)
        .key(Key::of("start-all"), Motion::Slide)
        .button("Tất cả ứng dụng", Action::StartGo(View::All));
    let head = row([heading("Đã ghim"), space(), all]).h(Len::Px(16.25)).pad(0.0, 0.0, 2.0, 0.0);

    let pins = s.pinned.iter().enumerate().map(|(i, id)| pinned(cx, i, id, hot(Some(i)))).collect::<Vec<_>>();
    let pins = pins.chunks(6).map(|line| row(line.to_vec()).align(Align::Start)).collect::<Vec<_>>();
    let mut kids = vec![inset(0.0, head), col(pins).pad((START_W - GRID) / 2.0, 8.0, 0.0, 0.0)];
    if repos > 0 {
        let tiles = (0..repos).map(|i| repo(cx, &s.repos[i], at(&Cell::Repo(i)), hot(at(&Cell::Repo(i)))));
        kids.push(inset(14.0, heading("Dự án")));
        kids.push(inset(8.0, two_columns(tiles.collect())));
    }
    if files > 0 {
        let rows = (0..files).map(|i| file(cx, &s.recent[i], hot(at(&Cell::File(i)))));
        kids.push(inset(14.0, heading("Mở gần đây")));
        kids.push(inset(8.0, two_columns(rows.collect())));
    }
    let mut body = col(kids);
    // Ghim rất nhiều app thì cuộn được, hàng dưới luôn thấy.
    let room = s.room - 24.0 - 64.0 - 72.0;
    if s.room > 0.0 && layout(cx.ink, &body, START_W, f32::INFINITY).rect.h > room {
        body = body.max_h(room).key(Key::of("start-home-scroll"), Motion::Slide).scroll();
        if let Some((_, _, Cell::App(id))) = s.picked.and_then(|i| cells.get(i)) {
            body = body.reveal(Key::at("start-app", id), s.reveal, false);
        }
    }
    body
}

fn below(top: f32, n: Node<Action>) -> Node<Action> {
    col([n]).pad(0.0, top, 0.0, 0.0)
}

/// Một phần của trang, thụt vào đúng lề.
fn inset(top: f32, n: Node<Action>) -> Node<Action> {
    col([n]).pad(PAD, top, PAD, 0.0)
}

fn two_columns(cells: Vec<Node<Action>>) -> Node<Action> {
    col(cells.chunks(2).map(|line| row(line.to_vec()).gap(8.0)).collect::<Vec<_>>()).gap(8.0)
}

fn pinned(cx: &Cx, i: usize, id: &str, hot: bool) -> Node<Action> {
    let name = app_name(cx, id);
    let label = Node::new(Kind::Text(super::single_line(name), TextStyle { lines: 2, ..TextStyle::new(12.0, 500) }));
    // Khoá để trượt khi đổi chỗ, và để menu biết mọc ra từ đâu.
    col([app_icon(cx, id, 34.0), label.max_w(GRID / 6.0 - 8.0).justify(Align::Center)])
        .size(GRID / 6.0, 88.0)
        .align(Align::Center)
        .gap(7.0)
        .pad(4.0, 11.0, 4.0, 0.0)
        .radius(15.0)
        .bg(if hot { HOT } else { WHITE.alpha(0.0) })
        .hover(HOT)
        .key(Key::at("start-app", id), Motion::Slide)
        .button(name, Action::AppOpen(id.into()))
        .on(Gesture::Right, Action::StartMenu(Some(id.into())))
        .carry(i as u64)
        .accept(i as u64, |from, to| Action::StartMove(from as usize, to as usize))
}

fn repo_state(r: &Repo) -> String {
    let mut s = r.branch.clone();
    if r.dirty > 0 {
        s += &format!(", {} file chưa commit", r.dirty);
    }
    if r.ahead > 0 {
        s += &format!(", {} commit chưa đẩy", r.ahead);
    }
    if r.dirty == 0 && r.ahead == 0 {
        s += ", sạch";
    }
    s
}

fn two_lines(name: &str, sub: &str) -> Node<Action> {
    col([ellipsis(name, 14.0, 600), ellipsis(sub, 13.0, 500).color(MUTED)]).grow()
}

fn repo(cx: &Cx, r: &Repo, at: Option<usize>, hot: bool) -> Node<Action> {
    let badge = row([icon("k-branch", 19.0)]).size(27.0, 27.0).center().bg(CHIP).radius(8.0);
    let mut kids = vec![badge, two_lines(&r.name, &repo_state(r))];
    if hot {
        // Icon thật của app nếu đã có sẵn trong bộ nhớ, không thì icon một màu.
        let tool = |names: [&str; 2], plain: &'static str, label: &str, how| {
            let known = cx.app.start.apps.iter().find(|a| names.contains(&a.name.as_str()));
            let image = known.and_then(|a| cx.app.start.icons.get(&a.id));
            let image = image.map_or_else(|| icon(plain, 18.0), |p| pic(p, 18.0, 18.0));
            row([image])
                .size(30.0, 30.0)
                .center()
                .radius(9.0)
                .bg(BLACK.alpha(0.3))
                .hover(CHIP)
                .button(format!("{label} {}", r.name), Action::RepoOpen(r.path.clone(), how))
                .on(Gesture::Enter, Action::StartPick(at))
                .on(Gesture::Leave, Action::StartPick(None))
        };
        kids.push(
            row([
                tool(["Visual Studio Code", "Code"], "f-code", "Mở bằng VS Code:", RepoIn::Code),
                tool(["Terminal", "Windows Terminal"], "f-window-console", "Mở Terminal:", RepoIn::Terminal),
            ])
            .gap(4.0),
        );
    }
    row(kids)
        .size(COLUMN, 58.0)
        .gap(11.0)
        .pad(12.0, 0.0, if hot { 9.0 } else { 12.0 }, 0.0)
        .bg(if hot { WHITE.alpha(0.15) } else { TILE })
        .radius(15.0)
        .button(&r.name, Action::RepoOpen(r.path.clone(), RepoIn::Default))
        .on(Gesture::Enter, Action::StartPick(at))
        .on(Gesture::Leave, Action::StartPick(None))
}

fn file_icon(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Folder => "f-folder",
        FileKind::Code => "f-code",
        FileKind::Image => "f-image",
        FileKind::Document | FileKind::Other => "f-document",
    }
}

/// Nơi chứa và lúc mở gần nhất, ví dụ "du-an-web, 20 phút".
fn file_state(cx: &Cx, f: &FileHit) -> String {
    let when = f.used.map(|at| fmt::ago(at, cx.app.unix()));
    let when = when.as_deref().map(|w| w.strip_suffix(" trước").unwrap_or(w));
    [Some(f.folder.as_str()).filter(|s| !s.is_empty()), when].into_iter().flatten().collect::<Vec<_>>().join(", ")
}

fn file(cx: &Cx, f: &FileHit, hot: bool) -> Node<Action> {
    row([icon(file_icon(f.kind), 20.0).color(MUTED), two_lines(&f.name, &file_state(cx, f))])
        .size(COLUMN, 46.0)
        .gap(12.0)
        .pad(12.0, 0.0, 12.0, 0.0)
        .radius(13.0)
        .bg(if hot { HOT } else { WHITE.alpha(0.0) })
        .hover(HOT)
        .button(&f.name, Action::FileOpen(f.path.clone()))
}

// ---- Tất cả ứng dụng ----

fn every_app(cx: &Cx) -> Node<Action> {
    let s = &cx.app.start;
    let back = row([icon("f-chevron-left", 16.0)])
        .size(28.0, 28.0)
        .center()
        .radius(14.0)
        .bg(CHIP)
        .hover(WHITE.alpha(0.18))
        .button("Quay lại", Action::Back);
    let count = text(format!("{} app", s.apps.len()), 13.0, 500).color(MUTED);
    let head = row([back, text("Tất cả ứng dụng", 16.0, 600), space(), count]).h(Len::Px(28.0)).gap(10.0);

    let mut groups: Vec<(char, Vec<(usize, &Installed)>)> = Vec::new();
    for (i, app) in s.apps.iter().enumerate() {
        let l = letter(&app.name);
        match groups.last_mut() {
            Some(g) if g.0 == l => g.1.push((i, app)),
            _ => groups.push((l, vec![(i, app)])),
        }
    }
    let h = if s.room > 0.0 { LIST_H.min(s.room - 24.0 - 64.0 - 34.0 - 72.0) } else { LIST_H };
    let letters = groups.iter().map(|g| {
        row([text(g.0.to_string(), 12.0, 600).color(MUTED)])
            .center()
            .size(26.0, (h / groups.len() as f32).min(28.0))
            .radius(7.0)
            .hover(WHITE.alpha(0.14))
            .button(format!("Tới chữ {}", g.0), Action::StartLetter(g.0))
    });
    let letters = col(letters.collect::<Vec<_>>()).justify(Align::Between).h(Len::Px(h));
    // Mỗi nhóm một lớp có khoá, để bấm cột chữ thì cuộn tới được.
    let sections = groups.iter().enumerate().map(|(n, (l, apps))| {
        let head = row([text(l.to_string(), 13.0, 600).color(MUTED)])
            .h(Len::Px(16.25))
            .pad(8.0, 0.0, 8.0, 0.0);
        let lines = apps.chunks(2).map(|line| row(line.iter().map(|(i, a)| listed(cx, *i, a)).collect::<Vec<_>>()).gap(10.0));
        let lines = col(lines.collect::<Vec<_>>());
        col([head, below(4.0, lines)])
            .w(Len::Px(LIST_W))
            .pad(0.0, if n == 0 { 2.0 } else { 10.0 }, 0.0, 0.0)
            .key(Key::at("start-letter", l), Motion::Slide)
    });
    let mut list = col(sections.collect::<Vec<_>>())
        .size(LIST_W, h)
        .key(Key::of("start-all-scroll"), Motion::Slide)
        .scroll();
    let target = match (s.letter, s.picked.and_then(|i| s.apps.get(i))) {
        (Some(l), _) => Some(Key::at("start-letter", l)),
        (_, Some(app)) => Some(Key::at("start-row", &app.id)),
        _ => None,
    };
    if let Some(target) = target {
        list = list.reveal(target, s.reveal, s.letter.is_some());
    }
    let body = row([list, letters]).gap(10.0).align(Align::Start);
    col([inset(0.0, head), body.pad(PAD, 6.0, 0.0, 0.0)])
}

fn listed(cx: &Cx, i: usize, app: &Installed) -> Node<Action> {
    let hot = cx.app.start.picked == Some(i);
    let name = ellipsis(&app.name, 14.0, 600);
    let mut kids = vec![app_icon(cx, &app.id, 22.0)];
    if is_new(app, cx.app.unix()) {
        kids.extend([name, blank(6.0, 6.0).bg(cx.theme().accent).radius(3.0)]);
    } else {
        // Đặt sẵn cỡ để khỏi phải đo chữ của vài trăm app.
        kids.push(name.grow().h(Len::Px(17.5)));
    }
    let n = row(kids)
        .size((LIST_W - 10.0) / 2.0, 38.0)
        .gap(11.0)
        .pad(9.0, 0.0, 9.0, 0.0)
        .radius(12.0)
        .hover(HOT)
        .button(&app.name, Action::AppOpen(app.id.clone()))
        .on(Gesture::Right, Action::StartMenu(Some(app.id.clone())));
    // Chỉ dòng đang chọn hoặc đang mở menu mới cần khoá: hàng trăm lớp riêng thì tốn bộ nhớ vô ích.
    let menu = cx.app.start.menu.as_ref() == Some(&app.id);
    let n = if hot { n.bg(HOT) } else { n };
    match (hot, menu) {
        (_, true) => n.key(Key::at("start-app", &app.id), Motion::Slide),
        (true, _) => n.key(Key::at("start-row", &app.id), Motion::Slide),
        _ => n,
    }
}

// ---- Kết quả tìm ----

fn found(cx: &Cx) -> Node<Action> {
    let s = &cx.app.start;
    let picked = s.picked.unwrap_or(0);
    let w = INNER + 2.0 * OUT;
    let mark = blank(w, 58.0).bg(WHITE.alpha(0.1)).radius(15.0).key(Key::of("start-picked"), Motion::Stretch);
    let rows = s.found.iter().enumerate().map(|(i, f)| result(cx, i, f, i == picked, w));
    let mark = row([mark]).pad(0.0, picked as f32 * 58.0, 0.0, 0.0);
    let list = stack([mark, col(rows.collect::<Vec<_>>())]).w(Len::Px(w));
    let word = |s: &str| text(s, 14.0, 500).color(MUTED);
    let mut hint = vec![kbd("↑↓"), word("chọn"), kbd("Enter"), word("mở")];
    if cx.app.config.t3code.enabled && matches!(s.found.get(picked), Some(Found::Repo(_))) {
        hint.extend([kbd("Ctrl+Enter"), word("mở bằng VS Code")]);
    }
    let hint = row(hint).gap(7.0).h(Len::Px(28.0)).pad(2.0, 0.0, 2.0, 0.0);
    col([row([list]).pad(PAD - OUT, 0.0, 0.0, 0.0), inset(9.0, hint)])
}

struct Line<'a> {
    image: Node<Action>,
    name: String,
    sub: String,
    act: &'a str,
}

fn result(cx: &Cx, i: usize, f: &Found, on: bool, w: f32) -> Node<Action> {
    let plain = |name: &'static str| icon(name, 25.0);
    let line = |image, name: &str, sub: &str, act| Line { image, name: name.into(), sub: sub.into(), act };
    let t3 = cx.app.config.t3code.enabled;
    let l = match f {
        Found::Event(w) => line(
            icon("k-calendar", 25.0),
            &w.title,
            &pilune_core::when::summary(w, &cx.app.clock),
            "Thêm",
        ),
        Found::Todo(text) => line(plain("f-checkmark-circle"), text, "Việc cần làm", "Thêm"),
        Found::App(id) => line(app_icon(cx, id, 26.0), app_name(cx, id), "Ứng dụng", "Mở"),
        Found::Repo(path) => {
            let repo = cx.app.start.repos.iter().find(|r| r.path == *path);
            let sub = repo.map_or("Dự án".to_string(), |r| format!("Dự án, {}", repo_state(r)));
            let act = if t3 { "Mở trong T3 Code" } else { "Mở bằng VS Code" };
            line(icon("k-branch", 26.0), repo.map_or(path, |r| &r.name), &sub, act)
        }
        Found::File(f) => line(plain(file_icon(f.kind)), &f.name, &file_state(cx, f), "Mở file"),
        Found::Setting(s) => {
            let image = match s {
                Setting::Wifi => "f-wifi-1",
                Setting::Bluetooth => "f-bluetooth",
                Setting::Display => "f-desktop",
                Setting::Sound => "f-speaker-2",
                Setting::CleanRam => "f-broom",
                Setting::Layouts => "f-layout-column-two-split-right",
                Setting::Pilune => "f-settings",
            };
            let name = SETTINGS.iter().find(|x| x.0 == *s).map_or("", |x| x.1);
            line(plain(image), name, "Cài đặt", "Mở")
        }
        Found::Widget(id) => {
            let image = match cx.app.widgets.plugins.iter().find(|p| p.id == *id) {
                Some(p) => p.icon.as_ref().map_or(blank(0.0, 0.0), |g| super::widget::glyph(cx, g, 25.0)),
                None => super::widget::glyph(cx, &Glyph::Icon(widget::find(id).map_or("", |i| i.icon)), 25.0),
            };
            line(image, cx.app.cluster_name(id), "Tiện ích", "Mở")
        }
        Found::Calc { value, input } => line(plain("f-calculator"), value, input, "Chép"),
        Found::Timer(n) => line(plain("f-timer"), &format!("Hẹn giờ {n} phút"), "Bắt đầu ngay", "Bắt đầu"),
        Found::Focus(n) => line(plain("f-weather-moon"), &format!("Tập trung {n} phút"), "Bắt đầu ngay", "Bắt đầu"),
        Found::Port(n) => line(plain("f-globe"), &format!("localhost:{n}"), "Mở trong trình duyệt", "Mở"),
        Found::Web(q) => line(plain("f-globe"), &format!("Tìm “{q}” trên web"), &web_name(&cx.app.config.start.web), "Mở"),
    };
    let title = if matches!(f, Found::Calc { .. }) {
        ellipsis(&l.name, 20.0, 600).color(cx.theme().accent)
    } else {
        ellipsis(&l.name, 16.0, 600)
    };
    let mut kids = vec![
        row([l.image]).size(38.0, 38.0).center().bg(CHIP).radius(11.0),
        col([title, ellipsis(&l.sub, 13.0, 500).color(MUTED)]).grow(),
    ];
    if on {
        kids.push(text(l.act, 13.0, 600).color(MUTED));
    }
    let n = row(kids)
        .size(w, 58.0)
        .gap(14.0)
        .pad(9.0, 0.0, 9.0, 0.0)
        .radius(15.0)
        .button(l.name, Action::StartRun(i))
        .on(Gesture::Enter, Action::StartPick(Some(i)));
    match f {
        Found::App(id) => n
            .key(Key::at("start-app", id), Motion::Slide)
            .on(Gesture::Right, Action::StartMenu(Some(id.clone()))),
        _ => n,
    }
}

/// Tên trang tìm kiếm, lấy từ địa chỉ trong cấu hình.
fn web_name(template: &str) -> String {
    let host = template.split("://").nth(1).unwrap_or(template).split('/').next().unwrap_or_default();
    let host = host.strip_prefix("www.").unwrap_or(host);
    match host {
        "google.com" => "Google".into(),
        "duckduckgo.com" => "DuckDuckGo".into(),
        "bing.com" => "Bing".into(),
        _ => host.into(),
    }
}

// ---- Hàng dưới ----

fn footer(cx: &Cx) -> Node<Action> {
    let accent = cx.theme().accent;
    let name = &cx.app.name;
    let initial: String = name.trim().chars().next().into_iter().flat_map(char::to_uppercase).collect();
    let face = if initial.is_empty() { icon("f-person", 16.0) } else { text(initial, 14.0, 700) };
    let face = row([face.color(BLACK)]).size(30.0, 30.0).center().bg(accent).radius(15.0);
    let button = |image: &'static str, label: &str, action: Action, ask: Option<&str>| {
        let color = if ask.is_some() { WARN } else { WHITE };
        let mut kids = vec![icon(image, 18.0).color(color)];
        kids.extend(ask.map(|s| text(s, 14.0, 600).color(color)));
        row(kids)
            .h(Len::Px(36.0))
            .center()
            .gap(7.0)
            .pad(9.0, 0.0, 9.0, 0.0)
            .radius(11.0)
            .hover(CHIP)
            .button(label, action)
    };
    let ask = |what: Sys, s: &'static str| (cx.app.start.confirm == Some(what)).then_some(s);
    row([
        row([row([face]).pad(2.0, 0.0, 7.0, 0.0), ellipsis(name, 14.0, 600).max_w(220.0)])
            .h(Len::Px(36.0))
            .gap(4.0)
            .radius(11.0)
            .button("Cài đặt Pilune", Action::Settings(settings::Do::Open(settings::Tab::Bar))),
        space(),
        button("f-settings", "Cài đặt", Action::Sys(Sys::Settings), None),
        button("f-lock-closed", "Khóa", Action::Sys(Sys::Lock), None),
        button("f-sleep", "Ngủ", Action::Sys(Sys::Sleep), None),
        button("f-arrow-clockwise", "Khởi động lại", Action::Sys(Sys::Restart), ask(Sys::Restart, "Khởi động lại?")),
        button("f-power", "Tắt máy", Action::Sys(Sys::ShutDown), ask(Sys::ShutDown, "Tắt máy?")),
    ])
    .h(Len::Px(72.0))
    .gap(4.0)
    .key(Key::of("start-foot"), Motion::Slide)
    .pad(PAD, 14.0, PAD, 14.0)
}
