use pilune_core::color::{BAD, BLACK, Color, MUTED, OK, WARN, WHITE};
use pilune_core::data::{Installed, Quota, QuotaKind, QuotaState, QuotaWindow, Tool, WallTab};
use pilune_core::fmt;
use pilune_core::home::{
    Do, FolderStyle, HomeMenuTarget, HomeState, HomeWidgetKind, WidgetCategory, grid_dims,
    page_has_placed_widget,
};
use pilune_core::msg::{Action, Card, ControlPage, Nav, Page, Place, Sys, Verb};
use pilune_core::quota;
use pilune_core::search;
use pilune_core::settings;
use pilune_core::{t, tf};
use pilune_ui::layout;
use pilune_ui::node::{
    Align, Fill, Gesture, Key, Kind, Len, Live, Motion, Node, Shape as UiShape, TextStyle, col,
    icon, row, shape, space, stack, text,
};
use pilune_ui::{Frame, RectF, Shadow};

use super::home_widgets::ink_on;
use super::{Cx, ellipsis};
use crate::frames::{self, decorate, glass_fill};

const EDGE: f32 = 24.0;
const FOLDER_COLS: usize = 4;
const FOLDER_ICON_SZ: f32 = 56.0;
const FOLDER_CELL_GAP: f32 = 12.0;

pub fn is_fullscreen_place(p: &Place) -> bool {
    matches!(
        p,
        Place::Folder(_)
            | Place::Drawer
            | Place::WidgetPicker
            | Place::HomeSettings
            | Place::HomeMenu
            | Place::HomeQuota
    )
}

pub(super) fn blank(w: f32, h: f32) -> Node<Action> {
    Node::new(Kind::Space).size(w, h)
}

pub(super) fn make_frame(id: Key, rect: RectF, fill: Fill, radius: f32, shadow: Shadow, content: Node<Action>) -> Frame<Action> {
    Frame {
        id,
        rect,
        radius: [radius; 4],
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

pub(super) fn backdrop(_cx: &Cx, key_name: &'static str, screen_w: f32, screen_h: f32) -> Frame<Action> {
    let mut hit = row([]).size(screen_w, screen_h).on(Gesture::Click, Action::Dismiss);
    hit.label = Some(t!("Đóng", "Close").into());
    make_frame(
        Key::of(key_name),
        RectF { x: 0.0, y: 0.0, w: screen_w, h: screen_h },
        Fill::Color(BLACK.alpha(0.50)),
        0.0,
        Shadow::None,
        hit,
    )
}

pub(super) fn close_button(hover: Color, fg: Color) -> Node<Action> {
    row([icon("f-dismiss", 15.0).color(fg)])
        .size(32.0, 32.0)
        .center()
        .radius(16.0)
        .bg(fg.alpha(0.10))
        .hover(hover)
        .button(t!("Đóng", "Close"), Action::Dismiss)
}

pub(super) fn app_pic(cx: &Cx, id: &str, name: &str, size: f32, _radius: f32) -> Node<Action> {
    super::home::glass_app_tile_named(cx, id, name, size)
}

fn app_display_name<'a>(cx: &Cx<'a>, id: &'a str) -> &'a str {
    cx.app
        .start
        .apps
        .iter()
        .find(|a| a.id == id)
        .map(|a| a.name.as_str())
        .or_else(|| cx.app.apps.iter().find(|a| a.id == id).map(|a| a.name.as_str()))
        .unwrap_or(id)
}

pub(super) fn pill_switch(cx: &Cx, on: bool, fg: Color) -> Node<Action> {
    let track = if on { cx.theme().accent } else { fg.alpha(0.18) };
    let knob = if on { ink_on(cx.theme().accent) } else { fg.alpha(0.92) };
    let pad_l = if on { 19.0 } else { 3.0 };
    stack([
        blank(40.0, 24.0).bg(track).radius(12.0),
        row([blank(18.0, 18.0).bg(knob).radius(9.0)]).pad(pad_l, 3.0, 0.0, 0.0),
    ])
    .size(40.0, 24.0)
}

fn border_overlay(w: f32, h: f32, radius: f32, color: Color) -> Node<Action> {
    shape(UiShape::Edge { width: 1.0, value: 1.0, color }, Len::Px(w), Len::Px(h)).radius(radius)
}

fn safe_bounds(cx: &Cx) -> (f32, f32) {
    let bar_h = frames::bar_strip(&cx.app.config).abs();
    let (mut top, mut bot) = if cx.below() { (0.0, bar_h) } else { (bar_h, 0.0) };
    if cx.apart() && cx.app.config.pill.reserve_space {
        let ph = cx.app.config.bar_height_reserved();
        if cx.app.config.pill_below() {
            bot += ph;
        } else {
            top += ph;
        }
    }
    (top, bot)
}

fn scroll_pair_buttons() -> Node<Action> {
    let btn = |ic: &'static str, lbl: &'static str, dy: i32| -> Node<Action> {
        row([icon(ic, 14.0).color(WHITE)])
            .size(32.0, 32.0)
            .center()
            .radius(16.0)
            .bg(WHITE.alpha(0.10))
            .hover(WHITE.alpha(0.20))
            .button(lbl, Action::Home(Do::ScrollView(dy)))
    };
    row([
        btn("f-chevron-up", t!("Cuộn lên", "Scroll up"), -300),
        btn("f-chevron-down", t!("Cuộn xuống", "Scroll down"), 300),
    ])
    .gap(6.0)
    .align(Align::Center)
}

fn sheet_fill(cx: &Cx) -> Fill {
    glass_fill(
        cx,
        Fill::Down(vec![
            (0.0, cx.theme().top.alpha(0.94)),
            (240.0, cx.theme().surface.bottom.alpha(0.96)),
        ]),
    )
}

fn widget_detail_action(kind: HomeWidgetKind) -> Option<Action> {
    match kind {
        HomeWidgetKind::ClockLarge => Some(Action::Open(Place::Panel(Page::Timer))),
        HomeWidgetKind::WeatherCard => Some(Action::Open(Place::Card(Card::Widget("weather")))),
        HomeWidgetKind::CalendarCard => Some(Action::Open(Place::Card(Card::Widget("calendar")))),
        HomeWidgetKind::NotesCard => Some(Action::Open(Place::Card(Card::Widget("notes")))),
        HomeWidgetKind::FocusCard => Some(Action::Open(Place::Panel(Page::Focus))),
        HomeWidgetKind::MusicCard => Some(Action::Open(Place::Panel(Page::Home))),
        HomeWidgetKind::QuotaCard => Some(Action::Open(Place::HomeQuota)),
        HomeWidgetKind::SystemCard => Some(Action::Sys(Sys::TaskManager)),
        HomeWidgetKind::VolumeCard => Some(Action::Open(Place::Card(Card::Control(ControlPage::Sound)))),
        HomeWidgetKind::ClipboardCard => Some(Action::Open(Place::Panel(Page::Clips))),
        HomeWidgetKind::NetworkCard => Some(Action::Open(Place::Card(Card::Widget("network")))),
        HomeWidgetKind::StorageCard => Some(Action::Open(Place::Card(Card::Widget("disks")))),
        HomeWidgetKind::SuggestedApps
        | HomeWidgetKind::QuickClean
        | HomeWidgetKind::QuickLock
        | HomeWidgetKind::QuickWifi
        | HomeWidgetKind::QuickNight
        | HomeWidgetKind::QuickSnap
        | HomeWidgetKind::QuickBluetooth => None,
    }
}

pub fn home_context_menu(cx: &Cx, screen_w: f32, screen_h: f32) -> Vec<Frame<Action>> {
    let mut dismiss_hit = row([])
        .size(screen_w, screen_h)
        .on(Gesture::Click, Action::Dismiss)
        .on(Gesture::Right, Action::Dismiss);
    dismiss_hit.label = Some(t!("Đóng menu", "Close menu").into());
    let dim = make_frame(
        Key::of("home-menu-backdrop"),
        RectF { x: 0.0, y: 0.0, w: screen_w, h: screen_h },
        Fill::Color(BLACK.alpha(0.08)),
        0.0,
        Shadow::None,
        dismiss_hit,
    );

    let target = cx.app.home.context_menu.as_ref().unwrap_or(&HomeMenuTarget::Empty);
    let menu_w = 276.0_f32.min((screen_w - 32.0).max(220.0));
    let inner_w = menu_w - 16.0;
    let sep = || blank(inner_w, 1.0).bg(WHITE.alpha(0.11));
    let item = |ic: &'static str, lbl: &str, action: Action| -> Node<Action> {
        let lbl = lbl.to_string();
        row([
            icon(ic, 15.0).color(MUTED),
            ellipsis(&lbl, 13.0, 500).color(WHITE).grow(),
        ])
        .size(inner_w, 36.0)
        .gap(10.0)
        .pad(10.0, 0.0, 10.0, 0.0)
        .radius(10.0)
        .hover(WHITE.alpha(0.12))
        .align(Align::Center)
        .button(lbl, action)
    };
    let danger_item = |ic: &'static str, lbl: &'static str, action: Action| -> Node<Action> {
        row([
            icon(ic, 15.0).color(BAD),
            ellipsis(lbl, 13.0, 500).color(BAD).grow(),
        ])
        .size(inner_w, 36.0)
        .gap(10.0)
        .pad(10.0, 0.0, 10.0, 0.0)
        .radius(10.0)
        .hover(BAD.alpha(0.16))
        .align(Align::Center)
        .button(lbl, action)
    };

    let cfg = &cx.app.config.home;
    let editing = cx.app.home.editing;
    let page_count = cfg.pages.len().max(1);
    let cur_page = cx.app.home.page.min(page_count - 1);

    let mut rows: Vec<Node<Action>> = Vec::new();
    match target {
        HomeMenuTarget::Empty => {
            rows.push(item(
                if editing { "f-checkmark" } else { "f-layer" },
                if editing { t!("Hoàn tất chỉnh sửa", "Done editing") } else { t!("Chỉnh sửa màn hình", "Edit Home screen") },
                Action::Home(Do::ToggleEdit(!editing)),
            ));
            rows.push(item("f-puzzle-piece", t!("Thêm tiện ích", "Add widgets"), Action::Open(Place::WidgetPicker)));
            rows.push(item(
                "f-image",
                t!("Hình nền & Phong cách", "Wallpaper & Style"),
                Action::Open(Place::Card(Card::Walls(WallTab::Art))),
            ));
            rows.push(sep());
            rows.push(item("f-add", t!("Thêm trang mới", "Add new page"), Action::Home(Do::AddPage)));
            if page_count > 1 {
                rows.push(danger_item(
                    "f-delete",
                    t!("Xóa trang hiện tại", "Delete current page"),
                    Action::Home(Do::RemovePage(cur_page)),
                ));
            }
            rows.push(item(
                "f-sparkle",
                &tf!("Hiệu ứng: {}", "Transition: {}", cfg.transition.name()),
                Action::Home(Do::CycleTransition),
            ));
            rows.push(item("f-apps", t!("Mở Ngăn ứng dụng", "Open App drawer"), Action::Open(Place::Drawer)));
            rows.push(sep());
            rows.push(item(
                if cfg.lock_layout { "f-lock-open" } else { "f-lock-closed" },
                if cfg.lock_layout { t!("Mở khóa bố cục", "Unlock layout") } else { t!("Khóa bố cục", "Lock layout") },
                Action::Home(Do::ToggleLockLayout(!cfg.lock_layout)),
            ));
            rows.push(item("f-settings", t!("Cài đặt Màn hình chính", "Home settings"), Action::Open(Place::HomeSettings)));
            rows.push(item("f-desktop", t!("Cài đặt Windows", "Windows Settings"), Action::Sys(Sys::Settings)));
        }
        HomeMenuTarget::App(id) => {
            let name = app_display_name(cx, id);
            let pinned = cx
                .app
                .config
                .apps
                .pinned
                .as_deref()
                .is_some_and(|p| p.iter().any(|x| x == id));
            rows.push(
                row([
                    app_pic(cx, id, name, 28.0, 8.0),
                    ellipsis(name, 13.5, 600).color(WHITE).grow(),
                ])
                .w(Len::Px(inner_w))
                .h(Len::Px(40.0))
                .gap(10.0)
                .pad(10.0, 0.0, 8.0, 0.0)
                .align(Align::Center),
            );
            rows.push(sep());
            rows.push(item("f-open", t!("Mở", "Open"), Action::AppOpen(id.clone())));
            rows.push(item("f-shield-checkmark", t!("Chạy quản trị", "Run as administrator"), Action::AppVerb(id.clone(), Verb::Admin)));
            rows.push(item("f-folder-open", t!("Mở vị trí file", "Open file location"), Action::AppVerb(id.clone(), Verb::Location)));
            rows.push(item(
                if pinned { "f-pin-off" } else { "f-pin" },
                if pinned { t!("Bỏ ghim khỏi Thanh", "Unpin from bar") } else { t!("Ghim lên Thanh", "Pin to bar") },
                Action::AppPin(id.clone(), !pinned),
            ));
            rows.push(sep());
            rows.push(item("f-folder", t!("Chọn để gộp thư mục", "Select to group folder"), Action::Home(Do::SelectAndEdit(id.clone()))));
            rows.push(item("f-arrow-up", t!("Đưa lên trước", "Move earlier"), Action::Home(Do::MoveItemOrder(id.clone(), -1))));
            rows.push(item("f-arrow-down", t!("Đưa ra sau", "Move later"), Action::Home(Do::MoveItemOrder(id.clone(), 1))));
            if cur_page > 0 {
                rows.push(item("f-chevron-left", t!("Chuyển trang trước", "Move to previous page"), Action::Home(Do::MoveItemPage(id.clone(), -1))));
            }
            if cur_page + 1 >= page_count {
                rows.push(item("f-add", t!("Chuyển sang trang mới", "Move to new page"), Action::Home(Do::MoveItemPage(id.clone(), 1))));
            } else {
                rows.push(item("f-chevron-right", t!("Chuyển trang kế", "Move to next page"), Action::Home(Do::MoveItemPage(id.clone(), 1))));
            }
            rows.push(sep());
            rows.push(danger_item("f-subtract", t!("Gỡ khỏi Màn hình chính", "Remove from Home"), Action::Home(Do::RemoveItem(id.clone()))));
            rows.push(danger_item("f-delete", t!("Gỡ cài đặt", "Uninstall"), Action::AppVerb(id.clone(), Verb::Uninstall)));
        }
        HomeMenuTarget::Folder(fid) => {
            let (fname, fstyle) = HomeState::find_folder(&cx.app.config.home, fid)
                .map(|(_, n, s, _)| (n.to_string(), s))
                .unwrap_or_else(|| (t!("Thư mục", "Folder").to_string(), FolderStyle::Large));
            rows.push(
                row([
                    icon("f-folder", 20.0).color(cx.theme().accent_light),
                    ellipsis(&fname, 13.5, 600).color(WHITE).grow(),
                ])
                .w(Len::Px(inner_w))
                .h(Len::Px(38.0))
                .gap(10.0)
                .pad(10.0, 0.0, 8.0, 0.0)
                .align(Align::Center),
            );
            rows.push(sep());
            rows.push(item("f-folder-open", t!("Mở thư mục", "Open folder"), Action::Home(Do::OpenFolder(fid.clone()))));
            rows.push(item("f-text-t", t!("Đổi tên", "Rename"), Action::Home(Do::OpenFolderRename(fid.clone()))));
            rows.push(item("f-add", t!("Thêm ứng dụng", "Add apps"), Action::Home(Do::OpenFolderAdd(fid.clone()))));
            rows.push(item(
                "f-scale-fill",
                if fstyle == FolderStyle::Large {
                    t!("Thu gọn 1×1", "Shrink to 1×1")
                } else {
                    t!("Phóng to 2×2", "Expand to 2×2")
                },
                Action::Home(Do::ToggleFolderStyle(fid.clone())),
            ));
            rows.push(item("f-open", t!("Bung ra Màn hình chính", "Unwrap to Home"), Action::Home(Do::FolderUnwrap(fid.clone()))));
            if cur_page > 0 {
                rows.push(item("f-chevron-left", t!("Chuyển trang trước", "Move to previous page"), Action::Home(Do::MoveItemPage(fid.clone(), -1))));
            }
            if cur_page + 1 >= page_count {
                rows.push(item("f-add", t!("Chuyển sang trang mới", "Move to new page"), Action::Home(Do::MoveItemPage(fid.clone(), 1))));
            } else {
                rows.push(item("f-chevron-right", t!("Chuyển trang kế", "Move to next page"), Action::Home(Do::MoveItemPage(fid.clone(), 1))));
            }
            rows.push(sep());
            rows.push(danger_item("f-delete", t!("Xóa thư mục", "Delete folder"), Action::Home(Do::RemoveItem(fid.clone()))));
        }
        HomeMenuTarget::Widget { id, kind } => {
            rows.push(
                row([
                    icon(widget_icon(*kind), 18.0).color(cx.theme().accent_light),
                    ellipsis(kind.name(), 13.5, 600).color(WHITE).grow(),
                ])
                .w(Len::Px(inner_w))
                .h(Len::Px(38.0))
                .gap(10.0)
                .pad(10.0, 0.0, 8.0, 0.0)
                .align(Align::Center),
            );
            rows.push(sep());
            if let Some(detail) = widget_detail_action(*kind) {
                rows.push(item("f-open", t!("Mở chi tiết", "Open details"), detail));
            }
            rows.push(item("f-arrow-up", t!("Đưa lên trước", "Move earlier"), Action::Home(Do::MoveItemOrder(id.clone(), -1))));
            rows.push(item("f-arrow-down", t!("Đưa ra sau", "Move later"), Action::Home(Do::MoveItemOrder(id.clone(), 1))));
            if cur_page > 0 {
                rows.push(item("f-chevron-left", t!("Chuyển trang trước", "Move to previous page"), Action::Home(Do::MoveItemPage(id.clone(), -1))));
            }
            if cur_page + 1 >= page_count {
                rows.push(item("f-add", t!("Chuyển sang trang mới", "Move to new page"), Action::Home(Do::MoveItemPage(id.clone(), 1))));
            } else {
                rows.push(item("f-chevron-right", t!("Chuyển trang kế", "Move to next page"), Action::Home(Do::MoveItemPage(id.clone(), 1))));
            }
            rows.push(sep());
            rows.push(item("f-puzzle-piece", t!("Thêm tiện ích khác", "Add more widgets"), Action::Open(Place::WidgetPicker)));
            rows.push(item("f-layer", t!("Chỉnh sửa màn hình", "Edit Home screen"), Action::Home(Do::ToggleEdit(true))));
            rows.push(danger_item("f-delete", t!("Gỡ tiện ích", "Remove widget"), Action::Home(Do::RemoveItem(id.clone()))));
        }
    }

    let (safe_top, safe_bottom) = safe_bounds(cx);
    let max_h = (screen_h - safe_top - safe_bottom - 24.0).max(180.0);
    let col_body = col(rows).w(Len::Px(menu_w)).pad(8.0, 8.0, 8.0, 8.0).gap(2.0);
    let raw_h = layout(cx.ink, &col_body, menu_w, f32::INFINITY).rect.h;
    let menu_h = raw_h.min(max_h);
    let content = if raw_h > max_h {
        col_body.size(menu_w, menu_h).key(Key::of("home-menu-scroll"), Motion::Slide).scroll()
    } else {
        col_body
    };

    let (pref_x, pref_y) = cx
        .app
        .home
        .menu_at
        .unwrap_or(((screen_w - menu_w) * 0.5, (screen_h - menu_h) * 0.5));
    let x = pref_x.clamp(16.0, (screen_w - menu_w - 16.0).max(16.0));
    let y = pref_y.clamp(safe_top + 12.0, (screen_h - safe_bottom - menu_h - 12.0).max(safe_top + 12.0));
    let card = decorate(
        cx,
        make_frame(
            Key::of("home-menu-card"),
            RectF { x, y, w: menu_w, h: menu_h },
            sheet_fill(cx),
            18.0,
            Shadow::Large,
            content,
        ),
        true,
    );

    vec![dim, card]
}

fn folder_rename_type(s: String) -> Action {
    Action::Home(Do::FolderRenameType(s))
}

fn folder_rename_submit(_: String) -> Action {
    Action::Home(Do::FolderRenameSave)
}

fn folder_rename_nav(n: Nav) -> Option<Action> {
    match n {
        Nav::Enter { .. } => Some(Action::Home(Do::FolderRenameSave)),
        _ => None,
    }
}

fn folder_pick_type(s: String) -> Action {
    Action::Home(Do::FolderAddSearch(s))
}

fn folder_pick_submit(s: String) -> Action {
    Action::Home(Do::FolderAddSearch(s))
}

fn widget_picker_type(s: String) -> Action {
    Action::Home(Do::WidgetPickerType(s))
}

fn widget_picker_submit(s: String) -> Action {
    Action::Home(Do::WidgetPickerType(s))
}

fn widget_picker_nav(_: Nav) -> Option<Action> {
    None
}

fn folder_pick_nav(_: Nav) -> Option<Action> {
    None
}

pub fn folder_overlay(cx: &Cx, folder_id: &str, screen_w: f32, screen_h: f32) -> Vec<Frame<Action>> {
    let Some((_, folder_name, _, app_ids)) = HomeState::find_folder(&cx.app.config.home, folder_id) else {
        return vec![backdrop(cx, "folder-backdrop", screen_w, screen_h)];
    };

    let (safe_top, safe_bottom) = safe_bounds(cx);
    let avail_h = (screen_h - safe_top - safe_bottom - 48.0).max(240.0);
    let card_w = (screen_w - 64.0).clamp(440.0, 520.0).min((screen_w - 2.0 * EDGE).max(280.0));
    let max_h = 580.0_f32.min(avail_h);
    let pad_x = 24.0;
    let pad_y = 20.0;
    let inner_w = card_w - 2.0 * pad_x;
    let home = &cx.app.home;
    let locked = cx.app.config.home.lock_layout;

    let header = if home.folder_renaming {
        let input = Node::new(Kind::Input {
            hint: t!("Tên thư mục", "Folder name").into(),
            style: TextStyle::new(18.0, 600),
            make: folder_rename_submit,
            live: Some(Live {
                value: home.folder_draft.clone(),
                turn: home.folder_refill,
                typed: folder_rename_type,
                nav: folder_rename_nav,
            }),
            secret: false,
        })
        .key(Key::of("folder-rename-input"), Motion::Slide)
        .grow()
        .h(Len::Px(36.0))
        .align(Align::Center);
        let input_box = row([input])
            .grow()
            .h(Len::Px(38.0))
            .pad(12.0, 0.0, 12.0, 0.0)
            .bg(WHITE.alpha(0.10))
            .radius(12.0)
            .align(Align::Center);
        let accent = cx.theme().accent;
        let save = row([icon("f-checkmark", 16.0).color(ink_on(accent))])
            .size(32.0, 32.0)
            .center()
            .radius(16.0)
            .bg(accent)
            .hover(cx.theme().accent_light)
            .button(t!("Lưu tên thư mục", "Save folder name"), Action::Home(Do::FolderRenameSave));
        let cancel = row([icon("f-dismiss", 15.0).color(WHITE)])
            .size(32.0, 32.0)
            .center()
            .radius(16.0)
            .bg(WHITE.alpha(0.10))
            .hover(WHITE.alpha(0.18))
            .button(t!("Hủy đổi tên", "Cancel rename"), Action::Home(Do::FolderRenameCancel));
        row([input_box, save, cancel]).w(Len::Px(inner_w)).h(Len::Px(40.0)).gap(8.0).align(Align::Center)
    } else {
        let mut title_kids = vec![ellipsis(folder_name, 20.0, 600).color(WHITE).max_w(inner_w - 220.0)];
        if !locked {
            title_kids.push(icon("f-text-t", 14.0).color(MUTED));
        }
        let title_btn = row(title_kids)
            .h(Len::Px(36.0))
            .gap(6.0)
            .pad(8.0, 0.0, 8.0, 0.0)
            .radius(10.0)
            .hover(WHITE.alpha(0.08))
            .align(Align::Center)
            .button(t!("Đổi tên thư mục", "Rename folder"), Action::Home(Do::FolderRenameStart));
        let mut right_items = Vec::new();
        if !app_ids.is_empty() && !locked {
            let unwrap_btn = row([text(t!("Bung ra", "Unwrap"), 12.5, 600).color(MUTED)])
                .h(Len::Px(32.0))
                .pad(12.0, 0.0, 12.0, 0.0)
                .radius(10.0)
                .bg(WHITE.alpha(0.08))
                .hover(WHITE.alpha(0.16))
                .center()
                .button(t!("Bung thư mục ra Màn hình chính", "Unwrap folder to Home"), Action::Home(Do::FolderUnwrap(folder_id.into())));
            right_items.push(unwrap_btn);
        }
        right_items.push(close_button(WHITE.alpha(0.18), WHITE));
        row([title_btn, space(), row(right_items).gap(8.0).align(Align::Center)])
            .w(Len::Px(inner_w))
            .h(Len::Px(40.0))
            .align(Align::Center)
    };

    let body_max_h = (max_h - 2.0 * pad_y - 40.0 - 14.0).max(160.0);
    let body = if home.folder_adding {
        folder_add_body(cx, folder_id, app_ids, inner_w, body_max_h)
    } else {
        folder_grid_body(cx, folder_id, app_ids, locked, inner_w, body_max_h)
    };

    let card_content = col([header, blank(1.0, 14.0), body])
        .w(Len::Px(card_w))
        .pad(pad_x, pad_y, pad_x, pad_y);

    let natural_h = layout(cx.ink, &card_content, card_w, f32::INFINITY).rect.h;
    let card_h = natural_h.min(max_h);
    let card_rect = RectF {
        x: (screen_w - card_w) * 0.5,
        y: (safe_top + (screen_h - safe_top - safe_bottom - card_h) * 0.5).max(safe_top + 12.0),
        w: card_w,
        h: card_h,
    };

    let card_frame = decorate(
        cx,
        make_frame(
            Key::at("folder-card", folder_id),
            card_rect,
            sheet_fill(cx),
            32.0,
            Shadow::Large,
            card_content,
        ),
        true,
    );

    vec![backdrop(cx, "folder-backdrop", screen_w, screen_h), card_frame]
}

fn folder_grid_body(
    cx: &Cx,
    folder_id: &str,
    app_ids: &[String],
    locked: bool,
    inner_w: f32,
    max_h: f32,
) -> Node<Action> {
    let cell_w = ((inner_w - (FOLDER_COLS as f32 - 1.0) * FOLDER_CELL_GAP) / FOLDER_COLS as f32).floor();
    let cell_h = 104.0;
    let mut tiles: Vec<Node<Action>> = app_ids
        .iter()
        .map(|app_id| {
            let name = app_display_name(cx, app_id);
            let icon_node = app_pic(cx, app_id, name, FOLDER_ICON_SZ, 14.0);
            let main_btn = col([
                icon_node,
                blank(1.0, 6.0),
                row([ellipsis(name, 12.0, 500).color(WHITE).max_w(cell_w - 8.0)]).center(),
            ])
            .size(cell_w, cell_h)
            .pad(4.0, 14.0, 4.0, 6.0)
            .radius(16.0)
            .hover(WHITE.alpha(0.09))
            .align(Align::Center)
            .button(name, Action::AppOpen(app_id.clone()));

            if locked {
                main_btn
            } else {
                let remove_badge = row([
                    stack([
                        row([icon("f-subtract", 11.0).color(WHITE)])
                            .size(20.0, 20.0)
                            .center()
                            .radius(10.0)
                            .bg(Color::rgb(0x454a56).alpha(0.96)),
                        shape(UiShape::Edge { width: 1.0, value: 1.0, color: WHITE.alpha(0.28) }, Len::Px(20.0), Len::Px(20.0))
                            .radius(10.0),
                    ])
                    .size(20.0, 20.0),
                ])
                .size(28.0, 28.0)
                .center()
                .hover(Color::rgb(0xd94848))
                .radius(14.0)
                .button(
                    tf!("Gỡ {} khỏi thư mục", "Remove {} from folder", name),
                    Action::Home(Do::FolderRemoveApp(folder_id.into(), app_id.clone())),
                );
                let badge_pos = row([space(), remove_badge]).w(Len::Px(cell_w)).pad(0.0, 0.0, 0.0, 0.0);
                stack([main_btn, badge_pos]).size(cell_w, cell_h)
            }
        })
        .collect();

    if !locked {
        let add_box = row([icon("f-add", 22.0).color(WHITE.alpha(0.85))])
            .size(FOLDER_ICON_SZ, FOLDER_ICON_SZ)
            .center()
            .bg(WHITE.alpha(0.10))
            .radius(14.0);
        let add_tile = col([
            add_box,
            blank(1.0, 6.0),
            row([ellipsis(t!("Thêm ứng dụng", "Add apps"), 12.0, 500).color(MUTED).max_w(cell_w - 8.0)]).center(),
        ])
        .size(cell_w, cell_h)
        .pad(4.0, 14.0, 4.0, 6.0)
        .radius(16.0)
        .hover(WHITE.alpha(0.09))
        .align(Align::Center)
        .button(t!("Thêm ứng dụng vào thư mục", "Add apps to folder"), Action::Home(Do::FolderAddToggle));
        tiles.push(add_tile);
    }

    let mut rows_nodes = Vec::new();
    for chunk in tiles.chunks(FOLDER_COLS) {
        let mut r: Vec<Node<Action>> = chunk.to_vec();
        while r.len() < FOLDER_COLS {
            r.push(blank(cell_w, cell_h));
        }
        rows_nodes.push(row(r).gap(FOLDER_CELL_GAP).align(Align::Start));
    }

    let grid = col(rows_nodes).w(Len::Px(inner_w)).gap(8.0);
    let natural = layout(cx.ink, &grid, inner_w, f32::INFINITY).rect.h;
    if natural > max_h {
        let scroll_h = (max_h - 40.0).max(120.0);
        let scrolled = grid.size(inner_w, scroll_h).key(Key::at("folder-grid-scroll", folder_id), Motion::Slide).scroll();
        let footer = row([space(), scroll_pair_buttons()]).w(Len::Px(inner_w)).h(Len::Px(32.0)).align(Align::Center);
        col([scrolled, blank(1.0, 8.0), footer]).w(Len::Px(inner_w))
    } else {
        grid
    }
}

fn folder_add_body(
    cx: &Cx,
    folder_id: &str,
    existing: &[String],
    inner_w: f32,
    max_h: f32,
) -> Node<Action> {
    let home = &cx.app.home;
    let q = search::bare(&home.folder_pick_query);
    let candidates: Vec<&Installed> = cx
        .app
        .start
        .visible_apps()
        .filter(|a| !existing.contains(&a.id))
        .filter(|a| q.is_empty() || search::bare(&a.name).contains(&q) || search::bare(&a.exe).contains(&q))
        .collect();

    let search_input = Node::new(Kind::Input {
        hint: t!("Tìm ứng dụng để thêm...", "Search apps to add...").into(),
        style: TextStyle::new(13.5, 500),
        make: folder_pick_submit,
        live: Some(Live {
            value: home.folder_pick_query.clone(),
            turn: home.folder_pick_refill,
            typed: folder_pick_type,
            nav: folder_pick_nav,
        }),
        secret: false,
    })
    .key(Key::of("folder-pick-input"), Motion::Slide)
    .grow()
    .h(Len::Px(36.0))
    .align(Align::Center);

    let search_bar = row([icon("f-search", 15.0).color(MUTED), search_input])
        .w(Len::Px(inner_w))
        .h(Len::Px(38.0))
        .gap(10.0)
        .pad(12.0, 0.0, 12.0, 0.0)
        .bg(WHITE.alpha(0.08))
        .radius(12.0)
        .align(Align::Center);

    let list_max_h = (max_h - 38.0 - 12.0 - 44.0 - 12.0).max(120.0);
    let list_node = if candidates.is_empty() {
        row([text(t!("Không có ứng dụng phù hợp", "No matching apps"), 13.0, 500).color(MUTED)])
            .w(Len::Px(inner_w))
            .h(Len::Px(72.0))
            .center()
    } else {
        let items: Vec<Node<Action>> = candidates
            .into_iter()
            .map(|app| {
                let staged = home.folder_pick_staged.contains(&app.id);
                let accent = cx.theme().accent;
                let check = if staged {
                    row([icon("f-checkmark", 13.0).color(ink_on(accent))])
                        .size(22.0, 22.0)
                        .center()
                        .bg(accent)
                        .radius(11.0)
                } else {
                    blank(22.0, 22.0).bg(WHITE.alpha(0.10)).radius(11.0)
                };
                row([
                    app_pic(cx, &app.id, &app.name, 28.0, 8.0),
                    ellipsis(&app.name, 13.5, 500).color(WHITE).grow(),
                    check,
                ])
                .w(Len::Px(inner_w))
                .h(Len::Px(44.0))
                .gap(12.0)
                .pad(10.0, 0.0, 10.0, 0.0)
                .radius(12.0)
                .bg(if staged { WHITE.alpha(0.11) } else { WHITE.alpha(0.0) })
                .hover(WHITE.alpha(0.10))
                .align(Align::Center)
                .button(&app.name, Action::Home(Do::FolderAddStage(app.id.clone())))
            })
            .collect();
        let col_items = col(items).w(Len::Px(inner_w)).gap(2.0);
        let natural = layout(cx.ink, &col_items, inner_w, f32::INFINITY).rect.h;
        if natural > list_max_h {
            col_items.size(inner_w, list_max_h).key(Key::of("folder-pick-scroll"), Motion::Slide).scroll()
        } else {
            col_items
        }
    };

    let staged_count = home.folder_pick_staged.len();
    let cancel_btn = row([text(t!("Hủy", "Cancel"), 13.0, 600).color(WHITE)])
        .h(Len::Px(34.0))
        .pad(16.0, 0.0, 16.0, 0.0)
        .bg(WHITE.alpha(0.10))
        .hover(WHITE.alpha(0.18))
        .radius(10.0)
        .center()
        .button(t!("Hủy thêm ứng dụng", "Cancel adding apps"), Action::Home(Do::FolderAddToggle));
    let confirm_label = if staged_count > 0 {
        tf!("Thêm ({})", "Add ({})", staged_count)
    } else {
        t!("Thêm", "Add").into()
    };
    let accent = cx.theme().accent;
    let confirm_btn = row([text(&confirm_label, 13.0, 600).color(if staged_count > 0 { ink_on(accent) } else { MUTED })])
        .h(Len::Px(34.0))
        .pad(16.0, 0.0, 16.0, 0.0)
        .bg(if staged_count > 0 { accent } else { WHITE.alpha(0.08) })
        .hover(if staged_count > 0 { cx.theme().accent_light } else { WHITE.alpha(0.12) })
        .radius(10.0)
        .center()
        .button(confirm_label, Action::Home(Do::FolderAddConfirm(folder_id.into())));

    let actions = row([space(), cancel_btn, confirm_btn])
        .w(Len::Px(inner_w))
        .h(Len::Px(40.0))
        .gap(8.0)
        .align(Align::Center);

    col([search_bar, blank(1.0, 10.0), list_node, blank(1.0, 10.0), actions]).w(Len::Px(inner_w))
}

fn widget_icon(kind: HomeWidgetKind) -> &'static str {
    match kind {
        HomeWidgetKind::ClockLarge => "f-clock",
        HomeWidgetKind::WeatherCard => "f-weather-partly-cloudy-day",
        HomeWidgetKind::MusicCard => "f-play",
        HomeWidgetKind::NotesCard => "f-document",
        HomeWidgetKind::SystemCard => "f-desktop-pulse",
        HomeWidgetKind::FocusCard => "f-timer",
        HomeWidgetKind::CalendarCard => "f-calendar-ltr",
        HomeWidgetKind::QuotaCard => "f-sparkle",
        HomeWidgetKind::QuickClean => "f-broom",
        HomeWidgetKind::QuickLock => "f-lock-closed",
        HomeWidgetKind::QuickWifi => "f-wifi-1",
        HomeWidgetKind::QuickNight => "f-weather-moon",
        HomeWidgetKind::SuggestedApps => "f-apps",
        HomeWidgetKind::StorageCard => "f-hard-drive",
        HomeWidgetKind::NetworkCard => "f-globe",
        HomeWidgetKind::VolumeCard => "f-speaker-2",
        HomeWidgetKind::ClipboardCard => "f-clipboard",
        HomeWidgetKind::QuickSnap => "f-screenshot",
        HomeWidgetKind::QuickBluetooth => "f-bluetooth",
    }
}

fn widget_live_preview(cx: &Cx, kind: HomeWidgetKind) -> String {
    match kind {
        HomeWidgetKind::ClockLarge => {
            let c = cx.app.clock;
            format!("{:02}:{:02}", c.hour, c.minute)
        }
        HomeWidgetKind::SystemCard => {
            let s = cx.app.sample;
            format!("CPU {}% · RAM {}%", s.cpu, s.ram.percent())
        }
        HomeWidgetKind::MusicCard => {
            cx.app
                .media
                .as_ref()
                .map(|m| m.title.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| t!("Chưa phát nhạc", "Nothing playing").into())
        }
        HomeWidgetKind::NotesCard => {
            let open = cx.app.saved.todos.iter().filter(|t| !t.done).count();
            if open == 0 {
                t!("Không có việc cần làm", "No pending tasks").into()
            } else {
                tf!("{} việc cần làm", "{} pending tasks", open)
            }
        }
        HomeWidgetKind::FocusCard => {
            if let Some(t) = &cx.app.saved.timer {
                let left = t.ends_at.saturating_sub(cx.app.unix()).max(0);
                format!("{:02}:{:02}", left / 60, left % 60)
            } else {
                t!("Sẵn sàng 25:00", "Ready 25:00").into()
            }
        }
        HomeWidgetKind::CalendarCard => {
            let c = cx.app.clock;
            format!("{:02}/{:02}/{}", c.day.max(1), c.month.max(1), c.year.max(2026))
        }
        HomeWidgetKind::QuotaCard => {
            if cx.app.quotas.is_empty() {
                t!("Chưa có dữ liệu hạn mức", "No quota data yet").into()
            } else {
                tf!("{} dịch vụ đang theo dõi", "{} services tracked", cx.app.quotas.len())
            }
        }
        HomeWidgetKind::QuickWifi => {
            if cx.app.control.radios.wifi.unwrap_or(false) {
                t!("Đang bật", "On").into()
            } else {
                t!("Đang tắt", "Off").into()
            }
        }
        HomeWidgetKind::QuickNight => {
            if cx.app.control.power.night.unwrap_or(false) {
                t!("Đang bật", "On").into()
            } else {
                t!("Đang tắt", "Off").into()
            }
        }
        HomeWidgetKind::WeatherCard => {
            if let Some(w) = cx.app.widgets.online.weather.as_ref().and_then(|r| r.forecast.as_ref()) {
                format!("{:.0}°C · {}%", w.temp, w.humidity)
            } else {
                t!("Dữ liệu thời tiết trực tiếp", "Live weather data").into()
            }
        }
        HomeWidgetKind::QuickClean => t!("Dọn nhanh bộ nhớ", "Quick memory cleanup").into(),
        HomeWidgetKind::QuickLock => t!("Khóa màn hình Windows", "Lock Windows screen").into(),
        HomeWidgetKind::SuggestedApps => {
            let n = cx.app.recommended_apps(4).len();
            if n == 0 {
                t!("Gợi ý theo tần suất mở", "Sorted by usage").into()
            } else {
                tf!("{} ứng dụng đề xuất", "{} suggested apps", n)
            }
        }
        HomeWidgetKind::StorageCard => {
            if let Some(d) = cx.app.widgets.machine.drives.first() {
                let gb = d.free as f64 / 1_073_741_824.0;
                tf!("{} còn {:.0} GB", "{} {:.0} GB free", d.letter, gb)
            } else {
                t!("Dung lượng ổ đĩa trực tiếp", "Live drive usage").into()
            }
        }
        HomeWidgetKind::NetworkCard => {
            if let Some(net) = &cx.app.widgets.machine.net {
                let down = net.down as f64 / 1_048_576.0;
                let up = net.up as f64 / 1_048_576.0;
                format!("↓ {down:.1} · ↑ {up:.1} MB/s")
            } else {
                t!("Tốc độ mạng trực tiếp", "Live network speed").into()
            }
        }
        HomeWidgetKind::VolumeCard => {
            let v = cx.app.volume;
            if v.muted || v.level == 0 {
                t!("Đang tắt tiếng", "Muted").into()
            } else {
                tf!("Âm lượng {}%", "Volume {}%", v.level)
            }
        }
        HomeWidgetKind::ClipboardCard => {
            let n = cx.app.coding.clips.len();
            if n == 0 {
                t!("Kho tạm đang trống", "Clipboard is empty").into()
            } else {
                tf!("{} mục gần đây", "{} recent items", n)
            }
        }
        HomeWidgetKind::QuickSnap => t!("Chụp vùng & OCR nhanh", "Quick capture & OCR").into(),
        HomeWidgetKind::QuickBluetooth => {
            if cx.app.control.radios.bluetooth.unwrap_or(false) {
                t!("Đang bật", "On").into()
            } else {
                t!("Đang tắt", "Off").into()
            }
        }
    }
}

pub fn widget_picker(cx: &Cx, screen_w: f32, screen_h: f32) -> Vec<Frame<Action>> {
    let (safe_top, safe_bottom) = safe_bounds(cx);
    let sheet_w = 880.0_f32.min((screen_w - 48.0).max(320.0));
    let sheet_h = 680.0_f32.min((screen_h - safe_top - safe_bottom - 40.0).max(320.0));
    let pad_x = 24.0;
    let pad_y = 20.0;
    let inner_w = sheet_w - 2.0 * pad_x;
    let locked = cx.app.config.home.lock_layout;
    let head_h = 56.0;
    let home = &cx.app.home;
    let q = search::bare(&home.picker_query);
    let active_cat = home.picker_cat;
    let accent = cx.theme().accent;

    let page_count = cx.app.config.home.pages.len().max(1);
    let cur_page = home.page.min(page_count - 1);
    let subtitle = tf!(
        "Trang {}/{} · Tự đặt vào trang còn chỗ nếu trang hiện tại đầy",
        "Page {}/{} · Places on a page with space if full",
        cur_page + 1,
        page_count
    );

    let head = row([
        col([
            ellipsis(t!("Thêm tiện ích", "Add widgets"), 20.0, 600).color(WHITE),
            blank(1.0, 2.0),
            ellipsis(subtitle, 12.5, 500).color(MUTED),
        ])
        .grow(),
        scroll_pair_buttons(),
        close_button(WHITE.alpha(0.18), WHITE),
    ])
    .w(Len::Px(inner_w))
    .h(Len::Px(head_h))
    .gap(10.0)
    .align(Align::Center);

    let search_input = Node::new(Kind::Input {
        hint: t!("Tìm tiện ích...", "Search widgets...").into(),
        style: TextStyle::new(13.5, 500),
        make: widget_picker_submit,
        live: Some(Live {
            value: home.picker_query.clone(),
            turn: home.picker_refill as u32,
            typed: widget_picker_type,
            nav: widget_picker_nav,
        }),
        secret: false,
    })
    .color(WHITE)
    .key(Key::of("widget-picker-input"), Motion::Slide)
    .grow()
    .h(Len::Px(34.0))
    .align(Align::Center);

    let mut search_kids = vec![icon("f-search", 15.0).color(MUTED), search_input];
    if !home.picker_query.is_empty() {
        search_kids.push(
            row([icon("f-dismiss", 13.0).color(WHITE)])
                .size(28.0, 28.0)
                .center()
                .radius(14.0)
                .hover(WHITE.alpha(0.16))
                .button(t!("Xóa tìm kiếm", "Clear search"), Action::Home(Do::WidgetPickerClear)),
        );
    }
    let search_box = stack([
        blank(inner_w, 36.0).bg(WHITE.alpha(0.08)).radius(12.0),
        border_overlay(inner_w, 36.0, 12.0, WHITE.alpha(0.12)),
        row(search_kids).size(inner_w, 36.0).gap(8.0).pad(12.0, 0.0, 6.0, 0.0).align(Align::Center),
    ])
    .size(inner_w, 36.0);

    let mut cat_pills = Vec::with_capacity(WidgetCategory::ALL.len() + 1);
    let all_on = active_cat.is_none();
    cat_pills.push(
        row([text(t!("Tất cả", "All"), 12.0, 600).color(if all_on { ink_on(accent) } else { WHITE })])
            .h(Len::Px(30.0))
            .pad(11.0, 0.0, 11.0, 0.0)
            .bg(if all_on { accent } else { WHITE.alpha(0.08) })
            .hover(if all_on { accent.alpha(0.86) } else { WHITE.alpha(0.16) })
            .radius(15.0)
            .center()
            .button(t!("Tất cả danh mục", "All categories"), Action::Home(Do::WidgetPickerCat(None))),
    );
    for cat in WidgetCategory::ALL {
        let on = active_cat == Some(cat);
        cat_pills.push(
            row([text(cat.name(), 12.0, 600).color(if on { ink_on(accent) } else { WHITE })])
                .h(Len::Px(30.0))
                .pad(11.0, 0.0, 11.0, 0.0)
                .bg(if on { accent } else { WHITE.alpha(0.08) })
                .hover(if on { accent.alpha(0.86) } else { WHITE.alpha(0.16) })
                .radius(15.0)
                .center()
                .button(cat.name(), Action::Home(Do::WidgetPickerCat(Some(cat)))),
        );
    }
    let cat_row = row(cat_pills).w(Len::Px(inner_w)).h(Len::Px(30.0)).gap(6.0).align(Align::Center);
    let filter_bar = col([search_box, cat_row]).w(Len::Px(inner_w)).gap(8.0);
    let filter_h = 74.0;

    let cols = if inner_w >= 680.0 { 2 } else { 1 };
    let card_gap = 12.0;
    let tile_w = ((inner_w - (cols as f32 - 1.0) * card_gap) / cols as f32).floor();

    let mut sections = Vec::new();
    for cat in WidgetCategory::ALL {
        if active_cat.is_some() && active_cat != Some(cat) {
            continue;
        }
        let cat_bare = search::bare(cat.name());
        let kinds: Vec<HomeWidgetKind> = HomeWidgetKind::ALL
            .iter()
            .copied()
            .filter(|k| k.category() == cat)
            .filter(|k| {
                q.is_empty()
                    || search::bare(k.name()).contains(&q)
                    || search::bare(k.summary()).contains(&q)
                    || cat_bare.contains(&q)
                    || search::bare(k.size_tag()).contains(&q)
            })
            .collect();
        if kinds.is_empty() {
            continue;
        }
        let sec_head = row([
            text(cat.name(), 13.5, 600).color(MUTED),
            blank(6.0, 1.0),
            row([text(format!("{}", kinds.len()), 11.5, 600).color(MUTED)])
                .h(Len::Px(20.0))
                .pad(7.0, 0.0, 7.0, 0.0)
                .bg(WHITE.alpha(0.08))
                .radius(10.0)
                .center(),
        ])
        .align(Align::Center)
        .pad(0.0, 6.0, 0.0, 8.0);

        let cards: Vec<Node<Action>> = kinds
            .into_iter()
            .map(|kind| widget_picker_card(cx, kind, tile_w, locked).key(Key::at("wp-card", kind.key_name()), Motion::Jump))
            .collect();
        let mut grid_rows = Vec::new();
        for chunk in cards.chunks(cols) {
            let mut r = chunk.to_vec();
            while r.len() < cols {
                r.push(blank(tile_w, 96.0));
            }
            grid_rows.push(row(r).gap(card_gap).align(Align::Start));
        }
        sections.push(col([sec_head, col(grid_rows).gap(card_gap)]).w(Len::Px(inner_w)));
    }

    let scroll_h = (sheet_h - 2.0 * pad_y - head_h - 12.0 - filter_h - 12.0).max(120.0);
    let body = if sections.is_empty() {
        let clear_btn = row([text(t!("Xóa bộ lọc", "Clear filter"), 13.0, 600).color(ink_on(accent))])
            .h(Len::Px(34.0))
            .pad(16.0, 0.0, 16.0, 0.0)
            .bg(accent)
            .hover(accent.alpha(0.86))
            .radius(17.0)
            .center()
            .button(t!("Xóa bộ lọc", "Clear filter"), Action::Home(Do::WidgetPickerClear));
        col([
            icon("f-search", 26.0).color(MUTED),
            text(t!("Không tìm thấy tiện ích phù hợp", "No matching widgets found"), 14.0, 500).color(MUTED),
            blank(1.0, 4.0),
            clear_btn,
        ])
        .size(inner_w, scroll_h)
        .gap(8.0)
        .center()
    } else {
        col(sections)
            .w(Len::Px(inner_w))
            .gap(18.0)
            .size(inner_w, scroll_h)
            .key(Key::of("widget-picker-scroll"), Motion::Slide)
            .scroll()
    };

    let content = col([head, blank(1.0, 12.0), filter_bar, blank(1.0, 12.0), body])
        .w(Len::Px(sheet_w))
        .h(Len::Px(sheet_h))
        .pad(pad_x, pad_y, pad_x, pad_y);

    let rect = RectF {
        x: (screen_w - sheet_w) * 0.5,
        y: (safe_top + (screen_h - safe_top - safe_bottom - sheet_h) * 0.5).max(safe_top + 12.0),
        w: sheet_w,
        h: sheet_h,
    };

    let sheet_frame = decorate(
        cx,
        make_frame(Key::of("widget-picker-sheet"), rect, sheet_fill(cx), 28.0, Shadow::Large, content),
        true,
    );

    vec![backdrop(cx, "widget-picker-backdrop", screen_w, screen_h), sheet_frame]
}

fn widget_picker_card(cx: &Cx, kind: HomeWidgetKind, w: f32, locked: bool) -> Node<Action> {
    let card_h = 96.0;
    let icon_box = row([icon(widget_icon(kind), 19.0).color(cx.theme().accent_light)])
        .size(38.0, 38.0)
        .center()
        .bg(WHITE.alpha(0.10))
        .radius(12.0);
    let size_pill = row([text(kind.size_tag(), 11.0, 600).color(MUTED)])
        .h(Len::Px(20.0))
        .pad(7.0, 0.0, 7.0, 0.0)
        .bg(WHITE.alpha(0.09))
        .radius(6.0)
        .center();
    let preview = widget_live_preview(cx, kind);
    let (cols, rows) = grid_dims(cx.screen_w());
    let cur_page = cx.app.home.page.min(cx.app.config.home.pages.len().saturating_sub(1));
    let on_page = cx.app.config.home.pages.get(cur_page).is_some_and(|p| {
        page_has_placed_widget(p, cur_page, cx.app.config.home.auto_fill, cols, rows, kind)
    });
    let accent = cx.theme().accent;
    let action_btn = if on_page {
        row([text(t!("Gỡ", "Remove"), 12.5, 600).color(if locked { MUTED } else { WHITE })])
            .h(Len::Px(32.0))
            .pad(14.0, 0.0, 14.0, 0.0)
            .bg(if locked { WHITE.alpha(0.08) } else { BAD.alpha(0.28) })
            .hover(if locked { WHITE.alpha(0.14) } else { BAD.alpha(0.46) })
            .radius(10.0)
            .center()
            .button(
                tf!("Gỡ tiện ích {}", "Remove widget {}", kind.name()),
                Action::Home(Do::RemoveWidgetKindOnPage(kind)),
            )
    } else {
        row([text(t!("Thêm", "Add"), 12.5, 600).color(if locked { MUTED } else { ink_on(accent) })])
            .h(Len::Px(32.0))
            .pad(14.0, 0.0, 14.0, 0.0)
            .bg(if locked { WHITE.alpha(0.10) } else { accent })
            .hover(if locked { WHITE.alpha(0.15) } else { cx.theme().accent_light })
            .radius(10.0)
            .center()
            .button(tf!("Thêm tiện ích {}", "Add widget {}", kind.name()), Action::Home(Do::AddWidget(kind)))
    };

    let mut title_row = vec![ellipsis(kind.name(), 14.0, 600).color(WHITE).grow()];
    if !on_page
        && let Some(other_idx) = pilune_core::home::widget_other_page(&cx.app.config.home, cur_page, cols, rows, kind)
    {
        title_row.push(
            row([text(tf!("Trang {}", "Page {}", other_idx + 1), 11.0, 600).color(MUTED)])
                .h(Len::Px(20.0))
                .pad(7.0, 0.0, 7.0, 0.0)
                .bg(WHITE.alpha(0.09))
                .radius(6.0)
                .center(),
        );
    }
    title_row.push(size_pill);

    let info = col([
        row(title_row).gap(6.0).align(Align::Center),
        blank(1.0, 3.0),
        ellipsis(kind.summary(), 12.0, 500).color(MUTED),
        blank(1.0, 3.0),
        ellipsis(preview, 11.5, 500).color(cx.theme().accent_light.alpha(0.9)),
    ])
    .grow();

    let inner = row([icon_box, info, action_btn])
        .size(w, card_h)
        .gap(12.0)
        .pad(14.0, 12.0, 14.0, 12.0)
        .align(Align::Center);
    stack([
        blank(w, card_h).bg(WHITE.alpha(0.06)).radius(18.0),
        border_overlay(w, card_h, 18.0, WHITE.alpha(0.09)),
        inner,
    ])
    .size(w, card_h)
}

pub fn home_settings_sheet(cx: &Cx, screen_w: f32, screen_h: f32) -> Vec<Frame<Action>> {
    let cfg = &cx.app.config.home;
    let (safe_top, safe_bottom) = safe_bounds(cx);
    let sheet_w = 400.0_f32.min((screen_w - 32.0).max(280.0));
    let pad_x = 18.0;
    let pad_y = 16.0;
    let inner_w = sheet_w - 2.0 * pad_x;
    let max_h = (screen_h - safe_top - safe_bottom - 48.0).max(220.0);

    let head = row([
        text(t!("Cài đặt Màn hình chính", "Home settings"), 17.0, 600).color(WHITE).grow(),
        close_button(WHITE.alpha(0.18), WHITE),
    ])
    .w(Len::Px(inner_w))
    .h(Len::Px(36.0))
    .align(Align::Center);

    let is_default_page = cfg.default_page == cx.app.home.page;
    let rows = vec![
        settings_value_row(
            t!("Hiệu ứng chuyển tiếp", "Transition effects"),
            cfg.transition.name(),
            inner_w,
            Action::Home(Do::CycleTransition),
        ),
        settings_toggle_row(
            cx,
            t!("Đặt làm màn hình mặc định", "Set as default home"),
            is_default_page,
            inner_w,
            Action::Home(Do::SetDefaultPage),
        ),
        settings_toggle_row(
            cx,
            t!("Tìm kiếm trên Màn hình chính", "Home screen search"),
            cfg.show_search,
            inner_w,
            Action::Home(Do::ToggleSearch(!cfg.show_search)),
        ),
        settings_toggle_row(
            cx,
            t!("Ẩn tên biểu tượng", "Hide icon labels"),
            cfg.hide_labels,
            inner_w,
            Action::Home(Do::ToggleHideLabels(!cfg.hide_labels)),
        ),
        settings_toggle_row(
            cx,
            t!("Tự lấp đầy ô ứng dụng", "Fill empty spaces"),
            cfg.auto_fill,
            inner_w,
            Action::Home(Do::ToggleAutoFill(!cfg.auto_fill)),
        ),
        settings_toggle_row(
            cx,
            t!("Khóa bố trí Màn hình chính", "Lock Home screen layout"),
            cfg.lock_layout,
            inner_w,
            Action::Home(Do::ToggleLockLayout(!cfg.lock_layout)),
        ),
        settings_toggle_row(
            cx,
            t!("Ẩn biểu tượng Desktop Windows", "Hide Windows desktop icons"),
            cfg.hide_desktop_icons,
            inner_w,
            Action::Home(Do::ToggleHideDesktopIcons(!cfg.hide_desktop_icons)),
        ),
        settings_chevron_row(
            t!("Cài đặt chung & Thanh", "General & Bar settings"),
            inner_w,
            Action::Settings(settings::Do::Open(settings::Tab::Hello)),
        ),
    ];

    let rows_col = col(rows).w(Len::Px(inner_w)).gap(2.0);
    let rows_natural = layout(cx.ink, &rows_col, inner_w, f32::INFINITY).rect.h;
    let body_max_h = (max_h - 2.0 * pad_y - 36.0 - 8.0).max(120.0);
    let body = if rows_natural > body_max_h {
        rows_col.size(inner_w, body_max_h).key(Key::of("home-settings-scroll"), Motion::Slide).scroll()
    } else {
        rows_col
    };

    let content = col([head, blank(1.0, 8.0), body])
        .w(Len::Px(sheet_w))
        .pad(pad_x, pad_y, pad_x, pad_y);

    let sheet_h = layout(cx.ink, &content, sheet_w, f32::INFINITY).rect.h.min(max_h);
    let rect = RectF {
        x: (screen_w - sheet_w) * 0.5,
        y: (screen_h - safe_bottom - sheet_h - 28.0).max(safe_top + EDGE),
        w: sheet_w,
        h: sheet_h,
    };

    let sheet_frame = decorate(
        cx,
        make_frame(Key::of("home-settings-sheet"), rect, sheet_fill(cx), 24.0, Shadow::Large, content),
        true,
    );

    vec![backdrop(cx, "home-settings-backdrop", screen_w, screen_h), sheet_frame]
}

fn settings_toggle_row(cx: &Cx, label: &str, on: bool, w: f32, action: Action) -> Node<Action> {
    row([
        ellipsis(label, 14.0, 500).color(WHITE).grow(),
        pill_switch(cx, on, WHITE),
    ])
    .size(w, 46.0)
    .gap(12.0)
    .pad(10.0, 0.0, 8.0, 0.0)
    .radius(12.0)
    .hover(WHITE.alpha(0.08))
    .align(Align::Center)
    .button(label, action)
}

fn settings_value_row(label: &str, value: &str, w: f32, action: Action) -> Node<Action> {
    row([
        ellipsis(label, 14.0, 500).color(WHITE).grow(),
        row([text(value, 12.5, 600).color(MUTED), icon("f-chevron-right", 13.0).color(MUTED)])
            .gap(4.0)
            .align(Align::Center),
    ])
    .size(w, 46.0)
    .gap(12.0)
    .pad(10.0, 0.0, 8.0, 0.0)
    .radius(12.0)
    .hover(WHITE.alpha(0.08))
    .align(Align::Center)
    .button(label, action)
}

fn settings_chevron_row(label: &str, w: f32, action: Action) -> Node<Action> {
    row([
        ellipsis(label, 14.0, 500).color(WHITE).grow(),
        icon("f-chevron-right", 14.0).color(MUTED),
    ])
    .size(w, 46.0)
    .gap(12.0)
    .pad(10.0, 0.0, 8.0, 0.0)
    .radius(12.0)
    .hover(WHITE.alpha(0.08))
    .align(Align::Center)
    .button(label, action)
}

fn quota_label_type(s: String) -> Action {
    Action::Home(Do::QuotaType(s))
}

fn quota_label_submit(_: String) -> Action {
    Action::Home(Do::QuotaCommitLabel)
}

fn quota_label_nav(n: Nav) -> Option<Action> {
    match n {
        Nav::Enter { .. } => Some(Action::Home(Do::QuotaCommitLabel)),
        _ => None,
    }
}

fn quota_provider_label(tool: Tool) -> &'static str {
    match tool {
        Tool::Antigravity => "Antigravity",
        Tool::Cursor => "Cursor",
        Tool::Claude => "Claude",
        Tool::Codex => "Codex",
        Tool::OpenCode => "OpenCode",
        Tool::Other => t!("Khác", "Other"),
    }
}

pub fn home_quota_sheet(cx: &Cx, screen_w: f32, screen_h: f32) -> Vec<Frame<Action>> {
    let (safe_top, safe_bottom) = safe_bounds(cx);
    let sheet_w = 520.0_f32.min((screen_w - 48.0).max(280.0));
    let pad_x = 22.0;
    let pad_y = 18.0;
    let inner_w = sheet_w - 2.0 * pad_x;
    let max_h = (screen_h - safe_top - safe_bottom - 48.0).max(260.0);
    let accent = cx.theme().accent;
    let tool = cx.app.saved.quota_tool.unwrap_or(Tool::Antigravity);
    let accounts: Vec<&Quota> = cx.app.quotas.iter().filter(|q| q.tool == tool).collect();
    let active_slot = cx.app.saved.active_quota_account.get(tool.key()).map(String::as_str);
    let now = cx.app.unix();

    let refresh_btn = row([
        icon("f-arrow-clockwise", 14.0).color(WHITE),
        text(t!("Làm mới", "Refresh"), 12.5, 600).color(WHITE),
    ])
    .h(Len::Px(32.0))
    .pad(11.0, 0.0, 11.0, 0.0)
    .gap(6.0)
    .radius(16.0)
    .bg(WHITE.alpha(0.10))
    .hover(WHITE.alpha(0.18))
    .center()
    .button(t!("Làm mới hạn mức AI", "Refresh AI quota"), Action::Home(Do::QuotaRefresh));

    let head = row([
        icon("f-sparkle", 18.0).color(cx.theme().accent_light),
        ellipsis(t!("Hạn mức AI trên máy", "Local AI Quota"), 18.0, 600).color(WHITE).grow(),
        refresh_btn,
        close_button(WHITE.alpha(0.18), WHITE),
    ])
    .w(Len::Px(inner_w))
    .h(Len::Px(36.0))
    .gap(8.0)
    .align(Align::Center);

    let tab_gap = 6.0;
    let tabs: Vec<Node<Action>> = Tool::PROVIDERS
        .into_iter()
        .map(|p| {
            let selected = p == tool;
            let fg = if selected { ink_on(accent) } else { WHITE };
            let bg = if selected { accent } else { WHITE.alpha(0.08) };
            let hv = if selected { cx.theme().accent_light } else { WHITE.alpha(0.16) };
            row([
                super::tool_logo(p, 14.0),
                ellipsis(quota_provider_label(p), 12.0, 600).color(fg),
            ])
            .grow()
            .h(Len::Px(32.0))
            .pad(6.0, 0.0, 6.0, 0.0)
            .gap(5.0)
            .radius(16.0)
            .bg(bg)
            .hover(hv)
            .center()
            .button(quota_provider_label(p), Action::Home(Do::QuotaSelectTool(p)))
        })
        .collect();
    let tab_bar = row(tabs)
        .w(Len::Px(inner_w))
        .h(Len::Px(34.0))
        .gap(tab_gap)
        .align(Align::Center);

    let toolbar = if let Some(target) = cx.app.home.quota_renaming.as_deref() {
        let hint = if target == "+new" {
            t!("Tên slot tài khoản (ví dụ: Chính, Công việc…)", "Account label (e.g. Main, Work…)")
        } else {
            t!("Tên mới cho tài khoản", "New account label")
        };
        let input = Node::new(Kind::Input {
            hint: hint.into(),
            style: TextStyle::new(13.5, 500),
            make: quota_label_submit,
            live: Some(Live {
                value: cx.app.home.quota_draft.clone(),
                turn: cx.app.home.quota_refill,
                typed: quota_label_type,
                nav: quota_label_nav,
            }),
            secret: false,
        })
        .key(Key::of("home-quota-input"), Motion::Slide)
        .grow()
        .h(Len::Px(34.0))
        .align(Align::Center);
        let input_box = row([input])
            .grow()
            .h(Len::Px(36.0))
            .pad(12.0, 0.0, 12.0, 0.0)
            .bg(WHITE.alpha(0.10))
            .radius(12.0)
            .align(Align::Center);
        let save_btn = row([text(t!("Lưu", "Save"), 12.5, 600).color(ink_on(accent))])
            .h(Len::Px(32.0))
            .pad(12.0, 0.0, 12.0, 0.0)
            .bg(accent)
            .hover(cx.theme().accent_light)
            .radius(12.0)
            .center()
            .button(t!("Lưu tên tài khoản", "Save account label"), Action::Home(Do::QuotaCommitLabel));
        let cancel_btn = row([text(t!("Hủy", "Cancel"), 12.5, 600).color(WHITE)])
            .h(Len::Px(32.0))
            .pad(10.0, 0.0, 10.0, 0.0)
            .bg(WHITE.alpha(0.10))
            .hover(WHITE.alpha(0.18))
            .radius(12.0)
            .center()
            .button(t!("Hủy", "Cancel"), Action::Home(Do::QuotaCancelLabel));
        row([input_box, save_btn, cancel_btn])
            .w(Len::Px(inner_w))
            .h(Len::Px(38.0))
            .gap(8.0)
            .align(Align::Center)
    } else {
        let count_lbl = if accounts.is_empty() {
            tf!("{}: chưa có tài khoản", "{}: no accounts saved", quota_provider_label(tool))
        } else {
            tf!("{} tài khoản đã lưu trên máy", "{} account(s) saved locally", accounts.len())
        };
        let add_btn = row([
            icon("f-add", 13.0).color(ink_on(accent)),
            text(t!("Thêm / Đặt tên TK", "Add / Label account"), 12.0, 600).color(ink_on(accent)),
        ])
        .h(Len::Px(30.0))
        .pad(10.0, 0.0, 10.0, 0.0)
        .gap(5.0)
        .bg(accent)
        .hover(cx.theme().accent_light)
        .radius(15.0)
        .center()
        .button(
            t!("Thêm hoặc đặt tên tài khoản", "Add or label account"),
            Action::Home(Do::QuotaStartLabel("+new".into())),
        );
        row([
            ellipsis(count_lbl, 12.5, 500).color(MUTED).grow(),
            add_btn,
        ])
        .w(Len::Px(inner_w))
        .h(Len::Px(34.0))
        .gap(8.0)
        .align(Align::Center)
    };

    let list_col = if accounts.is_empty() {
        let detail = match tool {
            Tool::Cursor | Tool::OpenCode => t!(
                "Hiện chưa có lệnh CLI chính thức để đọc hạn mức cục bộ. Bạn vẫn có thể thêm slot ghi chú hoặc chờ bản cập nhật tiếp theo.",
                "No official local CLI quota source is available yet. You can still add label slots or wait for a future update."
            ),
            Tool::Antigravity => t!(
                "Đảm bảo đã đăng nhập trên Antigravity App rồi bấm “Làm mới” để đọc hạn mức bằng agy CLI. Khi đổi tài khoản khác, Win Glass sẽ giữ lại tài khoản cũ để bạn so sánh.",
                "Make sure you are signed in to Antigravity App, then click “Refresh” to query usage via the official agy CLI. When switching accounts, previous accounts stay saved locally."
            ),
            _ => t!(
                "Chưa đọc được hạn mức. Hãy đăng nhập CLI tương ứng rồi bấm “Làm mới”.",
                "No quota data yet. Sign in via the provider CLI and click “Refresh”."
            ),
        };
        let style = TextStyle { lines: 4, line: 1.4, ..TextStyle::new(13.0, 500) };
        col([
            Node::new(Kind::Text(detail.into(), style)).color(MUTED).max_w(inner_w - 28.0),
        ])
        .w(Len::Px(inner_w))
        .pad(14.0, 18.0, 14.0, 18.0)
        .bg(WHITE.alpha(0.06))
        .radius(16.0)
    } else {
        let cards: Vec<Node<Action>> = accounts
            .iter()
            .enumerate()
            .map(|(i, q)| quota_account_card(cx, q, i, inner_w, now, active_slot))
            .collect();
        col(cards).w(Len::Px(inner_w)).gap(10.0)
    };

    let list_natural = layout(cx.ink, &list_col, inner_w, f32::INFINITY).rect.h;
    let header_used = pad_y * 2.0 + 36.0 + 12.0 + 34.0 + 10.0 + 38.0 + 10.0;
    let body_max_h = (max_h - header_used).max(120.0);
    let body = if list_natural > body_max_h {
        list_col
            .size(inner_w, body_max_h)
            .key(Key::of("home-quota-scroll"), Motion::Slide)
            .scroll()
    } else {
        list_col
    };

    let content = col([
        head,
        blank(1.0, 12.0),
        tab_bar,
        blank(1.0, 10.0),
        toolbar,
        blank(1.0, 10.0),
        body,
    ])
    .w(Len::Px(sheet_w))
    .pad(pad_x, pad_y, pad_x, pad_y);

    let sheet_h = layout(cx.ink, &content, sheet_w, f32::INFINITY).rect.h.min(max_h);
    let rect = RectF {
        x: (screen_w - sheet_w) * 0.5,
        y: safe_top + ((screen_h - safe_top - safe_bottom - sheet_h) * 0.5).max(EDGE),
        w: sheet_w,
        h: sheet_h,
    };

    let sheet_frame = decorate(
        cx,
        make_frame(Key::of("home-quota-sheet"), rect, sheet_fill(cx), 24.0, Shadow::Large, content),
        true,
    );

    vec![backdrop(cx, "home-quota-backdrop", screen_w, screen_h), sheet_frame]
}

fn quota_account_card(
    cx: &Cx,
    q: &Quota,
    idx: usize,
    w: f32,
    now: i64,
    active_slot: Option<&str>,
) -> Node<Action> {
    let display_name = if q.account.trim().is_empty() {
        tf!("Tài khoản {}", "Account {}", idx + 1)
    } else {
        q.account.clone()
    };
    let is_active = q.state == QuotaState::Ok
        || active_slot.is_some_and(|s| !q.account.is_empty() && s == q.account);
    let (status_txt, status_col) = match q.state {
        QuotaState::Ok => (t!("Đang dùng", "Active").to_string(), OK),
        QuotaState::Stale if q.read_at > 0 => (
            tf!("Đã lưu lúc {}", "Saved at {}", fmt::reset(&cx.app.clock, q.read_at)),
            MUTED,
        ),
        QuotaState::Stale => (t!("Chờ đồng bộ", "Pending sync").to_string(), MUTED),
        QuotaState::NotSignedIn => (t!("Chưa đăng nhập", "Signed out").to_string(), WARN),
        QuotaState::Unreadable => (t!("Không đọc được", "Unavailable").to_string(), WARN),
    };

    let mut top_left = vec![
        Node::new(Kind::Space).size(7.0, 7.0).bg(status_col).radius(3.5),
        ellipsis(&display_name, 14.0, 600).color(WHITE).grow(),
    ];
    if let Some(plan) = q.plan.as_deref().filter(|p| !p.is_empty()) {
        top_left.push(
            row([text(plan, 11.0, 600).color(cx.theme().accent_light)])
                .h(Len::Px(20.0))
                .pad(7.0, 0.0, 7.0, 0.0)
                .bg(cx.theme().accent_light.alpha(0.16))
                .radius(8.0)
                .center(),
        );
    }

    let rename_btn = row([text(t!("Đặt tên", "Label"), 11.5, 600).color(WHITE)])
        .h(Len::Px(28.0))
        .pad(9.0, 0.0, 9.0, 0.0)
        .bg(WHITE.alpha(0.09))
        .hover(WHITE.alpha(0.18))
        .radius(9.0)
        .center()
        .button(
            t!("Đặt tên tài khoản", "Label account"),
            Action::Home(Do::QuotaStartLabel(q.account.clone())),
        );
    let del_btn = row([icon("f-delete", 13.0).color(BAD)])
        .size(28.0, 28.0)
        .bg(BAD.alpha(0.14))
        .hover(BAD.alpha(0.28))
        .radius(9.0)
        .center()
        .button(
            t!("Xóa tài khoản", "Remove account"),
            Action::Home(Do::QuotaRemoveAccount(q.tool, q.account.clone())),
        );

    let mut actions = Vec::new();
    if !is_active && !q.account.trim().is_empty() {
        actions.push(
            row([text(t!("Đang dùng TK này", "Set active"), 11.5, 600).color(WHITE)])
                .h(Len::Px(28.0))
                .pad(9.0, 0.0, 9.0, 0.0)
                .bg(WHITE.alpha(0.09))
                .hover(WHITE.alpha(0.18))
                .radius(9.0)
                .center()
                .button(
                    t!("Đặt làm tài khoản đang dùng", "Set as active account"),
                    Action::Home(Do::QuotaActivateSlot(q.account.clone())),
                ),
        );
    }
    actions.push(rename_btn);
    actions.push(del_btn);

    let mut rows = vec![
        row(top_left).w(Len::Fill(1.0)).gap(7.0).align(Align::Center),
        row([
            ellipsis(status_txt, 11.5, 500).color(status_col).grow(),
            row(actions).gap(6.0).align(Align::Center),
        ])
        .w(Len::Fill(1.0))
        .gap(8.0)
        .align(Align::Center),
    ];

    let window_row = |label: &str, win: &QuotaWindow, is_five: bool| -> Node<Action> {
        let used = quota::effective_used(win, now);
        let left = 100u8.saturating_sub(used);
        let reset_info = match (is_five, win.resets_at) {
            (_, Some(at)) if now > 0 && at <= now => t!("đã làm mới", "reset").to_string(),
            (true, Some(at)) => tf!("làm mới sau {}", "resets in {}", fmt::until(now, at)),
            (false, Some(at)) => tf!("làm mới {}", "resets {}", fmt::reset(&cx.app.clock, at)),
            (_, None) => String::new(),
        };
        let bar_col = super::home_widgets::bar_color(cx, f32::from(used));
        col([
            row([
                text(label, 12.0, 600).color(WHITE),
                text(tf!("Đã dùng {used}% (Còn {left}%)", "{used}% used ({left}% left)"), 11.5, 500)
                    .color(MUTED)
                    .grow(),
                ellipsis(reset_info, 11.0, 500).color(MUTED),
            ])
            .w(Len::Fill(1.0))
            .gap(8.0)
            .align(Align::Center),
            shape(
                UiShape::Bar {
                    value: f32::from(used) / 100.0,
                    color: bar_col,
                    track: WHITE.alpha(0.14),
                },
                Len::Fill(1.0),
                Len::Px(6.0),
            ),
        ])
        .w(Len::Fill(1.0))
        .gap(4.0)
    };

    if let Some(w5) = q.windows.iter().find(|win| win.kind == QuotaKind::FiveHours) {
        rows.push(window_row(t!("5 giờ", "5h"), w5, true));
    }
    if let Some(ww) = q.windows.iter().find(|win| win.kind == QuotaKind::Week) {
        rows.push(window_row(t!("Tuần", "Week"), ww, false));
    }
    let cg5 = q.windows.iter().find(|win| win.kind == QuotaKind::ClaudeGptFiveHours).map(|win| quota::effective_used(win, now));
    let cgw = q.windows.iter().find(|win| win.kind == QuotaKind::ClaudeGptWeek).map(|win| quota::effective_used(win, now));
    if cg5.is_some() || cgw.is_some() {
        let cg_txt = match (cg5, cgw) {
            (Some(a), Some(b)) => tf!("Claude & GPT · 5h {a}% · Tuần {b}%", "Claude & GPT · 5h {a}% · Wk {b}%"),
            (Some(a), None) => format!("Claude & GPT · 5h {a}%"),
            (None, Some(b)) => tf!("Claude & GPT · Tuần {b}%", "Claude & GPT · Wk {b}%"),
            (None, None) => String::new(),
        };
        rows.push(ellipsis(cg_txt, 11.5, 500).color(MUTED));
    }

    let inner = col(rows).w(Len::Px(w)).pad(14.0, 12.0, 14.0, 12.0).gap(7.0);
    inner
        .bg(WHITE.alpha(0.06))
        .radius(16.0)
        .opacity(if q.state == QuotaState::Stale { 0.88 } else { 1.0 })
}
