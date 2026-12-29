pub mod ask;
pub mod bar;
pub mod billing;
pub mod cards;
mod coding;
pub mod control;
pub mod drawer;
pub mod home;
pub mod home_overlays;
pub mod home_widgets;
mod library;
mod lyrics;
pub use lyrics::lyrics;
mod math;
pub mod panel;
pub mod picker;
pub mod pill;
mod procs;
pub mod term;
pub mod settings;
pub mod snap;
pub mod sort;
pub mod start;
pub mod switch;
pub mod taskmgr;
mod widget;

use pilune_core::app::App;
use pilune_core::color::{Color, Theme, WHITE};
use pilune_core::config::Shape;
use pilune_core::data::{MonitorId, Net, Tool, TrayIcon, Volume};
use pilune_core::msg::Action;
use pilune_ui::Ink;
use pilune_ui::node::{Key, Kind, Len, Motion, Node, icon, pic, row, text};

pub(crate) use bar::{bar_wheel, dock_height};
pub use bar::{ARROW, Cluster, DOCK_H, apps_limit, bar, cluster, dock_pointer, lyric_room, movable, notch_bar, tray_key};
pub use cards::{card, menu, quotas};
pub use control::control;
pub use panel::{PANEL_RAD, PANEL_W, panel};
pub use pill::{LYRIC_W, NOTCH_RADIUS, SHOULDER_SZ, TUCKED, pill, pill_body, shoulders};
pub use start::{START_SEARCH_W, START_W, start, start_width};
pub use switch::switch;

#[derive(Clone, Copy)]
pub struct Cx<'a> {
    pub app: &'a App,
    pub monitor: MonitorId,
    pub ink: &'a Ink,
    pub wave: [f32; 4],
    pub pointer: Option<f32>,
    pub zoom: f32,
    pub lyric_room: f32,
    pub apps_cap: Option<usize>,
    pub pill_w: Option<f32>,
    pub preview_width: Option<f32>,
    pub below: bool,
    pub art: Option<&'a pilune_ui::Surface>,
}

static FALLBACK_THEME: Theme = Theme {
    accent: Color::rgb(0x8ab4ff),
    accent_light: Color::rgb(0xbbd4ff),
    top: Color::rgb(0x202020),
    deep: Color::rgb(0x101010),
    backdrop: None,
    strip: None,
    thumb: None,
    surface: pilune_core::color::Surface::WALLPAPER_DEFAULT,
};

impl<'a> Cx<'a> {
    pub fn new(app: &'a App, monitor: MonitorId, ink: &'a Ink) -> Self {
        Self { app, monitor, ink, wave: [1.0; 4], pointer: None, zoom: f32::INFINITY, lyric_room: LYRIC_W, apps_cap: None, pill_w: None, preview_width: None, below: app.config.bar_below(), art: None }
    }

    pub fn bar_gap(&self) -> f32 {
        if self.notch() { 0. } else { f32::from(self.app.bar_style(true)) }
    }

    pub fn notch(&self) -> bool {
        self.app.config.pill.shape == Shape::Notch
    }

    pub fn below(&self) -> bool {
        self.below
    }

    pub fn for_pill(&self) -> Self {
        Self { below: self.app.config.pill_below(), ..*self }
    }

    pub fn apart(&self) -> bool {
        self.app.config.pill_apart()
    }

    pub fn screen_w(&self) -> f32 {
        self.app.monitors.get(self.monitor).map_or(1920.0, |m| m.rect.w as f32 / m.scale)
    }

    pub fn screen_h(&self) -> f32 {
        self.app.monitors.get(self.monitor).map_or(1080.0, |m| m.rect.h as f32 / m.scale)
    }

    pub fn theme(&self) -> &Theme {
        self.app.themes.get(self.monitor).unwrap_or(&FALLBACK_THEME)
    }

    pub fn glass(&self) -> bool {
        self.app.glass()
    }
}

pub(crate) const fn key_const(name: &str) -> Key {
    let bytes = name.as_bytes();
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    let mut i = 0;
    while i < bytes.len() {
        h = (h ^ bytes[i] as u64).wrapping_mul(0x0000_0100_0000_01b3);
        i += 1;
    }
    Key(h)
}

pub fn single_line(s: &str) -> String {
    if !s.contains(['\n', '\r']) {
        return s.to_string();
    }
    s.split(['\r', '\n'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn ellipsis(s: impl AsRef<str>, size: f32, weight: u32) -> Node<Action> {
    text(single_line(s.as_ref()), size, weight)
}

pub fn small_button(label: impl Into<String>, action: Action) -> Node<Action> {
    let label = label.into();
    row([text(&label, 13.0, 600)])
        .h(Len::Px(28.0))
        .pad(11.0, 0.0, 11.0, 0.0)
        .bg(WHITE.alpha(0.12))
        .hover(WHITE.alpha(0.18))
        .radius(9.0)
        .center()
        .button(label, action)
}

pub fn icon_button(
    name: &'static str,
    icon_size: f32,
    label: impl Into<String>,
    action: Action,
) -> Node<Action> {
    row([icon(name, icon_size)])
        .size(28.0, 28.0)
        .bg(WHITE.alpha(0.12))
        .hover(WHITE.alpha(0.18))
        .radius(9.0)
        .center()
        .button(label, action)
}

pub fn tool_icon(tool: Tool) -> &'static str {
    match tool {
        Tool::Claude => "i-claude",
        Tool::Codex => "i-codex",
        Tool::Antigravity => "i-antigravity",
        Tool::Cursor => "i-cursor",
        Tool::OpenCode => "i-opencode",
        Tool::Other => "f-bot",
    }
}

pub fn tool_logo(tool: Tool, size: f32) -> Node<Action> {
    let n = icon(tool_icon(tool), size);
    if tool == Tool::Other { n.color(WHITE) } else { n }
}

pub fn tool_badge(tool: Tool, large: bool) -> Node<Action> {
    let (box_sz, rad, ic_sz) = if large { (38.0, 11.0, 25.0) } else { (27.0, 8.0, 19.0) };
    let (bg, inner) = match tool {
        Tool::Claude => (Color::rgb(0xd97757), icon("m-claude", ic_sz).color(WHITE)),
        Tool::Other => (WHITE.alpha(0.12), icon("f-bot", ic_sz).color(WHITE)),
        _ => (WHITE, icon(tool_icon(tool), ic_sz)),
    };
    row([inner]).size(box_sz, box_sz).bg(bg).radius(rad).center()
}

pub(crate) fn tray_image(t: &TrayIcon, max: f32) -> Node<Action> {
    let Some(p) = &t.icon else {
        return Node::new(Kind::Space).size(max, max);
    };
    let (w, h) = (p.0.w as f32, p.0.h as f32);
    let s = (max / w).min(max / h).min(1.0);
    pic(p, w * s, h * s)
}

pub fn wifi_icon(net: Net) -> &'static str {
    match net {
        Net::Wifi(4..) => "f-wifi-1",
        Net::Wifi(3) => "f-wifi-2",
        Net::Wifi(2) => "f-wifi-3",
        Net::Wifi(0..=1) => "f-wifi-4",
        Net::Ethernet => "f-globe",
        Net::Airplane => "f-airplane",
        Net::Offline => "f-wifi-off",
    }
}

pub fn speaker_icon(vol: Volume) -> &'static str {
    if vol.muted || vol.level == 0 {
        "f-speaker-mute"
    } else if vol.level < 40 {
        "f-speaker-1"
    } else {
        "f-speaker-2"
    }
}

pub(crate) fn digits(prefix: &str, s: &str, size: f32, weight: u32, color: Color) -> Node<Action> {
    let chars: Vec<char> = s.chars().collect();
    let len = chars.len();
    let nodes: Vec<Node<Action>> = chars
        .into_iter()
        .enumerate()
        .map(|(i, ch)| {
            let n = text(ch.to_string(), size, weight).color(color);
            if ch.is_ascii_digit() {
                n.key(Key::at(prefix, len - 1 - i), Motion::Roll)
            } else {
                n
            }
        })
        .collect();
    row(nodes).gap(0.0)
}

pub(super) fn month(m: u8) -> &'static str {
    ["", "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
        .get(usize::from(m)).copied().unwrap_or("")
}
