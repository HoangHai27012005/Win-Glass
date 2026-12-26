//! Alt+Tab.

use pilune_core::{t, tf};
use pilune_core::color::{MUTED, WHITE};
use pilune_core::data::{AppEntry, AppWindow, WindowId};
use pilune_core::msg::Action;
use pilune_core::switch::Switch;
use pilune_ui::node::{Align, Fill, Gesture, Key, Kind, Len, Motion, Node, Shape, col, icon, pic, row, shape, stack, text};

use super::{Cx, ellipsis};

const PAD: f32 = 16.0;
const GAP: f32 = 4.0;
/// Từ mép ô tới ảnh: viền 2 px và lề 7 px.
const INSET: f32 = 9.0;
const CAPTION_H: f32 = 33.75;
const RING: f32 = 2.5;
const RADIUS: f32 = 19.0;
const SHOWN_ROWS: usize = 3;
/// Lề trên dưới của khung và của màn hình, cùng dòng gợi ý.
const AROUND: f32 = 101.0;
/// Nhiều cửa sổ hơn thì dùng ô nhỏ.
const LARGE_MAX: usize = 12;
/// Đủ chỗ cho dòng gợi ý ở dưới.
const MIN_W: f32 = 520.0;

/// Hàng cửa sổ của `cx.app.switch`, bo 28. Rộng nhất là `max_w`: thừa thì xuống hàng, thừa hàng thì cuộn.
pub fn switch(cx: &Cx, max_w: f32) -> Node<Action> {
    let Some(s) = &cx.app.switch else {
        return col([]);
    };
    let count = s.windows.len() + usize::from(s.has_desktop());
    let (shot_w, shot_h) = if count > LARGE_MAX { (170.0, 104.0) } else { (244.0, 150.0) };
    let (cell_w, cell_h) = (shot_w + 2.0 * INSET, shot_h + 62.75);
    let room = max_w - 2.0 * PAD;
    let fit = (((room + GAP) / (cell_w + GAP)) as usize).max(1);
    let cols = fit.min(count.max(1));
    let grid_w = cols as f32 * (cell_w + GAP) - GAP;

    let body = if count == 0 {
        row([text(t!("Không có cửa sổ nào khớp", "No matching windows"), 14.0, 500).color(MUTED)]).center().h(Len::Px(120.0))
    } else {
        let mut cells: Vec<_> = s
            .windows
            .iter()
            .enumerate()
            .filter_map(|(i, id)| Some(cell(cx, find(cx, *id)?, i == s.picked, shot_w, shot_h)))
            .collect();
        if s.has_desktop() {
            let on = s.picked == 1;
            let desktop = col([
                row([icon("f-desktop", 58.0)]).center().size(shot_w, shot_h).bg(cx.theme().surface.shot).radius(12.0),
                row([text(t!("Màn hình nền", "Desktop"), 14.0, 600)]).center().h(Len::Px(CAPTION_H)),
            ])
            .gap(9.0)
            .size(cell_w, cell_h)
            .pad(INSET, INSET, INSET, 0.0)
            .opacity(if on { 1.0 } else { 0.5 })
            .key(Key::of("switch-desktop"), Motion::Slide)
            .button(t!("Màn hình nền", "Desktop"), Action::SwitchDesktop);
            cells.push(desktop);
        }
        let grid = col(cells.chunks(cols).map(|line| row(line.to_vec()).gap(GAP)).collect::<Vec<_>>())
            .gap(GAP)
            .align(Align::Start);
        // Viền chọn là một lớp riêng, trượt theo ô được chọn mà không phải vẽ lại ô nào.
        let ring = shape(Shape::Edge { width: RING, value: 1.0, color: WHITE }, Len::Px(cell_w), Len::Px(cell_h))
            .radius(RADIUS)
            .key(Key::of("switch-ring"), Motion::Slide);
        let at = |i: usize, size: f32| i as f32 * (size + GAP);
        let ring = row([ring]).pad(at(s.picked % cols, cell_w), at(s.picked / cols, cell_h), 0.0, 0.0);
        let mut grid = stack([grid, ring]).w(Len::Px(grid_w));
        // Màn hình thấp hay tỉ lệ hiển thị lớn thì không đủ chỗ cho ba hàng.
        let screen = cx.app.monitors.get(cx.monitor).map_or(1080.0, |m| m.rect.h as f32 / m.scale);
        let rows = (((screen - AROUND + GAP) / (cell_h + GAP)) as usize).clamp(1, SHOWN_ROWS);
        if count.div_ceil(cols) > rows {
            grid = grid
                .max_h(rows as f32 * (cell_h + GAP) - GAP)
                .key(Key::of("switch-scroll"), Motion::Slide)
                .scroll()
                .reveal(s.windows.get(s.picked).copied().map_or(Key::of("switch-desktop"), cell_key), s.picked as u32, false);
        }
        row([grid]).justify(Align::Center)
    };

    col([body, hint(s).pad(6.0, 12.0, 6.0, 0.0)])
        .w(Len::Px(grid_w.max(MIN_W.min(room)) + 2.0 * PAD))
        .pad(PAD, PAD, PAD, 14.0)
        .fill(Fill::Down(vec![(0.0, cx.theme().top), (190.0, cx.theme().surface.bottom)]))
        .radius(28.0)
}

fn find<'a>(cx: &Cx<'a>, id: WindowId) -> Option<(&'a AppEntry, &'a AppWindow)> {
    cx.app.apps.iter().find_map(|a| Some((a, a.windows.iter().find(|w| w.id == id)?)))
}

fn cell_key(id: WindowId) -> Key {
    Key::at("switch", id)
}

/// Hình đang chạy của một cửa sổ. Cửa sổ thu nhỏ hoặc không cho lấy ảnh thì hiện icon của app.
pub(super) fn shot(cx: &Cx, app: &AppEntry, window: &AppWindow, w: f32, h: f32, dim: f32) -> Node<Action> {
    let image = match &app.icon {
        Some(p) => pic(p, 58.0, 58.0),
        None => Node::new(Kind::Space).size(58.0, 58.0),
    };
    let back = Node::new(Kind::Space).size(w, h).bg(cx.theme().surface.shot).radius(12.0);
    let icon = row([image]).center().size(w, h);
    // Cửa sổ thu nhỏ thì Windows không còn hình để cho xem.
    let shot = if window.minimized {
        stack([back, icon])
    } else {
        let live = Node::new(Kind::Window(window.id)).size(w, h).radius(12.0).opacity(dim);
        stack([back, icon.key(Key::no_shot(window.id), Motion::Slide).opacity(dim), live])
    };
    shot.size(w, h)
}

fn cell(cx: &Cx, (app, window): (&AppEntry, &AppWindow), on: bool, w: f32, h: f32) -> Node<Action> {
    let image = |size: f32| match &app.icon {
        Some(p) => pic(p, size, size),
        None => Node::new(Kind::Space).size(size, size),
    };
    let shot = shot(cx, app, window, w, h, if on { 1.0 } else { 0.5 });
    let enter = Action::SwitchHover(Some(window.id));
    let leave = Action::SwitchHover(None);
    let shot = if cx.app.switch.as_ref().and_then(|s| s.hover) == Some(window.id) {
        let close = row([icon("f-dismiss", 14.0)])
            .size(28., 28.).center().radius(9.).bg(cx.theme().deep).hover(WHITE.alpha(0.15))
            .on(Gesture::Enter, enter.clone()).on(Gesture::Leave, leave.clone())
            .button(t!("Đóng cửa sổ", "Close window"), Action::WindowClose(window.id));
        stack([shot, row([close]).pad(w - 33., 5., 0., 0.)]).size(w, h)
    } else {
        shot
    };
    let name = if window.title.trim().is_empty() { &app.name } else { &window.title };
    let sub = if window.minimized { tf!("{}, thu nhỏ", "{}, minimized", app.name) } else { app.name.clone() };
    let caption = row([
        image(24.0),
        col([ellipsis(name, 14.0, 600), ellipsis(sub, 13.0, 500).color(MUTED)]).grow(),
    ])
    .h(Len::Px(CAPTION_H))
    .gap(10.0);
    col([
        if window.minimized && !on { shot.opacity(0.5) } else { shot },
        caption.pad(4.0, 0.0, 4.0, 0.0).opacity(if on { 1.0 } else { 0.72 }),
    ])
    .gap(9.0)
    .size(w + 2.0 * INSET, h + 62.75)
    .pad(INSET, INSET, INSET, 0.0)
    .radius(RADIUS)
    .key(cell_key(window.id), Motion::Slide)
    .on(Gesture::Enter, enter).on(Gesture::Leave, leave)
    .button(name.as_str(), Action::SwitchClick(window.id))
}

fn hint(s: &Switch) -> Node<Action> {
    let key = |name: &str| {
        row([text(name, 12.0, 600)]).h(Len::Px(23.0)).pad(8.0, 0.0, 8.0, 0.0).bg(WHITE.alpha(0.12)).radius(7.0)
    };
    let word = |s: &str| text(s, 14.0, 500);
    let filter = if s.filter.is_empty() {
        word(t!("Gõ để tìm cửa sổ", "Type to find a window")).grow()
    } else {
        ellipsis(&s.filter, 14.0, 600).color(WHITE).grow()
    };
    row([
        row([icon("f-search", 16.0)]).pad(0.0, 0.0, 4.0, 0.0),
        filter,
        key("Tab"),
        word(t!("tiếp", "next")),
        key("1–9"),
        word(t!("nhảy tới", "jump to")),
        key("Del"),
        word(t!("đóng", "close")),
    ])
    .h(Len::Px(35.0))
    .gap(7.0)
    .color(MUTED)
}
