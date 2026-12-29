use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::app::{App, Open};
use crate::config::Edit;
use crate::data::{Installed, MonitorId, Ms, Pic, Quota, QuotaSource, QuotaState, Tool};
use crate::msg::{Action, Effect, Place, Set, Sys, Why};
use crate::pill::FEEDBACK_MS;
use crate::search;
use crate::t;

pub const TOAST_MS: Ms = FEEDBACK_MS;
pub const TOAST_GUARD_MS: Ms = 2_200;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HomeConfig {
    pub enabled: bool,
    pub hide_desktop_icons: bool,
    pub show_search: bool,
    pub hide_labels: bool,
    pub auto_fill: bool,
    pub lock_layout: bool,
    pub default_page: usize,
    pub transition: TransitionEffect,
    pub drawer_suggestions: bool,
    pub drawer_bg: DrawerBg,
    pub drawer_az: bool,
    pub drawer_auto_place: bool,
    pub drawer_auto_search: bool,
    pub drawer_group_color: bool,
    #[serde(default)]
    pub pages: Vec<HomePage>,
}

impl Default for HomeConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            hide_desktop_icons: true,
            show_search: true,
            hide_labels: false,
            auto_fill: true,
            lock_layout: false,
            default_page: 0,
            transition: TransitionEffect::Slide,
            drawer_suggestions: true,
            drawer_bg: DrawerBg::Auto,
            drawer_az: true,
            drawer_auto_place: false,
            drawer_auto_search: false,
            drawer_group_color: false,
            pages: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HomePage {
    pub id: String,
    pub items: Vec<HomeItem>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub spots: BTreeMap<String, [u8; 2]>,
}

pub const HOME_SORT_GROUP: u64 = 7;
const CELL_SORT_MARKER: u64 = 0xC000_0000_0000_0000;
const PAGE_SORT_MARKER: u64 = 0x8000_0000_0000_0000;

pub fn grid_dims(screen_w: f32) -> (usize, usize) {
    if screen_w < 1600.0 {
        (10, 5)
    } else if screen_w < 2200.0 {
        (12, 6)
    } else {
        (14, 7)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageDropTarget {
    Prev,
    Next,
    New,
    Page(usize),
}

pub fn encode_page_drop(target: PageDropTarget) -> u64 {
    match target {
        PageDropTarget::Prev => PAGE_SORT_MARKER | 0x0100_0000,
        PageDropTarget::Next => PAGE_SORT_MARKER | 0x0200_0000,
        PageDropTarget::New => PAGE_SORT_MARKER | 0x0300_0000,
        PageDropTarget::Page(idx) => PAGE_SORT_MARKER | ((idx as u64) & 0x00FF_FFFF),
    }
}

pub fn decode_page_drop(code: u64) -> Option<PageDropTarget> {
    if (code & 0xC000_0000_0000_0000) != PAGE_SORT_MARKER {
        return None;
    }
    let kind = code & 0x3F00_0000;
    match kind {
        0x0100_0000 => Some(PageDropTarget::Prev),
        0x0200_0000 => Some(PageDropTarget::Next),
        0x0300_0000 => Some(PageDropTarget::New),
        0 => Some(PageDropTarget::Page((code & 0x00FF_FFFF) as usize)),
        _ => None,
    }
}

pub fn item_sort_id(item_id: &str) -> u64 {
    let h = item_id
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |acc, b| (acc ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3));
    h & 0x3FFF_FFFF_FFFF_FFFF
}

pub fn encode_grid_cell(col: usize, row: usize, cols: usize, rows: usize) -> u64 {
    CELL_SORT_MARKER
        | (((cols as u64) & 0xFF) << 24)
        | (((rows as u64) & 0xFF) << 16)
        | (((row as u64) & 0xFF) << 8)
        | ((col as u64) & 0xFF)
}

pub fn decode_grid_cell(code: u64) -> Option<(usize, usize, usize, usize)> {
    if (code & CELL_SORT_MARKER) != CELL_SORT_MARKER {
        return None;
    }
    let col = (code & 0xFF) as usize;
    let row = ((code >> 8) & 0xFF) as usize;
    let rows = ((code >> 16) & 0xFF) as usize;
    let cols = ((code >> 24) & 0xFF) as usize;
    if cols == 0 || rows == 0 || col >= cols || row >= rows {
        return None;
    }
    Some((col, row, cols, rows))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedItem {
    pub index: usize,
    pub col: usize,
    pub row: usize,
    pub span_c: usize,
    pub span_r: usize,
}

fn occ_free(occ: &[bool], cols: usize, rows: usize, c: usize, r: usize, sc: usize, sr: usize) -> bool {
    if c + sc > cols || r + sr > rows {
        return false;
    }
    for rr in r..r + sr {
        for cc in c..c + sc {
            if occ[rr * cols + cc] {
                return false;
            }
        }
    }
    true
}

fn occ_mark(occ: &mut [bool], cols: usize, c: usize, r: usize, sc: usize, sr: usize) {
    for rr in r..r + sr {
        for cc in c..c + sc {
            occ[rr * cols + cc] = true;
        }
    }
}

fn first_free(occ: &[bool], cols: usize, rows: usize, sc: usize, sr: usize) -> Option<(usize, usize)> {
    for r in 0..rows {
        for c in 0..cols {
            if occ_free(occ, cols, rows, c, r, sc, sr) {
                return Some((c, r));
            }
        }
    }
    None
}

fn first_free_from(
    occ: &[bool],
    cols: usize,
    rows: usize,
    start_r: usize,
    sc: usize,
    sr: usize,
) -> Option<(usize, usize)> {
    for r in start_r.min(rows)..rows {
        for c in 0..cols {
            if occ_free(occ, cols, rows, c, r, sc, sr) {
                return Some((c, r));
            }
        }
    }
    first_free(occ, cols, rows, sc, sr)
}

fn nearest_free(
    occ: &[bool],
    cols: usize,
    rows: usize,
    target_c: usize,
    target_r: usize,
    sc: usize,
    sr: usize,
) -> Option<(usize, usize)> {
    if sc > cols || sr > rows {
        return None;
    }
    let max_c = cols - sc;
    let max_r = rows - sr;
    let mut best: Option<(usize, usize, usize)> = None;
    for r in 0..=max_r {
        for c in 0..=max_c {
            if !occ_free(occ, cols, rows, c, r, sc, sr) {
                continue;
            }
            let dc = c.abs_diff(target_c);
            let dr = r.abs_diff(target_r);
            let d2 = dc * dc + dr * dr;
            if best.is_none_or(|(bd, br, bc)| (d2, r, c) < (bd, br, bc)) {
                best = Some((d2, r, c));
            }
        }
    }
    best.map(|(_, r, c)| (c, r))
}

fn spans_overlap(a: (usize, usize, usize, usize), b: (usize, usize, usize, usize)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

pub fn page_reserves_hero(page: &HomePage, page_idx: usize) -> bool {
    page_idx == 0
        && !page
            .items
            .iter()
            .any(|it| matches!(it, HomeItem::Widget { kind: HomeWidgetKind::ClockLarge, .. }))
}

pub fn layout_page_items(
    page: &HomePage,
    page_idx: usize,
    auto_fill: bool,
    cols: usize,
    rows: usize,
) -> Vec<PlacedItem> {
    if cols == 0 || rows == 0 {
        return Vec::new();
    }
    let mut occ = vec![false; cols * rows];
    let mut min_app_row = 0usize;
    if page_reserves_hero(page, page_idx) {
        let sc = 4.min(cols);
        let sr = 2.min(rows);
        occ_mark(&mut occ, cols, 0, 0, sc, sr);
        min_app_row = min_app_row.max(sr);
    }

    let mut placed: Vec<PlacedItem> = Vec::with_capacity(page.items.len());
    let mut pinned = vec![false; page.items.len()];

    for (index, item) in page.items.iter().enumerate() {
        let Some(&[raw_pc, raw_pr]) = page.spots.get(item.item_id()) else {
            continue;
        };
        pinned[index] = true;
        let (raw_c, raw_r) = item.span();
        let sc = usize::from(raw_c).clamp(1, cols);
        let sr = usize::from(raw_r).clamp(1, rows);
        let tc = usize::from(raw_pc).min(cols - sc);
        let tr = usize::from(raw_pr).min(rows - sr);
        let pos = if occ_free(&occ, cols, rows, tc, tr, sc, sr) {
            Some((tc, tr))
        } else {
            nearest_free(&occ, cols, rows, tc, tr, sc, sr)
        };
        if let Some((c, r)) = pos {
            occ_mark(&mut occ, cols, c, r, sc, sr);
            if !matches!(item, HomeItem::App { .. }) {
                min_app_row = min_app_row.max(r + sr);
            }
            placed.push(PlacedItem { index, col: c, row: r, span_c: sc, span_r: sr });
        }
    }

    if auto_fill {
        for (index, item) in page.items.iter().enumerate() {
            if pinned[index] {
                continue;
            }
            let (raw_c, raw_r) = item.span();
            let sc = usize::from(raw_c).clamp(1, cols);
            let sr = usize::from(raw_r).clamp(1, rows);
            if let Some((c, r)) = first_free(&occ, cols, rows, sc, sr) {
                occ_mark(&mut occ, cols, c, r, sc, sr);
                placed.push(PlacedItem { index, col: c, row: r, span_c: sc, span_r: sr });
            }
        }
    } else {
        let is_big = |it: &HomeItem| !matches!(it, HomeItem::App { .. });
        for (index, item) in page.items.iter().enumerate() {
            if pinned[index] || !is_big(item) {
                continue;
            }
            let (raw_c, raw_r) = item.span();
            let sc = usize::from(raw_c).clamp(1, cols);
            let sr = usize::from(raw_r).clamp(1, rows);
            if let Some((c, r)) = first_free(&occ, cols, rows, sc, sr) {
                occ_mark(&mut occ, cols, c, r, sc, sr);
                min_app_row = min_app_row.max(r + sr);
                placed.push(PlacedItem { index, col: c, row: r, span_c: sc, span_r: sr });
            }
        }
        let app_start = if min_app_row >= rows { 0 } else { min_app_row };
        for (index, item) in page.items.iter().enumerate() {
            if pinned[index] || is_big(item) {
                continue;
            }
            let (raw_c, raw_r) = item.span();
            let sc = usize::from(raw_c).clamp(1, cols);
            let sr = usize::from(raw_r).clamp(1, rows);
            if let Some((c, r)) = first_free_from(&occ, cols, rows, app_start, sc, sr) {
                occ_mark(&mut occ, cols, c, r, sc, sr);
                placed.push(PlacedItem { index, col: c, row: r, span_c: sc, span_r: sr });
            }
        }
    }

    placed.sort_by_key(|p| p.index);
    placed
}

pub fn page_can_fit(
    page: &HomePage,
    page_idx: usize,
    auto_fill: bool,
    cols: usize,
    rows: usize,
    item: &HomeItem,
) -> bool {
    let before = layout_page_items(page, page_idx, auto_fill, cols, rows).len();
    let new_idx = page.items.len();
    let mut cand = page.clone();
    cand.items.push(item.clone());
    let after = layout_page_items(&cand, page_idx, auto_fill, cols, rows);
    after.len() == before + 1 && after.iter().any(|p| p.index == new_idx)
}

pub fn page_has_placed_widget(
    page: &HomePage,
    page_idx: usize,
    auto_fill: bool,
    cols: usize,
    rows: usize,
    kind: HomeWidgetKind,
) -> bool {
    layout_page_items(page, page_idx, auto_fill, cols, rows).iter().any(|p| {
        matches!(page.items.get(p.index), Some(HomeItem::Widget { kind: k, .. }) if *k == kind)
    })
}

pub fn widget_other_page(
    cfg: &HomeConfig,
    cur_page: usize,
    cols: usize,
    rows: usize,
    kind: HomeWidgetKind,
) -> Option<usize> {
    cfg.pages.iter().enumerate().find_map(|(i, p)| {
        (i != cur_page && page_has_placed_widget(p, i, cfg.auto_fill, cols, rows, kind)).then_some(i)
    })
}

pub fn page_has_placed_app(
    page: &HomePage,
    page_idx: usize,
    auto_fill: bool,
    cols: usize,
    rows: usize,
    app_id: &str,
) -> bool {
    layout_page_items(page, page_idx, auto_fill, cols, rows).iter().any(|p| {
        matches!(page.items.get(p.index), Some(HomeItem::App { id }) if id == app_id)
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HomeItem {
    App {
        id: String,
    },
    Folder {
        id: String,
        name: String,
        #[serde(default)]
        style: FolderStyle,
        #[serde(default)]
        apps: Vec<String>,
    },
    Widget {
        id: String,
        kind: HomeWidgetKind,
    },
}

impl HomeItem {
    pub fn item_id(&self) -> &str {
        match self {
            Self::App { id } | Self::Folder { id, .. } | Self::Widget { id, .. } => id.as_str(),
        }
    }

    pub fn span(&self) -> (u8, u8) {
        match self {
            Self::App { .. } => (1, 1),
            Self::Folder { style, .. } => style.span(),
            Self::Widget { kind, .. } => kind.span(),
        }
    }

    pub fn is_app(&self) -> bool {
        matches!(self, Self::App { .. })
    }

    pub fn is_folder(&self) -> bool {
        matches!(self, Self::Folder { .. })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderStyle {
    #[default]
    Large,
    Compact,
}

impl FolderStyle {
    pub const fn span(self) -> (u8, u8) {
        match self {
            Self::Large => (2, 2),
            Self::Compact => (1, 1),
        }
    }

    pub const fn key_name(self) -> &'static str {
        match self {
            Self::Large => "large",
            Self::Compact => "compact",
        }
    }

    pub const fn toggle(self) -> Self {
        match self {
            Self::Large => Self::Compact,
            Self::Compact => Self::Large,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetCategory {
    Quick,
    Time,
    System,
    Media,
    Weather,
    Productivity,
}

impl WidgetCategory {
    pub const ALL: [Self; 6] = [
        Self::Quick,
        Self::Time,
        Self::System,
        Self::Media,
        Self::Weather,
        Self::Productivity,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Quick => t!("Truy cập nhanh", "Quick"),
            Self::Time => t!("Thời gian", "Time"),
            Self::System => t!("Hệ thống", "System"),
            Self::Media => t!("Âm nhạc", "Media"),
            Self::Weather => t!("Thời tiết", "Weather"),
            Self::Productivity => t!("Năng suất", "Productivity"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HomeWidgetKind {
    ClockLarge,
    WeatherCard,
    MusicCard,
    NotesCard,
    SystemCard,
    FocusCard,
    CalendarCard,
    QuotaCard,
    QuickClean,
    QuickLock,
    QuickWifi,
    QuickNight,
    SuggestedApps,
    StorageCard,
    NetworkCard,
    VolumeCard,
    ClipboardCard,
    QuickSnap,
    QuickBluetooth,
}

impl HomeWidgetKind {
    pub const ALL: [Self; 19] = [
        Self::ClockLarge,
        Self::WeatherCard,
        Self::MusicCard,
        Self::NotesCard,
        Self::SystemCard,
        Self::FocusCard,
        Self::CalendarCard,
        Self::QuotaCard,
        Self::QuickClean,
        Self::QuickLock,
        Self::QuickWifi,
        Self::QuickNight,
        Self::SuggestedApps,
        Self::StorageCard,
        Self::NetworkCard,
        Self::VolumeCard,
        Self::ClipboardCard,
        Self::QuickSnap,
        Self::QuickBluetooth,
    ];

    pub const fn span(self) -> (u8, u8) {
        match self {
            Self::ClockLarge | Self::WeatherCard | Self::MusicCard | Self::CalendarCard => (4, 2),
            Self::SuggestedApps => (4, 1),
            Self::NotesCard
            | Self::SystemCard
            | Self::QuotaCard
            | Self::StorageCard
            | Self::NetworkCard
            | Self::ClipboardCard => (2, 2),
            Self::FocusCard | Self::VolumeCard => (2, 1),
            Self::QuickClean
            | Self::QuickLock
            | Self::QuickWifi
            | Self::QuickNight
            | Self::QuickSnap
            | Self::QuickBluetooth => (1, 1),
        }
    }

    pub const fn size_tag(self) -> &'static str {
        match self.span() {
            (4, 2) => "4×2",
            (4, 1) => "4×1",
            (2, 2) => "2×2",
            (2, 1) => "2×1",
            _ => "1×1",
        }
    }

    pub const fn category(self) -> WidgetCategory {
        match self {
            Self::QuickClean
            | Self::QuickLock
            | Self::QuickWifi
            | Self::QuickNight
            | Self::QuickSnap
            | Self::QuickBluetooth => WidgetCategory::Quick,
            Self::ClockLarge | Self::CalendarCard => WidgetCategory::Time,
            Self::SystemCard | Self::QuotaCard | Self::StorageCard | Self::NetworkCard => WidgetCategory::System,
            Self::MusicCard | Self::VolumeCard => WidgetCategory::Media,
            Self::WeatherCard => WidgetCategory::Weather,
            Self::NotesCard | Self::FocusCard | Self::SuggestedApps | Self::ClipboardCard => {
                WidgetCategory::Productivity
            }
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::ClockLarge => t!("Đồng hồ lớn", "Large clock"),
            Self::WeatherCard => t!("Thời tiết", "Weather"),
            Self::MusicCard => t!("Âm nhạc", "Music"),
            Self::NotesCard => t!("Ghi chú", "Notes"),
            Self::SystemCard => t!("Hệ thống", "System"),
            Self::FocusCard => t!("Tập trung", "Focus"),
            Self::CalendarCard => t!("Lịch", "Calendar"),
            Self::QuotaCard => t!("Hạn mức AI", "AI quota"),
            Self::QuickClean => t!("Dọn RAM", "Clean RAM"),
            Self::QuickLock => t!("Khóa máy", "Lock PC"),
            Self::QuickWifi => t!("Wi-Fi", "Wi-Fi"),
            Self::QuickNight => t!("Ánh sáng đêm", "Night light"),
            Self::SuggestedApps => t!("Đề xuất hay dùng", "Suggested apps"),
            Self::StorageCard => t!("Ổ đĩa & Rác", "Drives & Bin"),
            Self::NetworkCard => t!("Mạng & Tốc độ", "Network speed"),
            Self::VolumeCard => t!("Âm thanh", "Audio"),
            Self::ClipboardCard => t!("Kho tạm", "Clipboard"),
            Self::QuickSnap => t!("Chụp màn", "Screenshot"),
            Self::QuickBluetooth => t!("Bluetooth", "Bluetooth"),
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::ClockLarge => t!("Giờ, ngày và lời chào lớn", "Big time, date and greeting"),
            Self::WeatherCard => t!("Nhiệt độ hiện tại và dự báo", "Current temperature and forecast"),
            Self::MusicCard => t!("Bài đang phát và nút điều khiển", "Now playing and controls"),
            Self::NotesCard => t!("Ghi chú nhanh và việc cần làm", "Quick notes and tasks"),
            Self::SystemCard => t!("CPU, GPU và RAM theo thời gian thực", "Live CPU, GPU and RAM"),
            Self::FocusCard => t!("Phiên tập trung 25 phút", "25-minute focus session"),
            Self::CalendarCard => t!("Lịch tháng và sự kiện sắp tới", "Month calendar and upcoming events"),
            Self::QuotaCard => t!("Hạn mức Claude, Codex, Antigravity", "Claude, Codex and Antigravity usage"),
            Self::QuickClean => t!("Giải phóng bộ nhớ một chạm", "One-tap memory cleanup"),
            Self::QuickLock => t!("Khóa màn hình ngay lập tức", "Lock the screen right away"),
            Self::QuickWifi => t!("Bật hoặc tắt kết nối Wi-Fi", "Toggle Wi-Fi connection"),
            Self::QuickNight => t!("Bật hoặc tắt lọc ánh sáng xanh", "Toggle Night light filter"),
            Self::SuggestedApps => t!("Ứng dụng hay mở và đang chạy trên máy", "Frequently used and running apps"),
            Self::StorageCard => t!("Dung lượng trống ổ đĩa và thùng rác", "Free drive space and recycle bin"),
            Self::NetworkCard => t!("Tốc độ tải xuống, tải lên trực tiếp", "Live download and upload speed"),
            Self::VolumeCard => t!("Chỉnh âm lượng và tắt tiếng nhanh", "Adjust volume and mute quickly"),
            Self::ClipboardCard => t!("3 mục vừa chép, bấm để chép lại", "Last 3 copied items, click to copy"),
            Self::QuickSnap => t!("Chụp vùng màn hình và lấy chữ OCR", "Capture screen region and OCR text"),
            Self::QuickBluetooth => t!("Bật hoặc tắt kết nối Bluetooth", "Toggle Bluetooth connection"),
        }
    }

    pub const fn is_quick_toggle(self) -> bool {
        matches!(
            self,
            Self::QuickClean | Self::QuickLock | Self::QuickWifi | Self::QuickNight | Self::QuickBluetooth
        )
    }

    pub const fn widget_source_id(self) -> Option<&'static str> {
        match self {
            Self::WeatherCard => Some("weather"),
            Self::CalendarCard => Some("calendar"),
            Self::SystemCard => Some("machine"),
            Self::QuotaCard => Some("quota"),
            Self::NotesCard => Some("notes"),
            Self::FocusCard => Some("focus"),
            Self::MusicCard => Some("music"),
            Self::StorageCard => Some("disks"),
            Self::NetworkCard => Some("network"),
            Self::ClockLarge
            | Self::QuickClean
            | Self::QuickLock
            | Self::QuickWifi
            | Self::QuickNight
            | Self::SuggestedApps
            | Self::VolumeCard
            | Self::ClipboardCard
            | Self::QuickSnap
            | Self::QuickBluetooth => None,
        }
    }

    pub const fn key_name(self) -> &'static str {
        match self {
            Self::ClockLarge => "clock_large",
            Self::WeatherCard => "weather_card",
            Self::MusicCard => "music_card",
            Self::NotesCard => "notes_card",
            Self::SystemCard => "system_card",
            Self::FocusCard => "focus_card",
            Self::CalendarCard => "calendar_card",
            Self::QuotaCard => "quota_card",
            Self::QuickClean => "quick_clean",
            Self::QuickLock => "quick_lock",
            Self::QuickWifi => "quick_wifi",
            Self::QuickNight => "quick_night",
            Self::SuggestedApps => "suggested_apps",
            Self::StorageCard => "storage_card",
            Self::NetworkCard => "network_card",
            Self::VolumeCard => "volume_card",
            Self::ClipboardCard => "clipboard_card",
            Self::QuickSnap => "quick_snap",
            Self::QuickBluetooth => "quick_bluetooth",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HomeMenuTarget {
    Empty,
    App(String),
    Folder(String),
    Widget { id: String, kind: HomeWidgetKind },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransitionEffect {
    #[default]
    Slide,
    Fade,
    Zoom,
}

impl TransitionEffect {
    pub const ALL: [Self; 3] = [Self::Slide, Self::Fade, Self::Zoom];

    pub const fn next(self) -> Self {
        match self {
            Self::Slide => Self::Fade,
            Self::Fade => Self::Zoom,
            Self::Zoom => Self::Slide,
        }
    }

    pub const fn key_name(self) -> &'static str {
        match self {
            Self::Slide => "slide",
            Self::Fade => "fade",
            Self::Zoom => "zoom",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Slide => t!("Trượt", "Slide"),
            Self::Fade => t!("Mờ dần", "Fade"),
            Self::Zoom => t!("Thu phóng", "Zoom"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrawerBg {
    #[default]
    Auto,
    Dark,
    Light,
}

impl DrawerBg {
    pub const ALL: [Self; 3] = [Self::Auto, Self::Dark, Self::Light];

    pub const fn next(self) -> Self {
        match self {
            Self::Auto => Self::Dark,
            Self::Dark => Self::Light,
            Self::Light => Self::Auto,
        }
    }

    pub const fn key_name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => t!("Tự động", "Auto"),
            Self::Dark => t!("Tối", "Dark"),
            Self::Light => t!("Sáng", "Light"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppCategory {
    #[default]
    All,
    Social,
    Entertainment,
    Productivity,
    Tools,
}

impl AppCategory {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Social,
        Self::Entertainment,
        Self::Productivity,
        Self::Tools,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::All => t!("Tất cả", "All"),
            Self::Social => t!("Truyền thông", "Social"),
            Self::Entertainment => t!("Giải trí", "Entertainment"),
            Self::Productivity => t!("Công việc", "Productivity"),
            Self::Tools => t!("Công cụ", "Tools"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorBucket {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Neutral,
}

impl ColorBucket {
    pub const ALL: [Self; 7] = [
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Blue,
        Self::Purple,
        Self::Neutral,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Red => t!("Đỏ", "Red"),
            Self::Orange => t!("Cam", "Orange"),
            Self::Yellow => t!("Vàng", "Yellow"),
            Self::Green => t!("Xanh lá", "Green"),
            Self::Blue => t!("Xanh dương", "Blue"),
            Self::Purple => t!("Tím", "Purple"),
            Self::Neutral => t!("Trung tính", "Neutral"),
        }
    }

    pub const fn swatch_rgb(self) -> u32 {
        match self {
            Self::Red => 0xEF4444,
            Self::Orange => 0xF97316,
            Self::Yellow => 0xEAB308,
            Self::Green => 0x22C55E,
            Self::Blue => 0x3B82F6,
            Self::Purple => 0xA855F7,
            Self::Neutral => 0x94A3B8,
        }
    }
}

fn has_word(haystack: &str, token: &str) -> bool {
    let bytes = haystack.as_bytes();
    let tbytes = token.as_bytes();
    if tbytes.is_empty() || tbytes.len() > bytes.len() {
        return false;
    }
    let is_word = |b: u8| b.is_ascii_alphanumeric();
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(token) {
        let abs = start + pos;
        let end = abs + tbytes.len();
        let left_ok = abs == 0 || !is_word(bytes[abs - 1]);
        let right_ok = end == bytes.len() || !is_word(bytes[end]);
        if left_ok && right_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

fn match_keywords(fields: &[&str], contains_kw: &[&str], word_kw: &[&str]) -> bool {
    for f in fields {
        if contains_kw.iter().any(|kw| f.contains(kw)) {
            return true;
        }
        if word_kw.iter().any(|kw| has_word(f, kw)) {
            return true;
        }
    }
    false
}

pub fn classify_app(app: &Installed) -> AppCategory {
    let id_lower = app.id.to_ascii_lowercase();
    if id_lower.starts_with("steam:") {
        return AppCategory::Entertainment;
    }

    let name = search::bare(&app.name);
    let exe = search::bare(&app.exe);
    let id = search::bare(&app.id);
    let fields = [name.as_str(), exe.as_str(), id.as_str()];

    const SOCIAL_CONTAINS: &[&str] = &[
        "zalo", "discord", "telegram", "messenger", "facebook", "whatsapp", "viber", "skype",
        "slack", "teams", "signal", "wechat", "lineapp", "instagram", "twitter", "threads",
        "tiktok", "reddit", "zoom", "outlook", "thunderbird", "gmail", "social", "truyen thong",
        "nhan tin", "goi dien",
    ];
    const SOCIAL_WORDS: &[&str] = &["fb", "mail", "chat", "line", "meet", "x"];

    if match_keywords(&fields, SOCIAL_CONTAINS, SOCIAL_WORDS) {
        return AppCategory::Social;
    }

    const ENTERTAINMENT_CONTAINS: &[&str] = &[
        "spotify", "netflix", "youtube", "twitch", "steam", "epicgames", "epic games", "riot",
        "valorant", "league of legends", "genshin", "honkai", "minecraft", "roblox", "blizzard",
        "battlenet", "battle.net", "ubisoft", "gog galaxy", "xbox", "itunes", "apple music",
        "soundcloud", "mpv", "potplayer", "kmplayer", "plex", "kodi", "jellyfin", "audible",
        "music", "media player", "movies", "groove", "giai tri", "nghe nhac", "xem phim",
        "game", "gaming", "stream", "photos", "clipchamp", "capcut", "davinci", "premiere",
    ];
    const ENTERTAINMENT_WORDS: &[&str] = &["vlc", "obs", "ea", "lol", "cs2", "dota"];

    if match_keywords(&fields, ENTERTAINMENT_CONTAINS, ENTERTAINMENT_WORDS) {
        return AppCategory::Entertainment;
    }

    const PRODUCTIVITY_CONTAINS: &[&str] = &[
        "visual studio", "vscode", "cursor", "windsurf", "antigravity", "intellij", "pycharm",
        "webstorm", "clion", "goland", "rider", "rustrover", "android studio", "sublime",
        "notepad++", "obsidian", "notion", "evernote", "onenote", "todo", "trello", "asana",
        "linear", "jira", "figma", "canva", "photoshop", "illustrator", "blender", "autocad",
        "excel", "powerpoint", "publisher", "access", "libreoffice", "wps office", "google docs",
        "chrome", "firefox", "coccoc", "coc coc", "brave", "opera", "vivaldi", "arc", "browser",
        "postman", "insomnia", "docker", "dbeaver", "datagrip", "github", "gitlab", "sourcetree",
        "fork", "acrobat", "foxit", "sumatra", "pdf", "markdown", "typora", "miro", "whimsical",
        "airtable", "clickup", "monday", "dropbox", "onedrive", "google drive", "cong viec",
        "van phong", "ghi chu", "trinh duyet", "lap trinh",
    ];
    const PRODUCTIVITY_WORDS: &[&str] = &["code", "edge", "word", "git", "zed", "vim", "nvim"];

    if match_keywords(&fields, PRODUCTIVITY_CONTAINS, PRODUCTIVITY_WORDS) {
        return AppCategory::Productivity;
    }

    const TOOLS_CONTAINS: &[&str] = &[
        "terminal", "powershell", "explorer", "file explorer", "settings", "control panel",
        "task manager", "taskmgr", "registry", "regedit", "device manager", "disk management",
        "7-zip", "7zip", "winrar", "bandizip", "peazip", "everything", "powertoys", "autohotkey",
        "unikey", "evkey", "openkey", "gokey", "calculator", "notepad", "paint", "snipping",
        "screen", "sharex", "greenshot", "lightshot", "flameshot", "rufus", "balena", "virtualbox",
        "vmware", "wireshark", "fiddler", "putty", "winscp", "filezilla", "bitwarden", "1password",
        "keepass", "tailscale", "wireguard", "openvpn", "cloudflare", "warp", "ccleaner", "wiztree",
        "windirstat", "hwinfo", "cpuz", "cpu-z", "gpuz", "gpu-z", "msi afterburner", "rivatuner",
        "geforce", "nvidia", "amd software", "intel arc", "logitech", "razer", "corsair", "steelseries",
        "realtek", "driver", "backup", "defender", "security", "update", "store", "microsoft store",
        "cong cu", "tien ich", "he thong",
    ];
    const TOOLS_WORDS: &[&str] = &["wt", "cmd", "calc", "wsl", "ssh", "ftp", "vpn"];

    if match_keywords(&fields, TOOLS_CONTAINS, TOOLS_WORDS) {
        return AppCategory::Tools;
    }

    AppCategory::Tools
}

pub fn dominant_color_bucket(pic: &Pic) -> ColorBucket {
    let bmp = &pic.0;
    let w = bmp.w as usize;
    let h = bmp.h as usize;
    if w == 0 || h == 0 || bmp.px.len() < w * h * 4 {
        return ColorBucket::Neutral;
    }

    let stride = (w.max(h) / 24).max(1);
    let mut scores = [0.0_f32; 6];
    let mut neutral_score = 0.0_f32;

    let mut y = 0;
    while y < h {
        let row_off = y * w * 4;
        let mut x = 0;
        while x < w {
            let i = row_off + x * 4;
            let b = bmp.px[i];
            let g = bmp.px[i + 1];
            let r = bmp.px[i + 2];
            let a = bmp.px[i + 3];
            x += stride;

            if a < 128 {
                continue;
            }
            let af = f32::from(a) / 255.0;
            let rf = (f32::from(r) / 255.0 / af).clamp(0.0, 1.0);
            let gf = (f32::from(g) / 255.0 / af).clamp(0.0, 1.0);
            let bf = (f32::from(b) / 255.0 / af).clamp(0.0, 1.0);

            let max = rf.max(gf).max(bf);
            let min = rf.min(gf).min(bf);
            let delta = max - min;
            let v = max;
            let s = if max > 0.0 { delta / max } else { 0.0 };

            if v < 0.18 || (v > 0.92 && s < 0.15) || s < 0.22 {
                neutral_score += af;
                continue;
            }

            let hue = if delta <= f32::EPSILON {
                0.0
            } else if (max - rf).abs() <= f32::EPSILON {
                60.0 * (((gf - bf) / delta).rem_euclid(6.0))
            } else if (max - gf).abs() <= f32::EPSILON {
                60.0 * ((bf - rf) / delta + 2.0)
            } else {
                60.0 * ((rf - gf) / delta + 4.0)
            };

            let weight = s * v * af;
            let bin = if !(18.0..340.0).contains(&hue) {
                0
            } else if hue < 45.0 {
                1
            } else if hue < 70.0 {
                2
            } else if hue < 165.0 {
                3
            } else if hue < 255.0 {
                4
            } else {
                5
            };
            scores[bin] += weight;
        }
        y += stride;
    }

    let mut best_idx = 0usize;
    let mut best_score = 0.0_f32;
    let mut ties = 0usize;
    for (idx, &score) in scores.iter().enumerate() {
        if score <= 0.0 {
            continue;
        }
        if score > best_score + 1e-4 {
            best_score = score;
            best_idx = idx;
            ties = 1;
        } else if (score - best_score).abs() <= 1e-4 {
            ties += 1;
        }
    }

    if best_score <= 0.0 || ties > 1 || (neutral_score > 0.0 && best_score < neutral_score * 0.15) {
        return ColorBucket::Neutral;
    }

    match best_idx {
        0 => ColorBucket::Red,
        1 => ColorBucket::Orange,
        2 => ColorBucket::Yellow,
        3 => ColorBucket::Green,
        4 => ColorBucket::Blue,
        _ => ColorBucket::Purple,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HomeDrag {
    pub item_id: String,
    pub span: (u8, u8),
    pub target: Option<(u8, u8)>,
    pub target_page: Option<PageDropTarget>,
    pub grid: Option<(u8, u8)>,
}

#[derive(Clone, Debug, Default)]
pub struct HomeState {
    pub page: usize,
    pub editing: bool,
    pub selected: Vec<String>,
    pub drag: Option<HomeDrag>,
    pub toast: Option<(String, Ms)>,
    pub seeded: bool,
    pub seeded_apps: bool,
    pub seeded_fallback: bool,
    pub next_seq: u32,
    pub folder_renaming: bool,
    pub folder_draft: String,
    pub folder_refill: u32,
    pub folder_adding: bool,
    pub folder_pick_query: String,
    pub folder_pick_refill: u32,
    pub folder_pick_staged: Vec<String>,
    pub drawer_tab: AppCategory,
    pub drawer_query: String,
    pub drawer_refill: u32,
    pub drawer_settings: bool,
    pub drawer_letter: Option<char>,
    pub drawer_reveal: u32,
    pub drawer_color: Option<ColorBucket>,
    pub drawer_menu: Option<String>,
    pub drawer_searching: bool,
    pub picker_query: String,
    pub picker_refill: u64,
    pub picker_cat: Option<WidgetCategory>,
    pub context_menu: Option<HomeMenuTarget>,
    pub menu_at: Option<(f32, f32)>,
    pub quota_page: usize,
    pub quota_renaming: Option<String>,
    pub quota_draft: String,
    pub quota_refill: u32,
    pub page_dir: i8,
    pub color_cache: HashMap<String, (usize, ColorBucket)>,
    suggested_checked: bool,
    pub started: bool,
}

impl HomeState {
    fn alloc_id(&mut self, prefix: &str) -> String {
        self.next_seq = self.next_seq.saturating_add(1);
        format!("{prefix}-{}", self.next_seq)
    }

    fn alloc_unique_id(&mut self, cfg: &HomeConfig, prefix: &str) -> String {
        loop {
            let candidate = self.alloc_id(prefix);
            let exists = cfg.pages.iter().any(|p| {
                p.id == candidate || p.items.iter().any(|item| item.item_id() == candidate)
            });
            if !exists {
                return candidate;
            }
        }
    }

    pub fn ensure_seeded(&mut self, cfg: &mut HomeConfig, apps: &[Installed], pins: &[String]) {
        if !cfg.pages.is_empty() && !(self.seeded_fallback && !apps.is_empty()) {
            self.seeded = true;
            self.seeded_fallback = false;
            self.seeded_apps = true;
            let max_page = cfg.pages.len().saturating_sub(1);
            cfg.default_page = cfg.default_page.min(max_page);
            self.page = self.page.min(max_page);
            return;
        }

        if apps.is_empty() {
            let items = vec![
                HomeItem::Widget { id: self.alloc_id("w"), kind: HomeWidgetKind::QuickClean },
                HomeItem::Widget { id: self.alloc_id("w"), kind: HomeWidgetKind::QuickLock },
                HomeItem::Widget { id: self.alloc_id("w"), kind: HomeWidgetKind::QuickWifi },
                HomeItem::Widget { id: self.alloc_id("w"), kind: HomeWidgetKind::QuickNight },
                HomeItem::Widget { id: self.alloc_id("w"), kind: HomeWidgetKind::FocusCard },
                HomeItem::Widget { id: self.alloc_id("w"), kind: HomeWidgetKind::SystemCard },
            ];
            cfg.pages = vec![HomePage { id: self.alloc_id("page"), items, spots: BTreeMap::new() }];
            self.seeded = true;
            self.seeded_apps = false;
            self.seeded_fallback = true;
            return;
        }

        let mut p1 = vec![
            HomeItem::Widget { id: self.alloc_id("w"), kind: HomeWidgetKind::QuickClean },
            HomeItem::Widget { id: self.alloc_id("w"), kind: HomeWidgetKind::QuickLock },
            HomeItem::Widget { id: self.alloc_id("w"), kind: HomeWidgetKind::QuickWifi },
            HomeItem::Widget { id: self.alloc_id("w"), kind: HomeWidgetKind::QuickBluetooth },
            HomeItem::Widget { id: self.alloc_id("w"), kind: HomeWidgetKind::SuggestedApps },
            HomeItem::Widget { id: self.alloc_id("w"), kind: HomeWidgetKind::MusicCard },
            HomeItem::Widget { id: self.alloc_id("w"), kind: HomeWidgetKind::NotesCard },
            HomeItem::Widget { id: self.alloc_id("w"), kind: HomeWidgetKind::FocusCard },
        ];

        let non_loose: Vec<&Installed> = apps.iter().filter(|a| !a.loose).collect();
        let pool: Vec<&Installed> = if non_loose.is_empty() { apps.iter().collect() } else { non_loose };

        let mut picked_ids: Vec<String> = Vec::new();
        let mut used: HashSet<&str> = HashSet::new();

        for pin in pins {
            if picked_ids.len() >= 8 {
                break;
            }
            if let Some(a) = pool.iter().find(|a| a.id == *pin)
                && used.insert(a.id.as_str())
            {
                picked_ids.push(a.id.clone());
            }
        }

        const PRIORITY: &[&str] = &[
            "chrome", "edge", "firefox", "coccoc", "brave", "zalo", "discord", "telegram",
            "vscode", "visual studio code", "cursor", "spotify", "steam", "terminal",
            "explorer", "notion", "figma", "word", "excel",
        ];
        for kw in PRIORITY {
            if picked_ids.len() >= 8 {
                break;
            }
            if let Some(a) = pool.iter().find(|a| {
                !used.contains(a.id.as_str())
                    && (search::bare(&a.name).contains(kw)
                        || search::bare(&a.exe).contains(kw)
                        || search::bare(&a.id).contains(kw))
            }) && used.insert(a.id.as_str())
            {
                picked_ids.push(a.id.clone());
            }
        }

        for a in &pool {
            if picked_ids.len() >= 6 {
                break;
            }
            if used.insert(a.id.as_str()) {
                picked_ids.push(a.id.clone());
            }
        }

        for id in picked_ids {
            p1.push(HomeItem::App { id });
        }

        let remaining: Vec<String> = pool
            .iter()
            .filter(|a| !used.contains(a.id.as_str()))
            .take(6)
            .map(|a| a.id.clone())
            .collect();
        if remaining.len() >= 2 {
            p1.push(HomeItem::Folder {
                id: self.alloc_id("f"),
                name: t!("Thư mục", "Folder").into(),
                style: FolderStyle::Large,
                apps: remaining,
            });
        }

        let mut pages = vec![HomePage { id: self.alloc_id("page"), items: p1, spots: BTreeMap::new() }];

        let mut p2 = Vec::new();
        for cat in [
            AppCategory::Social,
            AppCategory::Productivity,
            AppCategory::Entertainment,
            AppCategory::Tools,
        ] {
            let mut cat_apps = Vec::new();
            let mut seen_cat = HashSet::new();
            for a in &pool {
                if classify_app(a) == cat && seen_cat.insert(a.id.as_str()) {
                    cat_apps.push(a.id.clone());
                    if cat_apps.len() >= 16 {
                        break;
                    }
                }
            }
            if cat_apps.len() >= 2 {
                p2.push(HomeItem::Folder {
                    id: self.alloc_id("f"),
                    name: cat.name().into(),
                    style: FolderStyle::Large,
                    apps: cat_apps,
                });
            }
        }
        if !p2.is_empty() {
            pages.push(HomePage { id: self.alloc_id("page"), items: p2, spots: BTreeMap::new() });
        }

        cfg.pages = pages;
        self.seeded = true;
        self.seeded_apps = true;
        self.seeded_fallback = false;
        let max_page = cfg.pages.len().saturating_sub(1);
        cfg.default_page = cfg.default_page.min(max_page);
        self.page = self.page.min(max_page);
    }

    pub fn collect_app_ids(cfg: &HomeConfig) -> Vec<String> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for page in &cfg.pages {
            for item in &page.items {
                match item {
                    HomeItem::App { id } => {
                        if !id.is_empty() && seen.insert(id.clone()) {
                            out.push(id.clone());
                        }
                    }
                    HomeItem::Folder { apps, .. } => {
                        for id in apps {
                            if !id.is_empty() && seen.insert(id.clone()) {
                                out.push(id.clone());
                            }
                        }
                    }
                    HomeItem::Widget { .. } => {}
                }
            }
        }
        out
    }

    pub fn has_widget_kind_on_page(cfg: &HomeConfig, page: usize, kind: HomeWidgetKind) -> bool {
        cfg.pages.get(page).is_some_and(|p| {
            p.items.iter().any(|it| matches!(it, HomeItem::Widget { kind: k, .. } if *k == kind))
        })
    }

    pub fn ensure_suggested_widget(&mut self, cfg: &mut HomeConfig) {
        if self.suggested_checked || cfg.pages.is_empty() || cfg.lock_layout {
            return;
        }
        self.suggested_checked = true;
        let has_any = cfg.pages.iter().any(|p| {
            p.items.iter().any(|it| matches!(it, HomeItem::Widget { kind: HomeWidgetKind::SuggestedApps, .. }))
        });
        if !has_any && cfg.pages[0].items.len() <= 18 {
            let id = self.alloc_unique_id(cfg, "w");
            cfg.pages[0].items.insert(0, HomeItem::Widget { id, kind: HomeWidgetKind::SuggestedApps });
        }
    }

    pub fn active_widget_sources(cfg: &HomeConfig, page: usize) -> Vec<&'static str> {
        let mut out = vec!["weather"];
        if let Some(p) = cfg.pages.get(page) {
            for item in &p.items {
                if let HomeItem::Widget { kind, .. } = item {
                    if *kind == HomeWidgetKind::StorageCard {
                        for src in ["disks", "recycle_bin"] {
                            if !out.contains(&src) {
                                out.push(src);
                            }
                        }
                    } else if let Some(src) = kind.widget_source_id()
                        && !out.contains(&src)
                    {
                        out.push(src);
                    }
                }
            }
        }
        out
    }

    pub fn show_toast(&mut self, now: Ms, msg: impl Into<String>, ms: Ms) {
        self.toast = Some((msg.into(), now.saturating_add(ms)));
    }

    pub fn tick(&mut self, now: Ms) -> Option<Ms> {
        if let Some((_, until)) = &self.toast {
            if now >= *until {
                self.toast = None;
                return None;
            }
            return Some(*until);
        }
        None
    }

    pub fn find_folder<'a>(
        cfg: &'a HomeConfig,
        folder_id: &str,
    ) -> Option<(usize, &'a str, FolderStyle, &'a [String])> {
        for (page_idx, page) in cfg.pages.iter().enumerate() {
            for item in &page.items {
                if let HomeItem::Folder { id, name, style, apps } = item
                    && id == folder_id
                {
                    return Some((page_idx, name.as_str(), *style, apps.as_slice()));
                }
            }
        }
        None
    }

    pub fn color_of(&mut self, id: &str, pic: &Pic) -> ColorBucket {
        let ptr = Arc::as_ptr(&pic.0) as usize;
        if let Some(&(cached_ptr, bucket)) = self.color_cache.get(id)
            && cached_ptr == ptr
        {
            return bucket;
        }
        let bucket = dominant_color_bucket(pic);
        self.color_cache.insert(id.to_string(), (ptr, bucket));
        bucket
    }

    fn reset_folder_ui(&mut self) {
        self.folder_renaming = false;
        self.folder_draft.clear();
        self.folder_adding = false;
        self.folder_pick_query.clear();
        self.folder_pick_staged.clear();
    }

    pub(crate) fn clear_overlay_state(&mut self, prev: &Place, next: Option<&Place>) {
        if matches!(prev, Place::Folder(_)) && !matches!(next, Some(Place::Folder(_))) {
            self.reset_folder_ui();
        }
        if matches!(prev, Place::HomeMenu) && !matches!(next, Some(Place::HomeMenu)) {
            self.context_menu = None;
            self.menu_at = None;
        }
        if matches!(prev, Place::HomeQuota) && !matches!(next, Some(Place::HomeQuota)) {
            self.quota_renaming = None;
            self.quota_draft.clear();
        }
        if matches!(prev, Place::Drawer) && !matches!(next, Some(Place::Drawer)) {
            self.drawer_settings = false;
            self.drawer_menu = None;
            self.drawer_letter = None;
            self.drawer_color = None;
            self.drawer_searching = false;
            if !self.drawer_query.is_empty() {
                self.drawer_query.clear();
                self.drawer_refill = self.drawer_refill.wrapping_add(1);
            }
        }
        if matches!(prev, Place::WidgetPicker) && !matches!(next, Some(Place::WidgetPicker)) {
            if !self.picker_query.is_empty() {
                self.picker_query.clear();
                self.picker_refill = self.picker_refill.wrapping_add(1);
            }
            self.picker_cat = None;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Do {
    Page(usize),
    PageStep(i8),
    AddPage,
    RemovePage(usize),
    SetDefaultPage,
    ToggleEdit(bool),
    ToggleSelect(String),
    ClearSelect,
    GroupSelected,
    RemoveSelected,
    RemoveItem(String),
    ToggleFolderStyle(String),
    AddWidget(HomeWidgetKind),
    AddAppToHome(String),
    OpenFolder(String),
    FolderRenameStart,
    FolderRenameType(String),
    FolderRenameSave,
    FolderRenameCancel,
    FolderAddToggle,
    FolderAddSearch(String),
    FolderAddStage(String),
    FolderAddConfirm(String),
    FolderRemoveApp(String, String),
    FolderUnwrap(String),
    CycleTransition,
    SetTransition(TransitionEffect),
    ToggleSearch(bool),
    ToggleHideLabels(bool),
    ToggleAutoFill(bool),
    ToggleLockLayout(bool),
    ToggleHideDesktopIcons(bool),
    ToggleEnabled(bool),
    WidgetPickerType(String),
    WidgetPickerClear,
    WidgetPickerCat(Option<WidgetCategory>),
    DrawerTab(AppCategory),
    DrawerType(String),
    DrawerLetter(char),
    DrawerClearFilters,
    DrawerSettings(bool),
    DrawerSuggestions(bool),
    DrawerBg(DrawerBg),
    DrawerAz(bool),
    DrawerAutoPlace(bool),
    DrawerAutoSearch(bool),
    DrawerGroupColor(bool),
    DrawerColorFilter(Option<ColorBucket>),
    DrawerMenu(Option<String>),
    QuickClean,
    QuickLock,
    QuickWifi,
    QuickNight,
    QuickBluetooth,
    OpenContextMenu(HomeMenuTarget),
    OpenFolderRename(String),
    OpenFolderAdd(String),
    SelectAndEdit(String),
    MoveItemOrder(String, i8),
    MoveItemPage(String, i8),
    DragItem(u64, crate::msg::Sorted),
    RemoveWidgetKindOnPage(HomeWidgetKind),
    DrawerTabStep(i8),
    DrawerLaunchFirst,
    DrawerFocusSearch(bool),
    ScrollView(i32),
    QuotaToolStep(i8),
    QuotaSelectTool(Tool),
    QuotaPageStep(i8),
    QuotaRefresh,
    QuotaStartLabel(String),
    QuotaType(String),
    QuotaBackspace,
    QuotaCommitLabel,
    QuotaCancelLabel,
    QuotaActivateSlot(String),
    QuotaRemoveAccount(Tool, String),
}

impl App {
    pub(crate) fn home_load_missing_icons(&mut self, ids: Vec<String>, fx: &mut Vec<Effect>) {
        if ids.is_empty() {
            return;
        }
        let missing: Vec<String> = ids
            .into_iter()
            .filter(|id| !id.is_empty() && !self.start.icons.contains_key(id) && !self.custom_icons.contains_key(id))
            .collect();
        if missing.is_empty() {
            return;
        }
        self.load_start_icons(missing, fx);
    }

    pub(crate) fn home_sync_startup(&mut self, fx: &mut Vec<Effect>) {
        if !self.config.home.enabled || self.home.started {
            return;
        }
        self.home.started = true;
        self.home.ensure_seeded(&mut self.config.home, &self.start.apps, self.start.pinned.as_slice());
        let max_page = self.config.home.pages.len().saturating_sub(1);
        self.config.home.default_page = self.config.home.default_page.min(max_page);
        self.home.page = self.config.home.default_page;
        fx.push(Effect::LoadStart);
        fx.push(Effect::DesktopIcons(self.config.home.hide_desktop_icons));
        let ids = HomeState::collect_app_ids(&self.config.home);
        self.home_load_missing_icons(ids, fx);
    }

    pub(crate) fn home_moved(&mut self, before: Option<&Open>, fx: &mut Vec<Effect>) {
        let next = self.open.as_ref().map(|o| &o.place);
        if let Some(prev) = before.map(|o| &o.place) {
            self.home.clear_overlay_state(prev, next);
        }
        let opened_home_overlay = matches!(
            next,
            Some(
                Place::Folder(_)
                    | Place::Drawer
                    | Place::WidgetPicker
                    | Place::HomeSettings
                    | Place::HomeMenu
                    | Place::HomeQuota
            )
        );
        if opened_home_overlay {
            if self.start.apps.is_empty() {
                fx.push(Effect::LoadStart);
            }
            match next {
                Some(Place::Drawer) => {
                    self.home.drawer_searching = self.config.home.drawer_auto_search;
                    let ids: Vec<String> = self.start.apps.iter().map(|a| a.id.clone()).collect();
                    self.home_load_missing_icons(ids, fx);
                }
                Some(Place::Folder(fid)) => {
                    let ids = HomeState::find_folder(&self.config.home, fid)
                        .map(|(_, _, _, apps)| apps.to_vec())
                        .unwrap_or_default();
                    self.home_load_missing_icons(ids, fx);
                }
                _ => {
                    let ids = HomeState::collect_app_ids(&self.config.home);
                    self.home_load_missing_icons(ids, fx);
                }
            }
        }
    }

    pub(crate) fn home_back(&mut self, fx: &mut Vec<Effect>) -> bool {
        let Some(Open { place, .. }) = self.open.as_ref() else {
            return false;
        };
        match place {
            Place::HomeMenu => {
                self.set_open(None, fx);
                true
            }
            Place::Folder(_) => {
                if self.home.folder_renaming {
                    self.home.folder_renaming = false;
                    self.home.folder_draft.clear();
                    return true;
                }
                if self.home.folder_adding {
                    self.home.folder_adding = false;
                    self.home.folder_pick_query.clear();
                    self.home.folder_pick_staged.clear();
                    return true;
                }
                self.set_open(None, fx);
                true
            }
            Place::Drawer => {
                if self.home.drawer_menu.take().is_some() {
                    return true;
                }
                if self.home.drawer_settings {
                    self.home.drawer_settings = false;
                    return true;
                }
                if !self.home.drawer_query.is_empty() {
                    self.home.drawer_query.clear();
                    self.home.drawer_refill = self.home.drawer_refill.wrapping_add(1);
                    return true;
                }
                if self.home.drawer_color.take().is_some() {
                    return true;
                }
                if self.home.drawer_letter.take().is_some() {
                    return true;
                }
                self.home.drawer_searching = false;
                self.set_open(None, fx);
                true
            }
            Place::HomeQuota => {
                if self.home.quota_renaming.take().is_some() {
                    self.home.quota_draft.clear();
                    return true;
                }
                self.set_open(None, fx);
                true
            }
            Place::WidgetPicker => {
                if !self.home.picker_query.is_empty() {
                    self.home.picker_query.clear();
                    self.home.picker_refill = self.home.picker_refill.wrapping_add(1);
                    return true;
                }
                if self.home.picker_cat.take().is_some() {
                    return true;
                }
                self.set_open(None, fx);
                true
            }
            Place::HomeSettings => {
                self.set_open(None, fx);
                true
            }
            _ => false,
        }
    }

    fn home_guard_locked(&mut self, now: Ms) -> bool {
        if self.config.home.lock_layout {
            self.home.show_toast(
                now,
                t!("Bố cục đang khóa. Mở khóa trong Cài đặt để sửa.", "Layout is locked. Unlock in Settings to edit."),
                TOAST_GUARD_MS,
            );
            return true;
        }
        false
    }

    fn home_persist(&self, fx: &mut Vec<Effect>) {
        fx.push(Effect::EditConfig(Edit::Home(self.config.home.clone())));
    }

    fn home_clamp_page(&mut self) {
        let count = self.config.home.pages.len();
        if count == 0 {
            self.home.page = 0;
        } else if self.home.page >= count {
            self.home.page = count - 1;
        }
    }

    fn home_grid_dims(&self, mon: MonitorId) -> (usize, usize) {
        let screen_w = self.monitors.get(mon).map_or(1920.0, |m| {
            if m.scale > 0.0 {
                m.rect.w as f32 / m.scale
            } else {
                m.rect.w as f32
            }
        });
        grid_dims(screen_w)
    }

    fn home_move_item_to_target(
        &mut self,
        now: Ms,
        mon: MonitorId,
        id: &str,
        target: PageDropTarget,
        fx: &mut Vec<Effect>,
    ) {
        if self.home_guard_locked(now) {
            return;
        }
        self.home_clamp_page();
        let page_idx = self.home.page;
        let Some(pos) = self
            .config
            .home
            .pages
            .get(page_idx)
            .and_then(|p| p.items.iter().position(|it| it.item_id() == id))
        else {
            return;
        };
        let (cols, rows) = self.home_grid_dims(mon);
        let auto_fill = self.config.home.auto_fill;
        let item_clone = self.config.home.pages[page_idx].items[pos].clone();
        let len = self.config.home.pages.len();

        let target_idx = match target {
            PageDropTarget::New => {
                let new_id = self.home.alloc_unique_id(&self.config.home, "page");
                self.config.home.pages.push(HomePage { id: new_id, items: Vec::new(), spots: BTreeMap::new() });
                len
            }
            PageDropTarget::Next => {
                if let Some(found) = ((page_idx + 1)..len)
                    .find(|&p| page_can_fit(&self.config.home.pages[p], p, auto_fill, cols, rows, &item_clone))
                {
                    found
                } else {
                    let new_id = self.home.alloc_unique_id(&self.config.home, "page");
                    self.config.home.pages.push(HomePage { id: new_id, items: Vec::new(), spots: BTreeMap::new() });
                    len
                }
            }
            PageDropTarget::Prev => {
                let Some(found) = (0..page_idx)
                    .rev()
                    .find(|&p| page_can_fit(&self.config.home.pages[p], p, auto_fill, cols, rows, &item_clone))
                else {
                    self.home.show_toast(
                        now,
                        t!("Trang trước không còn đủ chỗ", "Previous page is full"),
                        TOAST_GUARD_MS,
                    );
                    return;
                };
                found
            }
            PageDropTarget::Page(idx) => {
                if idx == page_idx || idx >= len {
                    return;
                }
                if !page_can_fit(&self.config.home.pages[idx], idx, auto_fill, cols, rows, &item_clone) {
                    let n = idx + 1;
                    self.home.show_toast(
                        now,
                        crate::tf!("Trang {n} không còn đủ chỗ", "Page {n} is full"),
                        TOAST_GUARD_MS,
                    );
                    return;
                }
                idx
            }
        };

        if target_idx == page_idx {
            return;
        }
        let item = self.config.home.pages[page_idx].items.remove(pos);
        self.config.home.pages[page_idx].spots.remove(id);
        self.config.home.pages[target_idx].items.push(item);
        self.home.page_dir = if target_idx > page_idx { 1 } else { -1 };
        self.home.page = target_idx;
        self.home.drag = None;
        self.home.selected.retain(|x| x != id);
        let n = target_idx + 1;
        self.home.show_toast(
            now,
            crate::tf!("Đã chuyển sang trang {n}", "Moved to page {n}"),
            TOAST_MS,
        );
        self.home_persist(fx);
    }

    pub fn app_running(&self, id: &str) -> bool {
        self.apps.iter().any(|e| !e.windows.is_empty() && ids_match(&e.id, id))
    }

    pub fn recommended_apps(&self, limit: usize) -> Vec<String> {
        if limit == 0 {
            return Vec::new();
        }
        const DAILY_KEYWORDS: &[&str] = &[
            "antigravity", "chrome", "coccoc", "brave", "firefox", "vscode",
            "visual studio code", "cursor", "zalo", "discord", "telegram",
            "spotify", "terminal", "explorer", "powertoys", "notion", "obsidian",
            "figma", "word", "excel",
        ];
        const BLOAT_KEYWORDS: &[&str] = &[
            "solitaire", "xbox", "clipchamp", "get help", "feedback hub", "mixed reality",
        ];

        let bar_pins = self.config.apps.pinned.as_deref().unwrap_or(&[]);
        let mut scored: Vec<(i64, i64, String)> = Vec::new();
        let mut seen = HashSet::new();

        for app in self.start.visible_apps() {
            if !seen.insert(app.id.clone()) {
                continue;
            }
            let mut score: i64 = 0;
            let mut recency: i64 = 0;

            let traced = search::trace(&app.id);
            if let Some(u) = self.saved.uses.iter().find(|u| u.id == traced) {
                score += i64::from(u.count) * 120;
                recency = u.last;
            }

            if let Some(entry) = self.apps.iter().find(|e| {
                !e.windows.is_empty() && (ids_match(&e.id, &app.id) || ids_match(&e.name, &app.name))
            }) {
                let _ = entry;
                score += 180;
            }

            if bar_pins.iter().any(|p| ids_match(p, &app.id)) {
                score += 95;
            } else if self.start.pinned.iter().any(|p| ids_match(p, &app.id)) {
                score += 40;
            }

            let name_b = search::bare(&app.name);
            let exe_b = search::bare(&app.exe);
            let id_b = search::bare(&app.id);
            let fields = [name_b.as_str(), exe_b.as_str(), id_b.as_str()];

            if DAILY_KEYWORDS.iter().any(|kw| fields.iter().any(|f| f.contains(kw))) {
                score += 50;
            }
            if BLOAT_KEYWORDS.iter().any(|kw| fields.iter().any(|f| f.contains(kw))) {
                score -= 200;
            }

            scored.push((score, recency, app.id.clone()));
        }

        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)).then_with(|| a.2.cmp(&b.2)));
        scored.into_iter().take(limit).map(|(_, _, id)| id).collect()
    }

    pub(crate) fn home_do(&mut self, now: Ms, mon: MonitorId, what: Do, fx: &mut Vec<Effect>) {
        match what {
            Do::Page(idx) => {
                let prev = self.home.page;
                let next = if idx < self.config.home.pages.len() {
                    idx
                } else if !self.config.home.pages.is_empty() {
                    self.config.home.pages.len() - 1
                } else {
                    0
                };
                self.home.page_dir = if next > prev {
                    1
                } else if next < prev {
                    -1
                } else {
                    0
                };
                self.home.page = next;
                self.home.drag = None;
            }
            Do::PageStep(delta) => {
                let len = self.config.home.pages.len();
                if len == 0 {
                    return;
                }
                let next = (self.home.page as isize + isize::from(delta)).clamp(0, len as isize - 1) as usize;
                self.home.page_dir = delta.signum();
                self.home.page = next;
                self.home.drag = None;
            }
            Do::AddPage => {
                if self.home_guard_locked(now) {
                    return;
                }
                let id = self.home.alloc_unique_id(&self.config.home, "page");
                self.config.home.pages.push(HomePage { id, items: Vec::new(), spots: BTreeMap::new() });
                self.home.page = self.config.home.pages.len() - 1;
                self.home.show_toast(now, t!("Đã thêm trang mới", "Added new page"), TOAST_MS);
                self.home_persist(fx);
            }
            Do::RemovePage(idx) => {
                if self.home_guard_locked(now) {
                    return;
                }
                if self.config.home.pages.len() <= 1 {
                    self.home.show_toast(
                        now,
                        t!("Cần giữ ít nhất một trang", "Keep at least one page"),
                        TOAST_GUARD_MS,
                    );
                    return;
                }
                if idx >= self.config.home.pages.len() {
                    return;
                }
                self.config.home.pages.remove(idx);
                if idx < self.config.home.default_page {
                    self.config.home.default_page = self.config.home.default_page.saturating_sub(1);
                }
                if self.config.home.default_page >= self.config.home.pages.len() {
                    self.config.home.default_page = self.config.home.pages.len() - 1;
                }
                self.home_clamp_page();
                self.home.selected.clear();
                self.home.show_toast(now, t!("Đã xóa trang", "Removed page"), TOAST_MS);
                self.home_persist(fx);
            }
            Do::SetDefaultPage => {
                self.config.home.default_page = self.home.page;
                let n = self.home.page + 1;
                self.home.show_toast(
                    now,
                    crate::tf!("Đã đặt trang {n} làm mặc định", "Set page {n} as default"),
                    TOAST_MS,
                );
                self.home_persist(fx);
            }
            Do::ToggleEdit(on) => {
                if on && self.home_guard_locked(now) {
                    return;
                }
                self.home.editing = on;
                if !on {
                    self.home.selected.clear();
                    self.home.drag = None;
                }
            }
            Do::ToggleSelect(id) => {
                if let Some(pos) = self.home.selected.iter().position(|x| x == &id) {
                    self.home.selected.remove(pos);
                } else {
                    self.home.selected.push(id);
                }
            }
            Do::ClearSelect => {
                self.home.selected.clear();
            }
            Do::GroupSelected => {
                if self.home_guard_locked(now) {
                    return;
                }
                self.home_clamp_page();
                let page_idx = self.home.page;
                let Some(page) = self.config.home.pages.get(page_idx) else {
                    return;
                };
                let mut apps = Vec::new();
                let mut to_remove = HashSet::new();
                for item in &page.items {
                    if let HomeItem::App { id } = item
                        && self.home.selected.contains(id)
                    {
                        apps.push(id.clone());
                        to_remove.insert(id.clone());
                    }
                }
                if apps.len() < 2 {
                    self.home.show_toast(
                        now,
                        t!("Chọn ít nhất 2 ứng dụng để gom nhóm", "Select at least 2 apps to group"),
                        TOAST_GUARD_MS,
                    );
                    return;
                }
                let fid = self.home.alloc_unique_id(&self.config.home, "f");
                let page = &mut self.config.home.pages[page_idx];
                let insert_at = page
                    .items
                    .iter()
                    .position(|it| matches!(it, HomeItem::App { id } if to_remove.contains(id)))
                    .unwrap_or(page.items.len());
                let first_spot = page
                    .items
                    .iter()
                    .find_map(|it| match it {
                        HomeItem::App { id } if to_remove.contains(id) => page.spots.get(id).copied(),
                        _ => None,
                    });
                for id in &to_remove {
                    page.spots.remove(id);
                }
                if let Some(spot) = first_spot {
                    page.spots.insert(fid.clone(), spot);
                }
                page.items.retain(|it| !matches!(it, HomeItem::App { id } if to_remove.contains(id)));
                let pos = insert_at.min(page.items.len());
                page.items.insert(
                    pos,
                    HomeItem::Folder {
                        id: fid,
                        name: t!("Thư mục mới", "New folder").into(),
                        style: FolderStyle::Large,
                        apps,
                    },
                );
                self.home.selected.clear();
                self.home.show_toast(now, t!("Đã tạo thư mục", "Folder created"), TOAST_MS);
                self.home_persist(fx);
            }
            Do::RemoveSelected => {
                if self.home_guard_locked(now) {
                    return;
                }
                if self.home.selected.is_empty() {
                    return;
                }
                let sel: HashSet<String> = self.home.selected.drain(..).collect();
                let mut removed = 0usize;
                for page in &mut self.config.home.pages {
                    let before = page.items.len();
                    page.items.retain(|it| !sel.contains(it.item_id()));
                    for id in &sel {
                        page.spots.remove(id);
                    }
                    removed += before - page.items.len();
                }
                if removed > 0 {
                    self.home.show_toast(
                        now,
                        crate::tf!("Đã gỡ {removed} mục", "Removed {removed} items"),
                        TOAST_MS,
                    );
                    self.home_persist(fx);
                }
            }
            Do::RemoveItem(id) => {
                if self.home_guard_locked(now) {
                    return;
                }
                let mut removed = false;
                for page in &mut self.config.home.pages {
                    let before = page.items.len();
                    page.items.retain(|it| it.item_id() != id);
                    page.spots.remove(&id);
                    if page.items.len() != before {
                        removed = true;
                    }
                }
                self.home.selected.retain(|x| x != &id);
                if removed {
                    self.home.show_toast(now, t!("Đã gỡ khỏi màn hình chính", "Removed from Home"), TOAST_MS);
                    self.home_persist(fx);
                }
            }
            Do::ToggleFolderStyle(fid) => {
                if self.home_guard_locked(now) {
                    return;
                }
                let mut changed = false;
                for page in &mut self.config.home.pages {
                    for item in &mut page.items {
                        if let HomeItem::Folder { id, style, .. } = item
                            && *id == fid
                        {
                            *style = style.toggle();
                            changed = true;
                        }
                    }
                }
                if changed {
                    self.home_persist(fx);
                }
            }
            Do::AddWidget(kind) => {
                if self.home_guard_locked(now) {
                    return;
                }
                if self.config.home.pages.is_empty() {
                    let pid = self.home.alloc_unique_id(&self.config.home, "page");
                    self.config.home.pages.push(HomePage { id: pid, items: Vec::new(), spots: BTreeMap::new() });
                }
                self.home_clamp_page();
                let cur = self.home.page;
                let (cols, rows) = self.home_grid_dims(mon);
                let auto_fill = self.config.home.auto_fill;
                if page_has_placed_widget(&self.config.home.pages[cur], cur, auto_fill, cols, rows, kind) {
                    self.home.show_toast(
                        now,
                        t!("Tiện ích đã có trên trang này", "Widget is already on this page"),
                        TOAST_GUARD_MS,
                    );
                    return;
                }
                let unplaced_ids: Vec<String> = self.config.home.pages[cur]
                    .items
                    .iter()
                    .filter(|it| matches!(it, HomeItem::Widget { kind: k, .. } if *k == kind))
                    .map(|it| it.item_id().to_string())
                    .collect();
                if !unplaced_ids.is_empty() {
                    let page = &mut self.config.home.pages[cur];
                    page.items.retain(|it| !matches!(it, HomeItem::Widget { kind: k, .. } if *k == kind));
                    for id in unplaced_ids {
                        page.spots.remove(&id);
                    }
                }
                let wid = self.home.alloc_unique_id(&self.config.home, "w");
                let item = HomeItem::Widget { id: wid, kind };
                let len = self.config.home.pages.len();
                let target_idx = if page_can_fit(&self.config.home.pages[cur], cur, auto_fill, cols, rows, &item) {
                    cur
                } else if let Some(found) = ((cur + 1)..len)
                    .chain(0..cur)
                    .find(|&p| {
                        !HomeState::has_widget_kind_on_page(&self.config.home, p, kind)
                            && page_can_fit(&self.config.home.pages[p], p, auto_fill, cols, rows, &item)
                    })
                {
                    found
                } else {
                    let pid = self.home.alloc_unique_id(&self.config.home, "page");
                    self.config.home.pages.push(HomePage { id: pid, items: Vec::new(), spots: BTreeMap::new() });
                    len
                };
                self.config.home.pages[target_idx].items.push(item);
                if target_idx != cur {
                    self.home.page_dir = if target_idx > cur { 1 } else { -1 };
                    self.home.page = target_idx;
                    self.home.drag = None;
                    let n = target_idx + 1;
                    self.home.show_toast(
                        now,
                        crate::tf!("Đã thêm {} vào trang {n}", "Added {} to page {n}", kind.name()),
                        TOAST_MS,
                    );
                } else {
                    self.home.show_toast(
                        now,
                        crate::tf!("Đã thêm {}", "Added {}", kind.name()),
                        TOAST_MS,
                    );
                }
                self.home_persist(fx);
            }
            Do::AddAppToHome(app_id) => {
                if self.home_guard_locked(now) {
                    return;
                }
                if self.config.home.pages.is_empty() {
                    let pid = self.home.alloc_unique_id(&self.config.home, "page");
                    self.config.home.pages.push(HomePage { id: pid, items: Vec::new(), spots: BTreeMap::new() });
                }
                self.home_clamp_page();
                let cur = self.home.page;
                let (cols, rows) = self.home_grid_dims(mon);
                let auto_fill = self.config.home.auto_fill;
                if page_has_placed_app(&self.config.home.pages[cur], cur, auto_fill, cols, rows, &app_id) {
                    self.home.show_toast(
                        now,
                        t!("Ứng dụng đã có trên trang này", "App is already on this page"),
                        TOAST_GUARD_MS,
                    );
                    return;
                }
                if self.config.home.pages[cur]
                    .items
                    .iter()
                    .any(|it| matches!(it, HomeItem::App { id } if *id == app_id))
                {
                    let page = &mut self.config.home.pages[cur];
                    page.items.retain(|it| !matches!(it, HomeItem::App { id } if *id == app_id));
                    page.spots.remove(&app_id);
                }
                let item = HomeItem::App { id: app_id.clone() };
                let len = self.config.home.pages.len();
                let target_idx = if page_can_fit(&self.config.home.pages[cur], cur, auto_fill, cols, rows, &item) {
                    cur
                } else if let Some(found) = ((cur + 1)..len)
                    .chain(0..cur)
                    .find(|&p| {
                        !self.config.home.pages[p]
                            .items
                            .iter()
                            .any(|it| matches!(it, HomeItem::App { id } if *id == app_id))
                            && page_can_fit(&self.config.home.pages[p], p, auto_fill, cols, rows, &item)
                    })
                {
                    found
                } else {
                    let pid = self.home.alloc_unique_id(&self.config.home, "page");
                    self.config.home.pages.push(HomePage { id: pid, items: Vec::new(), spots: BTreeMap::new() });
                    len
                };
                self.config.home.pages[target_idx].items.push(item);
                if target_idx != cur {
                    self.home.page_dir = if target_idx > cur { 1 } else { -1 };
                    self.home.page = target_idx;
                    self.home.drag = None;
                    let n = target_idx + 1;
                    self.home.show_toast(
                        now,
                        crate::tf!("Đã thêm vào trang {n}", "Added to page {n}"),
                        TOAST_MS,
                    );
                } else {
                    self.home.show_toast(now, t!("Đã thêm vào màn hình chính", "Added to Home"), TOAST_MS);
                }
                self.home_load_missing_icons(vec![app_id], fx);
                self.home_persist(fx);
            }
            Do::OpenFolder(fid) => {
                if HomeState::find_folder(&self.config.home, &fid).is_some() {
                    self.set_open(Some(Open { monitor: mon, place: Place::Folder(fid), held: true }), fx);
                }
            }
            Do::FolderRenameStart => {
                if self.home_guard_locked(now) {
                    return;
                }
                if let Some(Open { place: Place::Folder(fid), .. }) = &self.open
                    && let Some((_, name, _, _)) = HomeState::find_folder(&self.config.home, fid)
                {
                    self.home.folder_renaming = true;
                    self.home.folder_draft = name.to_string();
                    self.home.folder_refill = self.home.folder_refill.wrapping_add(1);
                }
            }
            Do::FolderRenameType(text) => {
                self.home.folder_draft = text;
            }
            Do::FolderRenameSave => {
                if self.home_guard_locked(now) {
                    return;
                }
                let trimmed = self.home.folder_draft.trim().to_string();
                let folder_id = match &self.open {
                    Some(Open { place: Place::Folder(fid), .. }) => Some(fid.clone()),
                    _ => None,
                };
                self.home.folder_renaming = false;
                self.home.folder_draft.clear();
                if let Some(fid) = folder_id
                    && !trimmed.is_empty()
                {
                    for page in &mut self.config.home.pages {
                        for item in &mut page.items {
                            if let HomeItem::Folder { id, name, .. } = item
                                && *id == fid
                            {
                                *name = trimmed.clone();
                            }
                        }
                    }
                    self.home.show_toast(now, t!("Đã đổi tên thư mục", "Folder renamed"), TOAST_MS);
                    self.home_persist(fx);
                }
            }
            Do::FolderRenameCancel => {
                self.home.folder_renaming = false;
                self.home.folder_draft.clear();
            }
            Do::FolderAddToggle => {
                if !self.home.folder_adding && self.home_guard_locked(now) {
                    return;
                }
                self.home.folder_adding = !self.home.folder_adding;
                self.home.folder_pick_query.clear();
                self.home.folder_pick_refill = self.home.folder_pick_refill.wrapping_add(1);
                self.home.folder_pick_staged.clear();
                if self.home.folder_adding {
                    let ids: Vec<String> = self.start.apps.iter().map(|a| a.id.clone()).collect();
                    self.home_load_missing_icons(ids, fx);
                }
            }
            Do::FolderAddSearch(q) => {
                self.home.folder_pick_query = q;
            }
            Do::FolderAddStage(app_id) => {
                if let Some(pos) = self.home.folder_pick_staged.iter().position(|x| x == &app_id) {
                    self.home.folder_pick_staged.remove(pos);
                } else {
                    self.home.folder_pick_staged.push(app_id);
                }
            }
            Do::FolderAddConfirm(fid) => {
                if self.home_guard_locked(now) {
                    return;
                }
                let staged = std::mem::take(&mut self.home.folder_pick_staged);
                self.home.folder_adding = false;
                self.home.folder_pick_query.clear();
                if staged.is_empty() {
                    return;
                }
                let mut added = 0usize;
                let mut added_ids = Vec::new();
                for page in &mut self.config.home.pages {
                    for item in &mut page.items {
                        if let HomeItem::Folder { id, apps, .. } = item
                            && *id == fid
                        {
                            for app_id in &staged {
                                if !apps.contains(app_id) {
                                    apps.push(app_id.clone());
                                    added_ids.push(app_id.clone());
                                    added += 1;
                                }
                            }
                        }
                    }
                }
                if added > 0 {
                    self.home_load_missing_icons(added_ids, fx);
                    self.home.show_toast(
                        now,
                        crate::tf!("Đã thêm {added} ứng dụng", "Added {added} apps"),
                        TOAST_MS,
                    );
                    self.home_persist(fx);
                }
            }
            Do::FolderRemoveApp(fid, app_id) => {
                if self.home_guard_locked(now) {
                    return;
                }
                let mut changed = false;
                let mut emptied = false;
                for page in &mut self.config.home.pages {
                    let mut remove_idx = None;
                    for (idx, item) in page.items.iter_mut().enumerate() {
                        if let HomeItem::Folder { id, apps, .. } = item
                            && *id == fid
                        {
                            let before = apps.len();
                            apps.retain(|x| x != &app_id);
                            changed |= apps.len() != before;
                            if apps.is_empty() {
                                remove_idx = Some(idx);
                            }
                        }
                    }
                    if let Some(idx) = remove_idx {
                        page.items.remove(idx);
                        page.spots.remove(&fid);
                        emptied = true;
                    }
                }
                if changed {
                    if emptied
                        && matches!(&self.open, Some(Open { place: Place::Folder(open_id), .. }) if open_id == &fid)
                    {
                        self.set_open(None, fx);
                    }
                    self.home.show_toast(now, t!("Đã gỡ khỏi thư mục", "Removed from folder"), TOAST_MS);
                    self.home_persist(fx);
                }
            }
            Do::FolderUnwrap(fid) => {
                if self.home_guard_locked(now) {
                    return;
                }
                let mut unwrapped = false;
                for page in &mut self.config.home.pages {
                    if let Some(pos) = page.items.iter().position(|it| it.item_id() == fid && it.is_folder())
                        && let HomeItem::Folder { apps, .. } = page.items.remove(pos)
                    {
                        page.spots.remove(&fid);
                        for (offset, app_id) in apps.into_iter().enumerate() {
                            page.items.insert(pos + offset, HomeItem::App { id: app_id });
                        }
                        unwrapped = true;
                        break;
                    }
                }
                if unwrapped {
                    if matches!(&self.open, Some(Open { place: Place::Folder(open_id), .. }) if open_id == &fid) {
                        self.set_open(None, fx);
                    }
                    self.home.show_toast(now, t!("Đã giải nén thư mục", "Folder unwrapped"), TOAST_MS);
                    self.home_persist(fx);
                }
            }
            Do::CycleTransition => {
                self.config.home.transition = self.config.home.transition.next();
                self.home_persist(fx);
            }
            Do::SetTransition(effect) => {
                self.config.home.transition = effect;
                self.home_persist(fx);
            }
            Do::ToggleSearch(on) => {
                self.config.home.show_search = on;
                self.home_persist(fx);
            }
            Do::ToggleHideLabels(on) => {
                self.config.home.hide_labels = on;
                self.home_persist(fx);
            }
            Do::ToggleAutoFill(on) => {
                self.config.home.auto_fill = on;
                self.home_persist(fx);
            }
            Do::ToggleLockLayout(on) => {
                self.config.home.lock_layout = on;
                if on {
                    self.home.editing = false;
                    self.home.selected.clear();
                    self.home.drag = None;
                    self.home.folder_renaming = false;
                    self.home.folder_draft.clear();
                    self.home.folder_adding = false;
                    self.home.folder_pick_query.clear();
                    self.home.folder_pick_staged.clear();
                    if matches!(self.open.as_ref().map(|o| &o.place), Some(Place::HomeMenu)) {
                        self.set_open(None, fx);
                    }
                }
                self.home_persist(fx);
            }
            Do::ToggleHideDesktopIcons(on) => {
                self.config.home.hide_desktop_icons = on;
                fx.push(Effect::DesktopIcons(self.config.home.enabled && on));
                self.home_persist(fx);
            }
            Do::ToggleEnabled(on) => {
                self.config.home.enabled = on;
                if on {
                    self.home.started = false;
                    self.home_sync_startup(fx);
                } else {
                    self.home.editing = false;
                    self.home.selected.clear();
                    self.home.drag = None;
                    self.home.started = false;
                    if matches!(
                        self.open.as_ref().map(|o| &o.place),
                        Some(
                            Place::Folder(_)
                                | Place::Drawer
                                | Place::WidgetPicker
                                | Place::HomeSettings
                                | Place::HomeMenu
                                | Place::HomeQuota
                        )
                    ) {
                        self.set_open(None, fx);
                    }
                }
                let hide = on && self.config.home.hide_desktop_icons;
                if !fx.contains(&Effect::DesktopIcons(hide)) {
                    fx.push(Effect::DesktopIcons(hide));
                }
                self.home_persist(fx);
            }
            Do::WidgetPickerType(q) => {
                self.home.picker_query = q;
            }
            Do::WidgetPickerClear => {
                self.home.picker_query.clear();
                self.home.picker_refill = self.home.picker_refill.wrapping_add(1);
                self.home.picker_cat = None;
            }
            Do::WidgetPickerCat(cat) => {
                self.home.picker_cat = cat;
            }
            Do::DrawerClearFilters => {
                self.home.drawer_query.clear();
                self.home.drawer_refill = self.home.drawer_refill.wrapping_add(1);
                self.home.drawer_color = None;
                self.home.drawer_tab = AppCategory::All;
                self.home.drawer_letter = None;
            }
            Do::DrawerTab(tab) => {
                self.home.drawer_tab = tab;
                self.home.drawer_letter = None;
                self.home.drawer_menu = None;
            }
            Do::DrawerType(q) => {
                self.home.drawer_query = q;
                self.home.drawer_letter = None;
                self.home.drawer_menu = None;
            }
            Do::DrawerLetter(c) => {
                let upper = c.to_ascii_uppercase();
                self.home.drawer_letter = if self.home.drawer_letter == Some(upper) {
                    None
                } else {
                    Some(upper)
                };
                self.home.drawer_reveal = self.home.drawer_reveal.wrapping_add(1);
            }
            Do::DrawerSettings(on) => {
                self.home.drawer_settings = on;
                self.home.drawer_menu = None;
            }
            Do::DrawerSuggestions(on) => {
                self.config.home.drawer_suggestions = on;
                self.home_persist(fx);
            }
            Do::DrawerBg(bg) => {
                self.config.home.drawer_bg = bg;
                self.home_persist(fx);
            }
            Do::DrawerAz(on) => {
                self.config.home.drawer_az = on;
                self.home_persist(fx);
            }
            Do::DrawerAutoPlace(on) => {
                self.config.home.drawer_auto_place = on;
                self.home_persist(fx);
            }
            Do::DrawerAutoSearch(on) => {
                self.config.home.drawer_auto_search = on;
                self.home_persist(fx);
            }
            Do::DrawerGroupColor(on) => {
                self.config.home.drawer_group_color = on;
                if !on {
                    self.home.drawer_color = None;
                }
                self.home_persist(fx);
            }
            Do::DrawerColorFilter(color) => {
                self.home.drawer_color = color;
            }
            Do::DrawerMenu(id) => {
                self.home.drawer_menu = id;
            }
            Do::QuickClean => {
                self.on_action(now, mon, Action::Clean, fx);
                self.home.show_toast(now, t!("Đang dọn RAM...", "Cleaning RAM..."), TOAST_MS);
            }
            Do::QuickLock => {
                fx.push(Effect::Sys(Sys::Lock));
            }
            Do::QuickWifi => {
                if let Some(on) = self.control.radios.wifi {
                    self.on_action(now, mon, Action::Set(Set::Wifi(!on)), fx);
                    self.home.show_toast(
                        now,
                        if !on { t!("Đã bật Wi-Fi", "Wi-Fi turned on") } else { t!("Đã tắt Wi-Fi", "Wi-Fi turned off") },
                        TOAST_MS,
                    );
                } else {
                    fx.push(Effect::Sys(Sys::SettingsWifi));
                    self.home.show_toast(
                        now,
                        t!("Mở cài đặt Wi-Fi...", "Opening Wi-Fi settings..."),
                        TOAST_MS,
                    );
                }
            }
            Do::QuickBluetooth => {
                if let Some(on) = self.control.radios.bluetooth {
                    self.on_action(now, mon, Action::Set(Set::Bluetooth(!on)), fx);
                    self.home.show_toast(
                        now,
                        if !on {
                            t!("Đã bật Bluetooth", "Bluetooth turned on")
                        } else {
                            t!("Đã tắt Bluetooth", "Bluetooth turned off")
                        },
                        TOAST_MS,
                    );
                } else {
                    fx.push(Effect::Sys(Sys::SettingsBluetooth));
                    self.home.show_toast(
                        now,
                        t!("Mở cài đặt Bluetooth...", "Opening Bluetooth settings..."),
                        TOAST_MS,
                    );
                }
            }
            Do::QuickNight => {
                let had = self.control.power.night.is_some();
                let on = self.control.power.night.unwrap_or(false);
                self.on_action(now, mon, Action::Set(Set::Night(!on)), fx);
                if had {
                    self.home.show_toast(
                        now,
                        if !on { t!("Đã bật ánh sáng đêm", "Night light on") } else { t!("Đã tắt ánh sáng đêm", "Night light off") },
                        TOAST_MS,
                    );
                }
            }
            Do::OpenContextMenu(target) => {
                self.home.context_menu = Some(target);
                self.set_open(Some(Open { monitor: mon, place: Place::HomeMenu, held: true }), fx);
            }
            Do::OpenFolderRename(fid) => {
                if self.home_guard_locked(now) {
                    return;
                }
                if let Some((_, name, _, _)) = HomeState::find_folder(&self.config.home, &fid) {
                    let name = name.to_string();
                    self.set_open(Some(Open { monitor: mon, place: Place::Folder(fid), held: true }), fx);
                    self.home.folder_renaming = true;
                    self.home.folder_draft = name;
                    self.home.folder_refill = self.home.folder_refill.wrapping_add(1);
                }
            }
            Do::OpenFolderAdd(fid) => {
                if self.home_guard_locked(now) {
                    return;
                }
                if HomeState::find_folder(&self.config.home, &fid).is_some() {
                    self.set_open(Some(Open { monitor: mon, place: Place::Folder(fid), held: true }), fx);
                    self.home.folder_adding = true;
                    self.home.folder_pick_query.clear();
                    self.home.folder_pick_refill = self.home.folder_pick_refill.wrapping_add(1);
                    self.home.folder_pick_staged.clear();
                    let ids: Vec<String> = self.start.apps.iter().map(|a| a.id.clone()).collect();
                    self.home_load_missing_icons(ids, fx);
                }
            }
            Do::SelectAndEdit(id) => {
                if self.home_guard_locked(now) {
                    return;
                }
                self.home.editing = true;
                if !self.home.selected.contains(&id) {
                    self.home.selected.push(id);
                }
                self.set_open(None, fx);
            }
            Do::MoveItemOrder(id, delta) => {
                if self.home_guard_locked(now) || delta == 0 {
                    return;
                }
                self.home_clamp_page();
                let Some(page) = self.config.home.pages.get_mut(self.home.page) else {
                    return;
                };
                let Some(pos) = page.items.iter().position(|it| it.item_id() == id) else {
                    return;
                };
                let len = page.items.len();
                let target = (pos as isize + isize::from(delta.signum())).clamp(0, len as isize - 1) as usize;
                if target != pos {
                    if !page.spots.is_empty() {
                        let a_id = page.items[pos].item_id().to_string();
                        let b_id = page.items[target].item_id().to_string();
                        let a_spot = page.spots.remove(&a_id);
                        let b_spot = page.spots.remove(&b_id);
                        if let Some(s) = b_spot {
                            page.spots.insert(a_id, s);
                        }
                        if let Some(s) = a_spot {
                            page.spots.insert(b_id, s);
                        }
                    }
                    let item = page.items.remove(pos);
                    page.items.insert(target, item);
                    self.home_persist(fx);
                }
            }
            Do::MoveItemPage(id, delta) => {
                if delta == 0 {
                    return;
                }
                let target = if delta > 0 {
                    PageDropTarget::Next
                } else {
                    PageDropTarget::Prev
                };
                self.home_move_item_to_target(now, mon, &id, target, fx);
            }
            Do::DragItem(item_hash, step) => {
                if self.home_guard_locked(now) || !self.home.editing {
                    self.home.drag = None;
                    return;
                }
                self.home_clamp_page();
                let page_idx = self.home.page;
                let auto_fill = self.config.home.auto_fill;
                match step {
                    crate::msg::Sorted::Start => {
                        let Some(page) = self.config.home.pages.get(page_idx) else {
                            return;
                        };
                        if let Some(item) = page.items.iter().find(|it| item_sort_id(it.item_id()) == item_hash) {
                            self.home.drag = Some(HomeDrag {
                                item_id: item.item_id().to_string(),
                                span: item.span(),
                                target: None,
                                target_page: None,
                                grid: None,
                            });
                        }
                    }
                    crate::msg::Sorted::Near(cell_code, _) | crate::msg::Sorted::Over(cell_code) => {
                        if let Some(pt) = decode_page_drop(cell_code) {
                            if let Some(drag) = self.home.drag.as_mut() {
                                drag.target_page = Some(pt);
                                drag.target = None;
                            }
                            return;
                        }
                        let Some((c, r, cols, rows)) = decode_grid_cell(cell_code) else {
                            return;
                        };
                        let Some(page) = self.config.home.pages.get(page_idx) else {
                            return;
                        };
                        let reserves_hero = page_reserves_hero(page, page_idx);
                        let Some(drag) = self.home.drag.as_mut() else {
                            return;
                        };
                        let sc = usize::from(drag.span.0).clamp(1, cols);
                        let sr = usize::from(drag.span.1).clamp(1, rows);
                        let raw_c = c.saturating_sub(sc / 2).min(cols - sc);
                        let raw_r = r.saturating_sub(sr / 2).min(rows - sr);
                        let (tc, tr) = if reserves_hero {
                            let mut hero_occ = vec![false; cols * rows];
                            occ_mark(&mut hero_occ, cols, 0, 0, 4.min(cols), 2.min(rows));
                            if occ_free(&hero_occ, cols, rows, raw_c, raw_r, sc, sr) {
                                (raw_c, raw_r)
                            } else {
                                nearest_free(&hero_occ, cols, rows, raw_c, raw_r, sc, sr).unwrap_or((raw_c, raw_r))
                            }
                        } else {
                            (raw_c, raw_r)
                        };
                        drag.target_page = None;
                        drag.target = Some((tc as u8, tr as u8));
                        drag.grid = Some((cols as u8, rows as u8));
                    }
                    crate::msg::Sorted::Away => {}
                    crate::msg::Sorted::Cancel => {
                        self.home.drag = None;
                    }
                    crate::msg::Sorted::Drop => {
                        let Some(drag) = self.home.drag.take() else {
                            return;
                        };
                        if let Some(pt) = drag.target_page {
                            self.home_move_item_to_target(now, mon, &drag.item_id, pt, fx);
                            return;
                        }
                        let (Some((tc_u8, tr_u8)), Some((cols_u8, rows_u8))) = (drag.target, drag.grid) else {
                            return;
                        };
                        let (tc, tr) = (usize::from(tc_u8), usize::from(tr_u8));
                        let (cols, rows) = (usize::from(cols_u8), usize::from(rows_u8));
                        let Some(page) = self.config.home.pages.get_mut(page_idx) else {
                            return;
                        };
                        let current = layout_page_items(page, page_idx, auto_fill, cols, rows);
                        let Some(moved_pos) = current
                            .iter()
                            .find(|p| page.items.get(p.index).is_some_and(|it| it.item_id() == drag.item_id))
                            .copied()
                        else {
                            return;
                        };
                        if (moved_pos.col, moved_pos.row) == (tc, tr) {
                            return;
                        }
                        let old_spot = (moved_pos.col, moved_pos.row);
                        let sc = moved_pos.span_c;
                        let sr = moved_pos.span_r;
                        let target_rect = (tc, tr, sc, sr);

                        let mut occ = vec![false; cols * rows];
                        if page_reserves_hero(page, page_idx) {
                            occ_mark(&mut occ, cols, 0, 0, 4.min(cols), 2.min(rows));
                        }
                        if !occ_free(&occ, cols, rows, tc, tr, sc, sr) {
                            return;
                        }
                        occ_mark(&mut occ, cols, tc, tr, sc, sr);

                        let mut new_spots: BTreeMap<String, [u8; 2]> = BTreeMap::new();
                        new_spots.insert(drag.item_id.clone(), [tc as u8, tr as u8]);

                        let mut colliding = Vec::new();
                        for p in &current {
                            let item_id = page.items[p.index].item_id().to_string();
                            if item_id == drag.item_id {
                                continue;
                            }
                            let prect = (p.col, p.row, p.span_c, p.span_r);
                            if spans_overlap(prect, target_rect) {
                                colliding.push((*p, item_id));
                            } else if occ_free(&occ, cols, rows, p.col, p.row, p.span_c, p.span_r) {
                                occ_mark(&mut occ, cols, p.col, p.row, p.span_c, p.span_r);
                                new_spots.insert(item_id, [p.col as u8, p.row as u8]);
                            } else {
                                colliding.push((*p, item_id));
                            }
                        }

                        for (p, item_id) in colliding {
                            let swap_c = old_spot.0.min(cols - p.span_c);
                            let swap_r = old_spot.1.min(rows - p.span_r);
                            let placed = if occ_free(&occ, cols, rows, swap_c, swap_r, p.span_c, p.span_r) {
                                Some((swap_c, swap_r))
                            } else {
                                nearest_free(&occ, cols, rows, p.col, p.row, p.span_c, p.span_r)
                            };
                            if let Some((nc, nr)) = placed {
                                occ_mark(&mut occ, cols, nc, nr, p.span_c, p.span_r);
                                new_spots.insert(item_id, [nc as u8, nr as u8]);
                            }
                        }

                        page.spots = new_spots;
                        self.home_persist(fx);
                    }
                }
            }
            Do::RemoveWidgetKindOnPage(kind) => {
                if self.home_guard_locked(now) {
                    return;
                }
                self.home_clamp_page();
                let Some(page) = self.config.home.pages.get_mut(self.home.page) else {
                    return;
                };
                let before = page.items.len();
                let removed_ids: Vec<String> = page
                    .items
                    .iter()
                    .filter(|&it| matches!(it, HomeItem::Widget { kind: k, .. } if *k == kind))
                    .map(|it| it.item_id().to_string())
                    .collect();
                page.items.retain(|it| !matches!(it, HomeItem::Widget { kind: k, .. } if *k == kind));
                for id in removed_ids {
                    page.spots.remove(&id);
                }
                if page.items.len() != before {
                    self.home.show_toast(
                        now,
                        crate::tf!("Đã gỡ {}", "Removed {}", kind.name()),
                        TOAST_MS,
                    );
                    self.home_persist(fx);
                }
            }
            Do::DrawerTabStep(delta) => {
                let len = AppCategory::ALL.len() as isize;
                let cur = AppCategory::ALL.iter().position(|c| *c == self.home.drawer_tab).unwrap_or(0) as isize;
                let next = (cur + isize::from(delta.signum())).rem_euclid(len) as usize;
                self.home.drawer_tab = AppCategory::ALL[next];
                self.home.drawer_letter = None;
                self.home.drawer_menu = None;
            }
            Do::DrawerLaunchFirst => {
                let query = search::bare(&self.home.drawer_query);
                let tab = self.home.drawer_tab;
                let letter = self.home.drawer_letter;
                let color_filter = if self.config.home.drawer_group_color {
                    self.home.drawer_color
                } else {
                    None
                };
                let first_id = self
                    .start
                    .visible_apps()
                    .find(|app| {
                        if tab != AppCategory::All && classify_app(app) != tab {
                            return false;
                        }
                        if !query.is_empty()
                            && !search::bare(&app.name).contains(&query)
                            && !search::bare(&app.exe).contains(&query)
                        {
                            return false;
                        }
                        if let Some(ch) = letter {
                            let first = app
                                .name
                                .chars()
                                .find(|c| c.is_alphanumeric())
                                .map(|c| c.to_ascii_uppercase())
                                .unwrap_or('#');
                            if first != ch {
                                return false;
                            }
                        }
                        if let Some(want) = color_filter {
                            let bucket = self
                                .home
                                .color_cache
                                .get(&app.id)
                                .map(|&(_, b)| b)
                                .or_else(|| {
                                    self.custom_icons
                                        .get(&app.id)
                                        .or_else(|| self.start.icons.get(&app.id))
                                        .map(dominant_color_bucket)
                                })
                                .unwrap_or(ColorBucket::Neutral);
                            if bucket != want {
                                return false;
                            }
                        }
                        true
                    })
                    .map(|app| app.id.clone());
                if let Some(id) = first_id {
                    self.on_action(now, mon, Action::AppOpen(id), fx);
                }
            }
            Do::DrawerFocusSearch(on) => {
                self.home.drawer_searching = on;
            }
            Do::ScrollView(dy) => {
                fx.push(Effect::ScrollPop(dy));
            }
            Do::QuotaToolStep(delta) => {
                if delta == 0 {
                    return;
                }
                let current = self.saved.quota_tool.unwrap_or(Tool::Antigravity);
                let idx = Tool::PROVIDERS
                    .iter()
                    .position(|&t| t == current)
                    .unwrap_or(0) as isize;
                let len = Tool::PROVIDERS.len() as isize;
                let next = (idx + isize::from(delta.signum())).rem_euclid(len) as usize;
                self.saved.quota_tool = Some(Tool::PROVIDERS[next]);
                self.home.quota_page = 0;
                self.home.quota_renaming = None;
                self.home.quota_draft.clear();
                fx.push(Effect::Save(Box::new(self.saved.clone())));
            }
            Do::QuotaSelectTool(tool) => {
                self.saved.quota_tool = Some(tool);
                self.home.quota_page = 0;
                self.home.quota_renaming = None;
                self.home.quota_draft.clear();
                fx.push(Effect::Save(Box::new(self.saved.clone())));
            }
            Do::QuotaPageStep(delta) => {
                let tool = self.saved.quota_tool.unwrap_or(Tool::Antigravity);
                let count = self.quotas.iter().filter(|q| q.tool == tool).count();
                let pages = count.div_ceil(2).max(1);
                let next = (self.home.quota_page as isize + isize::from(delta.signum()))
                    .rem_euclid(pages as isize) as usize;
                self.home.quota_page = next;
            }
            Do::QuotaRefresh => {
                if !fx.contains(&Effect::RefreshQuota(Why::Manual)) {
                    fx.push(Effect::RefreshQuota(Why::Manual));
                }
                self.home.show_toast(
                    now,
                    t!("Đang làm mới hạn mức AI…", "Refreshing AI quota…"),
                    TOAST_MS,
                );
            }
            Do::QuotaStartLabel(target) => {
                let draft = if target == "+new" {
                    String::new()
                } else {
                    target.clone()
                };
                self.home.quota_renaming = Some(target);
                self.home.quota_draft = draft;
                self.home.quota_refill = self.home.quota_refill.wrapping_add(1);
            }
            Do::QuotaType(text) => {
                self.home.quota_draft = text;
            }
            Do::QuotaBackspace => {
                self.home.quota_draft.pop();
                self.home.quota_refill = self.home.quota_refill.wrapping_add(1);
            }
            Do::QuotaCancelLabel => {
                self.home.quota_renaming = None;
                self.home.quota_draft.clear();
            }
            Do::QuotaCommitLabel => {
                let Some(target) = self.home.quota_renaming.take() else {
                    return;
                };
                let label = self.home.quota_draft.trim().to_string();
                self.home.quota_draft.clear();
                if label.is_empty() {
                    return;
                }
                let tool = self.saved.quota_tool.unwrap_or(Tool::Antigravity);
                if target == "+new" {
                    if let Some(q) = self.quotas.iter().find(|q| q.tool == tool && q.account == label) {
                        let _ = q;
                        self.saved
                            .active_quota_account
                            .insert(tool.key().into(), label.clone());
                        self.home.show_toast(
                            now,
                            t!("Đã chọn slot tài khoản", "Account slot selected"),
                            TOAST_MS,
                        );
                    } else {
                        self.quotas.push(Quota {
                            tool,
                            account: label.clone(),
                            plan: None,
                            windows: Vec::new(),
                            source: QuotaSource::Tool,
                            state: QuotaState::Stale,
                            read_at: 0,
                        });
                        self.saved
                            .active_quota_account
                            .insert(tool.key().into(), label);
                        self.saved.quotas = self.quotas.clone();
                    }
                    fx.push(Effect::Save(Box::new(self.saved.clone())));
                } else {
                    let old_key = target;
                    let mut changed = false;
                    if let Some(q) = self
                        .quotas
                        .iter_mut()
                        .find(|q| q.tool == tool && q.account == old_key)
                    {
                        q.account = label.clone();
                        changed = true;
                    }
                    if self
                        .saved
                        .active_quota_account
                        .get(tool.key())
                        .is_some_and(|a| a == &old_key)
                    {
                        self.saved
                            .active_quota_account
                            .insert(tool.key().into(), label);
                        changed = true;
                    }
                    if changed {
                        self.saved.quotas = self.quotas.clone();
                        fx.push(Effect::Save(Box::new(self.saved.clone())));
                    }
                }
            }
            Do::QuotaActivateSlot(account) => {
                let tool = self.saved.quota_tool.unwrap_or(Tool::Antigravity);
                self.saved
                    .active_quota_account
                    .insert(tool.key().into(), account.clone());
                self.saved.quotas = self.quotas.clone();
                fx.push(Effect::Save(Box::new(self.saved.clone())));
                if !fx.contains(&Effect::RefreshQuota(Why::Manual)) {
                    fx.push(Effect::RefreshQuota(Why::Manual));
                }
                self.home.show_toast(
                    now,
                    t!("Đã chọn tài khoản đang dùng", "Active account updated"),
                    TOAST_MS,
                );
            }
            Do::QuotaRemoveAccount(tool, account) => {
                let before = self.quotas.len();
                self.quotas
                    .retain(|q| !(q.tool == tool && q.account == account));
                if self.quotas.len() != before {
                    if self
                        .saved
                        .active_quota_account
                        .get(tool.key())
                        .is_some_and(|a| a == &account)
                    {
                        self.saved.active_quota_account.remove(tool.key());
                    }
                    self.saved.quotas = self.quotas.clone();
                    let remaining = self.quotas.iter().filter(|q| q.tool == tool).count();
                    let pages = remaining.div_ceil(2).max(1);
                    if self.home.quota_page >= pages {
                        self.home.quota_page = pages - 1;
                    }
                    fx.push(Effect::Save(Box::new(self.saved.clone())));
                }
            }
        }
    }
}

fn ids_match(a: &str, b: &str) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    a.eq_ignore_ascii_case(b) || search::bare(a) == search::bare(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{self, Config};
    use crate::data::{Bitmap, MonitorInfo, Rect, Saved};
    use crate::msg::{Event, Msg};

    fn installed(id: &str, name: &str, exe: &str) -> Installed {
        Installed { id: id.into(), name: name.into(), exe: exe.into(), since: None, loose: false }
    }

    fn solid_pic(w: u32, h: u32, r: u8, g: u8, b: u8, a: u8) -> Pic {
        let af = f32::from(a) / 255.0;
        let pr = (f32::from(r) * af).round() as u8;
        let pg = (f32::from(g) * af).round() as u8;
        let pb = (f32::from(b) * af).round() as u8;
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..(w * h) {
            px.extend_from_slice(&[pb, pg, pr, a]);
        }
        Pic(Arc::new(Bitmap { w, h, px }))
    }

    #[test]
    fn classify_vn_and_global_apps() {
        assert_eq!(classify_app(&installed("zalo", "Zalo", "Zalo")), AppCategory::Social);
        assert_eq!(classify_app(&installed("discord", "Discord", "Discord")), AppCategory::Social);
        assert_eq!(classify_app(&installed("fb", "FB Lite", "fb")), AppCategory::Social);
        assert_eq!(classify_app(&installed("steam:123", "Some Indie", "game")), AppCategory::Entertainment);
        assert_eq!(classify_app(&installed("spotify", "Spotify", "Spotify")), AppCategory::Entertainment);
        assert_eq!(classify_app(&installed("vlc", "VLC Media Player", "vlc")), AppCategory::Entertainment);
        assert_eq!(classify_app(&installed("vscode", "Visual Studio Code", "code")), AppCategory::Productivity);
        assert_eq!(classify_app(&installed("cursor", "Cursor", "Cursor")), AppCategory::Productivity);
        assert_eq!(classify_app(&installed("word", "Microsoft Word", "WINWORD")), AppCategory::Productivity);
        assert_eq!(classify_app(&installed("chrome", "Google Chrome", "chrome")), AppCategory::Productivity);
        assert_eq!(classify_app(&installed("coccoc", "Cốc Cốc", "browser")), AppCategory::Productivity);
        assert_eq!(classify_app(&installed("wt", "Windows Terminal", "wt")), AppCategory::Tools);
        assert_eq!(classify_app(&installed("explorer", "File Explorer", "explorer")), AppCategory::Tools);
        assert_eq!(classify_app(&installed("cmd", "Command Prompt", "cmd")), AppCategory::Tools);
        assert_eq!(classify_app(&installed("calc", "Calculator", "calc")), AppCategory::Tools);
        assert_eq!(classify_app(&installed("unknown", "Mystery Utility", "myst")), AppCategory::Tools);
    }

    #[test]
    fn dominant_color_bucket_detects_hues_neutral_and_tie() {
        assert_eq!(dominant_color_bucket(&solid_pic(32, 32, 240, 30, 30, 255)), ColorBucket::Red);
        assert_eq!(dominant_color_bucket(&solid_pic(32, 32, 30, 220, 60, 255)), ColorBucket::Green);
        assert_eq!(dominant_color_bucket(&solid_pic(32, 32, 30, 90, 245, 255)), ColorBucket::Blue);
        assert_eq!(dominant_color_bucket(&solid_pic(32, 32, 128, 128, 128, 255)), ColorBucket::Neutral);
        assert_eq!(dominant_color_bucket(&solid_pic(32, 32, 240, 30, 30, 0)), ColorBucket::Neutral);
        assert_eq!(dominant_color_bucket(&solid_pic(32, 32, 250, 250, 250, 255)), ColorBucket::Neutral);

        let mut px = Vec::with_capacity(16 * 16 * 4);
        for y in 0..16 {
            for _ in 0..16 {
                if y < 8 {
                    px.extend_from_slice(&[0, 0, 255, 255]);
                } else {
                    px.extend_from_slice(&[255, 0, 0, 255]);
                }
            }
        }
        let tie_pic = Pic(Arc::new(Bitmap { w: 16, h: 16, px }));
        assert_eq!(dominant_color_bucket(&tie_pic), ColorBucket::Neutral);
    }

    #[test]
    fn ensure_seeded_handles_empty_few_and_rich_apps() {
        let mut state = HomeState::default();
        let mut cfg = HomeConfig::default();
        state.ensure_seeded(&mut cfg, &[], &[]);
        assert_eq!(cfg.pages.len(), 1);
        assert!(state.seeded && !state.seeded_apps);
        assert!(cfg.pages[0].items.iter().any(|it| matches!(it, HomeItem::Widget { kind: HomeWidgetKind::SystemCard, .. })));

        let few = vec![
            installed("chrome", "Google Chrome", "chrome"),
            installed("wt", "Windows Terminal", "wt"),
            installed("calc", "Calculator", "calc"),
        ];
        state.ensure_seeded(&mut cfg, &few, &["wt".into()]);
        assert!(state.seeded && state.seeded_apps);
        assert!(cfg.pages[0].items.iter().any(|it| matches!(it, HomeItem::App { id } if id == "wt")));

        let mut state2 = HomeState::default();
        let mut cfg2 = HomeConfig::default();
        let rich = vec![
            installed("zalo", "Zalo", "Zalo"),
            installed("discord", "Discord", "Discord"),
            installed("spotify", "Spotify", "Spotify"),
            installed("steam:1", "Half-Life", "hl"),
            installed("vscode", "Visual Studio Code", "code"),
            installed("chrome", "Google Chrome", "chrome"),
            installed("cursor", "Cursor", "Cursor"),
            installed("word", "Microsoft Word", "winword"),
            installed("wt", "Windows Terminal", "wt"),
            installed("explorer", "File Explorer", "explorer"),
            installed("calc", "Calculator", "calc"),
            installed("7zip", "7-Zip", "7zFM"),
            installed("notepad", "Notepad", "notepad"),
            installed("paint", "Paint", "mspaint"),
        ];
        state2.ensure_seeded(&mut cfg2, &rich, &["vscode".into()]);
        assert_eq!(cfg2.pages.len(), 2);
        assert!(cfg2.pages[0].items.iter().any(|it| it.is_folder()));
        assert!(cfg2.pages[1].items.iter().any(|it| it.is_folder()));
    }

    #[test]
    fn config_edit_home_round_trip_and_backward_compat() {
        let old = config::parse("[bar]\nposition = \"top\"\n").unwrap();
        assert_eq!(old.home, HomeConfig::default());

        let home = HomeConfig {
            hide_labels: true,
            transition: TransitionEffect::Zoom,
            drawer_bg: DrawerBg::Dark,
            default_page: 1,
            pages: vec![
                HomePage {
                    id: "page-1".into(),
                    spots: BTreeMap::new(),
                    items: vec![
                        HomeItem::Widget { id: "w-1".into(), kind: HomeWidgetKind::QuickClean },
                        HomeItem::App { id: "chrome".into() },
                        HomeItem::Folder {
                            id: "f-1".into(),
                            name: "Thư mục".into(),
                            style: FolderStyle::Compact,
                            apps: vec!["zalo".into(), "discord".into()],
                        },
                    ],
                },
                HomePage {
                    id: "page-2".into(),
                    spots: BTreeMap::new(),
                    items: vec![HomeItem::Widget { id: "w-2".into(), kind: HomeWidgetKind::WeatherCard }],
                },
            ],
            ..Default::default()
        };

        let src = format!("# keep me\n{}", config::DEFAULT);
        let edited = config::edit(&src, &Edit::Home(home.clone())).unwrap();
        assert!(edited.contains("# keep me"));
        let parsed = config::parse(&edited).unwrap();
        assert_eq!(parsed.home, home);
    }

    #[test]
    fn lock_layout_guards_mutating_actions() {
        let mut cfg = Config::default();
        cfg.home.lock_layout = true;
        cfg.home.pages = vec![HomePage {
            id: "page-1".into(),
            spots: BTreeMap::new(),
            items: vec![
                HomeItem::App { id: "a".into() },
                HomeItem::App { id: "b".into() },
                HomeItem::Folder {
                    id: "f-1".into(),
                    name: "Old".into(),
                    style: FolderStyle::Large,
                    apps: vec!["c".into(), "d".into()],
                },
            ],
        }];

        let mut app = App::new(cfg, Saved::default());
        app.on(
            0,
            Msg::Event(Event::Monitors(vec![MonitorInfo {
                rect: Rect { x: 0, y: 0, w: 1920, h: 1080 },
                scale: 1.0,
                hz: 60,
            }])),
        );

        app.on(10, Msg::Do(0, Action::Home(Do::AddPage)));
        assert_eq!(app.config.home.pages.len(), 1);
        assert!(app.home.toast.is_some());

        app.on(20, Msg::Do(0, Action::Home(Do::RemoveItem("a".into()))));
        assert_eq!(app.config.home.pages[0].items.len(), 3);

        app.on(30, Msg::Do(0, Action::Home(Do::AddWidget(HomeWidgetKind::ClockLarge))));
        assert_eq!(app.config.home.pages[0].items.len(), 3);

        app.on(40, Msg::Do(0, Action::Home(Do::ToggleFolderStyle("f-1".into()))));
        match &app.config.home.pages[0].items[2] {
            HomeItem::Folder { style, .. } => assert_eq!(*style, FolderStyle::Large),
            _ => panic!("expected folder"),
        }

        app.on(50, Msg::Do(0, Action::Home(Do::FolderUnwrap("f-1".into()))));
        assert_eq!(app.config.home.pages[0].items.len(), 3);

        app.on(60, Msg::Do(0, Action::Home(Do::ToggleEdit(true))));
        assert!(!app.home.editing);

        let fx = app.on(70, Msg::Do(0, Action::Home(Do::ToggleLockLayout(false))));
        assert!(fx.iter().any(|e| matches!(e, Effect::EditConfig(Edit::Home(_)))));
        let fx = app.on(80, Msg::Do(0, Action::Home(Do::AddPage)));
        assert_eq!(app.config.home.pages.len(), 2);
        assert!(fx.iter().any(|e| matches!(e, Effect::EditConfig(Edit::Home(_)))));
    }

    #[test]
    fn no_em_dashes_in_home_strings() {
        for k in HomeWidgetKind::ALL {
            assert!(!k.name().contains('—'));
            assert!(!k.summary().contains('—'));
        }
        for c in WidgetCategory::ALL {
            assert!(!c.name().contains('—'));
        }
        for c in AppCategory::ALL {
            assert!(!c.name().contains('—'));
        }
        for t in TransitionEffect::ALL {
            assert!(!t.name().contains('—'));
        }
        for b in DrawerBg::ALL {
            assert!(!b.name().contains('—'));
        }
        for c in ColorBucket::ALL {
            assert!(!c.name().contains('—'));
        }
    }

    #[test]
    fn home_keeps_icons_after_start_closes_and_loads_on_installed() {
        let mut app = App::new(Config::default(), Saved::default());
        let fx = app.on(
            0,
            Msg::Event(Event::Monitors(vec![MonitorInfo {
                rect: Rect { x: 0, y: 0, w: 1920, h: 1080 },
                scale: 1.0,
                hz: 60,
            }])),
        );
        assert!(fx.contains(&Effect::LoadStart));
        assert!(fx.contains(&Effect::DesktopIcons(true)));

        let fx = app.on(
            10,
            Msg::Event(Event::Installed(vec![
                installed("chrome", "Google Chrome", "chrome"),
                installed("zalo", "Zalo", "Zalo"),
            ])),
        );
        assert!(fx.iter().any(|e| matches!(e, Effect::LoadIcons(ids) if ids.contains(&"chrome".to_string()))));
        app.on(20, Msg::Event(Event::Icons(vec![("chrome".into(), solid_pic(8, 8, 30, 90, 245, 255))])));

        app.on(100, Msg::Do(0, Action::StartButton));
        app.on(200, Msg::Do(0, Action::StartButton));
        app.on(20_000, Msg::Event(Event::Wake));
        assert!(app.start.icons.contains_key("chrome"));
    }

    #[test]
    fn widget_catalog_covers_all_19_kinds_and_sources() {
        assert_eq!(HomeWidgetKind::ALL.len(), 19);
        assert_eq!(HomeWidgetKind::SuggestedApps.span(), (4, 1));
        assert_eq!(HomeWidgetKind::SuggestedApps.size_tag(), "4×1");
        assert!(HomeWidgetKind::QuickBluetooth.is_quick_toggle());
        assert_eq!(HomeWidgetKind::StorageCard.widget_source_id(), Some("disks"));
        assert_eq!(HomeWidgetKind::NetworkCard.widget_source_id(), Some("network"));

        let cfg = HomeConfig {
            pages: vec![HomePage {
                id: "p1".into(),
                spots: BTreeMap::new(),
                items: vec![
                    HomeItem::Widget { id: "w1".into(), kind: HomeWidgetKind::StorageCard },
                    HomeItem::Widget { id: "w2".into(), kind: HomeWidgetKind::NetworkCard },
                ],
            }],
            ..Default::default()
        };
        let sources = HomeState::active_widget_sources(&cfg, 0);
        assert!(sources.contains(&"weather"));
        assert!(sources.contains(&"disks"));
        assert!(sources.contains(&"recycle_bin"));
        assert!(sources.contains(&"network"));
    }

    #[test]
    fn recommended_apps_scores_uses_running_pins_and_demotes_bloat() {
        let mut cfg = Config::default();
        cfg.apps.pinned = Some(vec!["PinnedApp".into()]);
        let mut saved = Saved::default();
        search::remember(&mut saved.uses, "used_app", 100);
        search::remember(&mut saved.uses, "used_app", 200);

        let mut app = App::new(cfg, saved);
        app.on(
            0,
            Msg::Event(Event::Installed(vec![
                installed("solitaire", "Microsoft Solitaire", "solitaire"),
                installed("used_app", "Used App", "used"),
                installed("running_app", "Running App", "run"),
                installed("PinnedApp", "Pinned Tool", "pin"),
                installed("chrome", "Google Chrome", "chrome"),
            ])),
        );
        app.on(
            10,
            Msg::Event(Event::Apps(vec![crate::data::AppEntry {
                id: "running_app".into(),
                name: "Running App".into(),
                icon: None,
                windows: vec![crate::data::AppWindow {
                    id: 1,
                    title: "Main".into(),
                    monitor: 0,
                    minimized: false,
                    active: true,
                    attention: false,
                    used: 1,
                }],
            }])),
        );

        assert!(app.app_running("RUNNING_APP"));
        let top = app.recommended_apps(4);
        assert_eq!(top.first().map(String::as_str), Some("used_app"));
        assert_eq!(top.get(1).map(String::as_str), Some("running_app"));
        assert!(top.contains(&"PinnedApp".to_string()));
        assert!(!top.contains(&"solitaire".to_string()));
    }

    #[test]
    fn duplicate_widget_guard_and_quick_bluetooth_and_menu_state() {
        let mut cfg = Config::default();
        cfg.home.auto_fill = false;
        cfg.home.transition = TransitionEffect::Fade;
        cfg.home.pages = vec![HomePage {
            id: "p1".into(),
            spots: BTreeMap::new(),
            items: vec![HomeItem::Widget { id: "w1".into(), kind: HomeWidgetKind::VolumeCard }],
        }];

        let src = config::edit(config::DEFAULT, &Edit::Home(cfg.home.clone())).unwrap();
        let parsed = config::parse(&src).unwrap();
        assert!(!parsed.home.auto_fill);
        assert_eq!(parsed.home.transition, TransitionEffect::Fade);

        let mut app = App::new(cfg, Saved::default());
        app.on(
            0,
            Msg::Event(Event::Monitors(vec![MonitorInfo {
                rect: Rect { x: 0, y: 0, w: 1920, h: 1080 },
                scale: 1.0,
                hz: 60,
            }])),
        );

        let before = app.config.home.pages[0].items.len();
        app.on(10, Msg::Do(0, Action::Home(Do::AddWidget(HomeWidgetKind::VolumeCard))));
        assert_eq!(app.config.home.pages[0].items.len(), before);
        assert!(app.home.toast.is_some());

        let fx = app.on(20, Msg::Do(0, Action::Home(Do::QuickBluetooth)));
        assert!(fx.contains(&Effect::Sys(Sys::SettingsBluetooth)));

        app.control.radios.bluetooth = Some(true);
        let fx = app.on(30, Msg::Do(0, Action::Home(Do::QuickBluetooth)));
        assert!(fx.contains(&Effect::Set(Set::Bluetooth(false))));

        app.on(40, Msg::Do(0, Action::Home(Do::OpenContextMenu(HomeMenuTarget::Empty))));
        assert_eq!(app.home.context_menu, Some(HomeMenuTarget::Empty));
        assert!(matches!(app.open, Some(Open { place: Place::HomeMenu, .. })));
        app.on(50, Msg::Do(0, Action::Back));
        assert!(app.open.is_none());
        assert!(app.home.context_menu.is_none());

        let fx = app.on(60, Msg::Do(0, Action::Home(Do::ScrollView(-120))));
        assert!(fx.contains(&Effect::ScrollPop(-120)));
    }

    #[test]
    fn drag_and_drop_repositions_swaps_cancels_and_persists_spots() {
        let mut cfg = Config::default();
        cfg.home.pages = vec![HomePage {
            id: "p1".into(),
            spots: BTreeMap::new(),
            items: vec![
                HomeItem::Widget { id: "w-a".into(), kind: HomeWidgetKind::SystemCard },
                HomeItem::Widget { id: "w-b".into(), kind: HomeWidgetKind::NotesCard },
            ],
        }];
        let mut app = App::new(cfg, Saved::default());
        app.on(10, Msg::Do(0, Action::Home(Do::ToggleEdit(true))));

        let wa_id = item_sort_id("w-a");
        let wb_id = item_sort_id("w-b");
        assert_ne!(wa_id, wb_id);

        app.on(20, Msg::Do(0, Action::Home(Do::DragItem(wa_id, crate::msg::Sorted::Start))));
        let cell = encode_grid_cell(10, 4, 12, 6);
        assert_eq!(decode_grid_cell(cell), Some((10, 4, 12, 6)));
        app.on(21, Msg::Do(0, Action::Home(Do::DragItem(wa_id, crate::msg::Sorted::Near(cell, false)))));
        let fx = app.on(22, Msg::Do(0, Action::Home(Do::DragItem(wa_id, crate::msg::Sorted::Drop))));
        assert!(fx.iter().any(|e| matches!(e, Effect::EditConfig(Edit::Home(_)))));
        assert_eq!(app.config.home.pages[0].spots.get("w-a").copied(), Some([9, 3]));

        app.on(30, Msg::Do(0, Action::Home(Do::DragItem(wb_id, crate::msg::Sorted::Start))));
        app.on(31, Msg::Do(0, Action::Home(Do::DragItem(wb_id, crate::msg::Sorted::Near(encode_grid_cell(8, 2, 12, 6), false)))));
        app.on(32, Msg::Do(0, Action::Home(Do::DragItem(wb_id, crate::msg::Sorted::Cancel))));
        assert_eq!(app.config.home.pages[0].spots.get("w-a").copied(), Some([9, 3]));

        let wa_spot = app.config.home.pages[0].spots["w-a"];
        app.on(40, Msg::Do(0, Action::Home(Do::DragItem(wb_id, crate::msg::Sorted::Start))));
        app.on(
            41,
            Msg::Do(
                0,
                Action::Home(Do::DragItem(
                    wb_id,
                    crate::msg::Sorted::Near(encode_grid_cell(wa_spot[0] as usize + 1, wa_spot[1] as usize + 1, 12, 6), false),
                )),
            ),
        );
        app.on(42, Msg::Do(0, Action::Home(Do::DragItem(wb_id, crate::msg::Sorted::Drop))));
        let placed = layout_page_items(&app.config.home.pages[0], 0, true, 12, 6);
        assert_eq!(placed.len(), 2);
        let a = (placed[0].col, placed[0].row, placed[0].span_c, placed[0].span_r);
        let b = (placed[1].col, placed[1].row, placed[1].span_c, placed[1].span_r);
        assert!(!spans_overlap(a, b), "swapped items must not overlap: {a:?} vs {b:?}");

        let src = config::edit(config::DEFAULT, &Edit::Home(app.config.home.clone())).unwrap();
        let parsed = config::parse(&src).unwrap();
        assert_eq!(parsed.home.pages[0].spots, app.config.home.pages[0].spots);

        app.on(50, Msg::Do(0, Action::Home(Do::RemoveItem("w-a".into()))));
        assert!(!app.config.home.pages[0].spots.contains_key("w-a"));
    }

    #[test]
    fn ensure_seeded_preserves_saved_pages_across_startup_installed_event() {
        let mut cfg = Config::default();
        let mut spots = BTreeMap::new();
        spots.insert("w-custom".into(), [4, 2]);
        cfg.home.pages = vec![HomePage {
            id: "page-saved".into(),
            items: vec![
                HomeItem::Widget { id: "w-custom".into(), kind: HomeWidgetKind::QuotaCard },
                HomeItem::App { id: "vscode".into() },
            ],
            spots,
        }];
        let expected = cfg.home.pages.clone();

        let mut app = App::new(cfg, Saved::default());
        assert!(app.start.apps.is_empty());
        app.on(
            0,
            Msg::Event(Event::Monitors(vec![MonitorInfo {
                rect: Rect { x: 0, y: 0, w: 1920, h: 1080 },
                scale: 1.0,
                hz: 60,
            }])),
        );
        assert_eq!(app.config.home.pages, expected);

        app.on(
            100,
            Msg::Event(Event::Installed(vec![
                installed("chrome", "Google Chrome", "chrome"),
                installed("vscode", "VS Code", "Code"),
                installed("zalo", "Zalo", "Zalo"),
            ])),
        );
        assert_eq!(app.config.home.pages, expected);
        assert!(!HomeState::has_widget_kind_on_page(&app.config.home, 0, HomeWidgetKind::SuggestedApps));
    }

    #[test]
    fn add_widget_auto_places_on_fitting_page_or_creates_new_page() {
        let mut cfg = Config::default();
        let mut full_items: Vec<HomeItem> = (0..64).map(|i| HomeItem::App { id: format!("app-{i}") }).collect();
        full_items.push(HomeItem::Widget { id: "w-stuck".into(), kind: HomeWidgetKind::WeatherCard });
        cfg.home.pages = vec![HomePage {
            id: "p0".into(),
            items: full_items,
            spots: BTreeMap::new(),
        }];
        let mut app = App::new(cfg, Saved::default());
        app.on(
            0,
            Msg::Event(Event::Monitors(vec![MonitorInfo {
                rect: Rect { x: 0, y: 0, w: 1920, h: 1080 },
                scale: 1.0,
                hz: 60,
            }])),
        );
        assert!(!page_has_placed_widget(&app.config.home.pages[0], 0, true, 12, 6, HomeWidgetKind::WeatherCard));

        app.on(10, Msg::Do(0, Action::Home(Do::AddWidget(HomeWidgetKind::WeatherCard))));
        assert_eq!(app.config.home.pages.len(), 2);
        assert_eq!(app.home.page, 1);
        assert!(!HomeState::has_widget_kind_on_page(&app.config.home, 0, HomeWidgetKind::WeatherCard));
        assert!(page_has_placed_widget(&app.config.home.pages[1], 1, true, 12, 6, HomeWidgetKind::WeatherCard));

        app.on(20, Msg::Do(0, Action::Home(Do::Page(0))));
        app.on(21, Msg::Do(0, Action::Home(Do::AddWidget(HomeWidgetKind::SystemCard))));
        assert_eq!(app.config.home.pages.len(), 2);
        assert_eq!(app.home.page, 1);
        assert!(page_has_placed_widget(&app.config.home.pages[1], 1, true, 12, 6, HomeWidgetKind::SystemCard));

        app.on(30, Msg::Do(0, Action::Home(Do::AddWidget(HomeWidgetKind::SystemCard))));
        assert_eq!(app.config.home.pages.len(), 2);
        assert_eq!(
            app.config.home.pages[1]
                .items
                .iter()
                .filter(|it| matches!(it, HomeItem::Widget { kind: HomeWidgetKind::SystemCard, .. }))
                .count(),
            1
        );
    }

    #[test]
    fn drag_and_move_item_between_pages_respects_capacity() {
        assert_eq!(decode_page_drop(encode_page_drop(PageDropTarget::Prev)), Some(PageDropTarget::Prev));
        assert_eq!(decode_page_drop(encode_page_drop(PageDropTarget::Next)), Some(PageDropTarget::Next));
        assert_eq!(decode_page_drop(encode_page_drop(PageDropTarget::New)), Some(PageDropTarget::New));
        assert_eq!(decode_page_drop(encode_page_drop(PageDropTarget::Page(3))), Some(PageDropTarget::Page(3)));
        assert_eq!(decode_grid_cell(encode_page_drop(PageDropTarget::Next)), None);
        assert_eq!(decode_page_drop(encode_grid_cell(1, 2, 12, 6)), None);

        let mut cfg = Config::default();
        let full_apps: Vec<HomeItem> = (0..64).map(|i| HomeItem::App { id: format!("app-{i}") }).collect();
        cfg.home.pages = vec![
            HomePage { id: "p0".into(), items: full_apps, spots: BTreeMap::new() },
            HomePage {
                id: "p1".into(),
                items: vec![HomeItem::Widget { id: "w-move".into(), kind: HomeWidgetKind::SystemCard }],
                spots: BTreeMap::new(),
            },
        ];
        let mut app = App::new(cfg, Saved::default());
        app.on(
            0,
            Msg::Event(Event::Monitors(vec![MonitorInfo {
                rect: Rect { x: 0, y: 0, w: 1920, h: 1080 },
                scale: 1.0,
                hz: 60,
            }])),
        );
        app.home.page = 1;
        app.on(10, Msg::Do(0, Action::Home(Do::ToggleEdit(true))));

        app.on(20, Msg::Do(0, Action::Home(Do::MoveItemPage("w-move".into(), -1))));
        assert_eq!(app.home.page, 1);
        assert!(app.config.home.pages[1].items.iter().any(|it| it.item_id() == "w-move"));
        assert!(app.home.toast.is_some());

        let wid = item_sort_id("w-move");
        app.on(21, Msg::Do(0, Action::Home(Do::DragItem(wid, crate::msg::Sorted::Start))));
        app.on(22, Msg::Do(0, Action::Home(Do::DragItem(wid, crate::msg::Sorted::Near(encode_page_drop(PageDropTarget::Page(0)), false)))));
        app.on(23, Msg::Do(0, Action::Home(Do::DragItem(wid, crate::msg::Sorted::Drop))));
        assert_eq!(app.home.page, 1);
        assert!(app.config.home.pages[1].items.iter().any(|it| it.item_id() == "w-move"));

        app.on(30, Msg::Do(0, Action::Home(Do::DragItem(wid, crate::msg::Sorted::Start))));
        app.on(31, Msg::Do(0, Action::Home(Do::DragItem(wid, crate::msg::Sorted::Near(encode_page_drop(PageDropTarget::Next), false)))));
        let fx = app.on(32, Msg::Do(0, Action::Home(Do::DragItem(wid, crate::msg::Sorted::Drop))));
        assert!(fx.iter().any(|e| matches!(e, Effect::EditConfig(Edit::Home(_)))));
        assert_eq!(app.config.home.pages.len(), 3);
        assert_eq!(app.home.page, 2);
        assert!(app.config.home.pages[2].items.iter().any(|it| it.item_id() == "w-move"));

        app.on(40, Msg::Do(0, Action::Home(Do::DragItem(wid, crate::msg::Sorted::Start))));
        app.on(41, Msg::Do(0, Action::Home(Do::DragItem(wid, crate::msg::Sorted::Near(encode_page_drop(PageDropTarget::Prev), false)))));
        app.on(42, Msg::Do(0, Action::Home(Do::DragItem(wid, crate::msg::Sorted::Drop))));
        assert_eq!(app.home.page, 1);
        assert!(app.config.home.pages[1].items.iter().any(|it| it.item_id() == "w-move"));

        app.on(50, Msg::Do(0, Action::Home(Do::DragItem(wid, crate::msg::Sorted::Start))));
        app.on(51, Msg::Do(0, Action::Home(Do::DragItem(wid, crate::msg::Sorted::Near(encode_page_drop(PageDropTarget::New), false)))));
        app.on(52, Msg::Do(0, Action::Home(Do::DragItem(wid, crate::msg::Sorted::Drop))));
        assert_eq!(app.config.home.pages.len(), 4);
        assert_eq!(app.home.page, 3);
        assert!(app.config.home.pages[3].items.iter().any(|it| it.item_id() == "w-move"));
    }
}
