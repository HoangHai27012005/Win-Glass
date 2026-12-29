use pilune_core::t;
use pilune_core::color::{BLACK, Color, WHITE, adjust_chroma, mix_color};
use pilune_core::config::Config;
use pilune_core::look::Material;
use pilune_core::msg::{Action, Card, Menu, Place};
use pilune_core::settings;
use pilune_ui::node::{Fill, Gesture, Key, Kind, Len, Motion, Node, Shape as UiShape, row, shape, stack};
use pilune_ui::{Frame, RectF, Shadow, layout};

use crate::view::{self, Cluster, Cx};

const CLEAR: Fill = Fill::Color(BLACK.alpha(0.0));
const EDGE: f32 = 14.0;

fn strip(c: &Config, below: bool) -> f32 {
    let h = c.bar_height_reserved();
    if below { -h } else { h }
}

pub fn bar_strip(c: &Config) -> f32 {
    let h = c.bar_height_reserved();
    if c.bar_below() { -h } else { h }
}

pub fn reserved(c: &Config) -> Vec<f32> {
    let pill = c.pill_apart() && c.pill.reserve_space;
    let bar = (!c.bar.auto_hide.enabled()).then(|| bar_strip(c));
    bar.into_iter().chain(pill.then(|| strip(c, c.pill_below()))).collect()
}

fn bar_shadow(cx: &Cx) -> Shadow {
    match cx.app.bar_style(false) {
        0 => Shadow::None,
        18 => Shadow::Small,
        percent => Shadow::Bar(percent),
    }
}

fn at_edge(cx: &Cx, r: RectF) -> RectF {
    if cx.below() { RectF { y: cx.screen_h() - r.y - r.h, ..r } } else { r }
}

fn against_edge(cx: &Cx, r: f32) -> [f32; 4] {
    if cx.below() { [r, r, 0.0, 0.0] } else { [0.0, 0.0, r, r] }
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

pub fn glass_fill(cx: &Cx, fill: Fill) -> Fill {
    if !cx.glass() || is_clear(&fill) || cx.app.fullscreen.get(cx.monitor) == Some(&true) {
        return fill;
    }
    let t = cx.theme();
    let tune = t.surface.glass;
    let chroma = tune.chroma_scale();
    let tone = |c: Color| {
        if (chroma - 1.0).abs() < 0.01 { c } else { adjust_chroma(c, chroma) }
    };
    let top_c = tone(t.top);
    let deep_c = tone(t.deep);
    let tint = if t.surface.material == Material::LiquidGlass {
        let base_a = tune.liquid_wash_alpha();
        let spec = tune.liquid_specular();
        let top_sheen = mix_color(top_c, WHITE, 0.16 + 0.10 * spec);
        let top_a = (base_a * 0.72 + 0.06 * spec).min(0.65);
        let bot_a = (base_a + 0.10).min(0.75);
        match fill {
            Fill::Down(_) => Fill::Down(vec![
                (0.0, top_sheen.alpha(top_a)),
                (85.0, top_c.alpha(base_a)),
                (210.0, deep_c.alpha(bot_a)),
            ]),
            Fill::Fade(_) | Fill::Color(_) | Fill::Pic(_) => Fill::Fade(vec![
                (0.0, top_sheen.alpha(top_a)),
                (0.42, top_c.alpha(base_a)),
                (1.0, deep_c.alpha(bot_a)),
            ]),
            Fill::Glass(_) => return fill,
        }
    } else {
        let base_a = tune.wash_alpha();
        match fill {
            Fill::Down(_) => Fill::Down(vec![
                (0.0, top_c.alpha((base_a + 0.06).min(0.95))),
                (210.0, deep_c.alpha(base_a)),
            ]),
            Fill::Fade(_) => Fill::Fade(vec![
                (0.0, top_c.alpha((base_a + 0.04).min(0.95))),
                (1.0, deep_c.alpha(base_a)),
            ]),
            Fill::Color(_) | Fill::Pic(_) => Fill::Color(deep_c.alpha(base_a)),
            Fill::Glass(_) => return fill,
        }
    };
    Fill::Glass(Box::new(tint))
}

pub fn scale_frame_radius(r: RectF, rad: [f32; 4], factor: f32) -> [f32; 4] {
    if (factor - 1.0).abs() < 0.001 {
        return rad;
    }
    let half = (r.w * 0.5).min(r.h * 0.5);
    rad.map(|v| if v > 0.0 && v < half - 0.5 { (v * factor).min(half) } else { v })
}

fn scale_node_radii_fast(n: &mut Node<Action>, factor: f32) {
    if n.radius > 0.0 {
        let half = match (n.w, n.h) {
            (Len::Px(w), Len::Px(h)) => Some((w * 0.5).min(h * 0.5)),
            _ => None,
        };
        if let Some(h) = half {
            if n.radius < h - 0.5 {
                n.radius = (n.radius * factor).min(h);
            }
        } else {
            n.radius *= factor;
        }
    }
    if let Kind::Row(kids) | Kind::Col(kids) | Kind::Stack(kids) = &mut n.kind {
        for c in kids.iter_mut() {
            scale_node_radii_fast(c, factor);
        }
    }
}

pub(crate) fn decorate(cx: &Cx, mut f: Frame<Action>, allow_border: bool) -> Frame<Action> {
    let s = cx.theme().surface;
    let factor = s.corners.factor();
    if (factor - 1.0).abs() >= 0.001 {
        f.radius = scale_frame_radius(f.rect, f.radius, factor);
        scale_node_radii_fast(&mut f.content, factor);
    }
    if allow_border && !is_clear(&f.fill) {
        let edge_r = f.radius[0].max(f.radius[2]);
        if s.material == Material::LiquidGlass {
            let rim = shape(
                UiShape::GlassRim {
                    width: 1.25,
                    intensity: s.glass.liquid_specular(),
                    accent: cx.theme().accent_light,
                },
                Len::Px(f.rect.w),
                Len::Px(f.rect.h),
            )
            .radius(edge_r);
            f.content = stack([f.content, rim]).size(f.rect.w, f.rect.h);
        } else if s.thin_border {
            let border = shape(
                UiShape::Edge { width: 1.0, value: 1.0, color: WHITE.alpha(0.14) },
                Len::Px(f.rect.w),
                Len::Px(f.rect.h),
            )
            .radius(edge_r);
            f.content = stack([f.content, border]).size(f.rect.w, f.rect.h);
        }
    }
    f
}

fn off_edge(cx: &Cx, r: RectF) -> Option<RectF> {
    let peeking = cx.app.fullscreen.get(cx.monitor).copied().unwrap_or(false);
    (peeking || cx.app.config.bar.auto_hide.enabled()).then(|| beyond(cx, r))
}

fn edge_strip(cx: &Cx, screen_w: f32, tucked: bool) -> Frame<Action> {
    let h = if tucked { 2.0 } else { bar_strip(&cx.app.config).abs() + 6.0 };
    let area = row([]).size(screen_w, h);
    let area = if tucked { area.button(t!("Hiện thanh", "Show bar"), Action::BarShow) } else { blank_area(cx, area) };
    frame(Key::of("bar-edge"), at_edge(cx, RectF { x: 0.0, y: 0.0, w: screen_w, h }), area)
}

pub const BAR_SPACE: [&str; 3] = ["bar-space", "notch-band", "bar-edge"];

fn blank_area(cx: &Cx, mut n: Node<Action>) -> Node<Action> {
    use pilune_core::config::BlankAction;
    let bar = &cx.app.config.bar;
    n = n.on(Gesture::Right, Action::Open(Place::Menu(Menu::Windows)));
    if bar.double_click != BlankAction::None {
        n = n.on(Gesture::Double, Action::BlankBar(false));
    }
    if bar.middle_click != BlankAction::None {
        n = n.on(Gesture::Middle, Action::BlankBar(true));
    }
    if bar.wheel { n = n.wheel(view::bar_wheel); }
    n
}

fn beyond(cx: &Cx, r: RectF) -> RectF {
    RectF { y: if cx.below() { cx.screen_h() + 4.0 } else { -r.h - 4.0 }, ..r }
}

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

fn open_place<'a>(cx: &Cx<'a>) -> Option<&'a Place> {
    cx.app.open.as_ref().filter(|o| o.monitor == cx.monitor).map(|o| &o.place)
}

pub fn tucked_strip(cx: &Cx, screen_w: f32) -> Frame<Action> {
    let mut strip = edge_strip(cx, screen_w, true);
    (strip.enter, strip.leave) = (Some(Action::BarNear(true)), Some(Action::BarNear(false)));
    strip
}

pub fn bar(cx: &Cx, screen_w: f32) -> (Vec<Frame<Action>>, Vec<(Cluster, RectF)>) {
    let pill_w = match open_place(cx) {
        _ if cx.apart() => 0.0,
        Some(Place::Panel(_)) => view::PANEL_W,
        Some(Place::Chat) => view::ask::width(cx),
        Some(Place::Start) => view::start_width(cx),
        _ => layout(cx.ink, &view::pill(cx), screen_w, 100.0).rect.w,
    };
    let cap = view::apps_limit(cx, screen_w, pill_w);
    let sized = Cx { apps_cap: Some(cap), pill_w: Some(pill_w), ..*cx };
    let dock = view::dock_pointer(&sized, screen_w, pill_w);
    let cx = &Cx { pointer: dock.map(|d| d.0), zoom: dock.map_or(sized.zoom, |d| d.1), ..sized };
    let mut places = view::bar(cx, screen_w, pill_w);
    let mut zones = vec![];
    let carried = cx.app.sorting.as_ref().filter(|s| s.bar == Some(cx.monitor));
    if let Some(s) = carried {
        let (y, h) = places.last().map_or((0.0, 0.0), |p| (p.1.y, p.1.h));
        let c = Cluster::of(s.id);
        let left = (screen_w - pill_w) * 0.5;
        if !cx.apart() && !places.iter().any(|p| p.0 != Cluster::Walls && p.1.x < left) {
            let zone = at_edge(cx, RectF { x: left - 60.0, y, w: 46.0, h });
            zones.push(frame(Key::of("left-end"), zone, row([]).size(zone.w, h).sort(settings::LEFT_END, None)));
        }
        let right_edge = (screen_w + pill_w) * 0.5;
        let need_right_zone = (s.id == settings::STATUS_ID && cx.app.side_of(settings::STATUS_ID).is_some())
            || (!cx.apart() && !places.iter().any(|p| p.1.x >= right_edge));
        if need_right_zone {
            let x = (screen_w - EDGE - 72.0).max(right_edge + 14.0);
            let zone = at_edge(cx, RectF { x, y, w: (screen_w - EDGE - x).max(46.0), h });
            zones.push(frame(Key::of("right-end"), zone, row([]).size(zone.w, h).sort(settings::RIGHT_END, None)));
        }
        if !places.iter().any(|p| p.0 == c) {
            let w = layout(cx.ink, &view::cluster(cx, c), screen_w, h).rect.w;
            places.push((c, RectF { x: EDGE, y, w, h }));
        }
    }
    let mut frames = Vec::with_capacity(places.len() + 2);
    let tucked = cx.app.bar_tucked(cx.monitor);
    let hides = cx.app.config.bar.auto_hide.enabled() || tucked;
    if hides {
        frames.push(edge_strip(cx, screen_w, tucked));
    }
    let bar = &cx.app.config.bar;
    if !hides && !cx.notch() {
        let rect = at_edge(cx, RectF { x: 0., y: 0., w: screen_w, h: cx.bar_gap() + cx.app.bar_height() });
        frames.push(frame(Key::of(BAR_SPACE[0]), rect, blank_area(cx, row([]).size(rect.w, rect.h))));
    }
    if cx.notch() && !tucked {
        let mut band = blank_area(cx, view::notch_bar(cx, screen_w));
        let rect = RectF { x: 0.0, y: 0.0, w: screen_w, h: layout(cx.ink, &band, screen_w, 100.0).rect.h };
        let rect = at_edge(cx, rect);
        let (fill, _) = lift(&mut band);
        let slide = off_edge(cx, rect);
        frames.push(Frame { fill: glass_fill(cx, fill), from: slide, into: slide, ..frame(Key::of("notch-band"), rect, band) });
    }
    let places: Vec<_> = places.into_iter().map(|(c, r)| (c, at_edge(cx, r))).collect();
    for &(c, rect) in places.iter().filter(|_| !tucked) {
        let mut content = view::cluster(cx, c);
        let (fill, radius) = lift(&mut content);
        let dock = (c == Cluster::Apps).then(|| {
            let icons = std::mem::replace(&mut content, view::movable(row([]), c.id()));
            let h = view::dock_height(cx);
            let y = if cx.below() { rect.y + rect.h - h } else { rect.y };
            let rect = RectF { y, h, ..rect };
            let follow = |x: Option<f32>| Action::Dock(x.map(|x| x as i32));
            frame(Key::of("dock"), rect, icons.h(Len::Px(rect.h)).follow(follow))
        });
        let away = carried.is_some_and(|s| s.away && s.id == c.id());
        let mut f = cluster_frame(cx, c, rect, content, fill, radius);
        if away { f.opacity = 0.5; }
        frames.push(f);
        frames.extend(dock.map(|d| Frame { opacity: if away { 0.5 } else { 1.0 }, from: off_edge(cx, d.rect), into: off_edge(cx, d.rect), ..d }));
    }
    if bar.desktop_corner && !tucked {
        let w = if cx.notch() { 8.0 } else { 14.0 };
        let h = cx.app.bar_height() + cx.bar_gap();
        let rect = at_edge(cx, RectF { x: screen_w - w, y: 0.0, w, h });
        let slide = off_edge(cx, rect);

        let action = Action::Widget(pilune_core::widget::Do::Machine(pilune_core::widget::machine::Do::ShowDesktop));
        let mut area = row([]).size(w, h).hover(WHITE.alpha(0.42)).button(t!("Hiện desktop", "Show desktop"), action);
        area.hover_width = Some(1.5);
        frames.push(Frame { from: slide, into: slide, ..frame(Key::of("desktop-corner"), rect, area) });
    }
    frames.extend(zones);
    if hides {
        for f in &mut frames {
            (f.enter, f.leave) = (Some(Action::BarNear(true)), Some(Action::BarNear(false)));
        }
    }
    (frames, places)
}

fn cluster_frame(cx: &Cx, c: Cluster, rect: RectF, content: Node<Action>, fill: Fill, radius: f32) -> Frame<Action> {
    let slide = off_edge(cx, rect);
    decorate(cx, Frame {
        fill: glass_fill(cx, fill),
        radius: [radius; 4],
        shadow: if cx.notch() { Shadow::None } else { bar_shadow(cx) },
        from: slide,
        into: slide,
        ..frame(cluster_key(c), rect, content)
    }, !cx.notch())
}

pub(crate) fn update_machine(cx: &Cx, screen_w: f32, bar: &pilune_ui::Win<Action>, cache: &mut [Frame<Action>]) -> bool {
    let c = Cluster::Machine;
    if !cx.app.cluster_enabled(cx.monitor, c.id()) || cx.app.bar_tucked(cx.monitor) {
        return true;
    }
    let Some(old) = cache.iter_mut().find(|f| f.id == cluster_key(c)) else { return false };
    let mut content = view::cluster(cx, c);
    if layout(cx.ink, &content, screen_w, old.rect.h).rect.w != old.rect.w {
        return false;
    }
    let (fill, radius) = lift(&mut content);
    let mut next = cluster_frame(cx, c, old.rect, content, fill, radius);
    next.enter.clone_from(&old.enter);
    next.leave.clone_from(&old.leave);
    if *old != next {
        if !bar.replace_fixed(next.clone()) { return false; }
        *old = next;
    }
    true
}

pub fn steady_room(old: f32, room: f32) -> f32 {
    if (old..=old + 48.0).contains(&room) { old } else { ((room / 8.0).floor() * 8.0 - 8.0).max(view::LYRIC_W) }
}

pub fn pill(cx: &Cx, screen_w: f32) -> Vec<Frame<Action>> {
    if cx.apart() && matches!(open_place(cx), Some(Place::Start)) {
        let y = cx.app.bar_height() + 8. + cx.bar_gap();
        let mut start = grown(cx, view::start(cx), screen_w, y);
        let away = beyond(cx, start.rect);
        (start.id, start.from, start.into) = (Key::of("start"), Some(away), Some(away));
        (start.enter, start.leave) = (Some(Action::PillEnter), Some(Action::PillLeave));
        return vec![start];
    }
    let cx = &cx.for_pill();
    if cx.app.pill_tucked(cx.monitor) && cx.app.terminal_alert.is_none() {
        let rect = at_edge(cx, centered(screen_w, 0.0, view::TUCKED));
        let handle = row([])
            .size(rect.w, rect.h)
            .button(t!("Hiện pill", "Show pill"), Action::PillClick)
            .on(Gesture::Right, Action::Open(Place::Menu(Menu::Pill)));
        return vec![Frame {
            fill: Fill::Color(BLACK.alpha(0.6)),
            radius: against_edge(cx, rect.h * 0.7),
            enter: Some(Action::PillEnter),
            leave: Some(Action::PillLeave),
            ..frame(Key::of("pill"), rect, handle)
        }];
    }
    let notch = cx.notch();
    let y = cx.bar_gap();
    let mut out = match open_place(cx) {
        Some(Place::Panel(page)) => vec![grown(cx, view::panel(cx, *page), screen_w, y)],
        Some(Place::Chat) => vec![grown(cx, view::ask::panel(cx), screen_w, y)],
        Some(Place::Start) => vec![grown(cx, view::start(cx), screen_w, y)],
        _ => {
            let mut body = view::pill_body(cx).wheel(view::bar_wheel);
            let size = layout(cx.ink, &body, screen_w, 100.0).rect;
            let rect = at_edge(cx, centered(screen_w, y, (size.w, size.h)));
            let (fill, radius) = lift(&mut body);
            let mut main = frame(Key::of("pill"), rect, body);
            let slide = off_edge(cx, rect);
            (main.from, main.into) = (slide, slide);
            if notch {
                (main.fill, main.radius) = (glass_fill(cx, Fill::Color(cx.theme().surface.notch)), against_edge(cx, view::NOTCH_RADIUS));
            } else {
                (main.fill, main.radius, main.shadow) = (glass_fill(cx, fill), [radius; 4], bar_shadow(cx));
            }
            let main = decorate(cx, main, !notch);
            let mut frames = vec![main];
            if notch && !cx.glass() {
                let (left, right) = view::shoulders(cx);
                let s = view::SHOULDER_SZ;
                let at = |x| at_edge(cx, RectF { x, y: 0.0, w: s, h: s });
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
        (glass_fill(cx, Fill::Color(cx.theme().surface.notch)), against_edge(cx, r))
    } else {
        (glass_fill(cx, Fill::Down(vec![(0.0, cx.theme().top), (210.0, cx.theme().surface.bottom)])), [r; 4])
    };
    decorate(
        cx,
        Frame {
            fill,
            radius,
            shadow: Shadow::Large,
            ..frame(Key::of("pill"), at_edge(cx, centered(screen_w, y, (size.w, size.h))), content)
        },
        !cx.notch(),
    )
}

pub fn home(c: &Card) -> Cluster {
    match c {
        Card::Machine(_) => Cluster::Machine,
        Card::Quota => Cluster::Quota,
        Card::Tray | Card::Control(_) => Cluster::Status,
        Card::Windows(_) | Card::Group(_) => Cluster::Apps,
        Card::Project => Cluster::Project,
        Card::GitHub => Cluster::GitHub,
        Card::Walls(_) => Cluster::Walls,
        Card::Widget(id) => Cluster::Widget(id),
    }
}

pub fn same_spot(a: &Place, b: &Place) -> bool {
    match (a, b) {
        (Place::Card(Card::Windows(a)), Place::Card(Card::Windows(b))) => a == b,
        (Place::Card(Card::Group(a)), Place::Card(Card::Group(b))) => a == b,
        (Place::Card(Card::Widget(a)), Place::Card(Card::Widget(b))) => a == b,
        (Place::Card(a), Place::Card(b)) => std::mem::discriminant(a) == std::mem::discriminant(b),
        _ => a == b,
    }
}

pub fn home_screen(cx: &Cx, screen_w: f32, screen_h: f32) -> Vec<Frame<Action>> {
    view::home::home_frames(cx, screen_w, screen_h)
}

pub fn pop_frames(cx: &Cx, place: &Place, screen_w: f32, anchor: RectF) -> Vec<Frame<Action>> {
    let screen_h = cx.screen_h();
    match place {
        Place::Folder(id) => view::home_overlays::folder_overlay(cx, id, screen_w, screen_h),
        Place::Drawer => view::drawer::drawer_overlay(cx, screen_w, screen_h),
        Place::WidgetPicker => view::home_overlays::widget_picker(cx, screen_w, screen_h),
        Place::HomeSettings => view::home_overlays::home_settings_sheet(cx, screen_w, screen_h),
        Place::HomeMenu => view::home_overlays::home_context_menu(cx, screen_w, screen_h),
        Place::HomeQuota => view::home_overlays::home_quota_sheet(cx, screen_w, screen_h),
        _ => pop(cx, place, screen_w, anchor).into_iter().collect(),
    }
}

pub fn pop(cx: &Cx, place: &Place, screen_w: f32, anchor: RectF) -> Option<Frame<Action>> {
    let low = anchor.y + anchor.h * 0.5 > cx.screen_h() * 0.5;
    let cx = &Cx { below: if cx.apart() { low } else { cx.below }, ..*cx };
    let (id, mut content, grows) = match place {
        Place::Card(c) => {
            let key = match c {
                Card::Windows(id) if !id.is_empty() => Key::at("card", id.as_str()),
                Card::Group(i) => Key::at("card-group", *i),
                Card::Machine(_) => Key::at("card", "machine"),
                Card::Quota => Key::at("card", "quota"),
                Card::Tray => Key::at("card", "tray"),
                Card::Windows(_) => Key::at("card", "windows"),
                Card::Control(_) => Key::at("card", "control"),
                Card::Project => Key::at("card", "project"),
                Card::GitHub => Key::at("card", "github"),
                Card::Walls(_) => Key::at("card", "walls"),
                Card::Widget(id) => Key::at("card", id),
            };
            ("card", view::card(cx, c).key(key, Motion::Slide), true)
        }
        Place::Menu(m) => {
            let key = match m {
                Menu::App(id) | Menu::StartApp(id) => Key::at("menu", id.as_str()),
                Menu::Group(i) => Key::at("menu-group", *i),
                Menu::Pill => Key::at("menu", ""),
                Menu::Windows => Key::at("menu", "windows"),
                Menu::Cluster(id) | Menu::StatusIcon(id) => Key::at("menu", id),
                Menu::Tray(_) => Key::at("menu", "tray"),
            };
            ("menu", view::menu(cx, m).key(key, Motion::Slide), false)
        }
        Place::Panel(_)
        | Place::Chat
        | Place::Start
        | Place::Folder(_)
        | Place::Drawer
        | Place::WidgetPicker
        | Place::HomeSettings
        | Place::HomeMenu
        | Place::HomeQuota => return None,
    };
    let previewing = matches!(place, Place::Card(Card::Windows(id)) if !id.is_empty())
        || matches!(place, Place::Card(Card::Group(_)));
    let room = if previewing { screen_w - 2.0 * EDGE } else { 440.0 };
    let size = layout(cx.ink, &content, room, f32::INFINITY).rect;
    let (fill, radius) = lift(&mut content);
    let x = (anchor.x + (anchor.w - size.w) * 0.5).clamp(EDGE, (screen_w - EDGE - size.w).max(EDGE));
    let y = match place {
        Place::Menu(Menu::StartApp(_)) => {
            (anchor.y + anchor.h - 12.0).min(cx.screen_h() - EDGE - size.h).max(EDGE)
        }
        Place::Card(Card::Windows(_) | Card::Group(_)) | Place::Menu(Menu::App(_) | Menu::Group(_)) => {
            view::dock_height(cx) + cx.bar_gap()
        }
        _ => cx.app.bar_height() + 8. + cx.bar_gap(),
    }
    .clamp(EDGE, (cx.screen_h() - EDGE - size.h).max(EDGE));
    let rect = RectF { x, y, w: size.w, h: size.h };
    let in_start = matches!(place, Place::Menu(Menu::StartApp(_)));
    Some(decorate(
        cx,
        Frame {
            enter: previewing.then_some(Action::PreviewEnter),
            leave: previewing.then_some(Action::PreviewLeave),
            fill: glass_fill(cx, fill),
            radius: [radius; 4],
            shadow: Shadow::Large,
            from: grows.then_some(anchor),
            into: grows.then_some(anchor),
            ..frame(Key::of(id), if in_start { rect } else { at_edge(cx, rect) }, content)
        },
        true,
    ))
}

pub fn switch(cx: &Cx, screen_w: f32) -> Frame<Action> {
    let margin = Shadow::Large.margin();
    let room = screen_w - (2.0 * EDGE).max(margin[0] + margin[2]);
    let mut content = view::switch(cx, room);
    let size = layout(cx.ink, &content, room, f32::INFINITY).rect;
    let (fill, radius) = lift(&mut content);
    decorate(
        cx,
        Frame {
            fill: glass_fill(cx, fill),
            radius: [radius; 4],
            shadow: Shadow::Large,
            ..frame(Key::of("switch"), centered(screen_w, 10.0, (size.w, size.h)), content)
        },
        true,
    )
}

pub fn settings(cx: &Cx, s: &pilune_core::settings::Settings) -> Frame<Action> {
    let mut content = view::settings::settings(cx, s);
    let (fill, _) = lift(&mut content);
    let (w, h) = view::settings::window_size(cx);
    decorate(cx, Frame { fill, ..frame(Key::of("settings"), RectF { x: 0.0, y: 0.0, w, h }, content) }, false)
}

pub fn taskmgr(cx: &Cx, tm: &pilune_core::taskmgr::TaskMgrState) -> Frame<Action> {
    let mut content = view::taskmgr::taskmgr(cx, tm);
    let (fill, _) = lift(&mut content);
    let (w, h) = view::taskmgr::window_size(cx);
    decorate(cx, Frame { fill, ..frame(Key::of("taskmgr"), RectF { x: 0.0, y: 0.0, w, h }, content) }, false)
}

pub fn loupe(rect: RectF, content: Node<Action>) -> Frame<Action> {
    frame(Key::of("loupe-frame"), rect, content)
}

pub fn is_clear(f: &Fill) -> bool {
    matches!(f, Fill::Color(Color { a, .. }) if *a == 0.0)
}
