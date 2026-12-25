//! Đặt thanh, pill, bảng, thẻ và menu vào màn hình. Hàm thuần: cùng trạng thái thì ra cùng danh sách khung.

use pilune_core::color::{BLACK, Color};
use pilune_core::config::{Config, Edge};
use pilune_core::msg::{Action, Card, Menu, Place};
use pilune_core::settings;
use pilune_ui::node::{Fill, Key, Len, Motion, Node, row};
use pilune_ui::{Frame, RectF, Shadow, layout};

use crate::view::{self, Cluster, Cx};

const CLEAR: Fill = Fill::Color(BLACK.alpha(0.0));
const EDGE: f32 = 14.0;

const RESERVED: f32 = 48.0;

/// Chỗ cần giữ trên mỗi màn hình. Số âm là giữ ở mép dưới.
pub fn reserved(c: &Config) -> f32 {
    if c.thanh.vi_tri == Edge::Duoi { -RESERVED } else { RESERVED }
}

/// Mọi chỗ đứng được tính như khi thanh ở trên, thanh ở dưới thì lật lại qua giữa màn hình.
fn at_edge(cx: &Cx, r: RectF) -> RectF {
    if cx.below() { RectF { y: cx.screen_h() - r.y - r.h, ..r } } else { r }
}

fn frame(id: Key, rect: RectF, content: Node<Action>) -> Frame<Action> {
    Frame {
        id,
        rect,
        radius: [0.0; 4],
        fill: CLEAR,
        shadow: Shadow::None,
        opacity: 1.0,
        from: None,
        into: None,
        content,
        enter: None,
        leave: None,
    }
}

/// Nền và góc bo của nút gốc chuyển sang cho khung, để khung tự co giãn mà không phải vẽ lại.
fn lift(content: &mut Node<Action>) -> (Fill, f32) {
    let radius = std::mem::take(&mut content.radius);
    (content.fill.take().unwrap_or(CLEAR), radius)
}

fn centered(screen_w: f32, y: f32, (w, h): (f32, f32)) -> RectF {
    RectF { x: (screen_w - w) * 0.5, y, w, h }
}

fn cluster_key(c: Cluster) -> Key {
    Key::at("cluster", c.id())
}

/// Nơi đang mở trên màn hình này.
fn open_place<'a>(cx: &Cx<'a>) -> Option<&'a Place> {
    cx.app.open.as_ref().filter(|o| o.monitor == cx.monitor).map(|o| &o.place)
}

/// Các khung của cửa sổ thanh, và chỗ của từng cụm.
pub fn bar(cx: &Cx, screen_w: f32) -> (Vec<Frame<Action>>, Vec<(Cluster, RectF)>) {
    // Pill bung ra tới đâu thì các cụm hai bên dạt ra tới đó.
    let pill_w = match open_place(cx) {
        Some(Place::Panel(_)) => view::PANEL_W,
        Some(Place::Start) => view::start_width(cx),
        _ => layout(cx.ink, &view::pill(cx), screen_w, 100.0).rect.w,
    };
    let cap = view::apps_limit(cx, screen_w, pill_w);
    let sized = Cx { apps_cap: Some(cap), ..*cx };
    let cx = &Cx { pointer: view::dock_pointer(&sized, screen_w, pill_w), ..sized };
    let mut places = view::bar(cx, screen_w, pill_w);
    let mut zones = vec![];
    let carried = cx.app.sorting.as_ref().filter(|s| s.bar == Some(cx.monitor));
    if let Some(s) = carried {
        let (y, h) = places.last().map_or((0.0, 0.0), |p| (p.1.y, p.1.h));
        let c = Cluster::of(s.id);
        // Bên trái không còn cụm nào thì vẫn có chỗ để thả về.
        let left = (screen_w - pill_w) * 0.5;
        if !places.iter().any(|p| p.0 != Cluster::Walls && p.1.x < left) {
            let zone = at_edge(cx, RectF { x: left - 60.0, y, w: 46.0, h });
            zones.push(frame(Key::of("left-end"), zone, row([]).size(zone.w, h).sort(settings::LEFT_END, None)));
        }
        if !places.iter().any(|p| p.0 == c) {
            // Đã ra khỏi hàng, hoặc nơi định thả không đủ chỗ: cụm vẫn nằm dưới chuột.
            let w = layout(cx.ink, &view::cluster(cx, c), screen_w, h).rect.w;
            places.push((c, RectF { x: EDGE, y, w, h }));
        }
    }
    let mut frames = Vec::with_capacity(places.len() + 1);
    if cx.notch() {
        let mut band = view::notch_bar(cx, screen_w);
        let rect = RectF { x: 0.0, y: 0.0, w: screen_w, h: layout(cx.ink, &band, screen_w, 100.0).rect.h };
        let (fill, _) = lift(&mut band);
        frames.push(Frame { fill, ..frame(Key::of("notch-band"), rect, band) });
    }
    let places: Vec<_> = places.into_iter().map(|(c, r)| (c, at_edge(cx, r))).collect();
    for &(c, rect) in &places {
        let mut content = view::cluster(cx, c);
        let (fill, radius) = lift(&mut content);
        // Icon phóng to thò ra ngoài cụm, nên hàng icon có khung riêng nằm trên nền của cụm.
        let dock = (c == Cluster::Apps).then(|| {
            let icons = std::mem::replace(&mut content, view::movable(row([]), c.id()));
            let y = if cx.below() { rect.y + rect.h - view::DOCK_H } else { rect.y };
            let rect = RectF { y, h: view::DOCK_H, ..rect };
            let follow = |x: Option<f32>| Action::Dock(x.map(|x| x as i32));
            frame(Key::of("dock"), rect, icons.h(Len::Px(rect.h)).follow(follow))
        });
        let away = carried.is_some_and(|s| s.away && s.id == c.id());
        frames.push(Frame {
            fill,
            radius: [radius; 4],
            shadow: if cx.notch() { Shadow::None } else { Shadow::Small },
            opacity: if away { 0.5 } else { 1.0 },
            ..frame(cluster_key(c), rect, content)
        });
        frames.extend(dock.map(|d| Frame { opacity: if away { 0.5 } else { 1.0 }, ..d }));
    }
    frames.extend(zones);
    (frames, places)
}

/// Chỗ cho pill hiện lời bài hát. Các cụm hai bên to nhỏ vài pixel theo số liệu, nên chỉ đổi khi không còn đủ chỗ
/// hoặc dư ra hẳn, để pill khỏi co giãn liên tục.
pub fn steady_room(old: f32, room: f32) -> f32 {
    if (old..=old + 48.0).contains(&room) { old } else { ((room / 8.0).floor() * 8.0 - 8.0).max(view::LYRIC_W) }
}

/// Các khung của cửa sổ pill: pill, hoặc bảng chính khi đang mở trên màn hình này. Khung đầu là pill.
pub fn pill(cx: &Cx, screen_w: f32) -> Vec<Frame<Action>> {
    let notch = cx.notch();
    let y = if notch { 0.0 } else { 10.0 };
    let mut out = match open_place(cx) {
        Some(Place::Panel(page)) => vec![grown(cx, view::panel(cx, *page), screen_w, y)],
        Some(Place::Start) => vec![grown(cx, view::start(cx), screen_w, y)],
        _ => {
            let mut body = view::pill_body(cx);
            let size = layout(cx.ink, &body, screen_w, 100.0).rect;
            let rect = at_edge(cx, centered(screen_w, y, (size.w, size.h)));
            let (fill, radius) = lift(&mut body);
            let mut main = frame(Key::of("pill"), rect, body);
            if notch {
                let r = view::NOTCH_RADIUS;
                (main.fill, main.radius) = (Fill::Color(BLACK), [0.0, 0.0, r, r]);
            } else {
                (main.fill, main.radius, main.shadow) = (fill, [radius; 4], Shadow::Small);
            }
            let mut frames = vec![main];
            if notch {
                let (left, right) = view::shoulders();
                let s = view::SHOULDER_SZ;
                let at = |x| RectF { x, y: 0.0, w: s, h: s };
                frames.push(frame(Key::of("shoulder-left"), at(rect.x - s), left));
                frames.push(frame(Key::of("shoulder-right"), at(rect.x + rect.w), right));
            }
            frames
        }
    };
    out[0].enter = Some(Action::PillEnter);
    out[0].leave = Some(Action::PillLeave);
    out
}

/// Pill đã giãn ra thành bảng chính hoặc Start.
fn grown(cx: &Cx, mut content: Node<Action>, screen_w: f32, y: f32) -> Frame<Action> {
    let max_w = if matches!(open_place(cx), Some(Place::Start)) {
        view::start_width(cx)
    } else {
        view::START_W
    };
    let size = layout(cx.ink, &content, max_w, f32::INFINITY).rect;
    let (_, _) = lift(&mut content);
    let r = view::PANEL_RAD;
    let (fill, radius) = if cx.notch() {
        (Fill::Color(BLACK), [0.0, 0.0, r, r])
    } else {
        (Fill::Down(vec![(0.0, cx.theme().top), (210.0, BLACK)]), [r; 4])
    };
    Frame {
        fill,
        radius,
        shadow: Shadow::Large,
        ..frame(Key::of("pill"), at_edge(cx, centered(screen_w, y, (size.w, size.h))), content)
    }
}

/// Cụm trên thanh mà thẻ này thuộc về.
pub fn home(c: &Card) -> Cluster {
    match c {
        Card::Machine(_) => Cluster::Machine,
        Card::Quota => Cluster::Quota,
        Card::Tray | Card::Control(_) => Cluster::Status,
        Card::Windows(_) => Cluster::Apps,
        Card::Project => Cluster::Project,
        Card::GitHub => Cluster::GitHub,
        Card::Walls(_) => Cluster::Walls,
        Card::Widget(id) => Cluster::Widget(id),
    }
}

/// Vẫn là thẻ đang mở, chỉ đổi trang hay số liệu. Khi đó thẻ giữ chỗ cũ dù cụm trên thanh có xê dịch.
pub fn same_spot(a: &Place, b: &Place) -> bool {
    match (a, b) {
        (Place::Card(Card::Windows(a)), Place::Card(Card::Windows(b))) => a == b,
        (Place::Card(Card::Widget(a)), Place::Card(Card::Widget(b))) => a == b,
        (Place::Card(a), Place::Card(b)) => std::mem::discriminant(a) == std::mem::discriminant(b),
        _ => a == b,
    }
}

/// Khung của thẻ hoặc menu, chảy ra từ `anchor` và nằm trọn trong màn hình.
pub fn pop(cx: &Cx, place: &Place, screen_w: f32, anchor: RectF) -> Option<Frame<Action>> {
    let (id, mut content, grows) = match place {
        Place::Card(c) => {
            let kind = match c {
                // Lướt sang app khác thì hình xem trước mờ chéo sang nhau.
                Card::Windows(id) if !id.is_empty() => id.as_str(),
                Card::Machine(_) => "machine",
                Card::Quota => "quota",
                Card::Tray => "tray",
                Card::Windows(_) => "windows",
                Card::Control(_) => "control",
                Card::Project => "project",
                Card::GitHub => "github",
                Card::Walls(_) => "walls",
                Card::Widget(id) => id,
            };
            // Cùng một khung cho mọi thẻ, nên bấm sang cụm khác thì thẻ trượt sang và mờ chéo nội dung.
            ("card", view::card(cx, c).key(Key::at("card", kind), Motion::Slide), true)
        }
        Place::Menu(m) => {
            let kind = match m {
                Menu::App(id) | Menu::StartApp(id) => id.as_str(),
                Menu::Pill => "",
                Menu::Windows => "windows",
                Menu::Cluster(id) => id,
                Menu::Tray(_) => "tray",
            };
            ("menu", view::menu(cx, m).key(Key::at("menu", kind), Motion::Slide), false)
        }
        Place::Panel(_) | Place::Start => return None,
    };
    let previewing = matches!(place, Place::Card(Card::Windows(id)) if !id.is_empty());
    let room = if previewing { screen_w - 2.0 * EDGE } else { 440.0 };
    let size = layout(cx.ink, &content, room, f32::INFINITY).rect;
    let (fill, radius) = lift(&mut content);
    let x = (anchor.x + (anchor.w - size.w) * 0.5).clamp(EDGE, (screen_w - EDGE - size.w).max(EDGE));
    let y = match place {
        // Menu của app trong Start nằm sát ô của app đó.
        Place::Menu(Menu::StartApp(_)) => {
            (anchor.y + anchor.h - 12.0).min(cx.screen_h() - EDGE - size.h).max(EDGE)
        }
        // Dưới một icon trên Dock thì chừa chỗ cho icon phóng to.
        Place::Card(Card::Windows(_)) | Place::Menu(Menu::App(_)) => {
            view::DOCK_H + if cx.notch() { 0.0 } else { 10.0 }
        }
        _ if cx.notch() => 40.0,
        _ => 52.0,
    };
    let rect = RectF { x, y, w: size.w, h: size.h };
    let in_start = matches!(place, Place::Menu(Menu::StartApp(_)));
    Some(Frame {
        enter: previewing.then_some(Action::PreviewEnter),
        leave: previewing.then_some(Action::PreviewLeave),
        fill,
        radius: [radius; 4],
        shadow: Shadow::Large,
        from: grows.then_some(anchor),
        into: grows.then_some(anchor),
        ..frame(Key::of(id), if in_start { rect } else { at_edge(cx, rect) }, content)
    })
}

/// Khung Alt+Tab, giữa mép trên màn hình.
pub fn switch(cx: &Cx, screen_w: f32) -> Frame<Action> {
    let mut content = view::switch(cx, screen_w - 2.0 * EDGE);
    let size = layout(cx.ink, &content, screen_w - 2.0 * EDGE, f32::INFINITY).rect;
    let (fill, radius) = lift(&mut content);
    Frame {
        fill,
        radius: [radius; 4],
        shadow: Shadow::Large,
        ..frame(Key::of("switch"), at_edge(cx, centered(screen_w, 10.0, (size.w, size.h))), content)
    }
}

/// Khung duy nhất của cửa sổ Cài đặt. Bóng và góc bo do Windows lo.
pub fn settings(cx: &Cx, s: &pilune_core::settings::Settings) -> Frame<Action> {
    let mut content = view::settings::settings(cx, s);
    let (fill, _) = lift(&mut content);
    let (w, h) = view::settings::SIZE;
    Frame { fill, ..frame(Key::of("settings"), RectF { x: 0.0, y: 0.0, w, h }, content) }
}

/// Kính lúp lúc lấy màu.
pub fn loupe(rect: RectF, content: Node<Action>) -> Frame<Action> {
    frame(Key::of("loupe-frame"), rect, content)
}

/// Màu trong suốt vẫn là nền hợp lệ, dùng cho khung không có nền riêng.
pub fn is_clear(f: &Fill) -> bool {
    matches!(f, Fill::Color(Color { a, .. }) if *a == 0.0)
}
