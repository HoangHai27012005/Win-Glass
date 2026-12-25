//! Cửa sổ Cài đặt. Cột trái là các trang, bên phải là từng nhóm dòng. Mọi công tắc ghi thẳng vào file cấu hình.

use pilune_core::color::{BLACK, Color, MUTED, TILE, WARN, WHITE};
use pilune_core::config::{Edge, Magnify, OpenBy, Shape as BarShape, Value};
use pilune_core::data::Tool;
use pilune_core::msg::Action;
use pilune_core::settings::{self, Do, LEFT_END, RIGHT_END, Settings, Side, Slot, Tab};
use pilune_core::widget::time::city_now;
use pilune_core::widget::{ALL, Glyph, Group, Plugin, PluginField, PluginState, WidgetId, find, zones};
use pilune_ui::node::{Align, Fill, Key, Kind, Len, Live, Motion, Node, TextStyle, col, icon, pic, row, stack, text};

use super::cards::{blank, switch, title};
use super::{Cluster, Cx, ellipsis, small_button, tool_badge, tool_logo};

/// Cỡ cửa sổ, chưa nhân tỉ lệ hiển thị.
pub const SIZE: (f32, f32) = (900.0, 640.0);
const SIDE_W: f32 = 216.0;
const PAD: f32 = 26.0;
const HEAD_H: f32 = 60.0;
/// Bề rộng phần nội dung bên phải.
const W: f32 = SIZE.0 - SIDE_W - PAD * 2.0;
const HOVER: Color = WHITE.alpha(0.07);
const CHIP: Color = WHITE.alpha(0.12);
const CHIP_HOVER: Color = WHITE.alpha(0.18);

type N = Node<Action>;

fn act(what: Do) -> Action {
    Action::Settings(what)
}

fn put(section: &str, key: &str, value: Value) -> Action {
    act(Do::Put(section.into(), key.into(), value))
}

fn choose(section: &str, key: &str, value: &str) -> Action {
    put(section, key, Value::Text(value.into()))
}

pub fn settings(cx: &Cx, s: &Settings) -> N {
    let theme = cx.theme();
    let motion = if s.back { Motion::PageBack } else { Motion::PageForward };
    let page = match s.plugin {
        Some(id) => format!("{:?}/{id}", s.tab),
        None => format!("{:?}", s.tab),
    };
    // Mô hình của thanh đứng yên ở trên, nên thêm bớt gì trong kho bên dưới cũng thấy ngay.
    let (model, model_h) = if s.tab == Tab::Bar { (Some(model(cx, s)), MODEL_H) } else { (None, 0.0) };
    let body = col(body(cx, s))
        .pad(PAD, 2.0, PAD, PAD)
        .w(Len::Px(SIZE.0 - SIDE_W))
        .h(Len::Px(SIZE.1 - HEAD_H - model_h))
        .scroll()
        .key(Key::at("settings-page", page), motion);
    // Danh sách thành phố mở ra ở gần cuối trang nên phải cuộn tới cho thấy.
    let body = if s.editing == Some(Slot::Zone) { body.reveal(Key::of("zone-pick"), s.turn, false) } else { body };
    let page: Vec<N> = [head(cx, s)].into_iter().chain(model).chain([body]).collect();
    row([side(cx, s), col(page).w(Len::Px(SIZE.0 - SIDE_W)).h(Len::Px(SIZE.1))])
        .align(Align::Start)
        .size(SIZE.0, SIZE.1)
        .fill(Fill::Down(vec![(0.0, theme.top), (300.0, Color::rgb(0x0a0a0a))]))
}

fn tab_icon(t: Tab) -> &'static str {
    match t {
        Tab::Hello => "k-w-sunrise",
        Tab::Bar => "k-apps-list",
        Tab::Look => "k-paint-brush",
        Tab::Pill => "k-clock-alarm",
        Tab::Plugins => "k-puzzle-piece",
        Tab::Apps => "k-document-text",
        Tab::Start => "i-windows11",
        Tab::Ai => "k-bot-sparkle",
        Tab::Clock => "k-calendar",
        Tab::Memory => "k-ram",
        Tab::Privacy => "k-shield-checkmark",
        Tab::About => "k-lightbulb",
    }
}

fn side(cx: &Cx, s: &Settings) -> N {
    const H: f32 = 36.0;
    let list = s.tabs();
    let at = list.iter().position(|&t| t == s.tab).unwrap_or(0) as f32;
    let mark = blank(Len::Px(SIDE_W - 24.0), H).bg(WHITE.alpha(0.13)).radius(10.0).key(Key::of("settings-tab"), Motion::Stretch);
    let tabs: Vec<N> = list
        .iter()
        .map(|&t| {
            row([icon(tab_icon(t), 19.0), text(t.name(), 14.0, if t == s.tab { 600 } else { 500 })])
                .gap(11.0)
                .pad(11.0, 0.0, 11.0, 0.0)
                .h(Len::Px(H))
                .w(Len::Px(SIDE_W - 24.0))
                .radius(10.0)
                .hover(HOVER)
                .button(t.name(), act(Do::Open(t)))
        })
        .collect();
    let name = &cx.app.name;
    let who = if name.is_empty() { "Pilune".to_string() } else { name.clone() };
    col([
        row([text("Cài đặt", 16.0, 600)]).h(Len::Px(HEAD_H)).pad(11.0, 0.0, 0.0, 0.0),
        stack([row([mark]).pad(0.0, at * H, 0.0, 0.0), col(tabs)]),
        blank(Len::Px(1.0), (SIZE.1 - HEAD_H - H * list.len() as f32 - 44.0).max(8.0)),
        row([ellipsis(who, 13.0, 500).color(MUTED)]).pad(11.0, 0.0, 11.0, 0.0),
    ])
    .pad(12.0, 0.0, 12.0, 0.0)
    .w(Len::Px(SIDE_W))
    .h(Len::Px(SIZE.1))
    .bg(BLACK.alpha(0.22))
}

fn head(cx: &Cx, s: &Settings) -> N {
    let round = |name: &'static str, label: &str, a: Action| {
        row([icon(name, 14.0)]).size(28.0, 28.0).center().radius(14.0).bg(CHIP).hover(CHIP_HOVER).button(label, a)
    };
    let mut kids = vec![];
    let name = match s.plugin {
        Some(id) => {
            kids.push(round("f-chevron-left", "Quay lại", act(Do::Plugin(None))));
            cx.app.cluster_name(id).to_string()
        }
        None => s.tab.name().to_string(),
    };
    kids.push(ellipsis(name, 20.0, 600).grow());
    kids.push(round("f-subtract", "Thu nhỏ", act(Do::Minimize)));
    kids.push(round("f-dismiss", "Đóng", act(Do::Close)));
    row(kids).gap(10.0).h(Len::Px(HEAD_H)).pad(PAD, 0.0, 16.0, 0.0).w(Len::Px(SIZE.0 - SIDE_W))
}

fn body(cx: &Cx, s: &Settings) -> Vec<N> {
    match s.tab {
        Tab::Hello => hello(cx, s),
        Tab::Bar => bar(cx, s),
        Tab::Look => look(cx, s),
        Tab::Pill => pill(cx, s),
        Tab::Plugins => match s.plugin.and_then(|id| cx.app.widgets.plugins.iter().find(|p| p.id == id)) {
            Some(p) => plugin(cx, s, p),
            None => plugins(cx),
        },
        Tab::Apps => apps(cx, s),
        Tab::Start => start(cx, s),
        Tab::Ai => ai(cx, s),
        Tab::Clock => clock(cx, s),
        Tab::Memory => memory(cx, s),
        Tab::Privacy => privacy(cx),
        Tab::About => about(cx),
    }
}

// ---- Mảnh dùng chung ----

/// Một nhóm dòng trong cùng một ô bo góc, có tên ở trên.
fn group(name: &str, rows: Vec<N>) -> N {
    let boxed = col(rows).pad(0.0, 5.0, 0.0, 5.0).bg(TILE).radius(15.0).w(Len::Px(W));
    let mut kids = vec![];
    if !name.is_empty() {
        kids.push(title(name).pad(4.0, 0.0, 0.0, 8.0));
    }
    kids.push(boxed);
    col(kids).pad(0.0, 0.0, 0.0, 20.0)
}

fn note(s: impl Into<String>) -> N {
    let style = TextStyle { lines: 6, line: 1.4, ..TextStyle::new(13.0, 500) };
    Node::new(Kind::Text(s.into(), style)).color(MUTED).w(Len::Px(W - 8.0)).pad(4.0, 0.0, 4.0, 0.0)
}

fn words(name: &str, sub: &str) -> N {
    let mut kids = vec![ellipsis(name, 14.0, 600)];
    if !sub.is_empty() {
        kids.push(ellipsis(sub, 13.0, 500).color(MUTED));
    }
    col(kids).grow()
}

fn line(kids: Vec<N>) -> N {
    row(kids).gap(12.0).pad(15.0, 7.0, 13.0, 7.0).w(Len::Px(W))
}

fn setting(name: &str, sub: &str, right: N) -> N {
    let h = if sub.is_empty() { 44.0 } else { 54.0 };
    line(vec![words(name, sub), right]).h(Len::Px(h))
}

fn onoff(cx: &Cx, name: &str, on: bool, a: Action) -> N {
    row([switch(cx, &format!("settings/{name}"), on)]).center().size(46.0, 30.0).button(name, a)
}

fn toggle(cx: &Cx, name: &str, sub: &str, on: bool, section: &str, key: &str) -> N {
    setting(name, sub, onoff(cx, name, on, put(section, key, Value::Bool(!on))))
}

/// Chọn một trong vài lựa chọn. Nền của mục đang chọn trượt tới mục mới.
fn segments(cx: &Cx, name: &str, options: &[(&str, bool, Action)]) -> N {
    const H: f32 = 30.0;
    let wide = options
        .iter()
        .map(|o| pilune_ui::layout(cx.ink, &text::<Action>(o.0, 13.0, 600), 400.0, 40.0).rect.w)
        .fold(0.0, f32::max)
        .ceil()
        + 24.0;
    let at = options.iter().position(|o| o.1);
    let mark = at.map(|i| {
        let mark = blank(Len::Px(wide), H - 4.0).bg(WHITE.alpha(0.22)).radius(8.0).key(Key::at("segment", name), Motion::Stretch);
        row([mark]).pad(2.0 + i as f32 * wide, 2.0, 0.0, 0.0)
    });
    let cells = options.iter().map(|(label, on, a)| {
        row([text(*label, 13.0, 600).color(if *on { WHITE } else { MUTED })])
            .size(wide, H)
            .center()
            .radius(8.0)
            .button(format!("{name}: {label}"), a.clone())
    });
    let cells = row(cells.collect::<Vec<_>>()).pad(2.0, 0.0, 2.0, 0.0);
    stack(mark.into_iter().chain([cells]).collect::<Vec<_>>())
        .bg(WHITE.alpha(0.08))
        .radius(10.0)
        .size(wide * options.len() as f32 + 4.0, H)
}

fn button(label: &str, a: Action) -> N {
    small_button(label, a)
}

/// Ô gõ đang mở, kèm nút Lưu (hoặc nhãn tuỳ chọn như "Tiếp").
fn typing(cx: &Cx, s: &Settings, hint: &str, secret: bool) -> N {
    typing_with(cx, s, hint, secret, "Lưu")
}

fn typing_with(cx: &Cx, s: &Settings, hint: &str, secret: bool, save_label: &str) -> N {
    let field = Node::new(Kind::Input {
        hint: hint.into(),
        style: TextStyle::new(14.0, 500),
        make: |t| act(Do::Typed(t)),
        live: Some(Live { value: s.text.clone(), turn: s.turn, typed: |t| act(Do::Typing(t)), nav: |_| None }),
        secret,
    })
    .grow()
    .key(Key::of("settings-field"), Motion::Slide);
    let field = row([field]).h(Len::Px(34.0)).pad(11.0, 0.0, 11.0, 0.0).bg(BLACK.alpha(0.35)).radius(10.0).grow();
    let save = row([text(save_label, 13.0, 600).color(BLACK)])
        .h(Len::Px(30.0))
        .pad(13.0, 0.0, 13.0, 0.0)
        .center()
        .bg(cx.theme().accent)
        .hover(WHITE.alpha(0.15))
        .radius(9.0)
        .button(save_label, act(Do::Save));
    line(vec![field, save, button("Thôi", act(Do::Edit(None)))]).gap(8.0).h(Len::Px(50.0))
}

/// Dòng có chữ sửa được: bấm Sửa thì chính dòng đó thành ô gõ.
fn editable(cx: &Cx, s: &Settings, name: &str, value: &str, hint: &str, slot: Slot) -> N {
    if s.editing.as_ref() == Some(&slot) {
        return typing(cx, s, hint, false);
    }
    let shown = if value.is_empty() { hint } else { value };
    setting(name, shown, button("Sửa", act(Do::Edit(Some(slot)))))
}

/// Danh sách có nút bỏ từng dòng và một dòng để thêm.
fn list(cx: &Cx, s: &Settings, items: &[(String, String, Action)], add: &str, hint: &str, slot: Slot) -> Vec<N> {
    let mut rows: Vec<N> = items
        .iter()
        .map(|(name, sub, remove)| {
            let drop = row([icon("f-dismiss", 12.0).color(MUTED)])
                .size(30.0, 30.0)
                .center()
                .radius(9.0)
                .hover(CHIP)
                .button(format!("Bỏ {name}"), remove.clone());
            setting(name, sub, drop)
        })
        .collect();
    if s.editing.as_ref() == Some(&slot) {
        rows.push(typing(cx, s, hint, false));
    } else {
        let plus = row([icon("f-add", 14.0), text(add, 13.0, 600)]).gap(8.0);
        rows.push(
            row([plus])
                .h(Len::Px(40.0))
                .pad(15.0, 0.0, 15.0, 0.0)
                .w(Len::Px(W))
                .radius(10.0)
                .hover(HOVER)
                .button(add, act(Do::Edit(Some(slot)))),
        );
    }
    rows
}

/// Danh sách chữ nằm thẳng trong file cấu hình.
fn plain_list(cx: &Cx, s: &Settings, items: &[String], section: &str, key: &str, add: &str, hint: &str) -> Vec<N> {
    let rows: Vec<_> = items
        .iter()
        .map(|x| (x.clone(), String::new(), act(Do::Remove(section.into(), key.into(), x.clone()))))
        .collect();
    list(cx, s, &rows, add, hint, Slot::Append(section.into(), key.into()))
}

fn cluster_icon(cx: &Cx, id: &str, size: f32) -> N {
    if let Some(i) = find(id) {
        return super::widget::glyph(cx, &Glyph::Icon(i.icon), size);
    }
    match cx.app.widgets.plugins.iter().find(|p| p.id == id).and_then(|p| p.icon.as_ref()) {
        Some(g) => super::widget::glyph(cx, g, size),
        None => icon("k-puzzle-piece", size),
    }
}

// ---- Bắt đầu ----

fn hello_tool_name(t: Tool) -> &'static str {
    match t {
        Tool::Claude => "Claude Code",
        Tool::Codex => "Codex",
        Tool::Antigravity => "Antigravity",
        Tool::OpenCode => "OpenCode",
        Tool::Other => "Công cụ khác",
    }
}

/// Ô nơi xem thời tiết, dùng chung cho trang Bắt đầu và trang Lịch và thời tiết.
fn weather_rows(cx: &Cx, s: &Settings) -> Vec<N> {
    let c = &cx.app.config;
    let st = &cx.app.widgets.online;
    let mut rows = vec![];
    if s.editing == Some(Slot::City) {
        rows.push(typing(cx, s, "Gõ tên thành phố, ví dụ Hà Nội", false));
    } else if c.thoi_tiet.noi.is_empty() {
        rows.push(setting(
            "Nơi xem thời tiết",
            "Chưa chọn",
            button("Chọn", act(Do::Edit(Some(Slot::City)))),
        ));
    } else {
        rows.push(setting(
            "Nơi xem thời tiết",
            &c.thoi_tiet.noi,
            row([
                button("Chọn lại", act(Do::Edit(Some(Slot::City)))),
                button("Xoá", choose("thoi_tiet", "noi", "")),
            ])
            .gap(8.0),
        ));
    }
    if st.city_searching {
        rows.push(line(vec![text("Đang tìm thành phố…", 13.0, 500).color(MUTED)]).h(Len::Px(36.0)));
    } else if let Some(err) = &st.city_err {
        rows.push(line(vec![ellipsis(format!("Không tìm được: {err}"), 13.0, 500).color(WARN)]).h(Len::Px(36.0)));
    } else if !st.city_hits.is_empty() {
        for (i, h) in st.city_hits.iter().enumerate() {
            let sub = match (h.region.is_empty() || h.region == h.name, h.country.is_empty()) {
                (false, false) => format!("{}, {}", h.region, h.country),
                (false, true) => h.region.clone(),
                (true, false) => h.country.clone(),
                (true, true) => format!("{:.2}, {:.2}", h.lat, h.lon),
            };
            rows.push(setting(
                &h.name,
                &sub,
                button(
                    "Chọn",
                    Action::Widget(pilune_core::widget::Do::Online(
                        pilune_core::widget::online::Do::CityPick(i),
                    )),
                ),
            ));
        }
    } else if st.city_searched {
        rows.push(line(vec![text("Không tìm thấy nơi nào khớp.", 13.0, 500).color(MUTED)]).h(Len::Px(36.0)));
    }
    rows
}

fn hello(cx: &Cx, s: &Settings) -> Vec<N> {
    let app = cx.app;
    let c = &app.config;
    let edge = |name, e: Edge, key| (name, c.thanh.vi_tri == e, choose("thanh", "vi_tri", key));
    let shape = |name, v: BarShape, key| (name, c.pill.dang == v, choose("pill", "dang", key));

    let mut tools: Vec<Tool> = vec![];
    for q in &app.quotas {
        if !tools.contains(&q.tool) {
            tools.push(q.tool);
        }
    }
    let ai_sub = if tools.is_empty() {
        "Chưa thấy công cụ AI nào trên máy".to_string()
    } else {
        let names: Vec<&str> = tools.iter().map(|&t| hello_tool_name(t)).collect();
        format!("Đã thấy {}", names.join(", "))
    };
    let ai_right = if tools.is_empty() {
        button("AI và GitHub", act(Do::Open(Tab::Ai)))
    } else {
        row(tools.iter().map(|&t| tool_logo(t, 18.0)).collect::<Vec<_>>()).gap(8.0)
    };

    let mut quick = vec![
        setting(
            "Vị trí thanh",
            "",
            segments(cx, "Vị trí", &[edge("Trên", Edge::Tren, "tren"), edge("Dưới", Edge::Duoi, "duoi")]),
        ),
        setting(
            "Dáng của pill",
            "Notch dính mép trên, chỉ dùng khi thanh ở trên",
            segments(cx, "Dáng", &[shape("Nổi", BarShape::Noi, "noi"), shape("Notch", BarShape::Notch, "notch")]),
        ),
        setting(
            "Chạy cùng Windows",
            "",
            onoff(cx, "Chạy cùng Windows", app.autostart, Action::Autostart(!app.autostart)),
        ),
    ];
    quick.extend(weather_rows(cx, s));
    quick.push(setting("Công cụ AI", &ai_sub, ai_right));

    let tips = [
        ("Trỏ vào pill", "Mở bảng chính với nhạc, hẹn giờ, lịch và thông báo"),
        ("Phím Win", "Mở Start để tìm app, dự án và file"),
        ("Alt+Tab", "Chuyển nhanh cửa sổ, có hình xem trước và gõ để lọc"),
        ("Bấm phải vào pill", "Mở lại Cài đặt hoặc hiện taskbar của Windows"),
    ]
    .map(|(title, sub)| line(vec![words(title, sub)]).h(Len::Px(48.0)))
    .into();

    let done = row([text("Xong", 14.0, 600).color(BLACK)])
        .h(Len::Px(36.0))
        .pad(24.0, 0.0, 24.0, 0.0)
        .center()
        .bg(cx.theme().accent)
        .hover(WHITE.alpha(0.15))
        .radius(10.0)
        .button("Xong", act(Do::Close));

    vec![
        group("", quick),
        group("Bốn thao tác hay dùng", tips),
        row([done]).w(Len::Px(W)).justify(Align::End),
    ]
}

// ---- Thanh ----

const MODEL_H: f32 = 148.0;
const GAP: f32 = 10.0;

/// Mô hình thu nhỏ của thanh thật: kéo để đổi chỗ, kéo ra ngoài để bỏ, bấm để chọn.
fn model(cx: &Cx, s: &Settings) -> N {
    const PILL: f32 = 58.0;
    const STATUS: f32 = 74.0;
    let (left, right) = cx.app.bar_order();
    let walls = left.contains(&"hinh_nen");
    let left: Vec<WidgetId> = left.into_iter().filter(|id| *id != "hinh_nen").collect();
    // Đang kéo ra ngoài thì vẫn tính chỗ của nó, để các ô khác không phình ra.
    let out = usize::from(cx.app.sorting.as_ref().is_some_and(|x| x.away));
    let count = (left.len() + right.len() + out + usize::from(walls)).max(1) as f32;
    let cell = ((W - 20.0 - PILL - STATUS) / count).clamp(30.0, 84.0);
    let missing = missing(cx, &left, &right);

    let chip = |id: WidgetId| {
        let name = cx.app.cluster_name(id).to_string();
        let on = s.picked == Some(id);
        let carried = cx.app.sorting.as_ref().is_some_and(|x| x.id == id);
        let hidden = missing.iter().any(|m| m.0 == id);
        let mut kids = vec![cluster_icon(cx, id, 20.0)];
        if cell >= 52.0 {
            kids.push(ellipsis(&name, 11.0, 500).color(if on { WHITE } else { MUTED }).max_w(cell - 6.0));
        }
        let n = col(kids)
            .gap(5.0)
            .center()
            .size(cell - 4.0, if cell >= 52.0 { 54.0 } else { 36.0 })
            .radius(12.0)
            .hover(HOVER)
            .opacity(if carried { 0.3 } else if hidden { 0.45 } else { 1.0 })
            .button(&name, act(Do::Pick(if on { None } else { Some(id) })))
            .key(Key::at("order", id), Motion::Slide);
        let n = if on { n.bg(cx.theme().accent.alpha(0.24)) } else { n.bg(WHITE.alpha(0.07)) };
        if cell >= 52.0 { n } else { n.tip(name) }
    };
    let drag = |id: WidgetId| {
        chip(id).sort(settings::code(id), Some(|id, step| act(Do::Sort { id, step, bar: false })))
    };

    let pill = row([text("Pill", 12.0, 600).color(MUTED)]).size(PILL - 8.0, 30.0).center().radius(15.0).bg(BLACK.alpha(0.55));
    let time = format!("{:02}:{:02}", cx.app.clock.hour, cx.app.clock.minute);
    let status = row([icon("f-wifi-1", 14.0).color(MUTED), text(time, 12.0, 600).color(MUTED)])
        .gap(6.0)
        .size(STATUS - 4.0, 54.0)
        .center()
        .sort(RIGHT_END, None);
    let mut kids: Vec<N> = vec![];
    kids.extend(walls.then(|| chip("hinh_nen")));
    kids.push(blank(Len::Fill(1.0), 1.0));
    if left.is_empty() {
        kids.push(row([text("Kéo vào đây", 12.0, 500).color(MUTED)]).size(92.0, 54.0).center().sort(LEFT_END, None));
    }
    kids.extend(left.iter().map(|&id| drag(id)));
    kids.push(row([pill]).size(PILL, 54.0).center());
    kids.extend(right.iter().map(|&id| drag(id)));
    kids.push(blank(Len::Fill(1.0), 1.0));
    kids.push(status);
    let strip = row(kids).gap(0.0).align(Align::Center).size(W, 74.0).pad(10.0, 0.0, 6.0, 0.0).radius(18.0).bg(TILE);
    col([strip, about_picked(cx, s, &missing)]).pad(PAD, 2.0, PAD, 0.0).w(Len::Px(SIZE.0 - SIDE_W)).h(Len::Px(MODEL_H))
}

/// Các cụm có trong hàng mà thanh không hiện, kèm lý do.
fn missing(cx: &Cx, left: &[WidgetId], right: &[WidgetId]) -> Vec<(WidgetId, &'static str)> {
    let shown = super::bar(cx, cx.screen_w(), pilune_ui::layout(cx.ink, &super::pill(cx), cx.screen_w(), 100.0).rect.w);
    left.iter()
        .chain(right)
        .map(|&id| (id, Cluster::of(id)))
        .filter(|(_, c)| !shown.iter().any(|x| x.0 == *c))
        .map(|(id, c)| (id, if c.shows(cx) { "đang ẩn vì thanh hết chỗ" } else { "chưa có gì để hiện" }))
        .collect()
}

/// Dòng dưới mô hình: việc làm được với cụm đang chọn, cụm nào đang ẩn, hoặc cách dùng.
fn about_picked(cx: &Cx, s: &Settings, missing: &[(WidgetId, &'static str)]) -> N {
    let base = |kids: Vec<N>| row(kids).gap(8.0).align(Align::Center).h(Len::Px(52.0)).pad(4.0, 0.0, 0.0, 0.0).w(Len::Px(W));
    let Some((id, side)) = s.picked.and_then(|id| Some((id, cx.app.side_of(id)?))) else {
        let full: Vec<&str> =
            missing.iter().filter(|m| m.1.contains("hết chỗ")).map(|m| cx.app.cluster_name(m.0)).collect();
        let who = if full.len() > 2 { format!("{} cụm mờ ở trên", full.len()) } else { full.join(" và ") };
        return base(vec![if full.is_empty() {
            ellipsis("Kéo để đổi chỗ, kéo ra ngoài để bỏ. Kéo ngay trên thanh thật cũng được.", 13.0, 500).color(MUTED)
        } else {
            ellipsis(format!("Thanh hết chỗ nên đang ẩn {who}. Bỏ bớt, hoặc kéo lại gần pill."), 13.0, 500).color(WARN)
        }]);
    };
    let why = missing.iter().find(|m| m.0 == id).map(|m| m.1);
    let place = if side == Side::Left { "bên trái pill" } else { "bên phải pill" };
    let mut kids = vec![col([
        ellipsis(cx.app.cluster_name(id), 14.0, 600),
        ellipsis(why.unwrap_or(place), 13.0, 500).color(if why.is_some() { WARN } else { MUTED }),
    ])
    .grow()];
    let parts = cx.app.bar_parts(id);
    kids.extend((parts.len() > 1).then(|| {
        let chips = parts.into_iter().map(|(part, on)| {
            let name = super::cards::part_name(part);
            let n = row([text(name, 13.0, 600).color(if on { WHITE } else { MUTED })])
                .h(Len::Px(28.0))
                .pad(11.0, 0.0, 11.0, 0.0)
                .center()
                .radius(9.0)
                .hover(HOVER);
            let n = if on { n.bg(cx.theme().accent.alpha(0.3)) } else { n };
            let label = if on { format!("Ẩn {name} trên thanh") } else { format!("Hiện {name} trên thanh") };
            n.button(label, act(Do::Part(id, part)))
        });
        row(chips.collect::<Vec<_>>()).gap(2.0).pad(2.0, 0.0, 2.0, 0.0).h(Len::Px(32.0)).align(Align::Center).radius(11.0).bg(WHITE.alpha(0.07))
    }));
    if id != "hinh_nen" {
        let (name, to) = if side == Side::Left { ("Sang bên phải", Side::Right) } else { ("Sang bên trái", Side::Left) };
        kids.push(button(name, act(Do::Place(id, Some(to)))));
    }
    kids.push(button("Bỏ khỏi thanh", act(Do::Place(id, None))));
    base(kids)
}

fn bar(cx: &Cx, s: &Settings) -> Vec<N> {
    let side = roomier(cx);
    let c = &cx.app.config.thanh;
    let edge = |name, e: Edge, key| (name, c.vi_tri == e, choose("thanh", "vi_tri", key));
    let half = |name: &str, right: N| {
        row([text(name, 14.0, 600).grow(), right]).size((W - GAP) * 0.5, 50.0).align(Align::Center).pad(15.0, 0.0, 11.0, 0.0).radius(15.0).bg(TILE)
    };
    let options = row([
        half("Vị trí thanh", segments(cx, "Vị trí", &[edge("Ở trên", Edge::Tren, "tren"), edge("Ở dưới", Edge::Duoi, "duoi")])),
        half("Hiện trên màn hình phụ", onoff(cx, "Hiện trên màn hình phụ", c.man_phu, put("thanh", "man_phu", Value::Bool(!c.man_phu)))),
    ])
    .gap(GAP);

    let field = Node::new(Kind::Input {
        hint: "Tìm tiện ích".into(),
        style: TextStyle::new(14.0, 500),
        make: |t| act(Do::Query(t)),
        live: Some(Live { value: s.query.clone(), turn: s.turn, typed: |t| act(Do::Query(t)), nav: |_| None }),
        secret: false,
    })
    .grow()
    .key(Key::of("settings-search"), Motion::Slide);
    let field = row([icon("f-search", 15.0).color(MUTED), field])
        .gap(8.0)
        .align(Align::Center)
        .size(236.0, 34.0)
        .pad(11.0, 0.0, 11.0, 0.0)
        .bg(BLACK.alpha(0.35))
        .radius(10.0);
    let heading = row([text("Kho tiện ích", 16.0, 600).grow(), field]).align(Align::Center).w(Len::Px(W)).h(Len::Px(58.0)).pad(4.0, 12.0, 0.0, 0.0);

    let mut out = vec![options, heading];
    if s.query.trim().is_empty() {
        let chip = |label: &str, g: Option<Group>| {
            let on = s.group == g;
            let n = row([text(label, 13.0, 600).color(if on { WHITE } else { MUTED })])
                .h(Len::Px(30.0))
                .pad(12.0, 0.0, 12.0, 0.0)
                .center()
                .radius(15.0)
                .hover(HOVER)
                .key(Key::at("group", label), Motion::Stretch);
            (if on { n.bg(WHITE.alpha(0.16)) } else { n }).button(label, act(Do::Group(g)))
        };
        let mut chips = vec![chip("Tất cả", None)];
        chips.extend(Group::ALL.map(|g| chip(g.name(), Some(g))));
        out.push(row(chips).gap(4.0).pad(0.0, 6.0, 0.0, 14.0));
        for g in Group::ALL.into_iter().filter(|g| s.group.is_none_or(|x| x == *g)) {
            out.push(title(g.name()).pad(4.0, 0.0, 0.0, 8.0));
            out.push(tiles(ALL.iter().filter(|i| i.group == g).map(|i| tile(cx, side, i.id, i.name, i.about)).collect()));
        }
        let plus = row([icon("f-plug-connected", 15.0), text("Xem thêm plugin", 13.0, 600)]).gap(8.0);
        out.push(plus.h(Len::Px(34.0)).pad(13.0, 0.0, 13.0, 0.0).align(Align::Center).radius(10.0).bg(CHIP).hover(HOVER).button("Xem thêm plugin", act(Do::Open(Tab::Plugins))));
        return out;
    }
    let plugins = cx.app.widgets.plugins.iter().filter(|p| settings::fits(&s.query, &p.name, &p.about).is_some());
    let mut found: Vec<N> = settings::search(&s.query).into_iter().map(|i| tile(cx, side, i.id, i.name, i.about)).collect();
    found.extend(plugins.map(|p| tile(cx, side, p.id, &p.name, &p.about)));
    out.push(blank(Len::Px(1.0), 8.0));
    out.push(if found.is_empty() { note("Không có tiện ích nào như vậy.") } else { tiles(found) });
    out
}

/// Các ô xếp hai cột.
fn tiles(list: Vec<N>) -> N {
    let mut rows = vec![];
    let mut list = list.into_iter().peekable();
    while list.peek().is_some() {
        rows.push(row(list.by_ref().take(2).collect::<Vec<_>>()).gap(GAP));
    }
    col(rows).gap(GAP).pad(0.0, 0.0, 0.0, 20.0)
}

/// Một tiện ích trong kho: bấm là đặt lên thanh hoặc bỏ xuống.
fn tile(cx: &Cx, side: Side, id: WidgetId, name: &str, about: &str) -> N {
    let on = cx.app.side_of(id).is_some();
    let accent = cx.theme().accent;
    let mark = row([icon(if on { "f-checkmark" } else { "f-add" }, 13.0).color(if on { BLACK } else { WHITE })])
        .size(24.0, 24.0)
        .center()
        .radius(12.0)
        .bg(if on { accent } else { CHIP });
    let style = TextStyle { lines: 2, line: 1.3, ..TextStyle::new(12.5, 500) };
    let words = col([ellipsis(name, 14.0, 600), Node::new(Kind::Text(about.into(), style)).color(MUTED)]).gap(1.0).grow();
    // Plugin còn thiếu khoá thì mở trang của nó để điền trước.
    let setup = cx.app.widgets.plugins.iter().any(|p| p.id == id && p.state == PluginState::NeedsSetup);
    let click = match (on, setup) {
        (true, _) => Do::Place(id, None),
        (false, true) => Do::Plugin(Some(id)),
        (false, false) => Do::Place(id, Some(side)),
    };
    let label = if on { format!("Bỏ {name} khỏi thanh") } else { format!("Đặt {name} lên thanh") };
    row([cluster_icon(cx, id, 25.0), words, mark])
        .gap(12.0)
        .align(Align::Center)
        .size((W - GAP) * 0.5, 72.0)
        .pad(14.0, 0.0, 12.0, 0.0)
        .radius(15.0)
        .bg(if on { accent.alpha(0.15) } else { TILE })
        .hover(HOVER)
        .button(label, act(click))
}

/// Bên còn nhiều chỗ trống hơn, để tiện ích mới thêm không bị ẩn ngay. Phải đo cả thanh nên mỗi trang chỉ hỏi một lần.
fn roomier(cx: &Cx) -> Side {
    let w = cx.screen_w();
    let shown = super::bar(cx, w, pilune_ui::layout(cx.ink, &super::pill(cx), w, 100.0).rect.w);
    let inner = || shown.iter().filter(|x| !matches!(x.0, Cluster::Walls | Cluster::Status));
    let left = inner().map(|x| x.1.x).fold(w * 0.5, f32::min);
    let end = shown.iter().find(|x| x.0 == Cluster::Status).map_or(w, |x| x.1.x);
    let right = end - inner().map(|x| x.1.x + x.1.w).fold(w * 0.5, f32::max);
    if left > right { Side::Left } else { Side::Right }
}

// ---- Giao diện ----

fn look(cx: &Cx, s: &Settings) -> Vec<N> {
    const COLORS: [(&str, &str); 7] = [
        ("Xanh dương", "#8ab4ff"),
        ("Xanh ngọc", "#5fd3c4"),
        ("Xanh lá", "#8fd98a"),
        ("Vàng", "#f2cf63"),
        ("Cam", "#f0a36b"),
        ("Hồng", "#f191b2"),
        ("Tím", "#b9a0f5"),
    ];
    let c = &cx.app.config;
    let shape = |name, v: BarShape, key| (name, c.pill.dang == v, choose("pill", "dang", key));
    let now = c.mau.nhan.to_lowercase();
    let dot = |name: &str, fill: Fill, on: bool, value: &str| {
        let inside = Node::new(Kind::Space).size(22.0, 22.0).fill(fill).radius(11.0);
        let ring = row([inside]).size(30.0, 30.0).center().radius(15.0);
        let ring = if on { ring.bg(WHITE.alpha(0.55)) } else { ring.hover(CHIP) };
        ring.button(name, choose("mau", "nhan", value))
    };
    let own = [cx.theme().accent, cx.theme().accent_light];
    let mut dots = vec![dot("Theo hình nền", Fill::Down(vec![(0.0, own[1]), (22.0, own[0])]), now.is_empty(), "")];
    dots.extend(COLORS.map(|(name, hex)| {
        let c = pilune_core::color::hex(hex).unwrap_or(WHITE);
        dot(name, Fill::Color(c), now == hex, hex)
    }));
    let name = if now.is_empty() {
        "Theo hình nền".to_string()
    } else {
        COLORS.iter().find(|x| x.1 == now).map_or(now.clone(), |x| x.0.to_string())
    };
    vec![
        group(
            "",
            vec![
                setting(
                    "Dáng của pill",
                    "Notch dính vào mép trên như MacBook, chỉ dùng khi thanh ở trên",
                    segments(cx, "Dáng", &[shape("Nổi", BarShape::Noi, "noi"), shape("Notch", BarShape::Notch, "notch")]),
                ),
                setting("Màu nhấn", &name, row(dots).gap(4.0)),
                editable(cx, s, "Mã màu riêng", &c.mau.nhan, "Ví dụ #ff8800", Slot::Text("mau".into(), "nhan".into())),
            ],
        ),
        group(
            "Hình nền",
            vec![editable(
                cx,
                s,
                "Thư mục ảnh của tôi",
                &c.hinh_nen.thu_muc,
                "Thư mục Ảnh của Windows",
                Slot::Text("hinh_nen".into(), "thu_muc".into()),
            )],
        ),
        note("Hiệu ứng động theo cài đặt của Windows: Trợ năng, Hiệu ứng hình ảnh, Hiệu ứng hoạt hình."),
    ]
}

// ---- Pill ----

fn pill(cx: &Cx, s: &Settings) -> Vec<N> {
    let c = &cx.app.config;
    let open = |name, v: OpenBy, key| (name, c.pill.mo_bang == v, choose("pill", "mo_bang", key));
    let secs = c.pill.giay_tin.clamp(3, 15);
    let step = |label: &str, name: &str, enabled: bool, next: u8| {
        let mut btn = row([text(label, 15.0, 600).color(if enabled { WHITE } else { MUTED })])
            .size(30.0, 30.0)
            .center()
            .bg(WHITE.alpha(if enabled { 0.12 } else { 0.05 }))
            .radius(8.0);
        if enabled {
            btn = btn.hover(WHITE.alpha(0.18)).button(name, put("pill", "giay_tin", Value::Int(i64::from(next))));
        }
        btn
    };
    let duration = row([
        step("−", "Giảm thời gian hiện tin", secs > 3, secs.saturating_sub(1)),
        row([text(format!("{secs} giây"), 13.5, 600)]).w(Len::Px(56.0)).center(),
        step("+", "Tăng thời gian hiện tin", secs < 15, (secs + 1).min(15)),
    ])
    .gap(4.0);
    vec![
        group(
            "",
            vec![
                setting(
                    "Mở bảng chính khi",
                    "",
                    segments(cx, "Mở bảng", &[open("Trỏ chuột", OpenBy::ReChuot, "re_chuot"), open("Bấm", OpenBy::Bam, "bam")]),
                ),
                setting("Thời gian hiện tin trên pill", "Từ 3 tới 15 giây", duration),
                toggle(
                    cx,
                    "Báo tải file trên pill",
                    "Hiện tiến độ khi trình duyệt đang tải và lúc tải xong",
                    c.pill.tai_file,
                    "pill",
                    "tai_file",
                ),
                toggle(
                    cx,
                    "Thẻ Hôm nay trong bảng chính",
                    "Lịch tuần, sự kiện và ô thêm nhanh ở cuối bảng",
                    c.pill.hom_nay,
                    "pill",
                    "hom_nay",
                ),
                toggle(cx, "Lời bài hát", "Chạy theo nhạc trên pill, tìm ở lrclib.net", c.nhac.loi, "nhac", "loi"),
                toggle(cx, "Kho tạm", "Nhớ 30 thứ vừa chép, chỉ giữ trong RAM", c.kho_tam.bat, "kho_tam", "bat"),
            ],
        ),
        group(
            "Không báo tin từ các app này",
            plain_list(cx, s, &c.pill.bo_qua_app, "pill", "bo_qua_app", "Thêm app", "Tên app, ví dụ Zalo"),
        ),
    ]
}

/// Công tắc đặt một cụm lên thanh. Muốn nó nằm đâu thì kéo ở thanh hoặc ở trang Thanh và tiện ích.
fn placed(cx: &Cx, side: Side, id: WidgetId) -> N {
    let on = cx.app.side_of(id).is_some();
    let next = if on { None } else { Some(side) };
    onoff(cx, cx.app.cluster_name(id), on, act(Do::Place(id, next)))
}

// ---- Plugin ----

fn reach(p: &Plugin) -> String {
    match (p.command.is_empty(), p.hosts.is_empty()) {
        (false, _) => format!("Chạy lệnh {}", p.command),
        (_, false) => format!("Gửi tới {}", p.hosts.join(", ")),
        _ => String::new(),
    }
}

fn plugin_state(p: &Plugin) -> Option<(String, Color)> {
    match &p.state {
        PluginState::NeedsSetup => Some(("Cần điền thông tin".into(), WARN)),
        PluginState::Failed(why) => Some((why.clone(), WARN)),
        PluginState::Off | PluginState::Loading | PluginState::Ok(_) => None,
    }
}

fn plugins(cx: &Cx) -> Vec<N> {
    let side = roomier(cx);
    let list = &cx.app.widgets.plugins;
    let line_of = |p: &Plugin| {
        let sub = plugin_state(p);
        let words = col([
            ellipsis(&p.name, 14.0, 600),
            ellipsis(sub.as_ref().map_or(p.about.as_str(), |s| &s.0), 13.0, 500).color(sub.as_ref().map_or(MUTED, |s| s.1)),
        ])
        .grow();
        let open = row([cluster_icon(cx, p.id, 27.0), words])
            .gap(12.0)
            .h(Len::Px(46.0))
            .pad(8.0, 0.0, 8.0, 0.0)
            .grow()
            .radius(10.0)
            .hover(HOVER)
            .button(&p.name, act(Do::Plugin(Some(p.id))));
        row([open, placed(cx, side, p.id)]).gap(10.0).pad(7.0, 0.0, 13.0, 0.0).h(Len::Px(56.0)).w(Len::Px(W))
    };
    let mine: Vec<N> = list.iter().filter(|p| !p.bundled).map(line_of).collect();
    let mut out = vec![];
    if mine.is_empty() {
        out.push(note("Plugin là một thư mục nhỏ đọc một địa chỉ web hoặc chạy một lệnh, rồi hiện thành cụm trên thanh. Mở thư mục plugin để có sẵn một mẫu và bắt đầu từ đó."));
        out.push(blank(Len::Px(1.0), 12.0));
    }
    out.push(
        row([button("Mở thư mục plugin", act(Do::PluginFolder)), button("Đọc lại", act(Do::PluginReload))])
            .gap(8.0)
            .pad(0.0, 0.0, 0.0, 20.0),
    );
    if !mine.is_empty() {
        out.push(group("Của bạn", mine));
    }
    let mut groups: Vec<&str> = vec![];
    for p in list.iter().filter(|p| p.bundled) {
        if !groups.contains(&p.group.as_str()) {
            groups.push(&p.group);
        }
    }
    // Pilune dành cho việc coding, nên nhóm đó đứng đầu.
    groups.sort_by_key(|g| *g != Group::Code.name());
    for g in groups {
        out.push(group(g, list.iter().filter(|p| p.bundled && p.group == g).map(line_of).collect()));
    }
    out
}

fn plugin(cx: &Cx, s: &Settings, p: &Plugin) -> Vec<N> {
    let side = roomier(cx);
    let field = |f: &PluginField| {
        let slot = if f.secret { Slot::Secret(p.id, f.key.clone()) } else { Slot::Text(format!("plugin.{}", p.id), f.key.clone()) };
        if s.editing.as_ref() == Some(&slot) {
            return typing(cx, s, &f.hint, f.secret);
        }
        let has = !f.value.is_empty();
        let shown = match (f.secret, has) {
            (true, true) => "Đã lưu trong Windows".to_string(),
            (_, false) if f.hint.is_empty() => "Chưa có".into(),
            (_, false) => format!("Chưa có, ví dụ {}", f.hint),
            _ => f.value.clone(),
        };
        let mut right = vec![button(if has { "Sửa" } else { "Điền" }, act(Do::Edit(Some(slot))))];
        if f.secret && has {
            right.insert(0, button("Xoá", act(Do::Forget(p.id, f.key.clone()))));
        }
        setting(&f.name, &shown, row(right).gap(8.0))
    };
    let state = match plugin_state(p) {
        Some((s, c)) => ellipsis(s, 13.0, 600).color(c),
        None if matches!(p.state, PluginState::Ok(_)) => text("Đang chạy", 13.0, 600).color(MUTED),
        None => text("Đang tắt", 13.0, 600).color(MUTED),
    };
    let mut out = vec![group(
        "",
        vec![
            line(vec![cluster_icon(cx, p.id, 38.0), words(&p.about, &reach(p)), state]).h(Len::Px(64.0)),
            setting("Hiện trên thanh", "", placed(cx, side, p.id)),
        ],
    )];
    if !p.fields.is_empty() {
        out.push(group("Thông tin", p.fields.iter().map(field).collect()));
    }
    if p.fields.iter().any(|f| f.secret) {
        out.push(note("Khoá nằm trong Credential Manager của Windows và chỉ được gửi tới địa chỉ ghi ở trên. Nên tạo khoá chỉ có quyền đọc."));
        out.push(blank(Len::Px(1.0), 12.0));
    }
    if !p.help.is_empty() {
        out.push(row([button("Trang lấy khoá", Action::Url(p.help.clone()))]));
    }
    out
}

// ---- Ứng dụng ----

fn apps(cx: &Cx, s: &Settings) -> Vec<N> {
    let c = &cx.app.config;
    let zoom = |name, v: Magnify, key| (name, c.dock.phong_to == v, choose("dock", "phong_to", key));
    let app_row = |id: &str, action_label: &str, action: Action| {
        let img = match cx.app.app_icon(id) {
            Some(p) => pic(p, 20.0, 20.0),
            None => blank(Len::Px(20.0), 20.0),
        };
        line(vec![img, words(&cx.app.app_display_name(id), ""), button(action_label, action)]).h(Len::Px(46.0))
    };
    let mut out = vec![group(
        "Hàng app trên thanh",
        vec![
            setting(
                "Icon phóng to theo chuột",
                "",
                segments(
                    cx,
                    "Phóng to",
                    &[zoom("Lớn", Magnify::Lon, "lon"), zoom("Vừa", Magnify::Vua, "vua"), zoom("Tắt", Magnify::Tat, "tat")],
                ),
            ),
            toggle(cx, "Xem trước cửa sổ", "Dừng chuột trên app đang mở", c.dock.xem_truoc, "dock", "xem_truoc"),
        ],
    )];
    if !c.ung_dung.an.is_empty() {
        let rows = c.ung_dung.an.iter().map(|id| app_row(id, "Hiện lại", Action::AppHide(id.clone(), false))).collect();
        out.push(group("App đang ẩn", rows));
    }
    if !c.ung_dung.icon.is_empty() {
        let rows = c.ung_dung.icon.keys().map(|id| app_row(id, "Về icon gốc", Action::AppResetIcon(id.clone()))).collect();
        out.push(group("App đã đổi icon", rows));
    }
    out.push(group("Thời gian code", {
        let mut rows = vec![toggle(cx, "Đếm thời gian code", "Chỉ lưu tên app và số phút", c.thoi_gian_code.bat, "thoi_gian_code", "bat")];
        rows.extend(plain_list(cx, s, &c.thoi_gian_code.app, "thoi_gian_code", "app", "Tính thêm app", "Tên app, ví dụ Figma"));
        rows
    }));
    out.push(group(
        "Cổng dev hiện thêm",
        plain_list(cx, s, &c.cong_dev.them, "cong_dev", "them", "Thêm chương trình", "Tên file exe, ví dụ caddy.exe"),
    ));
    out
}

// ---- Start ----

fn start(cx: &Cx, s: &Settings) -> Vec<N> {
    const WEB: [(&str, &str); 3] = [
        ("Google", "https://www.google.com/search?q={}"),
        ("Bing", "https://www.bing.com/search?q={}"),
        ("DuckDuckGo", "https://duckduckgo.com/?q={}"),
    ];
    let c = &cx.app.config.start;
    let k = &cx.app.config.phim;
    let web = WEB.map(|(name, url)| (name, c.web == url, choose("start", "web", url)));
    let hidden_rows: Vec<N> = if c.an.is_empty() {
        vec![line(vec![text("Chưa ẩn app nào. Bấm phải vào app trong Start rồi chọn Ẩn khỏi Start.", 13.0, 500).color(MUTED)]).h(Len::Px(40.0))]
    } else {
        c.an.iter()
            .map(|id| {
                let known = cx.app.start.apps.iter().find(|a| a.id == *id);
                let name = known.map_or_else(
                    || {
                        std::path::Path::new(id)
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .filter(|s| !s.is_empty())
                            .unwrap_or(id)
                            .to_string()
                    },
                    |a| a.name.clone(),
                );
                let sub = if known.is_some() { "" } else { "Đã gỡ khỏi máy" };
                setting(&name, sub, button("Hiện lại", Action::StartHide(id.clone(), false)))
            })
            .collect()
    };
    vec![
        group(
            "Phím",
            vec![
                toggle(cx, "Phím Win mở Start của Pilune", "Tắt thì Start của Windows mở như cũ", c.phim_win, "start", "phim_win"),
                toggle(cx, "Alt+Tab của Pilune", "Có hình cửa sổ và gõ tên để lọc", c.alt_tab, "start", "alt_tab"),
                toggle(cx, "Win+A mở Control Center", "Tắt thì mở bảng cài đặt nhanh của Windows", k.win_a, "phim", "win_a"),
                toggle(cx, "Win+B mở khay hệ thống", "Đi giữa các biểu tượng khay bằng phím mũi tên", k.win_b, "phim", "win_b"),
                toggle(cx, "Phím âm lượng hiện trên pill", "Tắt thì Windows hiện ô âm lượng như cũ", k.am_luong, "phim", "am_luong"),
            ],
        ),
        group(
            "Start",
            vec![
                toggle(
                    cx,
                    "Chỉ hiện app đã ghim",
                    "Bỏ dự án và file gần đây ở trang chính Start",
                    c.chi_ghim,
                    "start",
                    "chi_ghim",
                ),
                setting("Tìm trên web bằng", "", segments(cx, "Tìm web", &web)),
                editable(cx, s, "Trang tìm khác", &c.web, "Địa chỉ có {} thay cho từ khoá", Slot::Text("start".into(), "web".into())),
            ],
        ),
        group("App đã ẩn", hidden_rows),
        group(
            "Thư mục dự án",
            plain_list(cx, s, &c.du_an, "start", "du_an", "Thêm thư mục", "Đường dẫn thư mục chứa các repo"),
        ),
        note("Để trống thì Pilune tự tìm dự án từ lịch sử của VS Code và T3 Code."),
    ]
}

// ---- AI và GitHub ----

fn ai(cx: &Cx, s: &Settings) -> Vec<N> {
    let c = &cx.app.config;
    let mut out = vec![group(
        "",
        vec![
            toggle(cx, "Lấy số liệu AI từ T3 Code", "Tắt thì hỏi thẳng Claude Code, Codex và Antigravity", c.t3code.enabled, "t3code", "enabled"),
            toggle(cx, "GitHub", "Cần lệnh gh đã đăng nhập", c.github.bat, "github", "bat"),
        ],
    )];
    let hooks = &cx.app.coding.hooks;
    if !hooks.is_empty() {
        let rows = hooks.iter().map(|h| {
            let name = super::cards::tool_name(h.tool);
            line(vec![tool_badge(h.tool, false), words(name, ""), onoff(cx, name, h.on, act(Do::Tool(h.tool, !h.on)))]).h(Len::Px(48.0))
        });
        out.push(group("Báo khi agent xong hoặc chờ duyệt", rows.collect()));
    }
    let sites: Vec<_> =
        c.theo_doi.server.iter().map(|x| (x.ten.clone(), x.url.clone(), act(Do::RemoveSite(x.url.clone())))).collect();
    out.push(group("Server cần theo dõi", list(cx, s, &sites, "Thêm server", "Tên rồi tới địa chỉ, ví dụ api https://…", Slot::Site)));
    let mut rows = plain_list(cx, s, &c.nut_nhanh.lenh, "nut_nhanh", "lenh", "Thêm lệnh", "Tên = lệnh, ví dụ Chạy dev = wt -d {du_an} npm run dev");
    rows.push(note("Lệnh hiện trong tiện ích Nút nhanh. {du_an} là thư mục của dự án đang mở."));
    out.push(group("Lệnh riêng", rows));
    out
}

// ---- Lịch và thời tiết ----

fn clock(cx: &Cx, s: &Settings) -> Vec<N> {
    let c = &cx.app.config;
    let calendars: Vec<_> = c
        .lich
        .nguon
        .iter()
        .map(|name| (name.clone(), "Địa chỉ đã lưu trong Windows".to_string(), act(Do::RemoveCalendar(name.clone()))))
        .collect();
    let mut rows = vec![toggle(cx, "Ngày âm lịch", "", c.lich.am_lich, "lich", "am_lich")];
    rows.extend(list(cx, s, &calendars, "Nối thêm lịch", "Tên rồi tới địa chỉ, ví dụ Việc https://….ics", Slot::Calendar));
    let mut mail_rows = mail_group_rows(cx, s);
    if let Some(err) = &s.mail_err {
        mail_rows.push(
            Node::new(Kind::Text(err.clone(), TextStyle { lines: 3, line: 1.35, ..TextStyle::new(13.0, 500) }))
                .color(WARN)
                .w(Len::Px(W - 30.0))
                .pad(15.0, 2.0, 15.0, 6.0),
        );
    }
    vec![
        group("Lịch", rows),
        note("Google Lịch: Cài đặt, chọn lịch, chép Địa chỉ bí mật ở định dạng iCal. Outlook: Cài đặt, Lịch dùng chung, Phát hành lịch, chép liên kết ICS."),
        blank(Len::Px(1.0), 20.0),
        group("Thư", mail_rows),
        note(pilune_core::widget::mail::READ_ONLY_NOTE),
        note("Gmail: vào Tài khoản Google, mục Bảo mật, bật Xác minh 2 bước rồi tạo Mật khẩu ứng dụng tại myaccount.google.com/apppasswords. Tên miền riêng: ghi địa chỉ rồi cách ra tên máy chủ IMAP. Outlook và Hotmail không còn hỗ trợ cách này."),
        blank(Len::Px(1.0), 20.0),
        group("Thời tiết", weather_rows(cx, s)),
        group("Giờ thế giới", world_rows(cx, s)),
        group("Nguồn tin", plain_list(cx, s, &c.tin.nguon, "tin", "nguon", "Thêm trang", "Địa chỉ RSS hoặc Atom")),
    ]
}

/// Các thành phố đã chọn, và khi đang thêm thì danh sách nơi khớp với chữ đang gõ, bấm là thêm.
fn world_rows(cx: &Cx, s: &Settings) -> Vec<N> {
    let chosen = &cx.app.config.gio_the_gioi.noi;
    let items: Vec<_> = chosen
        .iter()
        .map(|name| {
            let sub = match city_now(cx.app, name) {
                Some(((h, m), about)) => format!("{h:02}:{m:02} · {about}"),
                None => "Không rõ múi giờ, bỏ đi rồi chọn lại".into(),
            };
            (name.clone(), sub, act(Do::Remove("gio_the_gioi".into(), "noi".into(), name.clone())))
        })
        .collect();
    let mut rows = list(cx, s, &items, "Thêm thành phố", "Tên thành phố hoặc nước, ví dụ Paris, Đức", Slot::Zone);
    if s.editing != Some(Slot::Zone) {
        return rows;
    }
    let mut pick: Vec<N> = rows.pop().into_iter().collect();
    let hits = zones::search(&s.text, chosen);
    if hits.is_empty() {
        pick.push(note("Chưa có nơi này. Thử một thành phố lớn cùng múi giờ, hoặc tên nước.").pad(15.0, 2.0, 15.0, 10.0));
    }
    pick.extend(hits.into_iter().map(|city| {
        let ((h, m), about) = city_now(cx.app, city.name).unwrap_or_default();
        let time = col([text(format!("{h:02}:{m:02}"), 14.0, 600), ellipsis(about, 13.0, 500).color(MUTED)]).align(Align::End);
        line(vec![words(city.name, city.place), time])
            .h(Len::Px(52.0))
            .radius(10.0)
            .hover(HOVER)
            .button(format!("Thêm {}", city.name), act(Do::Typed(city.name.into())))
    }));
    rows.push(col(pick).key(Key::of("zone-pick"), Motion::Slide));
    rows
}

fn mail_group_rows(cx: &Cx, s: &Settings) -> Vec<N> {
    use pilune_core::widget::mail::{ParseBox, parse_box};
    let mut rows: Vec<N> = cx
        .app
        .config
        .thu
        .hop
        .iter()
        .map(|entry| {
            let (name, sub, can_pw) = match parse_box(entry) {
                ParseBox::Ok(spec) => {
                    (spec.email, format!("{} · mật khẩu nằm trong Windows", spec.host), true)
                }
                ParseBox::Unsupported { email, reason } => (email, reason.to_string(), false),
                ParseBox::NeedsHost { email } => (email, "Thiếu tên máy chủ IMAP".to_string(), false),
                ParseBox::Invalid(reason) => (entry.clone(), reason.to_string(), false),
            };
            let drop = row([icon("f-dismiss", 12.0).color(MUTED)])
                .size(30.0, 30.0)
                .center()
                .radius(9.0)
                .hover(CHIP)
                .button(format!("Bỏ {name}"), act(Do::RemoveMail(entry.clone())));
            let right = if can_pw {
                let change = button(
                    "Đổi mật khẩu",
                    act(Do::Edit(Some(Slot::MailPassword { entry: entry.clone(), email: name.clone() }))),
                );
                row([change, drop]).gap(6.0)
            } else {
                drop
            };
            setting(&name, &sub, right)
        })
        .collect();
    match &s.editing {
        Some(Slot::MailAddress) => {
            rows.push(typing_with(
                cx,
                s,
                "Bước 1/2: ten@gmail.com hoặc ten@congty.vn imap.congty.vn",
                false,
                "Tiếp",
            ));
        }
        Some(Slot::MailPassword { email, .. }) => {
            rows.push(typing_with(
                cx,
                s,
                &format!("Bước 2/2: mật khẩu ứng dụng cho {email}"),
                true,
                "Lưu",
            ));
        }
        _ => {
            let plus = row([icon("f-add", 14.0), text("Thêm hòm thư", 13.0, 600)]).gap(8.0);
            rows.push(
                row([plus])
                    .h(Len::Px(40.0))
                    .pad(15.0, 0.0, 15.0, 0.0)
                    .w(Len::Px(W))
                    .radius(10.0)
                    .hover(HOVER)
                    .button("Thêm hòm thư", act(Do::Edit(Some(Slot::MailAddress)))),
            );
        }
    }
    rows
}

// ---- Dọn RAM ----

fn memory(cx: &Cx, s: &Settings) -> Vec<N> {
    let c = &cx.app.config.don_ram;
    let zones = super::cards::ZONES.map(|(z, name, about)| {
        setting(name, about, onoff(cx, name, c.vung.contains(&(z as u8)), Action::ZoneToggle(z)))
    });
    vec![
        group(
            "",
            vec![
                setting("Tự dọn khi RAM vượt 90%", "Luôn bỏ qua hai vùng dễ làm khựng máy", onoff(cx, "Tự dọn", c.tu_don, Action::AutoClean(!c.tu_don))),
                toggle(
                    cx,
                    "Không hỏi quyền mỗi lần dọn",
                    "Tạo một tác vụ Windows chạy sẵn quyền quản trị",
                    c.khong_hoi_quyen,
                    "don_ram",
                    "khong_hoi_quyen",
                ),
            ],
        ),
        group("Vùng dọn", zones.into()),
        group(
            "Không đụng tới các app này",
            plain_list(cx, s, &c.loai_tru, "don_ram", "loai_tru", "Thêm app", "Tên file exe, ví dụ obs64.exe"),
        ),
    ]
}

// ---- Riêng tư ----

fn privacy(cx: &Cx) -> Vec<N> {
    let c = &cx.app.config;
    let mut rows: Vec<(String, String)> = vec![];
    let mut add = |on: bool, name: &str, what: &str| {
        if on {
            rows.push((name.into(), what.into()));
        }
    };
    add(true, "Hạn mức AI", "Do chính Claude Code, Codex, Antigravity hoặc T3 Code hỏi hãng của nó");
    add(c.nhac.loi, "Lời bài hát", "lrclib.net: tên bài, ca sĩ và độ dài");
    add(!c.theo_doi.server.is_empty(), "Theo dõi server", "Các địa chỉ bạn thêm, mỗi phút một lần");
    add(!c.lich.nguon.is_empty(), "Lịch", "Địa chỉ của từng lịch, 15 phút một lần");
    let mut mail_hosts: Vec<String> = c
        .thu
        .hop
        .iter()
        .filter_map(|e| match pilune_core::widget::mail::parse_box(e) {
            pilune_core::widget::mail::ParseBox::Ok(spec) => Some(format!("{}:993", spec.host)),
            _ => None,
        })
        .collect();
    mail_hosts.sort();
    mail_hosts.dedup();
    add(
        cx.app.side_of("thu").is_some() && !mail_hosts.is_empty(),
        "Thư",
        &format!("{}, 5 phút một lần qua IMAP", mail_hosts.join(", ")),
    );
    for id in cx.app.on_bar() {
        if let Some(i) = find(id).filter(|i| !i.net.is_empty()) {
            let off = i.id == "github" && !c.github.bat || i.id == "lich" || i.id == "server" || i.id == "thu";
            add(!off, i.name, i.net);
        }
        if let Some(p) = cx.app.widgets.plugins.iter().find(|p| p.id == id) {
            add(true, &p.name, &reach(p));
        }
    }
    vec![
        note("Pilune không có thống kê sử dụng và không gửi gì về cho người làm ra nó. Dưới đây là mọi nơi đang được hỏi, theo đúng những gì bạn đang bật."),
        blank(Len::Px(1.0), 14.0),
        group("Đang gửi ra mạng", rows.iter().map(|(a, b)| line(vec![words(a, b)]).h(Len::Px(52.0))).collect()),
        note(pilune_core::widget::mail::READ_ONLY_NOTE),
        note("Thông báo, mã đăng nhập, kho tạm, tiêu đề thư và những gì gõ vào Đồ nghề chỉ nằm trong RAM. Khoá API, địa chỉ lịch và mật khẩu ứng dụng thư nằm trong Credential Manager của Windows."),
    ]
}

// ---- Giới thiệu ----

fn about(cx: &Cx) -> Vec<N> {
    let app = cx.app;
    vec![
        group(
            "",
            vec![
                line(vec![words("Pilune", concat!("Bản ", env!("CARGO_PKG_VERSION"))), button("Mã nguồn mở đã dùng", Action::OpenLicenses)]).h(Len::Px(58.0)),
                setting("Chạy cùng Windows", "", onoff(cx, "Chạy cùng Windows", app.autostart, Action::Autostart(!app.autostart))),
                setting(
                    "Taskbar của Windows",
                    if app.taskbar_shown { "Đang hiện" } else { "Đang ẩn, thoát Pilune thì tự hiện lại" },
                    button(if app.taskbar_shown { "Ẩn đi" } else { "Hiện lại" }, Action::ShowTaskbar),
                ),
            ],
        ),
        group(
            "",
            vec![
                setting("File cấu hình", "Mọi cài đặt ở đây đều nằm trong file này, sửa tay cũng được", button("Mở", Action::OpenConfig)),
                setting("Thoát Pilune", "Taskbar của Windows trở lại ngay", button("Thoát", Action::Quit)),
            ],
        ),
    ]
}
