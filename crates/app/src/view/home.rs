use pilune_core::color::{BAD, BLACK, Color, MUTED, TILE, WHITE, mix_color};
use pilune_core::data::WallTab;
use pilune_core::home::{
    Do, FolderStyle, HOME_SORT_GROUP, HomeItem, HomeMenuTarget, HomeWidgetKind, PageDropTarget,
    TransitionEffect, encode_grid_cell, encode_page_drop, grid_dims, item_sort_id,
    layout_page_items, page_reserves_hero,
};
use pilune_core::msg::{Action, Card, Place, Sorted};
use pilune_core::{t, tf};
use pilune_ui::node::{
    Align, Fill, Gesture, Key, Kind, Len, Node, Shape as UiShape, col, icon, pic, row, shape,
    space, stack, text,
};
use pilune_ui::{Frame, RectF, Shadow};

use crate::frames;

use super::home_widgets::{self, ink_on};
use super::{Cx, ellipsis};

const CLEAR: Fill = Fill::Color(BLACK.alpha(0.0));
const DOCK_H: f32 = 68.0;
const DOCK_BOTTOM_MARGIN: f32 = 14.0;
const SEARCH_W: f32 = 210.0;
const SEARCH_H: f32 = 38.0;
const DOTS_H: f32 = 34.0;
const EDIT_TOOLBAR_H: f32 = 86.0;
const FALLBACK_COLORS: [u32; 7] = [0x3B82F6, 0x8B5CF6, 0x10B981, 0xF59E0B, 0xEF4444, 0x06B6D4, 0xEC4899];

#[derive(Clone, Copy, Debug)]
struct GridSpec {
    cols: usize,
    rows: usize,
    cell_w: f32,
    cell_h: f32,
    gap: f32,
    pad_x: f32,
    pad_top: f32,
    show_dock: bool,
    dock_y: f32,
    dots_y: f32,
    search_y: f32,
    safe_top: f32,
    safe_bottom: f32,
}

impl GridSpec {
    fn compute(cx: &Cx, screen_w: f32, screen_h: f32, editing: bool) -> Self {
        let bar_h = frames::bar_strip(&cx.app.config).abs();
        let below = cx.below();
        let (mut safe_top, mut safe_bottom) = if below { (0.0, bar_h) } else { (bar_h, 0.0) };
        if cx.apart() && cx.app.config.pill.reserve_space {
            let pill_h = cx.app.config.bar_height_reserved();
            if cx.app.config.pill_below() {
                safe_bottom += pill_h;
            } else {
                safe_top += pill_h;
            }
        }
        let show_dock = !below;
        let show_search = cx.app.config.home.show_search;

        let dock_y = screen_h - safe_bottom - DOCK_BOTTOM_MARGIN - DOCK_H;
        let bottom_anchor = if show_dock {
            dock_y - 10.0
        } else {
            screen_h - safe_bottom - 12.0
        };
        let dots_y = bottom_anchor - DOTS_H;
        let search_y = dots_y - if show_search { SEARCH_H + 8.0 } else { 0.0 };

        let top_chrome = if editing { 70.0 } else { 12.0 };
        let bottom_chrome = if editing {
            166.0
        } else if show_dock && show_search {
            172.0
        } else if show_dock {
            128.0
        } else if show_search {
            92.0
        } else {
            48.0
        };

        let (cols, rows) = grid_dims(screen_w);
        let (base_cw, base_ch, base_gap) = match (cols, rows) {
            (10, 5) => (112.0_f32, 98.0_f32, 12.0_f32),
            (12, 6) => (132.0_f32, 122.0_f32, 16.0_f32),
            _ => (148.0_f32, 152.0_f32, 18.0_f32),
        };

        let avail_w = (screen_w - 48.0).max(400.0);
        let avail_h = (screen_h - safe_top - safe_bottom - top_chrome - bottom_chrome - 8.0).max(260.0);
        let max_cw = (avail_w - base_gap * (cols as f32 - 1.0)) / cols as f32;
        let max_ch = (avail_h - base_gap * (rows as f32 - 1.0)) / rows as f32;

        let cell_w = base_cw.min(max_cw).max(64.0);
        let cell_h = base_ch.min(max_ch).max(60.0);
        let grid_w = cols as f32 * cell_w + (cols - 1) as f32 * base_gap;
        let grid_h = rows as f32 * cell_h + (rows - 1) as f32 * base_gap;

        let pad_x = ((screen_w - grid_w) * 0.5).max(16.0);
        let pad_top = safe_top + top_chrome + ((avail_h - grid_h) * 0.35).max(0.0);

        Self {
            cols,
            rows,
            cell_w,
            cell_h,
            gap: base_gap,
            pad_x,
            pad_top,
            show_dock,
            dock_y,
            dots_y,
            search_y,
            safe_top,
            safe_bottom,
        }
    }

    fn slot_rect(&self, c: usize, r: usize, span_c: usize, span_r: usize) -> RectF {
        RectF {
            x: self.pad_x + c as f32 * (self.cell_w + self.gap),
            y: self.pad_top + r as f32 * (self.cell_h + self.gap),
            w: span_c as f32 * self.cell_w + span_c.saturating_sub(1) as f32 * self.gap,
            h: span_r as f32 * self.cell_h + span_r.saturating_sub(1) as f32 * self.gap,
        }
    }
}

fn make_frame(id: Key, rect: RectF, radius: [f32; 4], fill: Fill, shadow: Shadow, content: Node<Action>) -> Frame<Action> {
    Frame {
        id,
        rect,
        radius,
        fill,
        shadow,
        opacity: 1.0,
        from: None,
        into: None,
        content,
        enter: None,
        leave: None,
    }
}

fn fallback_color(id: &str) -> Color {
    let h = id.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |acc, b| (acc ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3));
    Color::rgb(FALLBACK_COLORS[(h as usize) % FALLBACK_COLORS.len()])
}

fn app_initial(name: &str) -> String {
    name.trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_else(|| "?".into())
}

pub(crate) fn glass_app_tile(cx: &Cx, id: &str, size: f32) -> Node<Action> {
    let name = cx.app.app_display_name(id);
    glass_app_tile_named(cx, id, &name, size)
}

pub(crate) fn glass_app_tile_named(cx: &Cx, id: &str, name: &str, size: f32) -> Node<Action> {
    let outer_r = (size * 0.285).round().clamp(8.0, 18.0);
    if size < 30.0 {
        let mini_r = (size * 0.25).clamp(3.0, 8.0);
        if let Some(p) = cx.app.app_icon(id) {
            return pic(p, size, size).radius(mini_r);
        }
        let bg = fallback_color(id).alpha(0.92);
        let font_sz = (size * 0.44).clamp(7.0, 14.0);
        return row([text(app_initial(name), font_sz, 700).color(ink_on(bg))])
            .size(size, size)
            .bg(bg)
            .radius(mini_r)
            .center();
    }

    let inner_sz = (size * 0.74).round();
    let inner_r = (inner_sz * 0.24).round();
    let inner = if let Some(p) = cx.app.app_icon(id) {
        pic(p, inner_sz, inner_sz)
    } else {
        let bg = fallback_color(id).alpha(0.92);
        let font_sz = (inner_sz * 0.44).clamp(10.0, 24.0);
        row([text(app_initial(name), font_sz, 700).color(ink_on(bg))])
            .size(inner_sz, inner_sz)
            .bg(bg)
            .radius(inner_r)
            .center()
    };

    let t = cx.theme();
    let bezel_fill = Fill::Fade(vec![
        (0.0, mix_color(t.top, WHITE, 0.18).alpha(0.58)),
        (0.42, t.top.alpha(0.46)),
        (1.0, t.deep.alpha(0.68)),
    ]);
    let rim = shape(
        UiShape::Edge {
            width: 1.0,
            value: 1.0,
            color: WHITE.alpha(0.28),
        },
        Len::Px(size),
        Len::Px(size),
    )
    .radius(outer_r);

    stack([
        Node::new(Kind::Space).size(size, size).fill(bezel_fill).radius(outer_r),
        row([inner]).size(size, size).center(),
        rim,
    ])
    .size(size, size)
}

fn label_pill(label: &str, max_w: f32) -> Node<Action> {
    row([ellipsis(label, 12.0, 500).color(WHITE).max_w((max_w - 12.0).max(24.0))])
        .pad(6.0, 2.0, 6.0, 2.0)
        .bg(BLACK.alpha(0.60))
        .radius(8.0)
        .center()
}

fn home_item_sort(id: u64, step: Sorted) -> Action {
    Action::Home(Do::DragItem(id, step))
}

fn attach_home_drag(mut f: Frame<Action>, item_id: &str) -> Frame<Action> {
    f.content = f
        .content
        .sort_in(HOME_SORT_GROUP, item_sort_id(item_id), Some(home_item_sort))
        .sort_source()
        .sort_away(4000.0);
    f
}

fn edit_grid_node(
    cx: &Cx,
    g: &GridSpec,
    screen_w: f32,
    page_idx: usize,
    page_count: usize,
    reserve_hero: bool,
) -> Node<Action> {
    let drag = cx.app.home.drag.as_ref();
    let is_dragging = drag.is_some();
    let target_page = drag.and_then(|d| d.target_page);
    let drag_preview = drag.and_then(|d| {
        let (tc, tr) = d.target?;
        let sc = usize::from(d.span.0).clamp(1, g.cols);
        let sr = usize::from(d.span.1).clamp(1, g.rows);
        Some((usize::from(tc), usize::from(tr), sc, sr))
    });
    let accent = cx.theme().accent;
    let accent_light = cx.theme().accent_light;
    let hero_c = 4.min(g.cols);
    let hero_r = 2.min(g.rows);

    let grid_w = g.cols as f32 * g.cell_w + (g.cols - 1) as f32 * g.gap;
    let left_edge_w = (g.pad_x - 6.0).clamp(10.0, 56.0).min(g.pad_x);
    let left_gap = (g.pad_x - left_edge_w).max(0.0);
    let right_space = (screen_w - g.pad_x - grid_w).max(0.0);
    let right_edge_w = (right_space - 6.0).clamp(0.0, 56.0).min(right_space);
    let right_gap = (right_space - right_edge_w).max(0.0);

    let edge_cell = |w: f32, target: PageDropTarget, active: bool, show_icon: bool, ic: &'static str| -> Node<Action> {
        if !active || w < 10.0 {
            return space().size(w, g.cell_h);
        }
        let is_target = target_page == Some(target);
        let mut layers = Vec::new();
        if is_dragging {
            let (fill_c, rim_c, rim_w) = if is_target {
                (accent.alpha(0.38), accent_light.alpha(0.95), 2.0)
            } else {
                (WHITE.alpha(0.07), WHITE.alpha(0.20), 1.0)
            };
            layers.push(space().size(w, g.cell_h).bg(fill_c).radius(14.0));
            layers.push(
                shape(
                    UiShape::Edge { width: rim_w, value: 1.0, color: rim_c },
                    Len::Px(w),
                    Len::Px(g.cell_h),
                )
                .radius(14.0),
            );
            if show_icon && w >= 24.0 {
                layers.push(
                    row([icon(ic, 18.0).color(if is_target { WHITE } else { WHITE.alpha(0.86) })])
                        .size(w, g.cell_h)
                        .center(),
                );
            }
        }
        stack(layers)
            .size(w, g.cell_h)
            .sort_in(HOME_SORT_GROUP, encode_page_drop(target), None)
    };

    let mut grid_rows = Vec::with_capacity(g.rows);
    for r in 0..g.rows {
        let mut cells = Vec::with_capacity(g.cols);
        for c in 0..g.cols {
            let in_hero = reserve_hero && c < hero_c && r < hero_r;
            let in_preview = drag_preview
                .is_some_and(|(tc, tr, sc, sr)| c >= tc && c < tc + sc && r >= tr && r < tr + sr);
            let cell = if in_hero {
                space().size(g.cell_w, g.cell_h)
            } else {
                let (fill_c, rim_c, rim_w) = if in_preview {
                    (accent.alpha(0.30), accent_light.alpha(0.95), 2.0)
                } else {
                    (WHITE.alpha(0.05), WHITE.alpha(0.11), 1.0)
                };
                stack([
                    space().size(g.cell_w, g.cell_h).bg(fill_c).radius(16.0),
                    shape(
                        UiShape::Edge { width: rim_w, value: 1.0, color: rim_c },
                        Len::Px(g.cell_w),
                        Len::Px(g.cell_h),
                    )
                    .radius(16.0),
                ])
                .size(g.cell_w, g.cell_h)
                .sort_in(HOME_SORT_GROUP, encode_grid_cell(c, r, g.cols, g.rows), None)
            };
            cells.push(cell);
        }
        let show_ic = r == g.rows / 2;
        let left_edge = edge_cell(left_edge_w, PageDropTarget::Prev, page_idx > 0, show_ic, "f-chevron-left");
        let right_ic = if page_idx + 1 >= page_count { "f-add" } else { "f-chevron-right" };
        let right_edge = edge_cell(right_edge_w, PageDropTarget::Next, true, show_ic, right_ic);
        grid_rows.push(
            row([
                left_edge,
                space().size(left_gap, g.cell_h),
                row(cells).gap(g.gap),
                space().size(right_gap, g.cell_h),
                right_edge,
            ])
            .gap(0.0),
        );
    }
    col(grid_rows).gap(g.gap).pad(0.0, g.pad_top, 0.0, 0.0)
}

fn transition_from(effect: TransitionEffect, dir: i8, rect: RectF) -> RectF {
    match effect {
        TransitionEffect::Slide => RectF {
            x: rect.x + if dir > 0 { 96.0 } else { -96.0 },
            ..rect
        },
        TransitionEffect::Zoom => RectF {
            x: rect.x + rect.w * 0.08,
            y: rect.y + rect.h * 0.08,
            w: rect.w * 0.84,
            h: rect.h * 0.84,
        },
        TransitionEffect::Fade => RectF { y: rect.y + 8.0, ..rect },
    }
}

fn wheel_page(delta: i32) -> Action {
    Action::Home(Do::PageStep(if delta < 0 { 1 } else { -1 }))
}

fn widget_radius(kind: HomeWidgetKind) -> f32 {
    if kind.is_quick_toggle() {
        20.0
    } else if kind.span() == (2, 1) {
        22.0
    } else {
        26.0
    }
}

fn base_glass_fill(cx: &Cx) -> Fill {
    frames::glass_fill(cx, Fill::Color(cx.theme().deep.alpha(0.72)))
}

fn edit_overlay_controls(
    cx: &Cx,
    item: &HomeItem,
    w: f32,
    h: f32,
) -> Vec<Node<Action>> {
    let locked = cx.app.config.home.lock_layout;
    let item_id = item.item_id().to_string();
    let mut overlays = Vec::new();

    let remove_btn = row([
        row([icon("f-subtract", 12.0).color(ink_on(BAD))])
            .size(22.0, 22.0)
            .bg(if locked { BAD.alpha(0.45) } else { BAD })
            .radius(11.0)
            .center(),
    ])
    .size(28.0, 28.0)
    .center()
    .opacity(if locked { 0.55 } else { 1.0 })
    .button(t!("Gỡ mục", "Remove item"), Action::Home(Do::RemoveItem(item_id.clone())));

    overlays.push(
        row([remove_btn])
            .size(w, h)
            .pad(2.0, 2.0, 2.0, 2.0)
            .justify(Align::Start)
            .align(Align::Start),
    );

    if item.is_app() {
        let selected = cx.app.home.selected.iter().any(|x| x == &item_id);
        let accent = cx.theme().accent;
        let check_inner = if selected {
            row([icon("f-checkmark", 12.0).color(ink_on(accent))])
                .size(22.0, 22.0)
                .bg(accent)
                .radius(11.0)
                .center()
        } else {
            stack([
                row([])
                    .size(22.0, 22.0)
                    .bg(BLACK.alpha(0.50))
                    .radius(11.0),
                shape(
                    UiShape::Edge { width: 1.5, value: 1.0, color: WHITE.alpha(0.55) },
                    Len::Px(22.0),
                    Len::Px(22.0),
                )
                .radius(11.0),
            ])
            .size(22.0, 22.0)
        };
        let check_btn = row([check_inner])
            .size(28.0, 28.0)
            .center()
            .button(
                if selected { t!("Bỏ chọn ứng dụng", "Deselect app") } else { t!("Chọn ứng dụng", "Select app") },
                Action::Home(Do::ToggleSelect(item_id.clone())),
            );
        overlays.push(
            row([check_btn])
                .size(w, h)
                .pad(2.0, 2.0, 2.0, 2.0)
                .justify(Align::End)
                .align(Align::Start),
        );
    }

    if let HomeItem::Folder { id, style, .. } = item {
        let next_tag = match style {
            FolderStyle::Large => "2×2",
            FolderStyle::Compact => "1×1",
        };
        let pill = row([
            icon("f-scale-fill", 12.0).color(WHITE),
            text(next_tag, 11.5, 600).color(WHITE),
        ])
        .w(Len::Px(68.0))
        .h(Len::Px(28.0))
        .gap(5.0)
        .bg(BLACK.alpha(0.68))
        .hover(BLACK.alpha(0.82))
        .radius(14.0)
        .center()
        .button(t!("Đổi cỡ thư mục", "Resize folder"), Action::Home(Do::ToggleFolderStyle(id.clone())));

        overlays.push(
            row([pill])
                .size(w, h)
                .pad(4.0, 4.0, 4.0, 8.0)
                .justify(Align::Center)
                .align(Align::End),
        );
    }

    overlays
}

fn app_node(cx: &Cx, id: &str, w: f32, h: f32, hide_labels: bool) -> Node<Action> {
    let name = cx.app.app_display_name(id);
    let icon_sz = 56.0_f32.min(w - 8.0).min(h - if hide_labels { 8.0 } else { 28.0 }).max(32.0);
    let mut kids = vec![glass_app_tile_named(cx, id, &name, icon_sz)];
    if !hide_labels {
        kids.push(label_pill(&name, w));
    }
    col(kids)
        .size(w, h)
        .gap(6.0)
        .center()
        .button(name, Action::AppOpen(id.to_string()))
        .on(Gesture::Right, Action::Home(Do::OpenContextMenu(HomeMenuTarget::App(id.to_string()))))
}

fn compact_folder_node(cx: &Cx, fid: &str, name: &str, apps: &[String], w: f32, h: f32, hide_labels: bool) -> Node<Action> {
    let box_sz = 56.0_f32.min(w - 8.0).min(h - if hide_labels { 8.0 } else { 28.0 }).max(40.0);
    let mini_sz = 12.0_f32;
    let mini_gap = 3.0_f32;
    let mut rows_3x3 = Vec::new();
    for r in 0..3 {
        let mut cells = Vec::new();
        for c in 0..3 {
            let idx = r * 3 + c;
            if let Some(app_id) = apps.get(idx) {
                cells.push(glass_app_tile(cx, app_id, mini_sz));
            } else {
                cells.push(Node::new(Kind::Space).size(mini_sz, mini_sz));
            }
        }
        rows_3x3.push(row(cells).gap(mini_gap));
    }
    let card = col(rows_3x3)
        .size(box_sz, box_sz)
        .bg(WHITE.alpha(0.14))
        .hover(WHITE.alpha(0.22))
        .radius(16.0)
        .gap(mini_gap)
        .center();

    let mut kids = vec![card];
    if !hide_labels {
        kids.push(label_pill(name, w));
    }
    col(kids)
        .size(w, h)
        .gap(6.0)
        .center()
        .button(tf!("Mở thư mục {name}", "Open folder {name}"), Action::Home(Do::OpenFolder(fid.to_string())))
        .on(Gesture::Right, Action::Home(Do::OpenContextMenu(HomeMenuTarget::Folder(fid.to_string()))))
}

fn large_folder_frames(
    cx: &Cx,
    fid: &str,
    name: &str,
    apps: &[String],
    rect: RectF,
    item: &HomeItem,
) -> Vec<Frame<Action>> {
    let hide_labels = cx.app.config.home.hide_labels;
    let editing = cx.app.home.editing;
    let label_h = if hide_labels { 0.0 } else { 28.0 };
    let body_h = (rect.h - label_h).max(80.0);
    let pad_b = if editing { 34.0 } else { 12.0 };
    let many = apps.len() > 4;
    let cols_n = if many { 3 } else { 2 };
    let icon_sz = if many {
        ((rect.w - 48.0) / 3.0).min((body_h - 12.0 - pad_b - 12.0) / 2.0).clamp(32.0, 44.0)
    } else {
        40.0_f32.min((rect.w - 42.0) / 2.0).min((body_h - 12.0 - pad_b - 12.0) / 2.0).max(32.0)
    };
    let rad = (icon_sz * 0.285).round().clamp(8.0, 12.0);

    let direct_count = if many { 5.min(apps.len()) } else { apps.len().min(4) };
    let mut slots: Vec<Node<Action>> = Vec::with_capacity(if many { 6 } else { 4 });

    for app_id in apps.iter().take(direct_count) {
        let aname = cx.app.app_display_name(app_id);
        let btn = row([glass_app_tile_named(cx, app_id, &aname, icon_sz)])
            .size(icon_sz.max(28.0), icon_sz.max(28.0))
            .center()
            .button(aname, Action::AppOpen(app_id.clone()))
            .on(Gesture::Right, Action::Home(Do::OpenContextMenu(HomeMenuTarget::App(app_id.clone()))));
        slots.push(btn);
    }

    if many {
        let extra = apps.len().saturating_sub(5);
        let expand = row([text(format!("+{extra}"), 13.0, 700).color(WHITE)])
            .size(icon_sz.max(28.0), icon_sz.max(28.0))
            .bg(TILE)
            .hover(WHITE.alpha(0.18))
            .radius(rad)
            .center()
            .button(tf!("Mở thư mục {name}", "Open folder {name}"), Action::Home(Do::OpenFolder(fid.to_string())));
        slots.push(expand);
    } else {
        while slots.len() < 4 {
            slots.push(Node::new(Kind::Space).size(icon_sz, icon_sz));
        }
    }

    let mut grid_rows = Vec::new();
    for chunk in slots.chunks(cols_n) {
        grid_rows.push(row(chunk.to_vec()).gap(12.0).justify(Align::Center));
    }

    let bg_base = col(grid_rows)
        .size(rect.w, body_h)
        .pad(14.0, 12.0, 14.0, pad_b)
        .gap(12.0)
        .center();
    let draggable = editing && !cx.app.config.home.lock_layout;
    let bg_click = if draggable {
        bg_base
            .inert()
            .on(Gesture::Right, Action::Home(Do::OpenContextMenu(HomeMenuTarget::Folder(fid.to_string()))))
    } else {
        bg_base
            .button(tf!("Mở thư mục {name}", "Open folder {name}"), Action::Home(Do::OpenFolder(fid.to_string())))
            .on(Gesture::Right, Action::Home(Do::OpenContextMenu(HomeMenuTarget::Folder(fid.to_string()))))
    };

    let mut layers = vec![bg_click];
    if editing {
        layers.extend(edit_overlay_controls(cx, item, rect.w, body_h));
    }
    let body_rect = RectF { h: body_h, ..rect };
    let body = stack(layers).size(rect.w, body_h);
    let mut body_frame = frames::decorate(
        cx,
        make_frame(
            Key::at("home-folder", fid),
            body_rect,
            [26.0; 4],
            base_glass_fill(cx),
            Shadow::Small,
            body,
        ),
        true,
    );
    if draggable {
        body_frame = attach_home_drag(body_frame, fid);
    }

    if hide_labels {
        return vec![body_frame];
    }

    let label_rect = RectF {
        x: rect.x,
        y: rect.y + body_h,
        w: rect.w,
        h: label_h,
    };
    let title_base = row([label_pill(name, rect.w)]).size(rect.w, label_h).center();
    let title_btn = if draggable {
        title_base
            .inert()
            .on(Gesture::Right, Action::Home(Do::OpenContextMenu(HomeMenuTarget::Folder(fid.to_string()))))
    } else {
        title_base
            .button(tf!("Mở thư mục {name}", "Open folder {name}"), Action::Home(Do::OpenFolder(fid.to_string())))
            .on(Gesture::Right, Action::Home(Do::OpenContextMenu(HomeMenuTarget::Folder(fid.to_string()))))
    };
    let mut label_frame = make_frame(
        Key::at("home-folder-lbl", fid),
        label_rect,
        [0.0; 4],
        CLEAR,
        Shadow::None,
        title_btn,
    );
    if draggable {
        label_frame = attach_home_drag(label_frame, fid);
    }
    vec![body_frame, label_frame]
}

fn dock_apps(cx: &Cx, rec: &[String]) -> Vec<String> {
    let top_bar_pinned: Vec<&str> = cx
        .app
        .config
        .apps
        .pinned
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(String::as_str)
        .collect();
    let mut out = Vec::new();
    for id in rec {
        if out.len() >= 6 {
            break;
        }
        if !top_bar_pinned.contains(&id.as_str()) && !out.contains(id) {
            out.push(id.clone());
        }
    }
    if out.len() < 6 {
        for a in cx.app.start.apps.iter().filter(|a| !a.loose) {
            if out.len() >= 6 {
                break;
            }
            if !top_bar_pinned.contains(&a.id.as_str()) && !out.contains(&a.id) {
                out.push(a.id.clone());
            }
        }
    }
    out
}

fn edit_top_bar(cx: &Cx, screen_w: f32, safe_top: f32, page_count: usize, page_idx: usize) -> Frame<Action> {
    let accent = cx.theme().accent;
    let add_page = row([
        icon("f-add", 15.0).color(WHITE),
        text(t!("Trang", "Page"), 13.0, 600).color(WHITE),
    ])
    .h(Len::Px(32.0))
    .pad(12.0, 0.0, 12.0, 0.0)
    .gap(6.0)
    .bg(TILE)
    .hover(WHITE.alpha(0.18))
    .radius(16.0)
    .center()
    .button(t!("Thêm trang", "Add page"), Action::Home(Do::AddPage));

    let mut kids = vec![add_page];
    if page_count > 1 {
        let remove_page = row([
            icon("f-delete", 14.0).color(ink_on(BAD)),
            text(t!("Xóa", "Delete"), 13.0, 600).color(ink_on(BAD)),
        ])
        .h(Len::Px(32.0))
        .pad(11.0, 0.0, 11.0, 0.0)
        .gap(5.0)
        .bg(BAD.alpha(0.75))
        .hover(BAD)
        .radius(16.0)
        .center()
        .button(t!("Xóa trang hiện tại", "Delete current page"), Action::Home(Do::RemovePage(page_idx)));
        kids.push(remove_page);
    }

    let done_btn = row([text(t!("Hoàn tất", "Done"), 13.0, 600).color(ink_on(accent))])
        .h(Len::Px(32.0))
        .pad(16.0, 0.0, 16.0, 0.0)
        .bg(accent)
        .hover(cx.theme().accent_light)
        .radius(16.0)
        .center()
        .button(t!("Hoàn tất chỉnh sửa", "Done editing"), Action::Home(Do::ToggleEdit(false)));
    kids.push(done_btn);

    let bar_w = (if page_count > 1 { 326.0_f32 } else { 240.0_f32 }).min((screen_w - 32.0).max(200.0));
    let bar_h = 46.0;
    let rect = RectF {
        x: (screen_w - bar_w - 20.0).max(16.0),
        y: safe_top + 14.0,
        w: bar_w,
        h: bar_h,
    };
    let content = row(kids)
        .size(bar_w, bar_h)
        .pad(8.0, 0.0, 8.0, 0.0)
        .gap(8.0)
        .center();
    let f = make_frame(Key::of("home-edit-topbar"), rect, [23.0; 4], base_glass_fill(cx), Shadow::Small, content);
    frames::decorate(cx, f, true)
}

fn edit_page_bar(
    cx: &Cx,
    screen_w: f32,
    safe_top: f32,
    max_right: f32,
    page_count: usize,
    page_idx: usize,
    draggable: bool,
) -> Option<Frame<Action>> {
    let avail = max_right - 16.0;
    if avail < 152.0 {
        return None;
    }
    let target_page = cx.app.home.drag.as_ref().and_then(|d| d.target_page);
    let accent = cx.theme().accent;
    let count = page_count.max(1);
    let max_shown = (((avail - 112.0) / 36.0).floor() as isize).max(1) as usize;
    let shown = count.min(max_shown);
    let start = if shown >= count {
        0
    } else {
        page_idx.saturating_sub(shown / 2).min(count - shown)
    };
    let end = start + shown;

    let nav_btn = |ic: &'static str, lbl: &'static str, action: Action| -> Node<Action> {
        row([icon(ic, 14.0).color(WHITE.alpha(0.92))])
            .size(28.0, 32.0)
            .hover(WHITE.alpha(0.16))
            .radius(14.0)
            .center()
            .button(lbl, action)
    };

    let mut kids: Vec<Node<Action>> = Vec::with_capacity(shown + 3);
    kids.push(nav_btn("f-chevron-left", t!("Trang trước", "Previous page"), Action::Home(Do::PageStep(-1))));
    for i in start..end {
        let is_active = i == page_idx;
        let is_drop = target_page == Some(PageDropTarget::Page(i));
        let bg = if is_drop {
            accent
        } else if is_active {
            WHITE.alpha(0.24)
        } else {
            WHITE.alpha(0.06)
        };
        let fg = if is_drop { ink_on(accent) } else { WHITE };
        let hover = if is_drop { cx.theme().accent_light } else { WHITE.alpha(0.18) };
        let mut btn = row([text(format!("{}", i + 1), 12.5, 600).color(fg)])
            .size(32.0, 32.0)
            .bg(bg)
            .hover(hover)
            .radius(16.0)
            .center()
            .button(tf!("Trang {}", "Page {}", i + 1), Action::Home(Do::Page(i)));
        if draggable && !is_active {
            btn = btn.sort_in(HOME_SORT_GROUP, encode_page_drop(PageDropTarget::Page(i)), None);
        }
        kids.push(btn);
    }

    let is_new_drop = target_page == Some(PageDropTarget::New);
    let mut add_btn = row([icon("f-add", 14.0).color(if is_new_drop { ink_on(accent) } else { WHITE })])
        .size(32.0, 32.0)
        .bg(if is_new_drop { accent } else { WHITE.alpha(0.10) })
        .hover(if is_new_drop { cx.theme().accent_light } else { WHITE.alpha(0.20) })
        .radius(16.0)
        .center()
        .button(t!("Thêm trang mới", "Add new page"), Action::Home(Do::AddPage));
    if draggable {
        add_btn = add_btn.sort_in(HOME_SORT_GROUP, encode_page_drop(PageDropTarget::New), None);
    }
    kids.push(add_btn);
    kids.push(nav_btn("f-chevron-right", t!("Trang sau", "Next page"), Action::Home(Do::PageStep(1))));

    let gap = 4.0_f32;
    let w = 16.0
        + 56.0
        + (shown + 1) as f32 * 32.0
        + kids.len().saturating_sub(1) as f32 * gap;
    let h = 46.0;
    let x = ((screen_w - w) * 0.5).min(max_right - w).max(16.0);
    let rect = RectF { x, y: safe_top + 14.0, w, h };
    let content = row(kids)
        .size(w, h)
        .pad(8.0, 0.0, 8.0, 0.0)
        .gap(gap)
        .center();
    let f = make_frame(Key::of("home-edit-pages"), rect, [23.0; 4], base_glass_fill(cx), Shadow::Small, content);
    Some(frames::decorate(cx, f, true))
}

fn selection_bar(cx: &Cx, screen_w: f32, y: f32) -> Frame<Action> {
    let count = cx.app.home.selected.len();
    let can_group = count >= 2;
    let accent = cx.theme().accent;

    let group_btn = row([
        icon("f-folder", 15.0).color(if can_group { ink_on(accent) } else { MUTED }),
        text(t!("Gộp thư mục", "Group folder"), 13.0, 600).color(if can_group { ink_on(accent) } else { MUTED }),
    ])
    .h(Len::Px(32.0))
    .pad(12.0, 0.0, 12.0, 0.0)
    .gap(6.0)
    .bg(if can_group { accent } else { WHITE.alpha(0.08) })
    .hover(if can_group { cx.theme().accent_light } else { WHITE.alpha(0.08) })
    .radius(16.0)
    .opacity(if can_group { 1.0 } else { 0.55 })
    .center()
    .button(t!("Gộp thành thư mục", "Group into folder"), Action::Home(Do::GroupSelected));

    let del_btn = row([
        icon("f-subtract", 15.0).color(ink_on(BAD)),
        text(t!("Gỡ", "Remove"), 13.0, 600).color(ink_on(BAD)),
    ])
    .h(Len::Px(32.0))
    .pad(12.0, 0.0, 12.0, 0.0)
    .gap(6.0)
    .bg(BAD.alpha(0.85))
    .hover(BAD)
    .radius(16.0)
    .center()
    .button(t!("Gỡ các mục đã chọn", "Remove selected items"), Action::Home(Do::RemoveSelected));

    let cancel_btn = row([text(t!("Hủy", "Cancel"), 13.0, 600).color(WHITE)])
        .h(Len::Px(32.0))
        .pad(12.0, 0.0, 12.0, 0.0)
        .bg(TILE)
        .hover(WHITE.alpha(0.18))
        .radius(16.0)
        .center()
        .button(t!("Bỏ chọn tất cả", "Clear selection"), Action::Home(Do::ClearSelect));

    let bar_w = 390.0_f32.min(screen_w - 32.0);
    let bar_h = 46.0;
    let rect = RectF { x: (screen_w - bar_w) * 0.5, y, w: bar_w, h: bar_h };
    let content = row([
        text(format!("{count}"), 13.0, 700).color(WHITE),
        group_btn,
        del_btn,
        cancel_btn,
    ])
    .size(bar_w, bar_h)
    .pad(12.0, 0.0, 12.0, 0.0)
    .gap(8.0)
    .center();
    let f = make_frame(Key::of("home-select-bar"), rect, [23.0; 4], base_glass_fill(cx), Shadow::Small, content);
    frames::decorate(cx, f, true)
}

fn edit_bottom_toolbar(cx: &Cx, screen_w: f32, y: f32) -> Frame<Action> {
    let tool_btn = |icon_name: &'static str, label: &'static str, action: Action| -> Node<Action> {
        col([
            row([icon(icon_name, 22.0).color(WHITE)])
                .size(56.0, 56.0)
                .bg(WHITE.alpha(0.14))
                .hover(WHITE.alpha(0.24))
                .radius(28.0)
                .center(),
            ellipsis(label, 12.0, 600).color(WHITE),
        ])
        .w(Len::Px(84.0))
        .gap(6.0)
        .center()
        .button(label, action)
    };

    let bar_w = 392.0_f32.min(screen_w - 32.0);
    let bar_h = EDIT_TOOLBAR_H;
    let rect = RectF { x: (screen_w - bar_w) * 0.5, y, w: bar_w, h: bar_h };
    let content = row([
        tool_btn(
            "f-image",
            t!("Hình nền", "Wallpaper"),
            Action::Open(Place::Card(Card::Walls(WallTab::Art))),
        ),
        tool_btn(
            "f-apps",
            t!("Thêm app", "Add app"),
            Action::Open(Place::Drawer),
        ),
        tool_btn(
            "f-puzzle-piece",
            t!("Tiện ích", "Widgets"),
            Action::Open(Place::WidgetPicker),
        ),
        tool_btn(
            "f-settings",
            t!("Cài đặt", "Settings"),
            Action::Open(Place::HomeSettings),
        ),
    ])
    .size(bar_w, bar_h)
    .pad(14.0, 4.0, 14.0, 4.0)
    .gap(8.0)
    .justify(Align::Between)
    .align(Align::Center);

    let f = make_frame(Key::of("home-edit-toolbar"), rect, [28.0; 4], base_glass_fill(cx), Shadow::Small, content);
    frames::decorate(cx, f, true)
}

fn search_pill_frame(cx: &Cx, screen_w: f32, y: f32) -> Frame<Action> {
    let rect = RectF {
        x: (screen_w - SEARCH_W) * 0.5,
        y,
        w: SEARCH_W,
        h: SEARCH_H,
    };
    let content = row([
        icon("f-search", 15.0).color(WHITE.alpha(0.88)),
        ellipsis(t!("Tìm kiếm...", "Search..."), 13.5, 500).color(WHITE.alpha(0.88)),
    ])
    .size(SEARCH_W, SEARCH_H)
    .gap(8.0)
    .center()
    .hover(WHITE.alpha(0.10))
    .radius(19.0)
    .button(t!("Mở tìm kiếm", "Open search"), Action::Open(Place::Start));

    let f = make_frame(Key::of("home-search-pill"), rect, [19.0; 4], base_glass_fill(cx), Shadow::Small, content);
    frames::decorate(cx, f, true)
}

fn page_dots_frame(cx: &Cx, screen_w: f32, y: f32, total_pages: usize, active: usize, include_apps: bool) -> Frame<Action> {
    let count = total_pages.max(1);
    let nav_btn = |ic: &'static str, lbl: &'static str, action: Action| -> Node<Action> {
        row([icon(ic, 14.0).color(WHITE.alpha(0.92))])
            .size(30.0, 30.0)
            .hover(WHITE.alpha(0.16))
            .radius(15.0)
            .center()
            .button(lbl, action)
    };
    let mut kids: Vec<Node<Action>> = Vec::with_capacity(count + 6);
    kids.push(nav_btn("f-chevron-left", t!("Trang trước", "Previous page"), Action::Home(Do::PageStep(-1))));
    for i in 0..count {
        let is_active = i == active;
        let dot = Node::new(Kind::Space)
            .size(if is_active { 16.0 } else { 7.0 }, 7.0)
            .bg(if is_active { WHITE } else { WHITE.alpha(0.50) })
            .radius(3.5);
        kids.push(
            row([dot])
                .size(28.0, 28.0)
                .center()
                .button(tf!("Trang {}", "Page {}", i + 1), Action::Home(Do::Page(i))),
        );
    }
    kids.push(nav_btn("f-chevron-right", t!("Trang sau", "Next page"), Action::Home(Do::PageStep(1))));
    kids.push(Node::new(Kind::Space).size(1.0, 18.0).bg(WHITE.alpha(0.20)));
    if !include_apps {
        kids.push(nav_btn("f-chevron-up", t!("Mở Ngăn ứng dụng", "Open App drawer"), Action::Open(Place::Drawer)));
    }
    kids.push(nav_btn("f-chevron-down", t!("Mở Tìm kiếm", "Open Search"), Action::Open(Place::Start)));
    if include_apps {
        kids.push(nav_btn("f-apps", t!("Ngăn ứng dụng", "App drawer"), Action::Open(Place::Drawer)));
    }
    let gap = 2.0_f32;
    let raw_w = 16.0
        + (count as f32 * 28.0)
        + (4.0 * 30.0)
        + 1.0
        + (kids.len().saturating_sub(1) as f32 * gap);
    let w = raw_w.min((screen_w - 48.0).max(160.0));
    let rect = RectF { x: (screen_w - w) * 0.5, y, w, h: DOTS_H };
    let content = row(kids).size(w, DOTS_H).pad(8.0, 0.0, 8.0, 0.0).gap(gap).center();
    let f = make_frame(Key::of("home-page-dots"), rect, [17.0; 4], base_glass_fill(cx), Shadow::Small, content);
    frames::decorate(cx, f, true)
}

fn dock_frame(cx: &Cx, screen_w: f32, y: f32, rec: &[String]) -> Frame<Action> {
    let apps = dock_apps(cx, rec);
    let mut items: Vec<Node<Action>> = apps
        .iter()
        .map(|id| {
            let name = cx.app.app_display_name(id);
            row([glass_app_tile_named(cx, id, &name, 44.0)])
                .size(48.0, 48.0)
                .hover(WHITE.alpha(0.14))
                .radius(14.0)
                .center()
                .button(name, Action::AppOpen(id.clone()))
                .on(Gesture::Right, Action::Home(Do::OpenContextMenu(HomeMenuTarget::App(id.clone()))))
        })
        .collect();

    let has_sep = !items.is_empty();
    if has_sep {
        items.push(
            Node::new(Kind::Space)
                .size(1.0, 32.0)
                .bg(WHITE.alpha(0.22)),
        );
    }

    items.push(
        row([icon("f-apps", 22.0).color(WHITE)])
            .size(48.0, 48.0)
            .bg(WHITE.alpha(0.12))
            .hover(WHITE.alpha(0.22))
            .radius(14.0)
            .center()
            .button(t!("Ngăn ứng dụng", "App drawer"), Action::Open(Place::Drawer)),
    );
    items.push(
        row([icon("f-puzzle-piece", 21.0).color(WHITE)])
            .size(48.0, 48.0)
            .bg(WHITE.alpha(0.12))
            .hover(WHITE.alpha(0.22))
            .radius(14.0)
            .center()
            .button(t!("Tiện ích", "Widgets"), Action::Open(Place::WidgetPicker)),
    );

    let btn_count = apps.len() + 2;
    let sep_w = if has_sep { 1.0 } else { 0.0 };
    let raw_w = 24.0 + btn_count as f32 * 48.0 + sep_w + (items.len().saturating_sub(1) as f32 * 8.0);
    let dock_w = raw_w.min((screen_w - 32.0).max(120.0));
    let rect = RectF {
        x: (screen_w - dock_w) * 0.5,
        y,
        w: dock_w,
        h: DOCK_H,
    };
    let content = row(items)
        .size(dock_w, DOCK_H)
        .pad(12.0, 0.0, 12.0, 0.0)
        .gap(8.0)
        .center();
    let f = make_frame(Key::of("home-dock"), rect, [24.0; 4], base_glass_fill(cx), Shadow::Small, content);
    frames::decorate(cx, f, true)
}

fn toast_frame(cx: &Cx, screen_w: f32, y: f32, msg: &str) -> Frame<Action> {
    let w = (msg.chars().count() as f32 * 7.6 + 44.0).clamp(160.0, (screen_w - 48.0).max(160.0));
    let h = 36.0;
    let rect = RectF { x: (screen_w - w) * 0.5, y, w, h };
    let content = row([
        icon("f-info", 14.0).color(cx.theme().accent_light),
        ellipsis(msg, 12.5, 600).color(WHITE).max_w(w - 46.0),
    ])
    .size(w, h)
    .pad(14.0, 0.0, 14.0, 0.0)
    .gap(8.0)
    .center();
    let f = make_frame(Key::of("home-toast"), rect, [18.0; 4], base_glass_fill(cx), Shadow::Small, content);
    frames::decorate(cx, f, true)
}

pub fn home_frames(cx: &Cx, screen_w: f32, screen_h: f32) -> Vec<Frame<Action>> {
    let cfg = &cx.app.config.home;
    let st = &cx.app.home;
    let editing = st.editing;
    let draggable = editing && !cfg.lock_layout;
    let page_count = cfg.pages.len().max(1);
    let page_idx = st.page.min(page_count - 1);
    let hide_labels = cfg.hide_labels;
    let g = GridSpec::compute(cx, screen_w, screen_h, editing);

    let page_opt = cfg.pages.get(page_idx);
    let page_items: &[HomeItem] = page_opt.map(|p| p.items.as_slice()).unwrap_or(&[]);
    let reserve_hero = page_opt.map_or(page_idx == 0, |p| page_reserves_hero(p, page_idx));
    let page_has_weather = page_items
        .iter()
        .any(|it| matches!(it, HomeItem::Widget { kind: HomeWidgetKind::WeatherCard, .. }));

    let mut out = Vec::new();

    let mut backdrop = if draggable {
        stack([edit_grid_node(cx, &g, screen_w, page_idx, page_count, reserve_hero)])
            .size(screen_w, screen_h)
            .align(Align::Start)
            .justify(Align::Start)
    } else {
        space().size(screen_w, screen_h)
    };
    backdrop = backdrop
        .on(Gesture::Right, Action::Home(Do::OpenContextMenu(HomeMenuTarget::Empty)))
        .on(Gesture::Double, Action::Home(Do::ToggleEdit(!editing)))
        .wheel(wheel_page);
    if editing && !st.selected.is_empty() {
        backdrop = backdrop.on(Gesture::Click, Action::Home(Do::ClearSelect));
    }
    out.push(make_frame(
        Key::of("home-backdrop"),
        RectF { x: 0.0, y: 0.0, w: screen_w, h: screen_h },
        [0.0; 4],
        CLEAR,
        Shadow::None,
        backdrop,
    ));

    let slide_from = |r: RectF| (st.page_dir != 0).then(|| transition_from(cfg.transition, st.page_dir, r));

    if reserve_hero {
        let sc = 4.min(g.cols);
        let sr = 2.min(g.rows);
        let rect = g.slot_rect(0, 0, sc, sr);
        let mut f = make_frame(
            Key::of("home-hero"),
            rect,
            [24.0; 4],
            CLEAR,
            Shadow::None,
            home_widgets::hero_header(cx, rect.w, rect.h, page_has_weather),
        );
        f.from = slide_from(rect);
        out.push(frames::decorate(cx, f, false));
    }

    let needs_rec = (g.show_dock && !editing)
        || page_items
            .iter()
            .any(|it| matches!(it, HomeItem::Widget { kind: HomeWidgetKind::SuggestedApps, .. }));
    let rec_apps: Vec<String> = if needs_rec {
        cx.app.recommended_apps(6)
    } else {
        Vec::new()
    };

    let placements = page_opt
        .map(|page| layout_page_items(page, page_idx, cfg.auto_fill, g.cols, g.rows))
        .unwrap_or_default();
    let placed_items: Vec<(&HomeItem, RectF)> = placements
        .into_iter()
        .filter_map(|p| {
            let item = page_items.get(p.index)?;
            Some((item, g.slot_rect(p.col, p.row, p.span_c, p.span_r)))
        })
        .collect();

    for (item, rect) in placed_items {
        match item {
            HomeItem::App { id } => {
                let raw_node = app_node(cx, id, rect.w, rect.h, hide_labels);
                let content = if editing {
                    let node = if draggable {
                        raw_node
                            .inert()
                            .on(Gesture::Right, Action::Home(Do::OpenContextMenu(HomeMenuTarget::App(id.clone()))))
                    } else {
                        raw_node
                    };
                    let mut layers = vec![node];
                    layers.extend(edit_overlay_controls(cx, item, rect.w, rect.h));
                    stack(layers).size(rect.w, rect.h)
                } else {
                    raw_node
                };
                let mut f = make_frame(Key::at("home-app", id), rect, [0.0; 4], CLEAR, Shadow::None, content);
                f.from = slide_from(rect);
                if draggable {
                    f = attach_home_drag(f, id);
                }
                out.push(f);
            }
            HomeItem::Folder { id, name, style, apps } => match style {
                FolderStyle::Large => {
                    for mut f in large_folder_frames(cx, id, name, apps, rect, item) {
                        f.from = slide_from(f.rect);
                        out.push(f);
                    }
                }
                FolderStyle::Compact => {
                    let raw_node = compact_folder_node(cx, id, name, apps, rect.w, rect.h, hide_labels);
                    let content = if editing {
                        let node = if draggable {
                            raw_node.inert().on(
                                Gesture::Right,
                                Action::Home(Do::OpenContextMenu(HomeMenuTarget::Folder(id.clone()))),
                            )
                        } else {
                            raw_node
                        };
                        let mut layers = vec![node];
                        layers.extend(edit_overlay_controls(cx, item, rect.w, rect.h));
                        stack(layers).size(rect.w, rect.h)
                    } else {
                        raw_node
                    };
                    let mut f = make_frame(Key::at("home-folder", id), rect, [0.0; 4], CLEAR, Shadow::None, content);
                    f.from = slide_from(rect);
                    if draggable {
                        f = attach_home_drag(f, id);
                    }
                    out.push(f);
                }
            },
            HomeItem::Widget { id, kind } => {
                let rad = widget_radius(*kind);
                let raw_inner = home_widgets::widget_content_with_rec(cx, *kind, rect.w, rect.h, &rec_apps);
                let inner = if draggable {
                    raw_inner.inert()
                } else {
                    raw_inner
                }
                .on(
                    Gesture::Right,
                    Action::Home(Do::OpenContextMenu(HomeMenuTarget::Widget {
                        id: id.clone(),
                        kind: *kind,
                    })),
                );
                let content = if editing {
                    let mut layers = vec![inner];
                    layers.extend(edit_overlay_controls(cx, item, rect.w, rect.h));
                    stack(layers).size(rect.w, rect.h)
                } else {
                    inner
                };
                let mut f = make_frame(
                    Key::at("home-widget", id),
                    rect,
                    [rad; 4],
                    base_glass_fill(cx),
                    Shadow::Small,
                    content,
                );
                f.from = slide_from(rect);
                let mut f = frames::decorate(cx, f, true);
                if draggable {
                    f = attach_home_drag(f, id);
                }
                out.push(f);
            }
        }
    }

    if page_items.is_empty() && !reserve_hero && !editing {
        let accent = cx.theme().accent;
        let w = 420.0_f32.min((screen_w - 48.0).max(280.0));
        let h = 152.0;
        let grid_h = g.rows as f32 * g.cell_h + g.rows.saturating_sub(1) as f32 * g.gap;
        let rect = RectF {
            x: (screen_w - w) * 0.5,
            y: (g.pad_top + (grid_h - h) * 0.5).max(g.safe_top + 16.0),
            w,
            h,
        };
        let add_widgets_btn = row([text(t!("Thêm tiện ích", "Add widgets"), 13.0, 600).color(ink_on(accent))])
            .h(Len::Px(34.0))
            .pad(14.0, 0.0, 14.0, 0.0)
            .bg(accent)
            .hover(accent.alpha(0.86))
            .radius(17.0)
            .center()
            .button(t!("Thêm tiện ích", "Add widgets"), Action::Open(Place::WidgetPicker));
        let add_apps_btn = row([text(t!("Thêm ứng dụng", "Add apps"), 13.0, 600).color(WHITE)])
            .h(Len::Px(34.0))
            .pad(14.0, 0.0, 14.0, 0.0)
            .bg(WHITE.alpha(0.12))
            .hover(WHITE.alpha(0.20))
            .radius(17.0)
            .center()
            .button(t!("Thêm ứng dụng", "Add apps"), Action::Open(Place::Drawer));
        let content = col([
            icon("f-sparkle", 22.0).color(cx.theme().accent_light),
            text(t!("Trang trống", "Empty page"), 15.0, 600).color(WHITE),
            ellipsis(
                t!(
                    "Thêm tiện ích trực tiếp hoặc ứng dụng yêu thích vào trang này",
                    "Add live widgets or favorite apps to this page"
                ),
                12.5,
                500,
            )
            .color(MUTED)
            .max_w(w - 32.0),
            space().h(Len::Px(6.0)),
            row([add_widgets_btn, add_apps_btn]).gap(10.0).center(),
        ])
        .size(w, h)
        .pad(16.0, 14.0, 16.0, 14.0)
        .gap(4.0)
        .center();
        let mut f = make_frame(Key::of("home-empty-page"), rect, [24.0; 4], base_glass_fill(cx), Shadow::Small, content);
        f.from = slide_from(rect);
        out.push(frames::decorate(cx, f, true));
    }

    let overlay_open = cx.app.open.as_ref().is_some_and(|o| {
        o.monitor == cx.monitor
            && matches!(
                o.place,
                Place::Folder(_)
                    | Place::Drawer
                    | Place::WidgetPicker
                    | Place::HomeSettings
                    | Place::HomeQuota
            )
    });
    let safe_top = g.safe_top;
    let toolbar_y = screen_h - g.safe_bottom - EDIT_TOOLBAR_H - 14.0;
    let toast_y = if editing {
        if !st.selected.is_empty() {
            safe_top + 70.0
        } else {
            toolbar_y - 52.0
        }
    } else if cfg.show_search {
        g.search_y - 44.0
    } else {
        g.dots_y - 44.0
    };

    if editing {
        let top_bar = edit_top_bar(cx, screen_w, safe_top, page_count, page_idx);
        let max_right = top_bar.rect.x - 12.0;
        if let Some(page_bar) = edit_page_bar(cx, screen_w, safe_top, max_right, page_count, page_idx, draggable) {
            out.push(page_bar);
        }
        out.push(top_bar);
        if !st.selected.is_empty() {
            out.push(selection_bar(cx, screen_w, toolbar_y - 56.0));
        }
        out.push(edit_bottom_toolbar(cx, screen_w, toolbar_y));
    } else if !overlay_open {
        if cfg.show_search {
            out.push(search_pill_frame(cx, screen_w, g.search_y));
        }
        out.push(page_dots_frame(cx, screen_w, g.dots_y, page_count, page_idx, !g.show_dock));
        if g.show_dock {
            out.push(dock_frame(cx, screen_w, g.dock_y, &rec_apps));
        }
    }

    if let Some((msg, _)) = &st.toast {
        out.push(toast_frame(cx, screen_w, toast_y.max(safe_top + 12.0), msg));
    }

    out
}
