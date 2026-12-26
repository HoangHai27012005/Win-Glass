//! Giao diện cửa sổ cài đặt Pilune, dựng bằng cây [`Node`] theo đúng phong cách cửa sổ Cài đặt.

use pilune_core::{t, tf};
use std::sync::Arc;

use pilune_core::color::{BLACK, Color, MUTED, TILE, WARN, WHITE};
use pilune_core::data::{Bitmap, Pic};
use pilune_ui::node::{
    Align, Fill, Key, Kind, Len, Motion, Node, Shape, TextStyle, col, icon, pic, row, shape, space,
    stack, text,
};
use pilune_ui::{Frame, RectF, Shadow};

/// Cỡ cửa sổ cài đặt (chưa nhân tỉ lệ hiển thị).
pub const SIZE: (f32, f32) = (420.0, 460.0);

const PAD: f32 = 28.0;
const W: f32 = SIZE.0 - PAD * 2.0;
const TOP_BG: Color = Color::rgb(0x202020);
const BOT_BG: Color = Color::rgb(0x0a0a0a);
const ACCENT: Color = Color::rgb(0x8ab4ff);
const GOOD: Color = Color::rgb(0x63d69c);
const CHIP: Color = WHITE.alpha(0.12);
const CHIP_HOVER: Color = WHITE.alpha(0.18);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    ToggleAutostart,
    Start,
    Close,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Ready,
    Installing,
    Done,
    Error(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub phase: Phase,
    pub updating: bool,
    pub autostart: bool,
    pub install_dir: String,
    pub version: String,
}

type N = Node<Action>;

/// Vẽ logo Pilune khớp với `docs/mockup/assets/pilune.svg` thành ảnh BGRA nhân sẵn alpha 144×144 px.
pub fn logo() -> Pic {
    const N_PX: u32 = 144;
    const SUB: u32 = 4;
    const INV_SAMPLES: f32 = 1.0 / ((SUB * SUB) as f32);

    fn inside_rrect(x: f32, y: f32, x0: f32, y0: f32, w: f32, h: f32, r: f32) -> bool {
        let cx = x.clamp(x0 + r, x0 + w - r);
        let cy = y.clamp(y0 + r, y0 + h - r);
        let dx = x - cx;
        let dy = y - cy;
        dx * dx + dy * dy <= r * r
    }

    fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
        ]
    }

    let bg0 = [0x3a as f32, 0x4a as f32, 0x6b as f32];
    let bg1 = [0x14 as f32, 0x1a as f32, 0x2a as f32];
    let bg2 = [0x05 as f32, 0x07 as f32, 0x0d as f32];
    let fg0 = [0xff as f32, 0xfa as f32, 0xf0 as f32];
    let fg1 = [0xf3 as f32, 0xd9 as f32, 0xa8 as f32];

    let mut px = vec![0u8; (N_PX * N_PX * 4) as usize];
    for py in 0..N_PX {
        for px_i in 0..N_PX {
            let mut acc = [0.0f32; 4]; // R, G, B (premul), A
            for sy in 0..SUB {
                let fy = (py as f32 + (sy as f32 + 0.5) / SUB as f32) * (256.0 / N_PX as f32);
                let t = (fy / 256.0).clamp(0.0, 1.0);
                let bg = if t <= 0.55 {
                    lerp_rgb(bg0, bg1, t / 0.55)
                } else {
                    lerp_rgb(bg1, bg2, (t - 0.55) / 0.45)
                };
                let fg = lerp_rgb(fg0, fg1, t);
                for sx in 0..SUB {
                    let fx = (px_i as f32 + (sx as f32 + 0.5) / SUB as f32) * (256.0 / N_PX as f32);
                    if !inside_rrect(fx, fy, 0.0, 0.0, 256.0, 256.0, 58.0) {
                        continue;
                    }
                    let in_pill = inside_rrect(fx, fy, 26.0, 70.0, 204.0, 116.0, 58.0);
                    let cut = (fx - 170.0).powi(2) + (fy - 128.0).powi(2) <= 43.0 * 43.0;
                    let moon = (fx - 188.0).powi(2) + (fy - 117.0).powi(2) <= 37.0 * 37.0;
                    let c = if (in_pill && !cut) || moon { fg } else { bg };
                    acc[0] += c[0];
                    acc[1] += c[1];
                    acc[2] += c[2];
                    acc[3] += 1.0;
                }
            }
            let a = (acc[3] * INV_SAMPLES * 255.0).round().clamp(0.0, 255.0) as u8;
            let idx = ((py * N_PX + px_i) * 4) as usize;
            // Direct2D dùng BGRA nhân sẵn alpha.
            px[idx] = (acc[2] * INV_SAMPLES).round().clamp(0.0, 255.0) as u8;
            px[idx + 1] = (acc[1] * INV_SAMPLES).round().clamp(0.0, 255.0) as u8;
            px[idx + 2] = (acc[0] * INV_SAMPLES).round().clamp(0.0, 255.0) as u8;
            px[idx + 3] = a;
        }
    }
    Pic(Arc::new(Bitmap { w: N_PX, h: N_PX, px }))
}

fn switch(on: bool) -> N {
    let track = Node::new(Kind::Space)
        .size(42.0, 25.0)
        .bg(if on { ACCENT } else { WHITE.alpha(0.2) })
        .radius(13.0)
        .key(Key::of("setup-switch-track"), Motion::Stretch);
    let knob = Node::new(Kind::Space)
        .size(21.0, 21.0)
        .bg(WHITE)
        .radius(10.5)
        .key(Key::of("setup-switch-knob"), Motion::Stretch);
    stack([track, row([knob]).pad(if on { 19.0 } else { 2.0 }, 2.0, 0.0, 0.0)]).size(42.0, 25.0)
}

fn multiline(s: impl Into<String>, size: f32, weight: u32, lines: u32, color: Color, width: f32) -> N {
    let style = TextStyle { lines, line: 1.38, ..TextStyle::new(size, weight) };
    Node::new(Kind::Text(s.into(), style)).color(color).w(Len::Px(width))
}

/// Cây giao diện đầy đủ của cửa sổ bộ cài.
pub fn view(model: &Model, logo: &Pic) -> N {
    let close_btn: N = if matches!(model.phase, Phase::Installing) {
        Node::new(Kind::Space).size(28.0, 28.0)
    } else {
        row([icon("f-dismiss", 13.0)])
            .size(28.0, 28.0)
            .center()
            .radius(14.0)
            .bg(CHIP)
            .hover(CHIP_HOVER)
            .button(t!("Đóng", "Close"), Action::Close)
    };
    let top_bar = row([space(), close_btn])
        .w(Len::Px(SIZE.0))
        .h(Len::Px(46.0))
        .pad(14.0, 0.0, 14.0, 0.0);

    let hero = col([
        row([pic(logo, 72.0, 72.0)]).center().w(Len::Px(W)),
        Node::new(Kind::Space).size(1.0, 14.0),
        row([text("Pilune", 24.0, 600)]).center().w(Len::Px(W)),
        Node::new(Kind::Space).size(1.0, 6.0),
        row([text(t!("Thanh thay taskbar gọn nhẹ cho Windows 11", "A compact taskbar for Windows 11"), 14.0, 500).color(MUTED)])
            .center()
            .w(Len::Px(W)),
        Node::new(Kind::Space).size(1.0, 4.0),
        row([text(tf!("Phiên bản {}", "Version {}", model.version), 12.0, 500).color(WHITE.alpha(0.38))])
            .center()
            .w(Len::Px(W)),
    ])
    .w(Len::Px(W));

    let middle = match &model.phase {
        Phase::Ready => {
            let toggle = row([switch(model.autostart)])
                .center()
                .size(46.0, 30.0)
                .button(t!("Chạy cùng Windows", "Start with Windows"), Action::ToggleAutostart);
            row([text(t!("Chạy cùng Windows", "Start with Windows"), 14.0, 600).grow(), toggle])
                .gap(12.0)
                .pad(16.0, 0.0, 14.0, 0.0)
                .h(Len::Px(54.0))
                .w(Len::Px(W))
                .bg(TILE)
                .radius(15.0)
        }
        Phase::Installing => {
            let heading = if model.updating { t!("Đang cập nhật Pilune…", "Updating Pilune…") } else { t!("Đang cài đặt Pilune…", "Installing Pilune…") };
            let bar = shape(
                Shape::Bar { value: 0.62, color: ACCENT, track: WHITE.alpha(0.12) },
                Len::Px(W - 32.0),
                Len::Px(5.0),
            );
            col([
                text(heading, 14.0, 600),
                Node::new(Kind::Space).size(1.0, 4.0),
                text(t!("Dừng bản cũ và chép file vào máy", "Stopping Pilune and copying files"), 13.0, 500).color(MUTED),
                Node::new(Kind::Space).size(1.0, 12.0),
                bar,
            ])
            .pad(16.0, 14.0, 16.0, 14.0)
            .w(Len::Px(W))
            .bg(TILE)
            .radius(15.0)
        }
        Phase::Done => row([
            icon("f-checkmark-circle", 24.0).color(GOOD),
            col([
                text(t!("Đã cài xong", "Installed"), 14.0, 600),
                text(t!("Đang mở Pilune…", "Opening Pilune…"), 13.0, 500).color(MUTED),
            ])
            .gap(2.0)
            .grow(),
        ])
        .gap(12.0)
        .pad(16.0, 14.0, 16.0, 14.0)
        .w(Len::Px(W))
        .bg(TILE)
        .radius(15.0),
        Phase::Error(err) => row([
            icon("f-error-circle", 22.0).color(WARN),
            col([
                text(t!("Cài đặt không thành công", "Installation failed"), 14.0, 600),
                multiline(err.clone(), 13.0, 500, 3, MUTED, W - 66.0),
            ])
            .gap(3.0)
            .grow(),
        ])
        .align(Align::Start)
        .gap(12.0)
        .pad(16.0, 13.0, 16.0, 13.0)
        .w(Len::Px(W))
        .bg(TILE)
        .radius(15.0),
    };

    let primary = match &model.phase {
        Phase::Ready => {
            let label = if model.updating { t!("Cập nhật", "Update") } else { t!("Cài đặt", "Install") };
            row([text(label, 15.0, 600).color(BLACK)])
                .size(W, 44.0)
                .center()
                .bg(ACCENT)
                .hover(WHITE.alpha(0.15))
                .radius(12.0)
                .button(label, Action::Start)
        }
        Phase::Installing => row([text(t!("Đang cài", "Installing"), 15.0, 600).color(MUTED)])
            .size(W, 44.0)
            .center()
            .bg(WHITE.alpha(0.1))
            .radius(12.0),
        Phase::Done => row([text(t!("Xong", "Done"), 15.0, 600).color(BLACK)])
            .size(W, 44.0)
            .center()
            .bg(ACCENT)
            .hover(WHITE.alpha(0.15))
            .radius(12.0)
            .button(t!("Xong", "Done"), Action::Close),
        Phase::Error(_) => row([text(t!("Thử lại", "Retry"), 15.0, 600).color(BLACK)])
            .size(W, 44.0)
            .center()
            .bg(ACCENT)
            .hover(WHITE.alpha(0.15))
            .radius(12.0)
            .button(t!("Thử lại", "Retry"), Action::Start),
    };

    let where_line = multiline(
        tf!("Cài vào {}", "Install to {}", model.install_dir),
        12.0,
        500,
        2,
        WHITE.alpha(0.45),
        W,
    );

    let body = col([
        hero,
        Node::new(Kind::Space).size(1.0, 22.0),
        middle,
        space(),
        primary,
        Node::new(Kind::Space).size(1.0, 12.0),
        where_line,
    ])
    .pad(PAD, 4.0, PAD, 22.0)
    .w(Len::Px(SIZE.0))
    .h(Len::Px(SIZE.1 - 46.0));

    col([top_bar, body])
        .size(SIZE.0, SIZE.1)
        .fill(Fill::Down(vec![(0.0, TOP_BG), (300.0, BOT_BG)]))
}

/// Khung duy nhất cho cửa sổ `Win::window`.
#[allow(dead_code)]
pub fn frame(model: &Model, logo: &Pic) -> Frame<Action> {
    let mut content = view(model, logo);
    let fill = content.fill.take().unwrap_or(Fill::Color(BLACK));
    Frame {
        id: Key::of("setup"),
        rect: RectF { x: 0.0, y: 0.0, w: SIZE.0, h: SIZE.1 },
        radius: [0.0; 4],
        fill,
        shadow: Shadow::None,
        opacity: 1.0,
        from: None,
        into: None,
        content,
        enter: None,
        leave: None,
    }
}
