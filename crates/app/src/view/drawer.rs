use std::collections::HashSet;
use std::sync::Arc;

use pilune_core::color::{BLACK, Color, WHITE};
use pilune_core::data::Installed;
use pilune_core::home::{AppCategory, ColorBucket, Do, DrawerBg, classify_app, dominant_color_bucket};
use pilune_core::look::luminance;
use pilune_core::msg::{Action, Nav, Verb};
use pilune_core::search;
use pilune_core::start::letter;
use pilune_core::{t, tf};
use pilune_ui::layout;
use pilune_ui::node::{
    Align, Fill, Gesture, Key, Kind, Len, Live, Motion, Node, Shape as UiShape, TextStyle, col,
    icon, row, shape, space, stack, text,
};
use pilune_ui::{Frame, RectF, Shadow};

use super::home::glass_app_tile_named;
use super::home_overlays::{blank, close_button, make_frame, pill_switch};
use super::home_widgets::ink_on;
use super::{Cx, ellipsis};

const ICON_SZ: f32 = 56.0;
const TILE_H: f32 = 104.0;
const HEADER_H: f32 = 56.0;
const SEARCH_H: f32 = 42.0;
const RAIL_W: f32 = 30.0;

struct Palette {
    bg: Fill,
    fg: Color,
    muted: Color,
    card: Color,
    hover: Color,
    border: Color,
    pill_bg: Color,
    menu_bg: Color,
    is_light: bool,
}

fn palette(cx: &Cx) -> Palette {
    let is_light = match cx.app.config.home.drawer_bg {
        DrawerBg::Light => true,
        DrawerBg::Dark => false,
        DrawerBg::Auto => luminance(cx.theme().deep) > 0.45,
    };
    if is_light {
        let dark = Color::rgb(0x111318);
        Palette {
            bg: Fill::Color(Color::rgb(0xeef1f6).alpha(0.95)),
            fg: dark,
            muted: dark.alpha(0.62),
            card: dark.alpha(0.06),
            hover: dark.alpha(0.11),
            border: dark.alpha(0.12),
            pill_bg: WHITE.alpha(0.92),
            menu_bg: Color::rgb(0xf8fafc).alpha(0.98),
            is_light: true,
        }
    } else {
        Palette {
            bg: Fill::Color(cx.theme().deep.alpha(0.94)),
            fg: WHITE,
            muted: WHITE.alpha(0.68),
            card: WHITE.alpha(0.09),
            hover: WHITE.alpha(0.15),
            border: WHITE.alpha(0.14),
            pill_bg: Color::rgb(0x181a20).alpha(0.92),
            menu_bg: cx.theme().surface.menu.alpha(0.98),
            is_light: false,
        }
    }
}

fn drawer_search_type(q: String) -> Action {
    Action::Home(Do::DrawerType(q))
}

fn drawer_search_submit(_: String) -> Action {
    Action::Home(Do::DrawerLaunchFirst)
}

fn drawer_search_nav(n: Nav) -> Option<Action> {
    match n {
        Nav::Left => Some(Action::Home(Do::DrawerTabStep(-1))),
        Nav::Right => Some(Action::Home(Do::DrawerTabStep(1))),
        Nav::Up => Some(Action::Home(Do::ScrollView(-180))),
        Nav::Down => Some(Action::Home(Do::ScrollView(180))),
        Nav::Enter { .. } => Some(Action::Home(Do::DrawerLaunchFirst)),
        _ => None,
    }
}

fn app_color_bucket(cx: &Cx, id: &str) -> ColorBucket {
    let Some(pic) = cx.app.custom_icons.get(id).or_else(|| cx.app.start.icons.get(id)) else {
        return ColorBucket::Neutral;
    };
    let ptr = Arc::as_ptr(&pic.0) as usize;
    if let Some(&(cached_ptr, bucket)) = cx.app.home.color_cache.get(id)
        && cached_ptr == ptr
    {
        return bucket;
    }
    dominant_color_bucket(pic)
}

fn responsive_cols(screen_w: f32) -> usize {
    if screen_w < 1600.0 {
        8
    } else if screen_w < 2200.0 {
        10
    } else {
        12
    }
}

pub fn drawer_overlay(cx: &Cx, screen_w: f32, screen_h: f32) -> Vec<Frame<Action>> {
    let pal = palette(cx);
    let home = &cx.app.home;
    let pad_x = if screen_w >= 1600.0 { 48.0 } else { 28.0 };
    let content_w = (screen_w - 2.0 * pad_x).clamp(320.0, 1440.0);

    let header = drawer_header(cx, &pal, content_w);

    let mut root_kids = vec![header];
    if home.drawer_settings {
        let body_h = (screen_h - HEADER_H - 48.0).max(200.0);
        root_kids.push(drawer_settings_view(cx, &pal, content_w, body_h));
    } else {
        let bottom_bar_h = SEARCH_H + 34.0;
        let body_h = (screen_h - HEADER_H - bottom_bar_h - 16.0).max(180.0);
        root_kids.push(drawer_main_view(cx, &pal, screen_w, content_w, body_h));
        root_kids.push(drawer_search_pill(cx, &pal, screen_w, content_w));
    }

    let root = col(root_kids)
        .size(screen_w, screen_h)
        .pad(0.0, 12.0, 0.0, 0.0)
        .align(Align::Center);

    let mut frames = vec![make_frame(
        Key::of("drawer-root"),
        RectF { x: 0.0, y: 0.0, w: screen_w, h: screen_h },
        pal.bg.clone(),
        0.0,
        Shadow::None,
        root,
    )];

    if let Some(app_id) = &home.drawer_menu {
        frames.extend(drawer_context_menu(cx, &pal, app_id, screen_w, screen_h));
    }

    frames
}

fn drawer_header(cx: &Cx, pal: &Palette, content_w: f32) -> Node<Action> {
    let active_tab = cx.app.home.drawer_tab;
    let tabs: Vec<Node<Action>> = AppCategory::ALL
        .iter()
        .map(|&cat| {
            let active = cat == active_tab && !cx.app.home.drawer_settings;
            let bg = if active {
                cx.theme().accent
            } else {
                pal.card
            };
            let fg = if active {
                ink_on(cx.theme().accent)
            } else {
                pal.fg
            };
            row([text(cat.name(), 13.0, 600).color(fg)])
                .h(Len::Px(34.0))
                .pad(14.0, 0.0, 14.0, 0.0)
                .bg(bg)
                .hover(if active { cx.theme().accent.alpha(0.86) } else { pal.hover })
                .radius(17.0)
                .center()
                .button(cat.name(), Action::Home(Do::DrawerTab(cat)))
        })
        .collect();

    let step_btn = |ic: &'static str, lbl: &'static str, delta: i8| -> Node<Action> {
        row([icon(ic, 14.0).color(pal.fg)])
            .size(32.0, 32.0)
            .center()
            .bg(pal.card)
            .hover(pal.hover)
            .radius(16.0)
            .button(lbl, Action::Home(Do::DrawerTabStep(delta)))
    };
    let mut tab_strip = Vec::with_capacity(tabs.len() + 2);
    tab_strip.push(step_btn("f-chevron-left", t!("Danh mục trước", "Previous category"), -1));
    tab_strip.extend(tabs);
    tab_strip.push(step_btn("f-chevron-right", t!("Danh mục sau", "Next category"), 1));

    let gear_bg = if cx.app.home.drawer_settings { cx.theme().accent } else { pal.card };
    let gear_fg = if cx.app.home.drawer_settings {
        ink_on(cx.theme().accent)
    } else {
        pal.fg
    };
    let gear = row([icon("f-settings", 17.0).color(gear_fg)])
        .size(36.0, 36.0)
        .center()
        .bg(gear_bg)
        .hover(if cx.app.home.drawer_settings { cx.theme().accent.alpha(0.86) } else { pal.hover })
        .radius(18.0)
        .button(
            t!("Cài đặt ngăn ứng dụng", "Drawer settings"),
            Action::Home(Do::DrawerSettings(!cx.app.home.drawer_settings)),
        );
    let close = close_button(pal.hover, pal.fg);

    row([
        row(tab_strip).gap(8.0).align(Align::Center),
        space(),
        row([gear, close]).gap(8.0).align(Align::Center),
    ])
    .w(Len::Px(content_w))
    .h(Len::Px(HEADER_H))
    .align(Align::Center)
}

fn drawer_main_view(cx: &Cx, pal: &Palette, screen_w: f32, content_w: f32, body_h: f32) -> Node<Action> {
    let cfg = &cx.app.config.home;
    let home = &cx.app.home;
    let q = search::bare(&home.drawer_query);

    let mut top_strip_h = 0.0;
    let mut top_nodes = Vec::new();
    if cfg.drawer_group_color {
        let strip = color_filter_strip(cx, pal, content_w);
        top_nodes.push(strip);
        top_nodes.push(blank(1.0, 10.0));
        top_strip_h += 44.0;
    }

    let visible: Vec<&Installed> = cx
        .app
        .start
        .visible_apps()
        .filter(|a| home.drawer_tab == AppCategory::All || classify_app(a) == home.drawer_tab)
        .filter(|a| q.is_empty() || search::bare(&a.name).contains(&q) || search::bare(&a.exe).contains(&q))
        .filter(|a| {
            if cfg.drawer_group_color
                && let Some(filter_bucket) = home.drawer_color
            {
                app_color_bucket(cx, &a.id) == filter_bucket
            } else {
                true
            }
        })
        .collect();

    let mut letters: Vec<char> = Vec::new();
    for app in &visible {
        let ch = letter(&app.name);
        if letters.last().copied() != Some(ch) && !letters.contains(&ch) {
            letters.push(ch);
        }
    }

    let show_rail = cfg.drawer_az && home.drawer_query.is_empty() && !letters.is_empty();
    let grid_w = if show_rail { (content_w - RAIL_W - 12.0).max(240.0) } else { content_w };
    let cols = responsive_cols(screen_w).min((grid_w / 84.0).floor().max(2.0) as usize);
    let col_gap = 10.0;
    let tile_w = ((grid_w - (cols as f32 - 1.0) * col_gap) / cols as f32).floor().max(72.0);
    let scroll_h = (body_h - top_strip_h).max(120.0);

    let mut sections = Vec::new();
    if cfg.drawer_suggestions && home.drawer_query.is_empty() && home.drawer_color.is_none() && !visible.is_empty() {
        let suggested = suggested_apps(cx, &visible, 6.min(cols));
        if !suggested.is_empty() {
            let head = row([
                icon("f-sparkle", 14.0).color(if pal.is_light { cx.theme().accent } else { cx.theme().accent_light }),
                text(t!("Đề xuất hay dùng", "Suggested apps"), 13.0, 600).color(pal.muted),
            ])
            .gap(6.0)
            .pad(12.0, 10.0, 12.0, 6.0)
            .align(Align::Center);
            let s_len = suggested.len();
            let s_tile_w = ((grid_w - 16.0 - (s_len.saturating_sub(1) as f32) * col_gap)
                / s_len.max(1) as f32)
                .floor()
                .min(tile_w)
                .max(72.0);
            let s_tiles: Vec<Node<Action>> = suggested
                .into_iter()
                .map(|app| app_tile(cx, pal, app, s_tile_w))
                .collect();
            let s_row = row(s_tiles).gap(col_gap).pad(8.0, 0.0, 8.0, 8.0).align(Align::Start);
            let card_w = (s_tile_w * s_len as f32
                + col_gap * s_len.saturating_sub(1) as f32
                + 16.0)
                .min(grid_w)
                .max(220.0);
            let card_inner = col([head, s_row]).w(Len::Px(card_w));
            let card_h = layout(cx.ink, &card_inner, card_w, f32::INFINITY).rect.h;
            let card = stack([
                blank(card_w, card_h).bg(pal.card).radius(20.0),
                shape(UiShape::Edge { width: 1.0, value: 1.0, color: pal.border }, Len::Px(card_w), Len::Px(card_h)).radius(20.0),
                card_inner,
            ])
            .size(card_w, card_h)
            .key(Key::of("drawer-suggestions"), Motion::Slide);
            sections.push(col([card, blank(1.0, 14.0)]).w(Len::Px(grid_w)).align(Align::Start));
        }
    }

    if visible.is_empty() {
        let mut empty_kids = vec![
            icon("f-search", 26.0).color(pal.muted),
            text(t!("Không tìm thấy ứng dụng phù hợp", "No matching apps found"), 14.0, 500).color(pal.muted),
        ];
        if !home.drawer_query.is_empty() || home.drawer_color.is_some() || home.drawer_tab != AppCategory::All {
            let accent = cx.theme().accent;
            let reset_btn = row([text(t!("Xóa bộ lọc", "Reset filters"), 13.0, 600).color(ink_on(accent))])
                .h(Len::Px(34.0))
                .pad(16.0, 0.0, 16.0, 0.0)
                .bg(accent)
                .hover(accent.alpha(0.86))
                .radius(17.0)
                .center()
                .button(t!("Xóa bộ lọc", "Reset filters"), Action::Home(Do::DrawerClearFilters));
            empty_kids.push(blank(1.0, 4.0));
            empty_kids.push(reset_btn);
        }
        sections.push(
            col(empty_kids)
                .size(grid_w, scroll_h.clamp(160.0, 240.0))
                .gap(8.0)
                .center(),
        );
    } else {
        let mut seen_letters: HashSet<char> = HashSet::new();
        let mut rows_nodes = Vec::new();
        for (row_idx, chunk) in visible.chunks(cols).enumerate() {
            let mut r: Vec<Node<Action>> = chunk
                .iter()
                .map(|app| {
                    let tile = app_tile(cx, pal, app, tile_w);
                    let ch = letter(&app.name);
                    if seen_letters.insert(ch) {
                        tile.key(Key::at("drawer-letter", ch), Motion::Jump)
                    } else {
                        tile
                    }
                })
                .collect();
            while r.len() < cols {
                r.push(blank(tile_w, TILE_H));
            }
            rows_nodes.push(row(r).gap(col_gap).align(Align::Start).key(Key::at("drawer-row", row_idx), Motion::Jump));
        }
        sections.push(col(rows_nodes).w(Len::Px(grid_w)).gap(8.0));
    }

    let mut scroll_col = col(sections)
        .w(Len::Px(grid_w))
        .size(grid_w, scroll_h)
        .key(Key::of("drawer-grid-scroll"), Motion::Slide)
        .scroll();
    if let Some(ch) = home.drawer_letter {
        scroll_col = scroll_col.reveal(Key::at("drawer-letter", ch), home.drawer_reveal, true);
    }

    let main_row = if show_rail {
        let rail = az_rail(cx, pal, &letters, home.drawer_letter, scroll_h);
        row([scroll_col, rail]).w(Len::Px(content_w)).gap(12.0).align(Align::Start)
    } else {
        row([scroll_col]).w(Len::Px(content_w)).align(Align::Start)
    };

    top_nodes.push(main_row);
    col(top_nodes).w(Len::Px(content_w)).h(Len::Px(body_h)).align(Align::Start)
}

fn color_filter_strip(cx: &Cx, pal: &Palette, content_w: f32) -> Node<Action> {
    let active = cx.app.home.drawer_color;
    let all_active = active.is_none();
    let mut chips = Vec::with_capacity(ColorBucket::ALL.len() + 1);
    chips.push(
        row([text(t!("Tất cả", "All"), 12.0, 600).color(if all_active {
            ink_on(cx.theme().accent)
        } else {
            pal.fg
        })])
        .h(Len::Px(30.0))
        .pad(12.0, 0.0, 12.0, 0.0)
        .bg(if all_active { cx.theme().accent } else { pal.card })
        .hover(if all_active { cx.theme().accent.alpha(0.86) } else { pal.hover })
        .radius(15.0)
        .center()
        .button(t!("Tất cả màu", "All colors"), Action::Home(Do::DrawerColorFilter(None))),
    );
    for bucket in ColorBucket::ALL {
        let is_on = active == Some(bucket);
        let dot = blank(10.0, 10.0).bg(Color::rgb(bucket.swatch_rgb())).radius(5.0);
        let fg = if is_on {
            ink_on(cx.theme().accent)
        } else {
            pal.fg
        };
        chips.push(
            row([dot, text(bucket.name(), 12.0, 600).color(fg)])
                .h(Len::Px(30.0))
                .gap(6.0)
                .pad(10.0, 0.0, 12.0, 0.0)
                .bg(if is_on { cx.theme().accent } else { pal.card })
                .hover(if is_on { cx.theme().accent.alpha(0.86) } else { pal.hover })
                .radius(15.0)
                .align(Align::Center)
                .button(bucket.name(), Action::Home(Do::DrawerColorFilter(Some(bucket)))),
        );
    }
    row(chips).w(Len::Px(content_w)).h(Len::Px(34.0)).gap(8.0).align(Align::Center)
}

fn suggested_apps<'a>(cx: &Cx, visible: &[&'a Installed], limit: usize) -> Vec<&'a Installed> {
    let mut picked: Vec<&'a Installed> = Vec::with_capacity(limit);
    for id in cx.app.recommended_apps(limit) {
        if let Some(&app) = visible.iter().find(|a| a.id == id)
            && !picked.iter().any(|x| x.id == app.id)
        {
            picked.push(app);
        }
    }
    if picked.is_empty() {
        return visible.iter().copied().take(limit).collect();
    }
    picked
}

fn app_tile(cx: &Cx, pal: &Palette, app: &Installed, w: f32) -> Node<Action> {
    let running = cx.app.apps.iter().any(|r| r.id == app.id && !r.windows.is_empty());
    let mut kids = vec![
        glass_app_tile_named(cx, &app.id, &app.name, ICON_SZ),
        blank(1.0, 5.0),
        row([ellipsis(&app.name, 12.0, 500).color(pal.fg).max_w(w - 8.0)]).center(),
    ];
    if running {
        kids.push(blank(1.0, 3.0));
        kids.push(blank(5.0, 5.0).bg(cx.theme().accent).radius(2.5));
    }
    col(kids)
        .size(w, TILE_H)
        .pad(4.0, 8.0, 4.0, 4.0)
        .radius(16.0)
        .hover(pal.hover)
        .align(Align::Center)
        .button(&app.name, Action::AppOpen(app.id.clone()))
        .on(Gesture::Right, Action::Home(Do::DrawerMenu(Some(app.id.clone()))))
}

fn az_rail(cx: &Cx, pal: &Palette, letters: &[char], active: Option<char>, avail_h: f32) -> Node<Action> {
    let max_items = (avail_h / 28.0).floor().max(1.0) as usize;
    let shown: Vec<char> = if letters.len() <= max_items {
        letters.to_vec()
    } else if max_items == 1 {
        vec![letters[0]]
    } else {
        let last = letters.len() - 1;
        let mut picked = Vec::with_capacity(max_items);
        for i in 0..max_items {
            let idx = (i * last) / (max_items - 1);
            let ch = letters[idx];
            if picked.last().copied() != Some(ch) {
                picked.push(ch);
            }
        }
        picked
    };
    let btn_h = (avail_h / shown.len() as f32).clamp(28.0, 32.0);
    let nodes: Vec<Node<Action>> = shown
        .into_iter()
        .map(|ch| {
            let is_on = active == Some(ch);
            let fg = if is_on {
                ink_on(cx.theme().accent)
            } else {
                pal.muted
            };
            row([text(ch.to_string(), 11.5, 600).color(fg)])
                .size(28.0, btn_h)
                .center()
                .bg(if is_on { cx.theme().accent } else { pal.fg.alpha(0.0) })
                .hover(if is_on { cx.theme().accent.alpha(0.86) } else { pal.hover })
                .radius(7.0)
                .button(tf!("Nhảy tới chữ {}", "Jump to letter {}", ch), Action::Home(Do::DrawerLetter(ch)))
        })
        .collect();
    col(nodes).w(Len::Px(RAIL_W)).align(Align::Center).justify(Align::Center)
}

fn drawer_search_pill(cx: &Cx, pal: &Palette, screen_w: f32, _content_w: f32) -> Node<Action> {
    let home = &cx.app.home;
    let pill_w = 380.0_f32.min((screen_w - 152.0).max(200.0));
    let input = Node::new(Kind::Input {
        hint: t!("Tìm ứng dụng...", "Search apps...").into(),
        style: TextStyle::new(14.0, 500),
        make: drawer_search_submit,
        live: Some(Live {
            value: home.drawer_query.clone(),
            turn: home.drawer_refill,
            typed: drawer_search_type,
            nav: drawer_search_nav,
        }),
        secret: false,
    })
    .color(pal.fg)
    .key(Key::of("drawer-search-input"), Motion::Slide)
    .grow()
    .h(Len::Px(SEARCH_H - 4.0))
    .align(Align::Center);

    let mut kids = vec![icon("f-search", 16.0).color(pal.muted), input];
    if !home.drawer_query.is_empty() {
        let clear = row([icon("f-dismiss", 13.0).color(pal.fg)])
            .size(28.0, 28.0)
            .center()
            .radius(14.0)
            .hover(pal.hover)
            .button(t!("Xóa tìm kiếm", "Clear search"), Action::Back);
        kids.push(clear);
    }

    let pill_border = if home.drawer_searching {
        (if pal.is_light { cx.theme().accent } else { cx.theme().accent_light }).alpha(0.72)
    } else {
        pal.border
    };
    let pill = stack([
        blank(pill_w, SEARCH_H).bg(pal.pill_bg).radius(21.0),
        shape(UiShape::Edge { width: if home.drawer_searching { 1.4 } else { 1.0 }, value: 1.0, color: pill_border }, Len::Px(pill_w), Len::Px(SEARCH_H)).radius(21.0),
        row(kids).size(pill_w, SEARCH_H).gap(10.0).pad(16.0, 0.0, 8.0, 0.0).align(Align::Center),
    ])
    .size(pill_w, SEARCH_H);

    let scroll_btn = |ic: &'static str, lbl: &'static str, dy: i32| -> Node<Action> {
        row([icon(ic, 15.0).color(pal.fg)])
            .size(34.0, 34.0)
            .center()
            .bg(pal.pill_bg)
            .hover(pal.hover)
            .radius(17.0)
            .button(lbl, Action::Home(Do::ScrollView(dy)))
    };

    row([
        scroll_btn("f-chevron-up", t!("Cuộn lên", "Scroll up"), -320),
        pill,
        scroll_btn("f-chevron-down", t!("Cuộn xuống", "Scroll down"), 320),
    ])
    .gap(10.0)
    .pad(0.0, 12.0, 0.0, 22.0)
    .center()
}

fn drawer_settings_view(cx: &Cx, pal: &Palette, content_w: f32, body_h: f32) -> Node<Action> {
    let cfg = &cx.app.config.home;
    let card_w = 560.0_f32.min(content_w);
    let inner_w = card_w - 40.0;

    let back = row([icon("f-chevron-left", 16.0).color(pal.fg)])
        .size(32.0, 32.0)
        .center()
        .bg(pal.card)
        .hover(pal.hover)
        .radius(16.0)
        .button(t!("Quay lại ngăn ứng dụng", "Back to Drawer"), Action::Home(Do::DrawerSettings(false)));
    let head = row([
        back,
        text(t!("Cài đặt ngăn ứng dụng", "Drawer settings"), 18.0, 600).color(pal.fg).grow(),
    ])
    .w(Len::Px(inner_w))
    .gap(12.0)
    .align(Align::Center);

    let rows = vec![
        drawer_toggle_row(
            cx,
            pal,
            t!("Đề xuất ứng dụng", "App suggestions"),
            cfg.drawer_suggestions,
            inner_w,
            Action::Home(Do::DrawerSuggestions(!cfg.drawer_suggestions)),
        ),
        drawer_value_row(
            pal,
            t!("Nền", "Background"),
            cfg.drawer_bg.name(),
            inner_w,
            Action::Home(Do::DrawerBg(cfg.drawer_bg.next())),
        ),
        drawer_toggle_row(
            cx,
            pal,
            t!("Thanh cuộn A-Z", "A-Z scroll rail"),
            cfg.drawer_az,
            inner_w,
            Action::Home(Do::DrawerAz(!cfg.drawer_az)),
        ),
        drawer_toggle_row(
            cx,
            pal,
            t!("Đặt ứng dụng mới trên Màn hình chính", "Place new apps on Home screen"),
            cfg.drawer_auto_place,
            inner_w,
            Action::Home(Do::DrawerAutoPlace(!cfg.drawer_auto_place)),
        ),
        drawer_toggle_row(
            cx,
            pal,
            t!("Mở tìm kiếm sau khi mở Ngăn ứng dụng", "Open search when Drawer opens"),
            cfg.drawer_auto_search,
            inner_w,
            Action::Home(Do::DrawerAutoSearch(!cfg.drawer_auto_search)),
        ),
        drawer_toggle_row(
            cx,
            pal,
            t!("Nhóm biểu tượng theo màu", "Group icons by color"),
            cfg.drawer_group_color,
            inner_w,
            Action::Home(Do::DrawerGroupColor(!cfg.drawer_group_color)),
        ),
    ];

    let inner = col([head, blank(1.0, 12.0), col(rows).w(Len::Px(inner_w)).gap(4.0)])
        .w(Len::Px(card_w))
        .pad(20.0, 20.0, 20.0, 20.0);
    let raw_h = layout(cx.ink, &inner, card_w, f32::INFINITY).rect.h;
    let max_card_h = (body_h - 32.0).max(160.0);
    let h = raw_h.min(max_card_h);
    let card_inner = if raw_h > max_card_h {
        inner.size(card_w, h).key(Key::of("drawer-settings-scroll"), Motion::Slide).scroll()
    } else {
        inner
    };
    let card = stack([
        blank(card_w, h).bg(pal.card).radius(24.0),
        shape(UiShape::Edge { width: 1.0, value: 1.0, color: pal.border }, Len::Px(card_w), Len::Px(h)).radius(24.0),
        card_inner,
    ])
    .size(card_w, h);

    row([card]).w(Len::Px(content_w)).h(Len::Px(body_h)).pad(0.0, 24.0, 0.0, 0.0).align(Align::Start).justify(Align::Center)
}

fn drawer_toggle_row(cx: &Cx, pal: &Palette, label: &str, on: bool, w: f32, action: Action) -> Node<Action> {
    row([
        ellipsis(label, 14.0, 500).color(pal.fg).grow(),
        pill_switch(cx, on, pal.fg),
    ])
    .size(w, 52.0)
    .gap(12.0)
    .pad(12.0, 0.0, 10.0, 0.0)
    .radius(14.0)
    .hover(pal.hover)
    .align(Align::Center)
    .button(label, action)
}

fn drawer_value_row(pal: &Palette, label: &str, value: &str, w: f32, action: Action) -> Node<Action> {
    row([
        ellipsis(label, 14.0, 500).color(pal.fg).grow(),
        row([text(value, 13.0, 600).color(pal.muted), icon("f-chevron-right", 13.0).color(pal.muted)])
            .gap(6.0)
            .align(Align::Center),
    ])
    .size(w, 52.0)
    .gap(12.0)
    .pad(12.0, 0.0, 10.0, 0.0)
    .radius(14.0)
    .hover(pal.hover)
    .align(Align::Center)
    .button(label, action)
}

fn drawer_context_menu(cx: &Cx, pal: &Palette, app_id: &str, screen_w: f32, screen_h: f32) -> Vec<Frame<Action>> {
    let app_name = cx
        .app
        .start
        .apps
        .iter()
        .find(|a| a.id == app_id)
        .map(|a| a.name.as_str())
        .unwrap_or(app_id);
    let pinned = cx
        .app
        .config
        .apps
        .pinned
        .as_deref()
        .is_some_and(|p| p.iter().any(|x| x == app_id));

    let mut dismiss_hit = row([])
        .size(screen_w, screen_h)
        .on(Gesture::Click, Action::Home(Do::DrawerMenu(None)))
        .on(Gesture::Right, Action::Home(Do::DrawerMenu(None)));
    dismiss_hit.label = Some(t!("Đóng menu", "Close menu").into());
    let dim = make_frame(
        Key::of("drawer-menu-backdrop"),
        RectF { x: 0.0, y: 0.0, w: screen_w, h: screen_h },
        Fill::Color(BLACK.alpha(0.24)),
        0.0,
        Shadow::None,
        dismiss_hit,
    );

    let menu_w = 264.0_f32.min((screen_w - 32.0).max(220.0));
    let inner_w = menu_w - 16.0;
    let menu_item = |icon_name: &'static str, label: &'static str, action: Action| -> Node<Action> {
        row([
            icon(icon_name, 16.0).color(pal.muted),
            ellipsis(label, 13.5, 500).color(pal.fg).grow(),
        ])
        .size(inner_w, 38.0)
        .gap(10.0)
        .pad(10.0, 0.0, 10.0, 0.0)
        .radius(10.0)
        .hover(pal.hover)
        .align(Align::Center)
        .button(label, action)
    };

    let head = row([
        glass_app_tile_named(cx, app_id, app_name, 28.0),
        ellipsis(app_name, 13.5, 600).color(pal.fg).grow(),
    ])
    .w(Len::Px(inner_w))
    .h(Len::Px(38.0))
    .gap(10.0)
    .pad(10.0, 0.0, 8.0, 0.0)
    .align(Align::Center);

    let body = col([
        head,
        blank(inner_w, 1.0).bg(pal.border),
        blank(1.0, 4.0),
        menu_item("f-open", t!("Mở", "Open"), Action::AppOpen(app_id.into())),
        menu_item("f-add", t!("Thêm ra Màn hình chính", "Add to Home screen"), Action::Home(Do::AddAppToHome(app_id.into()))),
        menu_item(
            if pinned { "f-pin-off" } else { "f-pin" },
            if pinned { t!("Bỏ ghim khỏi Thanh", "Unpin from bar") } else { t!("Ghim lên Thanh", "Pin to bar") },
            Action::AppPin(app_id.into(), !pinned),
        ),
        menu_item("f-shield-checkmark", t!("Chạy quản trị", "Run as administrator"), Action::AppVerb(app_id.into(), Verb::Admin)),
        menu_item("f-folder-open", t!("Mở vị trí file", "Open file location"), Action::AppVerb(app_id.into(), Verb::Location)),
        blank(inner_w, 1.0).bg(pal.border),
        menu_item("f-delete", t!("Gỡ cài đặt", "Uninstall"), Action::AppVerb(app_id.into(), Verb::Uninstall)),
    ])
    .w(Len::Px(menu_w))
    .pad(8.0, 8.0, 8.0, 8.0);

    let menu_h = layout(cx.ink, &body, menu_w, f32::INFINITY).rect.h;
    let (pref_x, pref_y) = cx
        .app
        .home
        .menu_at
        .unwrap_or(((screen_w - menu_w) * 0.5, (screen_h - menu_h) * 0.5));
    let rect = RectF {
        x: pref_x.clamp(16.0, (screen_w - menu_w - 16.0).max(16.0)),
        y: pref_y.clamp(16.0, (screen_h - menu_h - 16.0).max(16.0)),
        w: menu_w,
        h: menu_h,
    };

    let menu_frame = make_frame(
        Key::at("drawer-menu-card", app_id),
        rect,
        Fill::Color(pal.menu_bg),
        18.0,
        Shadow::Large,
        body,
    );

    vec![dim, menu_frame]
}
