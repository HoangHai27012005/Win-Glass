//! Control Center và các trang con.

use pilune_core::color::{BLACK, Color, MUTED, TILE, WARN, WHITE};
use pilune_core::control::Awake;
use pilune_core::data::{BtDevice, DeviceKind, Display, Layout, Net, PowerMode, Secret, Wifi, WifiAbout, WifiNet};
use pilune_core::fmt;
use pilune_core::msg::{Action, Card, ControlPage, Nav, Place, Set, Sys};
use pilune_core::wifi::{Do, Joining, KeyView, band};
use pilune_ui::layout;
use pilune_ui::node::{
    Align, Fill, Key, Kind, Len, Live, Motion, Node, Shape, TextStyle, col, icon, pic, row, shape, space, stack, text,
};

use super::{Cx, ellipsis, single_line, small_button, speaker_icon, wifi_icon};

const W: f32 = 380.0;
const PAD: f32 = 12.0;
const GAP: f32 = 10.0;
/// Hai cột của trang chính.
const HALF: f32 = 173.0;
const FULL: f32 = W - 2.0 * PAD;
/// Lề trong của một ô.
const INNER: f32 = 13.0;
const CARD_TOP: f32 = 52.0;
const EDGE: f32 = 14.0;
/// Icon nằm trên phần trắng của thanh trượt.
const ON_WHITE: Color = Color::rgb(0x3a3a3c);
const SHADE: Color = WHITE.alpha(0.15);
const HOVER: Color = WHITE.alpha(0.07);

/// Rộng 380, bo 30. Nền và góc bo đặt ở nút gốc như các thẻ khác.
pub fn control(cx: &Cx, page: ControlPage) -> Node<Action> {
    let kids = match page {
        ControlPage::Main => main(cx),
        ControlPage::Wifi => wifi(cx),
        ControlPage::Bluetooth => bluetooth(cx),
        ControlPage::Sound => sound(cx),
        ControlPage::Display => display(cx),
        ControlPage::Power => power_page(cx),
        ControlPage::Awake => awake(cx),
    };
    let screen = cx.app.monitors.get(cx.monitor).map_or(1080.0, |m| m.rect.h as f32 / m.scale);
    let room = screen - CARD_TOP - EDGE - 2.0 * PAD;
    let motion = if cx.app.back { Motion::PageBack } else { Motion::PageForward };
    let mut body = col(kids).key(Key::at("control", page as u8), motion);
    if layout(cx.ink, &body, FULL, f32::INFINITY).rect.h > room {
        body = body.max_h(room).scroll();
    }
    col([body])
        .w(Len::Px(W))
        .pad(PAD, PAD, PAD, PAD)
        .fill(Fill::Down(vec![(0.0, cx.theme().top), (190.0, cx.theme().surface.bottom)]))
        .radius(30.0)
}

// ---- Mảnh dùng chung ----

fn blank(w: f32, h: f32) -> Node<Action> {
    Node::new(Kind::Space).size(w, h)
}

fn go(page: ControlPage) -> Action {
    Action::Open(Place::Card(Card::Control(page)))
}

/// Tên của ô, dòng thấp hơn chữ thường để hai dòng vừa 34 px.
fn tight(s: &str) -> Node<Action> {
    Node::new(Kind::Text(single_line(s), TextStyle { line: 1.2, ..TextStyle::new(14.0, 600) }))
}

fn tile(kids: Vec<Node<Action>>) -> Node<Action> {
    col(kids).pad(INNER, 12.0, INNER, 12.0).bg(TILE).radius(18.0)
}

/// Tiêu đề của ô. `more` là chữ bên phải và trang nó mở.
fn head(name: &str, right: Node<Action>) -> Node<Action> {
    row([text(name, 13.0, 600).color(MUTED), space(), right]).h(Len::Px(16.25)).pad(0.0, 0.0, 0.0, 0.0)
}

fn more(label: &str, page: ControlPage) -> Node<Action> {
    more_max(label, page, 190.0)
}

fn more_max(label: &str, page: ControlPage, max_w: f32) -> Node<Action> {
    // Vùng bấm rộng hơn chữ, nhưng chữ vẫn thẳng lề với ô.
    row([ellipsis(label, 13.0, 600).max_w(max_w), icon("f-chevron-right", 13.0).color(MUTED)])
        .h(Len::Px(32.25))
        .gap(3.0)
        .key(Key::at("control-more", page as u8), Motion::Slide)
        .button(label, go(page))
}

/// Nút tròn bật tắt. Màu nhấn nở ra từ giữa.
fn round(cx: &Cx, key: Key, image: &'static str, on: bool) -> Node<Action> {
    let d = if on { 34.0 } else { 0.0 };
    let glow = Node::new(Kind::Space).size(d, d).bg(cx.theme().accent).radius(17.0).key(key, Motion::Stretch);
    stack([
        blank(34.0, 34.0).bg(SHADE).radius(17.0),
        row([glow]).center().size(34.0, 34.0),
        row([icon(image, 18.0).color(if on { BLACK } else { WHITE })]).center().size(34.0, 34.0),
    ])
    .size(34.0, 34.0)
}

fn round_button(cx: &Cx, name: &str, image: &'static str, on: bool, action: Action) -> Node<Action> {
    round(cx, Key::at("control-round", name), image, on).button(name, action)
}

fn switch(cx: &Cx, name: &str, on: bool, action: Action) -> Node<Action> {
    // Vùng bấm cao 28 px, công tắc vẽ 25 px.
    row([super::cards::switch(cx, name, on)]).center().size(42.0, 28.0).button(name, action)
}

struct Slider {
    name: String,
    value: u8,
    w: f32,
    slot: u64,
    make: fn(u64, f32) -> Action,
}

fn percent(v: f32) -> u8 {
    (v * 100.0).round() as u8
}

impl Slider {
    /// Thanh dày có icon. Các phần động là lớp màu trơn riêng, nên kéo không phải vẽ lại gì.
    fn thick(self, image: Node<Action>) -> Node<Action> {
        let at = 16.0 + (self.w - 32.0) * f32::from(self.value.min(100)) / 100.0;
        let part = |name: &str, w: f32, h: f32, c: Color| {
            blank(w, h).bg(c).radius(h * 0.5).key(Key::at(name, format!("{}/{}", self.name, self.slot)), Motion::Jump)
        };
        stack([
            blank(self.w, 32.0).bg(SHADE).radius(16.0),
            part("slider-fill", at + 16.0, 32.0, WHITE),
            row([part("slider-shade", 33.0, 32.0, BLACK.alpha(0.1))]).pad(at - 17.5, 0.0, 0.0, 0.0),
            row([part("slider-knob", 32.0, 32.0, WHITE)]).pad(at - 16.0, 0.0, 0.0, 0.0),
            row([row([image.color(ON_WHITE)]).center().size(18.0, 18.0)]).pad(10.0, 7.0, 0.0, 0.0),
        ])
        .size(self.w, 32.0)
        .drag(self.slot, 16.0, self.make)
        .tip_name(self.name)
    }

    fn thin(self) -> Node<Action> {
        let at = 10.0 + (self.w - 20.0) * f32::from(self.value.min(100)) / 100.0;
        let part = |name: &str, w: f32, h: f32| {
            let key = Key::at(name, format!("{}/{}", self.name, self.slot));
            blank(w, h).bg(WHITE).radius(h * 0.5).key(key, Motion::Jump)
        };
        stack([
            row([blank(self.w, 6.0).bg(WHITE.alpha(0.18)).radius(3.0)]).pad(0.0, 11.0, 0.0, 0.0),
            row([part("thin-fill", at, 6.0)]).pad(0.0, 11.0, 0.0, 0.0),
            row([part("thin-knob", 16.0, 16.0)]).pad(at - 8.0, 6.0, 0.0, 0.0),
        ])
        .size(self.w, 28.0)
        .drag(self.slot, 10.0, self.make)
        .tip_name(self.name)
    }
}

trait Named {
    fn tip_name(self, name: String) -> Self;
}

impl Named for Node<Action> {
    /// Tên cho công cụ hỗ trợ, không hiện khi rê chuột.
    fn tip_name(mut self, name: String) -> Self {
        self.label = Some(name);
        self
    }
}

fn back(name: &str, right: Option<Node<Action>>) -> Node<Action> {
    let button = row([icon("f-chevron-left", 16.0)])
        .size(28.0, 28.0)
        .center()
        .radius(14.0)
        .bg(WHITE.alpha(0.12))
        .hover(WHITE.alpha(0.18))
        .button("Quay lại", Action::Back);
    let mut kids = vec![button, text(name, 16.0, 600).grow()];
    kids.extend(right);
    row(kids).gap(10.0).h(Len::Px(28.0)).pad(2.0, 0.0, 2.0, 0.0)
}

fn below(n: Node<Action>, top: f32) -> Node<Action> {
    col([n]).pad(0.0, top, 0.0, 0.0)
}

fn heading(s: &str, top: f32) -> Node<Action> {
    row([text(s, 13.0, 600).color(MUTED)]).pad(4.0, top, 4.0, 6.0)
}

fn note(s: &str) -> Node<Action> {
    row([text(s, 13.0, 500).color(MUTED)]).pad(4.0, 6.0, 4.0, 6.0)
}

/// Danh sách chỉ chọn được một dòng. Nền của dòng đang chọn trượt theo.
fn choices(cx: &Cx, key: &str, rows: Vec<(&'static str, String, bool, Action)>) -> Node<Action> {
    let picked = rows.iter().position(|r| r.2);
    let mark = picked.map(|i| {
        let back = blank(FULL, 38.0).bg(TILE).radius(12.0).key(Key::of(key), Motion::Stretch);
        row([back]).pad(0.0, i as f32 * 38.0, 0.0, 0.0)
    });
    let accent = cx.theme().accent;
    let lines = rows.into_iter().map(|(image, name, on, action)| {
        let mut kids = vec![icon(image, 18.0).color(MUTED), ellipsis(&name, 14.0, 600).grow()];
        if on {
            kids.push(icon("f-checkmark", 18.0).color(accent));
        }
        line(kids).button(name, action)
    });
    let list = col(lines.collect::<Vec<_>>());
    stack(mark.into_iter().chain([list]).collect::<Vec<_>>()).w(Len::Px(FULL))
}

fn line(kids: Vec<Node<Action>>) -> Node<Action> {
    row(kids).h(Len::Px(38.0)).gap(12.0).pad(10.0, 0.0, 10.0, 0.0).radius(12.0).hover(HOVER)
}

fn device_icon(kind: DeviceKind) -> &'static str {
    match kind {
        DeviceKind::Speaker => "f-speaker-2",
        DeviceKind::Headphones => "f-headphones",
        DeviceKind::Laptop => "f-laptop",
        DeviceKind::Monitor => "f-desktop",
        DeviceKind::Mouse => "f-mouse",
        DeviceKind::Phone => "f-phone",
        DeviceKind::Keyboard | DeviceKind::Gamepad | DeviceKind::Other => "f-bluetooth",
    }
}

fn screen_name(monitor: usize) -> String {
    match monitor {
        0 => "Màn chính".into(),
        1 => "Màn phụ".into(),
        n => format!("Màn {}", n + 1),
    }
}

// ---- Trang chính ----

fn main(cx: &Cx) -> Vec<Node<Action>> {
    let mut rows = vec![top(cx)];
    rows.extend(screens(cx));
    rows.push(volume(cx));
    rows.extend(power(cx));
    rows.push(actions(cx));
    let mut out: Vec<Node<Action>> = Vec::with_capacity(rows.len());
    for (i, n) in rows.into_iter().enumerate() {
        out.push(if i == 0 { n } else { below(n, GAP) });
    }
    out
}

/// Nút tròn bên trái, hai dòng chữ bên phải. Chữ mở trang con khi có.
fn radio(cx: &Cx, name: &str, sub: &str, image: &'static str, on: bool, set: Action, page: Option<ControlPage>) -> Node<Action> {
    let words = col([tight(name), ellipsis(sub, 12.0, 500).color(MUTED)]).grow();
    let mut kids = vec![words];
    if page.is_some() {
        kids.push(icon("f-chevron-right", 13.0).color(MUTED));
    }
    let label = row(kids).h(Len::Px(34.0)).gap(10.0).grow();
    let label = match page {
        Some(page) => label.button(format!("Mở {name}"), go(page)),
        None => label,
    };
    row([round_button(cx, name, image, on, set), label]).gap(10.0).h(Len::Px(34.0))
}

fn top(cx: &Cx) -> Node<Action> {
    let c = &cx.app.control;
    let mut nets = Vec::new();
    if let Some(on) = c.radios.wifi {
        let sub = match &c.wifi {
            _ if !on => "Đang tắt".to_string(),
            Some(w) if w.connected => w.name.clone().unwrap_or_else(|| "Đã kết nối".into()),
            _ => "Chưa kết nối".into(),
        };
        let image = if on { "f-wifi-1" } else { "f-wifi-off" };
        nets.push(radio(cx, "Wi-Fi", &sub, image, on, Action::Set(Set::Wifi(!on)), Some(ControlPage::Wifi)));
    }
    if let Some(on) = c.radios.bluetooth {
        let used: Vec<&BtDevice> = c.devices.iter().filter(|d| d.connected).collect();
        let sub = match used.as_slice() {
            _ if !on => "Đang tắt".to_string(),
            [] => "Chưa có thiết bị".into(),
            [one] => one.name.clone(),
            many => format!("{} thiết bị", many.len()),
        };
        nets.push(radio(cx, "Bluetooth", &sub, "f-bluetooth", on, Action::Set(Set::Bluetooth(!on)), Some(ControlPage::Bluetooth)));
    }
    if nets.is_empty() {
        let (name, sub) = match cx.app.net {
            Net::Offline | Net::Airplane => ("Mạng", "Mất kết nối"),
            _ => ("Mạng dây", "Đã kết nối"),
        };
        let image = wifi_icon(cx.app.net);
        nets.push(radio(cx, name, sub, image, sub == "Đã kết nối", Action::Sys(Sys::SettingsWifi), None));
    } else {
        let flying = c.radios.wifi != Some(true) && c.radios.bluetooth != Some(true);
        let sub = if flying { "Đang bật" } else { "Đang tắt" };
        nets.push(radio(cx, "Máy bay", sub, "f-airplane", flying, Action::Set(Set::Airplane(!flying)), None));
    }
    let nets = col(nets)
        .size(HALF, 158.0)
        .pad(12.0, 12.0, 12.0, 12.0)
        .gap(16.0)
        .justify(Align::Center)
        .bg(TILE)
        .radius(18.0);

    let (on, sub) = awake_state(cx);
    let next = if on {
        Awake::Off
    } else if cx.app.agents_busy() {
        Awake::Agents
    } else {
        Awake::Always
    };
    let label = col([tight("Giữ máy thức"), ellipsis(sub, 12.0, 500).color(MUTED)])
        .justify(Align::Center)
        .h(Len::Px(34.0))
        .grow()
        .button("Chọn cách giữ máy thức", go(ControlPage::Awake));
    let keep = row([round_button(cx, "Giữ máy thức", "f-drink-coffee", on, Action::Awake(next)), label])
        .size(HALF, 69.0)
        .gap(10.0)
        .pad(12.0, 0.0, 12.0, 0.0)
        .bg(TILE)
        .radius(18.0);

    let square = |name: &str, image, on: Option<bool>, set: fn(bool) -> Set| {
        let is_on = on == Some(true);
        col([
            row([round(cx, Key::at("control-round", name), image, is_on)]).justify(Align::Center),
            row([text(name, 12.0, 600)]).justify(Align::Center),
        ])
        .size(81.5, 79.0)
        .gap(6.0)
        .justify(Align::Center)
        .bg(TILE)
        .hover(HOVER)
        .radius(18.0)
        .button(name, Action::Set(set(!is_on)))
    };
    let pair = row([
        square("Yên lặng", "f-alert-off", c.power.quiet, Set::Quiet),
        square("Ánh đêm", "f-weather-moon", c.power.night, Set::Night),
    ])
    .gap(GAP);
    row([nets, col([keep, pair]).gap(GAP)]).gap(GAP).align(Align::Start)
}

fn awake_state(cx: &Cx) -> (bool, String) {
    match cx.app.control.awake {
        Awake::Off => (false, "Đang tắt".into()),
        Awake::Agents => (true, "Tới khi agent xong".into()),
        Awake::Until(at) => (true, format!("Tới {}", fmt::reset(&cx.app.clock, at))),
        Awake::Always => (true, "Tới khi tắt".into()),
    }
}

fn layout_name(l: Layout, laptop: bool) -> (&'static str, &'static str) {
    match l {
        Layout::Internal if laptop => ("f-laptop", "Chỉ laptop"),
        Layout::Internal => ("f-desktop", "Chỉ màn chính"),
        Layout::Clone => ("f-copy", "Nhân đôi"),
        Layout::Extend => ("f-desktop-arrow-right", "Mở rộng"),
        Layout::External if laptop => ("f-desktop", "Chỉ màn rời"),
        Layout::External => ("f-desktop", "Chỉ màn phụ"),
    }
}

fn brightness(d: &Display, level: u8, w: f32) -> Node<Action> {
    let sun = icon("f-weather-sunny", 18.0 * (0.78 + f32::from(level) / 360.0));
    Slider {
        name: format!("Độ sáng {}", screen_name(d.monitor)),
        value: level,
        w,
        slot: d.monitor as u64,
        make: |slot, v| Action::Set(Set::Brightness(slot as usize, percent(v))),
    }
    .thick(sun)
}

fn screens(cx: &Cx) -> Option<Node<Action>> {
    let d = cx.app.control.displays.as_ref()?;
    let label = d.layout.map_or("Chi tiết", |l| layout_name(l, d.laptop).1);
    let mut kids = vec![head("Màn hình", more(label, ControlPage::Display))];
    let bright: Vec<_> = d.list.iter().filter_map(|s| Some((s, s.brightness?))).collect();
    for (i, (s, level)) in bright.iter().enumerate() {
        let line = if d.list.len() == 1 {
            row([brightness(s, *level, FULL - 2.0 * INNER)])
        } else {
            row([brightness(s, *level, 252.0), text(screen_name(s.monitor), 13.0, 500).color(MUTED)]).gap(12.0)
        };
        kids.push(below(line, 9.0).key(Key::at("control-bright", i), Motion::Slide));
    }
    Some(tile(kids))
}

fn main_volume(cx: &Cx, w: f32) -> Node<Action> {
    let vol = cx.app.volume;
    Slider {
        name: "Âm lượng".into(),
        value: if vol.muted { 0 } else { vol.level },
        w,
        slot: 0,
        make: |_, v| Action::Set(Set::Volume(percent(v))),
    }
    .thick(icon(speaker_icon(vol), 18.0))
    .wheel(Action::Scroll)
}

fn volume(cx: &Cx) -> Node<Action> {
    let sound = cx.app.control.sound.as_ref();
    let output = sound.and_then(|s| s.outputs.iter().find(|o| o.active)).map_or("Chi tiết", |o| &o.name);
    let mic = sound.and_then(|s| s.mic.as_ref());
    let line = match mic {
        Some(m) => {
            let image = if m.muted { "f-mic-off" } else { "f-mic" };
            let mic = round_button(cx, "Micro", image, !m.muted, Action::Set(Set::MicMute(!m.muted)));
            row([main_volume(cx, 284.0), mic]).gap(12.0).h(Len::Px(34.0))
        }
        None => row([main_volume(cx, FULL - 2.0 * INNER)]).h(Len::Px(34.0)),
    };
    tile(vec![head("Âm thanh", more(output, ControlPage::Sound)), below(line, 9.0)])
}

fn power(cx: &Cx) -> Option<Node<Action>> {
    let c = &cx.app.control;
    let mode = c.power.mode;
    let mut batteries: Vec<(&'static str, String, u8)> = Vec::new();
    if let Some(b) = cx.app.battery {
        batteries.push(("f-laptop", "Laptop".into(), b.percent));
    }
    let devices = c.devices.iter().filter(|d| d.connected);
    batteries.extend(devices.filter_map(|d| Some((device_icon(d.kind), d.name.clone(), d.battery?))));
    batteries.truncate(3);
    let w = if mode.is_some() && !batteries.is_empty() { HALF } else { FULL };

    let mode = mode.map(|now| {
        let all = [
            (PowerMode::Saver, "f-leaf-one", "Tiết kiệm"),
            (PowerMode::Balanced, "f-scales", "Cân bằng"),
            (PowerMode::Performance, "f-rocket", "Hiệu suất"),
        ];
        let picked = all.iter().position(|m| m.0 == now).unwrap_or(1);
        let right = more_max(all[picked].2, ControlPage::Power, if w == HALF { 76.0 } else { 190.0 });
        let options = all.map(|(m, image, name)| (Some(image), name.to_string(), Action::Set(Set::Mode(m))));
        let body = segments("control-mode", w - 2.0 * INNER, 46.0, picked, options.into());
        tile(vec![head("Nguồn điện", right), below(body, 9.0)]).size(w, 99.25)
    });
    let battery = (!batteries.is_empty()).then(|| {
        let right = match (cx.app.battery, c.power.left) {
            (Some(b), _) if b.charging => "Đang sạc".to_string(),
            (_, Some(minutes)) => fmt::until(0, i64::from(minutes) * 60),
            _ => String::new(),
        };
        let rings = batteries.iter().map(|(image, name, v)| battery_ring(cx, image, name, *v)).collect::<Vec<_>>();
        let align = if rings.len() == 1 { Align::Start } else { Align::Between };
        tile(vec![
            head("Pin", text(right, 13.0, 600).color(MUTED)),
            row(rings).justify(align).pad(0.0, 6.0, 0.0, 0.0),
        ])
        .size(w, 99.25)
    });
    let both: Vec<_> = mode.into_iter().chain(battery).collect();
    (!both.is_empty()).then(|| row(both).gap(GAP))
}

fn battery_ring(cx: &Cx, image: &'static str, name: &str, v: u8) -> Node<Action> {
    let color = if v < 20 { WARN } else { cx.theme().accent };
    let value = f32::from(v.min(100)) / 100.0;
    let ring = shape(
        Shape::Ring { radius: 17.5, width: 3.5, value, color, track: WHITE.alpha(0.16) },
        Len::Px(40.0),
        Len::Px(40.0),
    )
    .key(Key::at("control-battery", name), Motion::Value);
    col([
        stack([ring, row([icon(image, 16.0)]).center().size(40.0, 40.0)]).size(40.0, 40.0),
        row([text(v.to_string(), 12.0, 600)]).justify(Align::Center).pad(0.0, 1.0, 0.0, 0.0),
    ])
    .w(Len::Px(40.0))
    .tip(name)
}

/// Nhiều nút hơn thì xuống hàng.
const PER_ROW: usize = 4;

/// Các nút cạnh nhau, chỉ chọn một. Nút không có icon thì hiện tên.
fn segments(key: &str, w: f32, h: f32, picked: usize, all: Vec<(Option<&'static str>, String, Action)>) -> Node<Action> {
    let rows = all.len().div_ceil(PER_ROW) as f32;
    let n = all.len().min(PER_ROW) as f32;
    let cell = (w - 4.0 - 2.0 * (n - 1.0)) / n;
    let mark = blank(cell, h).bg(WHITE.alpha(0.2)).radius(10.0).key(Key::of(key), Motion::Stretch);
    let buttons = all.into_iter().enumerate().map(|(i, (image, name, action))| {
        let color = if i == picked { WHITE } else { MUTED };
        let inside = match image {
            Some(image) => icon(image, 18.0),
            None => text(&name, 13.0, 600),
        };
        row([inside.color(color)]).center().size(cell, h).radius(10.0).button(name, action)
    });
    let at = |i: usize, size: f32| 2.0 + i as f32 * (size + 2.0);
    let buttons = buttons.collect::<Vec<_>>();
    stack([
        row([mark]).pad(at(picked % PER_ROW, cell), at(picked / PER_ROW, h), 0.0, 0.0),
        col(buttons.chunks(PER_ROW).map(|line| row(line.to_vec()).gap(2.0)).collect::<Vec<_>>()).gap(2.0).pad(2.0, 2.0, 2.0, 2.0),
    ])
    .size(w, rows * (h + 2.0) + 2.0)
    .bg(BLACK.alpha(0.28))
    .radius(12.0)
}

fn actions(cx: &Cx) -> Node<Action> {
    let sure = cx.app.control.confirm == Some(Sys::ShutDown);
    let all = [
        ("f-screenshot", "Chụp", Sys::Screenshot),
        ("f-clipboard", "Kho tạm", Sys::Clipboard),
        ("f-settings", "Cài đặt", Sys::Settings),
        ("f-lock-closed", "Khóa", Sys::Lock),
        ("f-sleep", "Ngủ", Sys::Sleep),
        ("f-power", if sure { "Tắt máy?" } else { "Tắt máy" }, Sys::ShutDown),
    ];
    let cells = all.map(|(image, name, what)| {
        let warn = sure && what == Sys::ShutDown;
        col([
            row([icon(image, 20.0).color(if warn { WARN } else { WHITE })]).justify(Align::Center),
            row([text(name, 12.0, 600).color(if warn { WARN } else { MUTED })]).justify(Align::Center),
        ])
        .size(FULL / 6.0, 50.0)
        .gap(5.0)
        .pad(0.0, 5.0, 0.0, 5.0)
        .radius(12.0)
        .hover(TILE)
        .button(name, Action::Sys(what))
    });
    row(Vec::from(cells)).pad(0.0, 4.0, 0.0, 2.0)
}

// ---- Trang Wi-Fi ----

/// Một dòng thiết bị hoặc mạng: icon tròn, tên, dòng phụ, nút.
fn entry(cx: &Cx, image: &'static str, on: bool, name: &str, sub: Node<Action>, button: Node<Action>) -> Node<Action> {
    row([
        round(cx, Key::at("control-entry", name), image, on),
        col([ellipsis(name, 14.0, 600).h(Len::Px(17.5)), sub]).grow(),
        button,
    ])
    .gap(11.0)
}

fn field(name: &str, value: &str, extra: Option<Node<Action>>) -> Node<Action> {
    let mut kids = vec![text(name, 14.0, 500).color(MUTED), space(), text(value, 14.0, 600)];
    kids.extend(extra);
    row(kids).h(Len::Px(32.0)).gap(10.0)
}

fn rate(bytes: u64) -> String {
    let mb = bytes as f64 / 1_048_576.0;
    if mb >= 0.1 { format!("{mb:.1} MB/s").replace('.', ",") } else { format!("{} KB/s", bytes / 1_024) }
}

fn wifi(cx: &Cx) -> Vec<Node<Action>> {
    let c = &cx.app.control;
    let on = c.radios.wifi == Some(true);
    let mut out = vec![back("Wi-Fi", Some(switch(cx, "Bật Wi-Fi", on, Action::Set(Set::Wifi(!on)))))];
    if !on {
        out.push(below(note("Wi-Fi đang tắt"), 8.0));
        return out;
    }
    let joined = c.wifi.as_ref().filter(|w| w.connected);
    if let Some(w) = joined {
        out.push(below(tile(connected(cx, w)), 14.0));
    }
    let others = c.wifi.as_ref().map_or(&[][..], |w| &w.others);
    out.push(heading(if joined.is_some() { "Mạng khác" } else { "Mạng quanh đây" }, if joined.is_some() { 15.0 } else { 14.0 }));
    if others.is_empty() {
        out.push(note("Chưa thấy mạng nào"));
    }
    out.extend(others.iter().map(|n| network(cx, n)));
    out
}

fn connected(cx: &Cx, w: &Wifi) -> Vec<Node<Action>> {
    let ui = &cx.app.control.wifi_ui;
    let sub = match w.locked {
        Some(true) => "Đã kết nối, có mật khẩu",
        Some(false) => "Đã kết nối, mạng mở",
        None => "Đã kết nối",
    };
    let name = w.name.as_deref().unwrap_or("Wi-Fi");
    let sub = text(sub, 13.0, 500).color(MUTED);
    let mut kids = vec![
        entry(cx, "f-wifi-1", true, name, sub, small_button("Ngắt", Action::Set(Set::WifiLeave)))
            .h(Len::Px(41.0))
            .align(Align::Start),
    ];
    if w.about.as_ref().is_some_and(|a| a.saved) {
        let (value, eye) = match &ui.key {
            KeyView::Shown(key) => (key.0.as_str(), ("f-eye-off", "Che mật khẩu")),
            KeyView::Denied => ("Windows không cho xem", ("f-eye", "Hiện mật khẩu")),
            KeyView::Hidden | KeyView::Reading(_) => ("••••••••", ("f-eye", "Hiện mật khẩu")),
        };
        kids.push(
            row([
                text("Mật khẩu", 14.0, 500).color(MUTED),
                row([ellipsis(value, 14.0, 600)]).justify(Align::End).grow(),
                super::icon_button(eye.0, 16.0, eye.1, Action::Wifi(Do::ShowKey)),
                super::icon_button("f-copy", 16.0, "Chép mật khẩu", Action::Wifi(Do::CopyKey)),
            ])
            .h(Len::Px(32.0))
            .gap(10.0),
        );
    }
    if let Some(ip) = &w.ip {
        let copy = super::icon_button("f-copy", 16.0, "Chép địa chỉ IP", Action::Wifi(Do::Copy("địa chỉ IP", ip.clone())));
        kids.push(field("Địa chỉ IP", ip, Some(copy)));
    }
    kids.push(field("Tải xuống", &rate(w.down), None));
    kids.push(field("Tải lên", &rate(w.up), None));
    if let Some(a) = &w.about {
        let chevron = icon(if ui.more { "f-chevron-up" } else { "f-chevron-down" }, 14.0).color(MUTED);
        kids.push(
            row([text("Thông tin chi tiết", 14.0, 500).color(MUTED), space(), chevron])
                .h(Len::Px(32.0))
                .button("Thông tin chi tiết", Action::Wifi(Do::More)),
        );
        if ui.more {
            kids.extend(details(a));
        }
    }
    kids
}

fn details(a: &WifiAbout) -> Vec<Node<Action>> {
    let mut signal = format!("{}%", a.quality);
    if let Some(dbm) = a.dbm {
        signal += &format!(", {dbm} dBm");
    }
    let mut out: Vec<_> = [
        ("Bảo mật", a.security.to_string()),
        ("Chuẩn", a.standard.to_string()),
        ("Băng tần", a.mhz.and_then(band).map_or(String::new(), |(name, channel)| format!("{name}, kênh {channel}"))),
        ("Tín hiệu", signal),
        ("Tốc độ nhận", if a.rx > 0 { format!("{} Mb/s", a.rx) } else { String::new() }),
        ("Tốc độ gửi", if a.tx > 0 { format!("{} Mb/s", a.tx) } else { String::new() }),
        ("Mặt nạ mạng", a.prefix.map_or(String::new(), mask)),
    ]
    .into_iter()
    .filter(|(_, value)| !value.is_empty())
    .map(|(name, value)| field(name, &value, None))
    .collect();
    let gateway = a.gateway.clone().unwrap_or_default();
    let ipv6 = a.ipv6.clone().unwrap_or_default();
    out.extend(
        [
            ("Cổng mạng", "cổng mạng", gateway),
            ("DNS", "DNS", a.dns.join(", ")),
            ("MAC máy này", "MAC máy này", a.mac.clone()),
            ("MAC bộ phát", "MAC bộ phát", a.bssid.clone()),
            ("IPv6", "địa chỉ IPv6", ipv6),
        ]
        .into_iter()
        .filter(|(.., value)| !value.is_empty())
        .map(|(name, said, value)| address(name, said, value)),
    );
    out
}

fn mask(prefix: u8) -> String {
    let bits = u32::MAX.checked_shl(32 - u32::from(prefix.min(32))).unwrap_or(0);
    std::net::Ipv4Addr::from(bits).to_string()
}

/// Địa chỉ dài, bấm cả dòng để chép. Không vừa thì xuống dòng chứ không cắt.
fn address(name: &'static str, said: &'static str, value: String) -> Node<Action> {
    let label = text(name, 14.0, 500).color(MUTED);
    let copy = icon("f-copy", 14.0).color(MUTED);
    let line = if value.chars().count() > 24 {
        let words = col([label, Node::new(Kind::Text(value.clone(), TextStyle { lines: 3, ..TextStyle::new(13.0, 600) }))]).gap(2.0).grow();
        row([words, copy]).pad(0.0, 5.0, 0.0, 5.0)
    } else {
        row([label, space(), text(value.clone(), 14.0, 600), copy]).h(Len::Px(32.0))
    };
    line.gap(10.0).radius(9.0).hover(HOVER).button(format!("Chép {said}"), Action::Wifi(Do::Copy(said, value)))
}

fn network(cx: &Cx, n: &WifiNet) -> Node<Action> {
    let joining = cx.app.control.wifi_ui.joining.as_ref().filter(|j| j.name == n.name);
    let mut kids = vec![
        icon(wifi_icon(Net::Wifi(n.bars)), 18.0).color(MUTED),
        ellipsis(&n.name, 14.0, 600).grow(),
    ];
    if joining.is_some_and(|j| j.busy) {
        kids.push(text("Đang nối…", 13.0, 500).color(MUTED));
    }
    if n.locked {
        kids.push(icon("f-lock-closed", 14.0).color(MUTED));
    }
    let head = line(kids).button(format!("Nối {}", n.name), Action::Wifi(Do::Pick(n.name.clone())));
    let Some(j) = joining else { return head };
    let mut kids = vec![head];
    if j.ask {
        kids.push(password(cx, j));
    }
    if let Some(error) = j.error {
        kids.push(row([text(error, 13.0, 500).color(WARN)]).pad(12.0, 0.0, 12.0, 10.0));
    }
    col(kids).bg(TILE).radius(12.0)
}

/// Ô mật khẩu, nút mắt để xem chữ đang gõ, và nút Nối.
fn password(cx: &Cx, j: &Joining) -> Node<Action> {
    let field = Node::new(Kind::Input {
        hint: "Mật khẩu Wi-Fi".into(),
        style: TextStyle::new(14.0, 500),
        make: |t| Action::Wifi(Do::Typed(Secret(t))),
        live: Some(Live {
            value: j.key.0.clone(),
            turn: 0,
            typed: |t| Action::Wifi(Do::Typed(Secret(t))),
            nav: |n| matches!(n, Nav::Enter { .. }).then_some(Action::Wifi(Do::Join)),
        }),
        secret: !j.shown,
    })
    .grow()
    .key(Key::at("wifi-password", &j.name), Motion::Slide);
    let (image, name) = if j.shown { ("f-eye-off", "Che mật khẩu") } else { ("f-eye", "Hiện mật khẩu") };
    let eye = row([icon(image, 16.0).color(MUTED)])
        .size(28.0, 28.0)
        .center()
        .radius(8.0)
        .hover(WHITE.alpha(0.1))
        .button(name, Action::Wifi(Do::Reveal));
    let field = row([field, eye]).h(Len::Px(34.0)).pad(11.0, 0.0, 3.0, 0.0).bg(BLACK.alpha(0.35)).radius(10.0).grow();
    let join = row([text("Nối", 13.0, 600).color(BLACK)])
        .h(Len::Px(34.0))
        .pad(15.0, 0.0, 15.0, 0.0)
        .center()
        .bg(cx.theme().accent)
        .hover(WHITE.alpha(0.15))
        .radius(10.0)
        .opacity(if j.busy { 0.5 } else { 1.0 })
        .button("Nối mạng này", Action::Wifi(Do::Join));
    row([field, join]).gap(8.0).pad(10.0, 0.0, 10.0, 10.0)
}

// ---- Trang Bluetooth ----

fn bluetooth(cx: &Cx) -> Vec<Node<Action>> {
    let c = &cx.app.control;
    let on = c.radios.bluetooth == Some(true);
    let mut out = vec![back("Bluetooth", Some(switch(cx, "Bật Bluetooth", on, Action::Set(Set::Bluetooth(!on)))))];
    if !on {
        out.push(below(note("Bluetooth đang tắt"), 8.0));
        return out;
    }
    for (connected, name) in [(true, "Đang kết nối"), (false, "Đã ghép đôi")] {
        let list: Vec<_> = c.devices.iter().filter(|d| d.connected == connected).collect();
        if list.is_empty() {
            continue;
        }
        out.push(heading(name, if out.len() == 1 { 14.0 } else { 15.0 }));
        out.extend(list.into_iter().map(|d| device(cx, d)));
    }
    if c.devices.is_empty() {
        out.push(below(note("Chưa ghép đôi thiết bị nào"), 8.0));
    }
    let add = row([text("Thêm thiết bị", 14.0, 600)])
        .center()
        .h(Len::Px(36.0))
        .bg(WHITE.alpha(0.12))
        .hover(WHITE.alpha(0.18))
        .radius(12.0)
        .button("Thêm thiết bị", Action::Sys(Sys::SettingsBluetooth));
    out.push(below(add, 14.0));
    out
}

fn device(cx: &Cx, d: &BtDevice) -> Node<Action> {
    let (sub, color) = match (d.connected, d.battery) {
        (false, _) => ("Chưa kết nối".to_string(), MUTED),
        (true, Some(v @ 0..20)) => (format!("Pin {v}%, sắp hết"), WARN),
        (true, Some(v)) => (format!("Pin {v}%"), MUTED),
        (true, None) => ("Đã kết nối".into(), MUTED),
    };
    let label = if d.connected { "Ngắt" } else { "Kết nối" };
    let button = small_button(label, Action::Set(Set::BtConnect(d.id.clone(), !d.connected)));
    entry(cx, device_icon(d.kind), d.connected, &d.name, text(sub, 13.0, 500).color(color), button).h(Len::Px(48.0))
}

// ---- Trang âm thanh ----

fn sound(cx: &Cx) -> Vec<Node<Action>> {
    let vol = cx.app.volume;
    let shown = if vol.muted { 0 } else { vol.level };
    let line = row([
        main_volume(cx, 320.0),
        row([text(shown.to_string(), 13.0, 500).color(MUTED)]).justify(Align::End).w(Len::Px(24.0)),
    ])
    .gap(12.0);
    let mut out = vec![back("Âm thanh", None), below(line, 14.0)];
    let Some(s) = &cx.app.control.sound else {
        out.push(below(note("Chưa đọc được thiết bị âm thanh"), 8.0));
        return out;
    };
    if !s.outputs.is_empty() {
        let rows = s.outputs.iter().map(|o| {
            (device_icon(o.kind), o.name.clone(), o.active, Action::Set(Set::Output(o.id.clone())))
        });
        out.push(heading("Phát ra", 15.0));
        out.push(choices(cx, "control-output", rows.collect()));
    }
    if !s.apps.is_empty() {
        out.push(heading("Từng ứng dụng", 15.0));
    }
    for a in &s.apps {
        let image = match &a.icon {
            Some(p) => pic(p, 21.0, 21.0),
            None => blank(21.0, 21.0),
        };
        let slider = Slider {
            name: format!("Âm lượng {}", a.name),
            value: if a.muted { 0 } else { a.level },
            w: 150.0,
            slot: a.id,
            make: |slot, v| Action::Set(Set::AppVolume(slot, percent(v))),
        };
        out.push(mix(image, 11.0, &a.name, slider));
    }
    if let Some(m) = &s.mic {
        let image = if m.muted { "f-mic-off" } else { "f-mic" };
        let button = round_button(cx, "Bật micro", image, !m.muted, Action::Set(Set::MicMute(!m.muted)));
        let slider = Slider {
            name: "Độ nhạy micro".into(),
            value: m.level,
            w: 150.0,
            slot: 0,
            make: |_, v| Action::Set(Set::MicVolume(percent(v))),
        };
        out.push(heading("Micro", 15.0));
        out.push(mix(button, 7.0, &m.name, slider).pad(1.0, 0.0, 6.0, 0.0));
    }
    out
}

fn mix(image: Node<Action>, gap: f32, name: &str, slider: Slider) -> Node<Action> {
    let value = slider.value.to_string();
    row([
        row([image, ellipsis(name, 14.0, 600).w(Len::Px(112.0))]).gap(gap).grow(),
        slider.thin(),
        row([text(value, 14.0, 600)]).justify(Align::End).w(Len::Px(24.0)),
    ])
    .h(Len::Px(38.0))
    .gap(11.0)
    .pad(10.0, 0.0, 6.0, 0.0)
}

// ---- Trang màn hình ----

fn display(cx: &Cx) -> Vec<Node<Action>> {
    let mut out = vec![back("Màn hình", None)];
    let Some(d) = &cx.app.control.displays else {
        out.push(below(note("Chưa đọc được màn hình"), 8.0));
        return out;
    };
    if let Some(now) = d.layout {
        let all = [Layout::Internal, Layout::Clone, Layout::Extend, Layout::External];
        let picked = all.iter().position(|l| *l == now).unwrap_or(2);
        let accent = cx.theme().accent;
        let mark = blank(83.0, 66.0).bg(accent).radius(15.0).key(Key::of("control-layout"), Motion::Stretch);
        let back = all.map(|_| blank(83.0, 66.0).bg(TILE).radius(15.0));
        let cells = all.iter().enumerate().map(|(i, l)| {
            let (image, name) = layout_name(*l, d.laptop);
            let on = i == picked;
            col([
                row([icon(image, 20.0).color(if on { BLACK } else { WHITE })]).justify(Align::Center),
                row([text(name, 12.0, 600).color(if on { BLACK } else { MUTED })]).justify(Align::Center),
            ])
            .size(83.0, 66.0)
            .gap(6.0)
            .justify(Align::Center)
            .radius(15.0)
            .button(name, Action::Set(Set::Layout(*l)))
        });
        let four = stack([
            row(Vec::from(back)).gap(8.0),
            row([mark]).pad(picked as f32 * 91.0, 0.0, 0.0, 0.0),
            row(cells.collect::<Vec<_>>()).gap(8.0),
        ]);
        out.push(below(four, 14.0));
    }
    for (i, s) in d.list.iter().enumerate() {
        out.push(below(screen(cx, s), if i == 0 && d.layout.is_none() { 14.0 } else { GAP }));
    }
    let dark = switch(cx, "Nền tối cho ứng dụng", d.dark, Action::Set(Set::Dark(!d.dark)));
    let line = row([text("Nền tối cho ứng dụng", 14.0, 500).color(MUTED).grow(), dark]).h(Len::Px(32.0));
    out.push(below(line, 12.0));
    out
}

fn screen(cx: &Cx, s: &Display) -> Node<Action> {
    let inner = FULL - 2.0 * INNER;
    let size = text(format!("{} × {}", s.w, s.h), 13.0, 600).color(MUTED);
    let mut kids = vec![row([text(screen_name(s.monitor), 14.0, 600), space(), size]).h(Len::Px(17.5))];
    if let Some(level) = s.brightness {
        kids.push(below(brightness(s, level, inner), 9.0));
    }
    if s.rates.len() > 1 {
        let picked = s.rates.iter().position(|r| *r == s.hz).unwrap_or(s.rates.len() - 1);
        let all = s.rates.iter().map(|r| (None, format!("{r} Hz"), Action::Set(Set::Rate(s.monitor, *r))));
        let key = format!("control-rate/{}", s.monitor);
        kids.push(below(segments(&key, inner, 34.0, picked, all.collect()), GAP));
    }
    // Tần số vẫn như cũ nghĩa là Windows chưa đổi, hoặc không đổi được.
    if let Some(r) = cx.app.control.rate_checks.iter().find(|r| r.monitor == s.monitor && r.old != s.hz) {
        let left = r.until.saturating_sub(cx.app.now).div_ceil(1_000);
        let ask = text(format!("Giữ {} Hz? Trở lại sau {left} giây", s.hz), 13.0, 500).grow();
        let keep = small_button("Giữ", Action::Set(Set::KeepRate(s.monitor)));
        kids.push(below(row([ask, keep]).h(Len::Px(28.0)).gap(GAP), GAP));
    }
    tile(kids)
}

// ---- Trang nguồn ----

fn power_page(cx: &Cx) -> Vec<Node<Action>> {
    let c = &cx.app.control;
    let mut out = vec![back("Nguồn điện", None)];
    if let Some(now) = c.power.mode {
        let rows = vec![
            ("f-leaf-one", "Tiết kiệm".into(), now == PowerMode::Saver, Action::Set(Set::Mode(PowerMode::Saver))),
            ("f-scales", "Cân bằng".into(), now == PowerMode::Balanced, Action::Set(Set::Mode(PowerMode::Balanced))),
            (
                "f-rocket",
                "Hiệu suất".into(),
                now == PowerMode::Performance,
                Action::Set(Set::Mode(PowerMode::Performance)),
            ),
        ];
        out.push(heading("Chế độ", 14.0));
        out.push(choices(cx, "control-power-mode", rows));
    } else {
        out.push(below(note("Chưa đọc được chế độ nguồn"), 8.0));
    }
    if c.plans.len() > 1 {
        let rows = c
            .plans
            .iter()
            .map(|p| ("f-flash", p.name.clone(), p.active, Action::Set(Set::PowerPlan(p.id.clone()))))
            .collect();
        out.push(heading("Kế hoạch nguồn", 15.0));
        out.push(choices(cx, "control-power-plan", rows));
    }
    let more = row([text("Thêm cài đặt nguồn", 14.0, 600)])
        .center()
        .h(Len::Px(36.0))
        .bg(WHITE.alpha(0.12))
        .hover(WHITE.alpha(0.18))
        .radius(12.0)
        .button("Thêm cài đặt nguồn", Action::Sys(Sys::SettingsPower));
    out.push(below(more, 14.0));
    out
}

// ---- Trang giữ máy thức ----

fn awake(cx: &Cx) -> Vec<Node<Action>> {
    let now = cx.app.control.awake;
    let hour = cx.app.unix() + 3_600;
    let mut rows = vec![("f-dismiss", "Tắt".to_string(), now == Awake::Off, Action::Awake(Awake::Off))];
    if cx.app.agents.is_some() {
        rows.push(("f-bot", "Tới khi agent xong".into(), now == Awake::Agents, Action::Awake(Awake::Agents)));
    }
    let until = match now {
        Awake::Until(at) => format!("Tới {}", fmt::reset(&cx.app.clock, at)),
        _ => "1 giờ".into(),
    };
    rows.push(("f-timer", until, matches!(now, Awake::Until(_)), Action::Awake(Awake::Until(hour))));
    rows.push(("f-drink-coffee", "Tới khi tắt".into(), now == Awake::Always, Action::Awake(Awake::Always)));
    vec![
        back("Giữ máy thức", None),
        below(choices(cx, "control-awake", rows), 14.0),
        note("Máy và màn hình không tự ngủ. Bấm nút Ngủ thì vẫn ngủ."),
    ]
}
