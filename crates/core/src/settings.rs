//! Cửa sổ Cài đặt: đang mở trang nào, và đổi từng khoá trong file cấu hình.
//!
//! Mọi thay đổi đi qua [`Edit::Put`]: ghi vào file rồi cấu hình mới quay lại bằng [`crate::msg::Event::Config`],
//! nên sửa bằng tay hay bằng cửa sổ này đều cho cùng kết quả.

use crate::app::{App, Open};
use crate::config::{Edit, Value};
use crate::data::{MonitorId, Ms, Tool};
use crate::msg::{Effect, Menu, Place, Sorted};
use crate::pill::FEEDBACK_MS;
use crate::widget::{self, Group, Info, WidgetId, find_tile, intern, zones};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tab {
    Hello,
    #[default]
    Bar,
    Look,
    Pill,
    Plugins,
    Apps,
    Start,
    Ai,
    Clock,
    Memory,
    Privacy,
    About,
}

impl Tab {
    pub const ALL: [Tab; 11] = [
        Tab::Bar,
        Tab::Look,
        Tab::Pill,
        Tab::Plugins,
        Tab::Apps,
        Tab::Start,
        Tab::Ai,
        Tab::Clock,
        Tab::Memory,
        Tab::Privacy,
        Tab::About,
    ];

    pub const ALL_WITH_HELLO: [Tab; 12] = [
        Tab::Hello,
        Tab::Bar,
        Tab::Look,
        Tab::Pill,
        Tab::Plugins,
        Tab::Apps,
        Tab::Start,
        Tab::Ai,
        Tab::Clock,
        Tab::Memory,
        Tab::Privacy,
        Tab::About,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Tab::Hello => "Bắt đầu",
            Tab::Bar => "Thanh và tiện ích",
            Tab::Look => "Giao diện",
            Tab::Pill => "Pill",
            Tab::Plugins => "Plugin",
            Tab::Apps => "Ứng dụng",
            Tab::Start => "Start và phím",
            Tab::Ai => "AI và GitHub",
            Tab::Clock => "Lịch và thời tiết",
            Tab::Memory => "Dọn RAM",
            Tab::Privacy => "Riêng tư",
            Tab::About => "Giới thiệu",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    pub monitor: MonitorId,
    pub tab: Tab,
    /// Lần chạy đầu: giữ trang Bắt đầu ở đầu cột trái cho tới khi đóng cửa sổ.
    pub hello: bool,
    /// Lần chuyển gần nhất là quay lại, nên trang mới vào từ bên trái.
    pub back: bool,
    /// Nhóm đang lọc và chữ đang tìm trong kho tiện ích.
    pub group: Option<Group>,
    pub query: String,
    /// Cụm đang chọn trong mô hình của thanh.
    pub picked: Option<WidgetId>,
    /// Plugin đang xem chi tiết.
    pub plugin: Option<WidgetId>,
    pub show_key: bool,
    /// Chỉ lưu số thứ tự clipboard, không giữ khoá người dùng chưa đồng ý.
    pub key_watch: Option<u32>,
    pub key_offer: Option<u32>,
    /// Ô đang gõ, chữ trong ô, và số lần mở ô để ô biết lúc nào phải lấy chữ mới.
    pub editing: Option<Slot>,
    pub text: String,
    pub turn: u32,
    /// Thông báo lỗi ngắn khi thêm hòm thư (ví dụ Outlook không còn hỗ trợ).
    pub mail_err: Option<String>,
    /// Thời điểm viên thuốc xem thử chuyển động co lại về cỡ nghỉ.
    pub motion_pulse_until: Option<Ms>,
    /// Chữ đang gõ trong ô "Tìm cài đặt" ở đầu cột trái.
    pub find: String,
    /// Dòng cài đặt vừa nhảy tới từ kết quả tìm, đang sáng lên một nhịp.
    pub highlight: Option<String>,
    pub highlight_until: Option<Ms>,
    /// Kết quả xuất hoặc nhập file cấu hình `.pilune` (`true` khi lỗi).
    pub io_note: Option<(String, bool)>,
    /// Đang xem phần "Cách hoạt động" của trang Pill (`false` là "Sắp xếp ô").
    pub pill_behavior: bool,
    /// Ô vừa được thêm hoặc chọn từ pill thật, để pill giả lập cuộn tới đúng ô đó.
    pub pill_reveal: Option<(WidgetId, u32)>,
}

pub fn key_matches(hint: &str, text: &str) -> bool {
    let Some(prefix) = hint.strip_suffix('…').or_else(|| hint.strip_suffix("...")) else { return false };
    (3..=32).contains(&prefix.len()) && prefix.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        && text.starts_with(prefix) && (16..=2560).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_graphic())
}

impl Settings {
    /// Danh sách trang hiện ở cột trái.
    pub fn tabs(&self) -> &'static [Tab] {
        if self.hello { &Tab::ALL_WITH_HELLO } else { &Tab::ALL }
    }
}

/// Một ô gõ được.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Slot {
    /// Mục và khoá trong file cấu hình.
    Text(String, String),
    /// Thêm một dòng vào danh sách.
    Append(String, String),
    /// Thêm server cần theo dõi: tên rồi tới địa chỉ, cách nhau bằng dấu cách.
    Site,
    /// Thêm lịch: tên rồi tới địa chỉ ICS. Địa chỉ là bí mật.
    Calendar,
    /// Tìm thành phố cho nơi xem thời tiết.
    City,
    /// Chọn thành phố cho Giờ thế giới.
    Zone,
    /// Bước 1 thêm hòm thư: địa chỉ (kèm máy chủ IMAP nếu tên miền riêng).
    MailAddress,
    /// Bước 2 thêm hoặc đổi mật khẩu ứng dụng của hòm thư.
    MailPassword { entry: String, email: String },
    /// Khoá bí mật của plugin.
    Secret(WidgetId, String),
}

/// Cụm đang được kéo đi, ngay trên thanh hoặc trong Cài đặt. Thứ tự trong `config` đổi theo từng bước kéo, thả ra mới ghi.
#[derive(Clone, Debug, PartialEq)]
pub struct Sorting {
    pub id: WidgetId,
    /// Màn hình có thanh đang bị kéo. `None` là kéo trong Cài đặt.
    pub bar: Option<MonitorId>,
    /// Đã ra khỏi hàng: thả tay là bỏ cụm.
    pub away: bool,
    /// Thứ tự lúc chưa kéo.
    before: (Vec<String>, Vec<String>),
}

/// Một phần của cụm mà người dùng chọn hiện hay không trên thanh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Machine(crate::msg::Tab),
    Quota(Tool),
}

impl Part {
    fn key(self) -> &'static str {
        match self {
            Part::Machine(crate::msg::Tab::Gpu) => "gpu",
            Part::Machine(crate::msg::Tab::Ram) => "ram",
            Part::Machine(_) => "cpu",
            Part::Quota(tool) => tool.key(),
        }
    }
}

/// Bên nào của pill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Mở cửa sổ ở trang này, hoặc chuyển trang khi đã mở.
    Open(Tab),
    Close,
    Group(Option<Group>),
    Plugin(Option<WidgetId>),
    Put(String, String, Value),
    /// Bỏ một dòng khỏi danh sách.
    Remove(String, String, String),
    RemoveSite(String),
    RemoveCalendar(String),
    RemoveMail(String),
    /// Đặt lên thanh, hoặc bỏ xuống khi `None`.
    Place(WidgetId, Option<Side>),
    /// Hiện hoặc ẩn một phần của cụm trên thanh. Phần cuối cùng còn lại thì không ẩn được.
    Part(WidgetId, Part),
    /// Một bước kéo cụm có mã `id`. Mốc có thể là một cụm khác, hoặc [`LEFT_END`], [`RIGHT_END`].
    Sort { id: u64, step: Sorted, bar: bool },
    /// Thêm một ô vào cuối bảng chính của pill, hoặc bỏ ô đó.
    Tile(WidgetId, bool),
    /// Một bước kéo ô có mã `id` trong bảng chính, ở pill thật hay trong Cài đặt.
    TileSort { id: u64, step: Sorted },
    /// Mở trang Pill và chọn sẵn ô này.
    Tiles(Option<WidgetId>),
    /// Chuyển giữa phần "Sắp xếp ô" (`false`) và "Cách hoạt động" (`true`) trong trang Pill.
    PillMode(bool),
    /// Chữ trong ô tìm tiện ích.
    Query(String),
    /// Chọn một cụm trong mô hình của thanh, hoặc một ô ở trang Pill.
    Pick(Option<WidgetId>),
    Edit(Option<Slot>),
    /// Chữ trong ô vừa đổi.
    Typing(String),
    /// Enter trong ô đang gõ.
    Typed(String),
    /// Ghi chữ đang có trong ô.
    Save,
    /// `Esc`: thôi gõ, thôi xem chi tiết, rồi mới đóng cửa sổ.
    Escape,
    Minimize,
    Tool(Tool, bool),
    PluginFolder,
    PluginReload,
    Account(WidgetId, Account),
    ToggleKey,
    KeyPage,
    UseKey,
    SkipKey,
    /// Xoá khoá đã lưu của plugin.
    Forget(WidgetId, String),
    /// Chạy lại viên thuốc xem thử chuyển động trong trang Giao diện.
    PreviewMotion,
    /// Chữ đang gõ trong ô "Tìm cài đặt" ở cột trái.
    Find(String),
    /// Bấm một dòng trong kết quả tìm: nhảy tới đúng trang và làm sáng dòng đó một nhịp.
    Jump { tab: Tab, row: String },
    /// Xuất cấu hình sang file `.pilune`.
    ExportConfig,
    /// Nhập cấu hình từ file `.pilune`.
    ImportConfig,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Account {
    Login,
    Cancel,
    Logout,
}

/// Việc `platform` phải làm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Cất vào Credential Manager. Trống là xoá.
    Secret(String, String, String),
    Account(WidgetId, Account),
    KeyPage,
    UseKey,
    Folder,
    Reload,
    Minimize,
    ExportConfig,
    ImportConfig,
}

/// Mốc ở cuối bên trái (sát pill) và cuối bên phải, cho lúc bên đó không còn cụm nào.
pub const LEFT_END: u64 = 0;
pub const RIGHT_END: u64 = 1;
/// Tên của cụm trạng thái trong `[thanh]`. Không nằm trong `trai` hay `phai` thì nằm góc phải mặc định.
pub const STATUS_ID: WidgetId = "trang_thai";

/// Mã số của một cụm, dùng khi kéo đổi chỗ.
pub fn code(id: &str) -> u64 {
    id.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)) | 2
}

/// Tên mục chứa khoá bí mật của các lịch, dùng làm tên plugin khi cất.
pub const CALENDARS: &str = "lich";
/// Tên chủ trong Credential Manager cho mật khẩu ứng dụng của các hòm thư.
pub const MAIL: &str = "thu";

impl App {
    /// Cụm này đang nằm bên nào của pill.
    pub fn side_of(&self, id: &str) -> Option<Side> {
        let c = &self.config.thanh;
        if c.trai.iter().any(|x| x == id) {
            return Some(Side::Left);
        }
        c.phai.iter().any(|x| x == id).then_some(Side::Right)
    }

    pub(crate) fn settings_do(&mut self, mon: MonitorId, what: Do, fx: &mut Vec<Effect>) {
        match what {
            Do::Open(tab) => {
                // Bấm sang trang khác ngay trong cửa sổ thì nó đang ở trước rồi.
                self.settings_up = self.settings.is_none() || self.open.is_some();
                self.set_open(None, fx);
                let old = self.settings.take();
                let hello = old.as_ref().map_or(tab == Tab::Hello, |s| s.hello || tab == Tab::Hello);
                let turn = old.as_ref().map_or(0, |s| s.turn.wrapping_add(1));
                self.settings = Some(Settings {
                    monitor: old.as_ref().map_or(mon, |s| s.monitor),
                    back: old.as_ref().is_some_and(|s| tab < s.tab),
                    tab,
                    hello,
                    turn,
                    ..Settings::default()
                });
            }
            Do::Close => self.settings = None,
            Do::Group(g) => {
                if let Some(s) = &mut self.settings {
                    s.group = g;
                }
            }
            Do::Plugin(id) => {
                // Mở từ kho tiện ích hay từ menu trên thanh thì phải sang trang Plugin trước.
                if id.is_some() && self.settings.as_ref().is_none_or(|s| s.tab != Tab::Plugins) {
                    self.settings_do(mon, Do::Open(Tab::Plugins), fx);
                }
                if let Some(s) = &mut self.settings {
                    s.back = id.is_none();
                    s.plugin = id;
                    s.key_watch = None;
                    s.key_offer = None;
                    s.show_key = false;
                    s.editing = None;
                }
            }
            Do::Put(section, key, value) => put(fx, &section, &key, value),
            Do::Remove(section, key, item) => {
                let mut list = self.list(&section, &key);
                list.retain(|x| *x != item);
                put(fx, &section, &key, Value::List(list));
            }
            Do::RemoveSite(url) => {
                let left = self.config.theo_doi.server.iter().filter(|s| s.url != url).cloned().collect();
                fx.push(Effect::EditConfig(Edit::Sites(left)));
            }
            Do::RemoveCalendar(name) => {
                let mut list = self.config.lich.nguon.clone();
                list.retain(|x| *x != name);
                fx.push(Effect::Settings(Ask::Secret(CALENDARS.into(), name, String::new())));
                put(fx, "lich", "nguon", Value::List(list));
            }
            Do::RemoveMail(entry) => {
                fx.push(Effect::Settings(Ask::Secret(MAIL.into(), entry, String::new())));
            }
            Do::Place(id, side) => {
                if matches!(self.open, Some(Open { place: Place::Menu(Menu::Cluster(_)), .. })) {
                    self.set_open(None, fx);
                }
                let c = &mut self.config.thanh;
                c.trai.retain(|x| x != id);
                c.phai.retain(|x| x != id);
                match side {
                    // Cụm mới nằm ngoài cùng, ngay sau hình nền ở góc: không chen vào chỗ các cụm đang quen mắt.
                    Some(Side::Left) => {
                        let at = usize::from(c.trai.first().is_some_and(|x| x == "hinh_nen") && id != "hinh_nen");
                        c.trai.insert(at, id.into());
                    }
                    Some(Side::Right) => c.phai.push(id.into()),
                    None => {}
                }
                self.put_bar(fx);
            }
            Do::Part(id, part) => {
                let mut on: Vec<Part> = self.bar_parts(id).into_iter().filter(|p| p.1).map(|p| p.0).collect();
                match on.iter().position(|p| *p == part) {
                    Some(i) => _ = on.remove(i),
                    None => on.push(part),
                }
                if on.is_empty() {
                    return;
                }
                let list: Vec<String> = on.iter().map(|p| p.key().into()).collect();
                match part {
                    Part::Machine(_) => self.config.may_tinh.hien = list.clone(),
                    Part::Quota(_) => self.config.han_muc.hien = list.clone(),
                }
                put(fx, id, "hien", Value::List(list));
            }
            Do::Sort { id, step, bar } => self.sort_cluster(id, step, bar.then_some(mon), fx),
            Do::Query(text) => {
                if let Some(s) = &mut self.settings {
                    s.query = text;
                }
            }
            Do::Tile(id, on) => self.put_tile(id, on, fx),
            Do::TileSort { id, step } => self.sort_tile(id, step, fx),
            Do::Tiles(id) => {
                self.settings_do(mon, Do::Open(Tab::Pill), fx);
                if let Some(s) = &mut self.settings {
                    s.pill_behavior = false;
                    s.picked = id;
                    if let Some(id) = id {
                        let turn = s.pill_reveal.map_or(1, |(_, t)| t.wrapping_add(1));
                        s.pill_reveal = Some((id, turn));
                    }
                }
            }
            Do::PillMode(behavior) => {
                if let Some(s) = &mut self.settings {
                    s.back = !behavior && s.pill_behavior;
                    s.pill_behavior = behavior;
                    s.pill_reveal = None;
                    s.editing = None;
                }
            }
            Do::Pick(id) => {
                if let Some(s) = &mut self.settings {
                    s.picked = id;
                }
            }
            Do::Edit(slot) => {
                let text = slot.as_ref().map(|s| self.text_of(s)).unwrap_or_default();
                if slot == Some(Slot::Zone) {
                    use crate::widget::{Ask, time};
                    fx.push(Effect::Widget(Ask::Time(time::Ask::Zones)));
                }
                if let Some(s) = &mut self.settings {
                    (s.editing, s.text, s.mail_err) = (slot, text, None);
                    s.turn += 1;
                }
            }
            Do::Typing(text) => {
                if let Some(s) = &mut self.settings {
                    s.text = text;
                    s.mail_err = None;
                }
            }
            Do::Save => {
                let text = self.settings.as_ref().map(|s| s.text.clone()).unwrap_or_default();
                self.settings_do(mon, Do::Typed(text), fx);
            }
            Do::Escape => match &mut self.settings {
                Some(s) if s.editing.is_some() => {
                    s.editing = None;
                    s.mail_err = None;
                }
                Some(s) if !s.find.is_empty() => {
                    s.find.clear();
                    s.turn = s.turn.wrapping_add(1);
                }
                Some(s) if s.plugin.is_some() => (s.plugin, s.back) = (None, true),
                Some(s) if !s.query.is_empty() => {
                    s.query.clear();
                    s.turn = s.turn.wrapping_add(1);
                }
                Some(s) if s.picked.is_some() => s.picked = None,
                _ => self.settings = None,
            },
            Do::Minimize => fx.push(Effect::Settings(Ask::Minimize)),
            Do::Typed(text) => {
                let slot = self.settings.as_mut().and_then(|s| s.editing.take());
                if let Some(slot) = slot {
                    let text = if matches!(slot, Slot::MailPassword { .. }) { &text } else { text.trim() };
                    self.typed(slot, text, fx);
                }
            }
            Do::Tool(tool, on) => fx.push(Effect::Hook(tool, on)),
            Do::KeyPage => fx.push(Effect::Settings(Ask::KeyPage)),
            Do::UseKey => fx.push(Effect::Settings(Ask::UseKey)),
            Do::SkipKey => {
                if let Some(s) = &mut self.settings {
                    s.key_offer = None;
                }
            }
            Do::Account(id, action) => {
                if let Some(s) = &mut self.settings {
                    s.show_key = false;
                    s.key_offer = None;
                    s.key_watch = None;
                    s.editing = None;
                    s.text.clear();
                }
                fx.push(Effect::Settings(Ask::Account(id, action)));
            }
            Do::ToggleKey => {
                if let Some(s) = &mut self.settings {
                    s.show_key = !s.show_key;
                    s.key_offer = None;
                    s.key_watch = None;
                    s.editing = None;
                    s.text.clear();
                }
            }
            Do::PluginFolder => fx.push(Effect::Settings(Ask::Folder)),
            Do::PluginReload => fx.push(Effect::Settings(Ask::Reload)),
            Do::Forget(id, key) => fx.push(Effect::Settings(Ask::Secret(id.into(), key, String::new()))),
            Do::PreviewMotion => self.trigger_motion_preview(self.now),
            Do::Find(text) => {
                if let Some(s) = &mut self.settings {
                    s.find = text;
                }
            }
            Do::Jump { tab, row } => {
                if let Some(s) = &mut self.settings {
                    s.back = tab < s.tab;
                    s.tab = tab;
                    s.pill_behavior = tab == Tab::Pill;
                    s.pill_reveal = None;
                    s.find.clear();
                    s.plugin = None;
                    s.editing = None;
                    s.mail_err = None;
                    s.highlight = Some(row);
                    s.highlight_until = Some(self.now.saturating_add(1_200));
                    s.turn = s.turn.wrapping_add(1);
                }
            }
            Do::ExportConfig => fx.push(Effect::Settings(Ask::ExportConfig)),
            Do::ImportConfig => fx.push(Effect::Settings(Ask::ImportConfig)),
        }
    }

    pub(crate) fn trigger_motion_preview(&mut self, now: Ms) {
        if let Some(s) = &mut self.settings
            && s.tab == Tab::Look
        {
            let hold = (360.0 * self.config.giao_dien.toc_do.factor()).round() as u64;
            s.motion_pulse_until = Some(now.saturating_add(hold));
        }
    }

    /// Chữ đang có của một ô. Khoá bí mật không bao giờ được đọc lại để hiện.
    fn text_of(&self, slot: &Slot) -> String {
        let Slot::Text(section, key) = slot else { return String::new() };
        let c = &self.config;
        match (section.as_str(), key.as_str()) {
            ("mau", "nhan") => c.mau.nhan.clone(),
            ("start", "web") => c.start.web.clone(),
            ("terminal", "phim") => c.terminal.phim.clone(),
            ("terminal", "chu") => c.terminal.chu.clone(),
            ("hinh_nen", "thu_muc") => c.hinh_nen.thu_muc.clone(),
            ("tro_chuyen", "phim") => c.tro_chuyen.phim.clone(),
            ("tro_chuyen", "model") => c.tro_chuyen.model.clone(),
            ("tro_chuyen", "dia_chi") => c.tro_chuyen.dia_chi.clone(),
            ("chup", "phim") => c.chup.phim.clone(),
            ("chup", "thu_muc") => c.chup.thu_muc.clone(),
            ("tai_xuong", "thu_muc") => c.tai_xuong.thu_muc.clone(),
            _ => {
                let id = section.strip_prefix("plugin.").unwrap_or_default();
                let field = |p: &crate::widget::Plugin| p.fields.iter().find(|f| f.key == *key && !f.secret).map(|f| f.value.clone());
                self.widgets.plugins.iter().find(|p| p.id == id).and_then(field).unwrap_or_default()
            }
        }
    }

    fn put_bar(&self, fx: &mut Vec<Effect>) {
        let c = &self.config.thanh;
        put(fx, "thanh", "trai", Value::List(c.trai.clone()));
        put(fx, "thanh", "phai", Value::List(c.phai.clone()));
    }

    fn sort_cluster(&mut self, carried: u64, step: Sorted, bar: Option<MonitorId>, fx: &mut Vec<Effect>) {
        if step == Sorted::Start {
            let c = &self.config.thanh;
            let id = c
                .trai
                .iter()
                .chain(&c.phai)
                .find(|x| code(x) == carried)
                .map(|x| intern(x))
                .or_else(|| (carried == code(STATUS_ID)).then_some(STATUS_ID));
            let Some(id) = id else { return };
            self.sorting =
                Some(Sorting { id, bar, away: false, before: (c.trai.clone(), c.phai.clone()) });
            self.dock = None;
            self.set_open(None, fx);
            return;
        }
        let Some(sorting) = &mut self.sorting else { return };
        let (id, c) = (sorting.id, &mut self.config.thanh);
        let name = |app: &Self| app.cluster_name(id).to_string();
        match step {
            Sorted::Start | Sorted::Over(_) => {}
            Sorted::Near(slot, after) => {
                if std::mem::take(&mut sorting.away) {
                    self.state.pill.clear_said();
                }
                c.trai.retain(|x| x != id);
                c.phai.retain(|x| x != id);
                // Thả cụm trạng thái ở góc phải (`RIGHT_END`) thì gỡ khỏi danh sách để về góc phải mặc định.
                if id == STATUS_ID && slot == RIGHT_END {
                    return;
                }
                let at = |list: &[String]| list.iter().position(|x| code(x) == slot).map(|i| i + usize::from(after));
                match (slot, at(&c.trai), at(&c.phai)) {
                    (LEFT_END, ..) => c.trai.push(id.into()),
                    (_, Some(i), _) => c.trai.insert(i, id.into()),
                    (_, _, Some(i)) => c.phai.insert(i, id.into()),
                    _ => c.phai.push(id.into()),
                }
            }
            Sorted::Away => {
                // Cụm trạng thái không kéo ra khỏi thanh được: trả tạm về chỗ cũ để thả ngoài thì về chỗ cũ.
                if id == STATUS_ID {
                    (c.trai, c.phai) = sorting.before.clone();
                    sorting.away = false;
                    return;
                }
                sorting.away = true;
                c.trai.retain(|x| x != id);
                c.phai.retain(|x| x != id);
                let hint = format!("Thả tay để bỏ {}", name(self));
                self.state.pill.show_said(self.now, hint, 10 * FEEDBACK_MS);
            }
            Sorted::Cancel => {
                (c.trai, c.phai) = std::mem::take(&mut sorting.before);
                self.sorting = None;
                self.state.pill.clear_said();
            }
            Sorted::Drop => {
                let moved = sorting.before != (c.trai.clone(), c.phai.clone());
                let away = sorting.away;
                self.sorting = None;
                if moved {
                    self.put_bar(fx);
                }
                if away {
                    let said = format!("Đã bỏ {} khỏi thanh", name(self));
                    self.state.pill.show_said(self.now, said, FEEDBACK_MS);
                }
            }
        }
    }

    /// Danh sách đang có của một khoá mà cửa sổ Cài đặt cho thêm bớt từng dòng.
    fn list(&self, section: &str, key: &str) -> Vec<String> {
        let c = &self.config;
        match (section, key) {
            ("pill", "bo_qua_app") => c.pill.bo_qua_app.clone(),
            ("start", "du_an") => c.start.du_an.clone(),
            ("don_ram", "loai_tru") => c.don_ram.loai_tru.clone(),
            ("cong_dev", "them") => c.cong_dev.them.clone(),
            ("thoi_gian_code", "app") => c.thoi_gian_code.app.clone(),
            ("tin", "nguon") => c.tin.nguon.clone(),
            ("nut_nhanh", "lenh") => c.nut_nhanh.lenh.clone(),
            ("gio_the_gioi", "noi") => c.gio_the_gioi.noi.clone(),
            _ => vec![],
        }
    }

    fn typed(&mut self, slot: Slot, text: &str, fx: &mut Vec<Effect>) {
        // "Tên địa chỉ": địa chỉ là từ cuối cùng.
        let pair = || text.rsplit_once(char::is_whitespace).map(|(a, b)| (a.trim().to_string(), b.to_string()));
        match slot {
            Slot::Text(section, key) => put(fx, &section, &key, Value::Text(text.into())),
            Slot::Append(section, key) => {
                let mut list = self.list(&section, &key);
                if text.is_empty() || list.iter().any(|x| x == text) {
                    return;
                }
                list.push(text.into());
                put(fx, &section, &key, Value::List(list));
            }
            Slot::Site => {
                let (name, url) = pair().unwrap_or_else(|| (host(text).to_string(), text.into()));
                if !is_web(&url) || self.config.theo_doi.server.iter().any(|s| s.url == url) {
                    return;
                }
                let mut all = self.config.theo_doi.server.clone();
                all.push(crate::config::SiteConfig { ten: name, url });
                fx.push(Effect::EditConfig(Edit::Sites(all)));
            }
            Slot::Calendar => {
                let mut list = self.config.lich.nguon.clone();
                // Không đặt tên thì tự chọn tên chưa dùng, để không ghi đè lịch đã thêm.
                let free = || {
                    let named = (2..).map(|i| format!("Lịch {i}"));
                    std::iter::once("Lịch".to_string()).chain(named).find(|n| !list.contains(n)).unwrap_or_default()
                };
                let (name, url) = pair().unwrap_or_else(|| (free(), text.into()));
                let url = url.replacen("webcal://", "https://", 1);
                if !is_web(&url) {
                    return;
                }
                if !list.contains(&name) {
                    list.push(name.clone());
                }
                // Cất địa chỉ trước, để lúc cấu hình mới tới thì đã đọc được.
                fx.push(Effect::Settings(Ask::Secret(CALENDARS.into(), name, url)));
                put(fx, "lich", "nguon", Value::List(list));
            }
            Slot::City => {
                if !text.is_empty() {
                    self.widget_do(
                        self.now,
                        crate::widget::Do::Online(crate::widget::online::Do::CitySearch(text.into())),
                        fx,
                    );
                }
            }
            Slot::Zone => {
                let mut list = self.config.gio_the_gioi.noi.clone();
                // Không khớp nơi nào thì giữ ô để gõ lại, không thêm một dòng không ra giờ.
                match zones::search(text, &list).first().filter(|_| !text.is_empty()) {
                    Some(city) => {
                        list.push(city.name.into());
                        put(fx, "gio_the_gioi", "noi", Value::List(list));
                    }
                    None => {
                        if let Some(s) = &mut self.settings {
                            s.editing = Some(Slot::Zone);
                        }
                    }
                }
            }
            Slot::MailAddress => {
                use crate::widget::mail::{ParseBox, parse_box};
                match parse_box(text) {
                    ParseBox::Ok(spec) => {
                        let has_host = text.split_whitespace().nth(1).is_some();
                        let entry = if has_host {
                            format!("{} {}", spec.email, spec.host)
                        } else {
                            spec.email.clone()
                        };
                        if let Some(s) = &mut self.settings {
                            s.mail_err = None;
                            s.editing = Some(Slot::MailPassword { entry, email: spec.email });
                            s.text.clear();
                            s.turn += 1;
                        }
                    }
                    ParseBox::Unsupported { reason, .. } => {
                        if let Some(s) = &mut self.settings {
                            s.mail_err = Some(reason.into());
                            s.editing = Some(Slot::MailAddress);
                        }
                    }
                    ParseBox::NeedsHost { .. } => {
                        if let Some(s) = &mut self.settings {
                            s.mail_err = Some(
                                "Tên miền riêng cần ghi thêm máy chủ IMAP, ví dụ ten@congty.vn imap.congty.vn".into(),
                            );
                            s.editing = Some(Slot::MailAddress);
                        }
                    }
                    ParseBox::Invalid(reason) => {
                        if let Some(s) = &mut self.settings {
                            s.mail_err = Some(reason.into());
                            s.editing = Some(Slot::MailAddress);
                        }
                    }
                }
            }
            Slot::MailPassword { entry, email } => {
                use crate::widget::mail::{ParseBox, parse_box};
                let ParseBox::Ok(spec) = parse_box(&entry) else { return };
                let password = if spec.host == "imap.gmail.com" { text.replace(' ', "") } else { text.into() };
                if password.is_empty() {
                    if let Some(s) = &mut self.settings {
                        s.mail_err = Some("Cần nhập mật khẩu ứng dụng".into());
                        s.editing = Some(Slot::MailPassword { entry, email });
                    }
                    return;
                }
                if let Some(s) = &mut self.settings {
                    s.mail_err = None;
                    s.text.clear();
                }
                fx.push(Effect::Settings(Ask::Secret(MAIL.into(), entry, password)));
            }
            Slot::Secret(id, key) => {
                if !text.is_empty() {
                    fx.push(Effect::Settings(Ask::Secret(id.into(), key, text.into())));
                }
            }
        }
    }

    /// Tên để hiện của một cụm, có sẵn hay của plugin.
    pub fn cluster_name<'a>(&'a self, id: &'a str) -> &'a str {
        if id == STATUS_ID {
            return "Trạng thái";
        }
        let plugin = || self.widgets.plugins.iter().find(|p| p.id == id).map(|p| p.name.as_str());
        find_tile(id).map(|i| i.name).or_else(plugin).unwrap_or(id)
    }

    /// Các phần chọn được của cụm `id`, và phần nào đang hiện trên thanh. Luôn có ít nhất một phần hiện.
    pub fn bar_parts(&self, id: &str) -> Vec<(Part, bool)> {
        use crate::data::QuotaState;
        use crate::msg::Tab;
        let (all, chosen, usual): (Vec<Part>, &[String], usize) = match id {
            "may_tinh" => {
                let gpu = self.sample.gpu.is_some();
                let all = [Tab::Cpu, Tab::Gpu, Tab::Ram].into_iter().filter(|t| *t != Tab::Gpu || gpu);
                (all.map(Part::Machine).collect(), &self.config.may_tinh.hien, 1)
            }
            "han_muc" => {
                let ready = self.quotas.iter().filter(|q| q.state != QuotaState::NotSignedIn && !q.windows.is_empty());
                (ready.map(|q| Part::Quota(q.tool)).collect(), &self.config.han_muc.hien, 2)
            }
            _ => return vec![],
        };
        let on = |p: &Part| chosen.iter().any(|k| k == p.key());
        let any = all.iter().any(on);
        all.iter().enumerate().map(|(i, p)| (*p, if any { on(p) } else { i < usual })).collect()
    }

    /// Mọi cụm trên thanh theo thứ tự đang hiện.
    pub fn bar_order(&self) -> (Vec<WidgetId>, Vec<WidgetId>) {
        let ids = |v: &[String]| v.iter().map(|x| intern(x)).collect();
        (ids(&self.config.thanh.trai), ids(&self.config.thanh.phai))
    }
}

/// Tiện ích khớp với chữ đang tìm: theo tên trước, rồi theo lời giới thiệu và nhóm.
pub fn search(query: &str) -> Vec<&'static Info> {
    let mut hits: Vec<(f32, &Info)> = widget::ALL
        .iter()
        .filter_map(|i| Some((fits(query, i.name, &format!("{} {}", i.about, i.group.name()))?, i)))
        .collect();
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    hits.into_iter().map(|h| h.1).collect()
}

/// Một món tên `name` có lời giới thiệu `about` khớp tới đâu với chữ đang tìm.
pub fn fits(query: &str, name: &str, about: &str) -> Option<f32> {
    use crate::search::{bare, matches, ways};
    let (name, about) = (bare(name), bare(about));
    let best = ways(query.trim()).iter().map(|q| matches(&name, &about, q)).fold(0.0, f32::max);
    (best > 0.0).then_some(best)
}

fn put(fx: &mut Vec<Effect>, section: &str, key: &str, value: Value) {
    fx.push(Effect::EditConfig(Edit::Put(section.into(), key.into(), value)));
}

fn is_web(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |x| x.1);
    rest.split(['/', '?', ':']).next().unwrap_or(rest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::data::Saved;
    use crate::msg::{Action, Msg};

    fn run(app: &mut App, what: Do) -> Vec<Effect> {
        app.on(app.now + 1, Msg::Do(0, Action::Settings(what))).into_iter().filter(|e| !matches!(e, Effect::Wake(_) | Effect::Widgets(..))).collect()
    }

    fn app() -> App {
        App::new(Config::default(), Saved::default())
    }

    #[test]
    fn clipboard_keys_need_an_explicit_prefix() {
        assert!(key_matches("lin_api_…", "lin_api_0123456789abcdef"));
        assert!(key_matches("sk-…", "sk-abcdefghijklmno"));
        assert!(!key_matches("…", "sk-abcdefghijklmno"));
        assert!(!key_matches("sk-…", "sk-short"));
        assert!(!key_matches("sk-…", "sk-abcd efghijklmnop"));
        assert!(!key_matches("sk-…", "lin_api_0123456789abcdef"));
    }

    #[test]
    fn a_new_widget_goes_to_the_outer_end_and_comes_off_again() {
        let mut app = app();
        run(&mut app, Do::Place(intern("thoi_tiet"), Some(Side::Left)));
        assert_eq!(app.config.thanh.trai, ["hinh_nen", "thoi_tiet", "du_an", "may_tinh", "han_muc"]);
        run(&mut app, Do::Place(intern("thoi_tiet"), Some(Side::Right)));
        assert_eq!(app.config.thanh.trai, ["hinh_nen", "du_an", "may_tinh", "han_muc"]);
        assert_eq!(app.config.thanh.phai, ["ung_dung", "github", "thoi_tiet"]);
        let fx = run(&mut app, Do::Place(intern("thoi_tiet"), None));
        assert_eq!(app.side_of("thoi_tiet"), None);
        assert_eq!(fx.len(), 2, "ghi cả hai bên");
    }

    #[test]
    fn dragging_reorders_live_and_saves_only_on_drop() {
        let mut app = app();
        let step = |app: &mut App, id: &str, step| run(app, Do::Sort { id: code(id), step, bar: true });
        let (left, right) = (app.config.thanh.trai.clone(), app.config.thanh.phai.clone());

        step(&mut app, "github", Sorted::Start);
        assert_eq!(step(&mut app, "github", Sorted::Near(code("may_tinh"), false)), [], "chưa thả thì chưa ghi file");
        assert_eq!(app.config.thanh.trai, ["hinh_nen", "du_an", "github", "may_tinh", "han_muc"]);
        step(&mut app, "github", Sorted::Near(code("may_tinh"), true));
        assert_eq!(app.config.thanh.trai, ["hinh_nen", "du_an", "may_tinh", "github", "han_muc"]);
        assert_eq!(app.config.thanh.phai, ["ung_dung"]);
        // Esc trả về đúng như cũ, không ghi gì.
        assert_eq!(step(&mut app, "github", Sorted::Cancel), []);
        assert_eq!((&app.config.thanh.trai, &app.config.thanh.phai), (&left, &right));
        assert_eq!(app.sorting, None);

        // Kéo qua bên kia, tới mốc cuối mỗi bên.
        step(&mut app, "du_an", Sorted::Start);
        step(&mut app, "du_an", Sorted::Near(RIGHT_END, false));
        assert_eq!(app.config.thanh.phai, ["ung_dung", "github", "du_an"]);
        step(&mut app, "du_an", Sorted::Near(LEFT_END, true));
        assert_eq!(app.config.thanh.trai, ["hinh_nen", "may_tinh", "han_muc", "du_an"]);
        assert_eq!(step(&mut app, "du_an", Sorted::Drop).len(), 2, "ghi cả hai bên");

        // Nhấc lên rồi đặt lại chỗ cũ thì không ghi, mã lạ thì bỏ qua.
        step(&mut app, "du_an", Sorted::Start);
        assert_eq!(step(&mut app, "du_an", Sorted::Drop), []);
        step(&mut app, "khong_co", Sorted::Start);
        assert_eq!(app.sorting, None);
    }

    #[test]
    fn dragging_a_cluster_off_the_bar_removes_it() {
        let mut app = app();
        let step = |app: &mut App, step| run(app, Do::Sort { id: code("github"), step, bar: true });
        step(&mut app, Sorted::Start);
        step(&mut app, Sorted::Away);
        assert!(app.sorting.as_ref().unwrap().away);
        assert_eq!(app.pill, crate::app::Pill::Said("Thả tay để bỏ GitHub".into()));
        // Đưa về lại thì vẫn còn.
        step(&mut app, Sorted::Near(code("ung_dung"), true));
        assert_eq!(app.config.thanh.phai, ["ung_dung", "github"]);
        step(&mut app, Sorted::Away);
        assert_eq!(step(&mut app, Sorted::Drop).len(), 2);
        assert_eq!(app.side_of("github"), None);
        assert_eq!(app.pill, crate::app::Pill::Said("Đã bỏ GitHub khỏi thanh".into()));
    }

    #[test]
    fn parts_of_a_cluster_are_chosen_one_by_one_and_never_all_hidden() {
        use crate::msg::Tab as Card;
        let mut app = app();
        let (cpu, gpu, ram) = (Part::Machine(Card::Cpu), Part::Machine(Card::Gpu), Part::Machine(Card::Ram));
        app.sample.gpu = Some(5);
        assert_eq!(app.bar_parts("may_tinh"), [(cpu, true), (gpu, false), (ram, false)]);
        let id = intern("may_tinh");
        let fx = run(&mut app, Do::Part(id, ram));
        let list = |v: &[&str]| Value::List(v.iter().map(|s| s.to_string()).collect());
        assert_eq!(fx, [Effect::EditConfig(Edit::Put("may_tinh".into(), "hien".into(), list(&["cpu", "ram"])))]);
        run(&mut app, Do::Part(id, cpu));
        assert_eq!(app.bar_parts("may_tinh"), [(cpu, false), (gpu, false), (ram, true)]);
        assert_eq!(run(&mut app, Do::Part(id, ram)), [], "phần cuối cùng thì giữ lại");

        // Máy không có GPU rời mà cấu hình chỉ chọn GPU: vẫn có gì đó để hiện.
        app.config.may_tinh.hien = vec!["gpu".into()];
        app.sample.gpu = None;
        assert_eq!(app.bar_parts("may_tinh"), [(cpu, true), (ram, false)]);
    }

    #[test]
    fn widgets_are_found_by_name_then_by_what_they_do() {
        let ids = |q: &str| search(q).iter().map(|i| i.id).collect::<Vec<_>>();
        assert_eq!(ids("pin")[..2], ["pin", "pin_thiet_bi"]);
        assert!(ids("bàn phím").contains(&"pin_thiet_bi"));
        assert!(ids("json").contains(&"do_nghe"));
        assert!(ids("qqqq").is_empty());
    }

    #[test]
    fn escape_clears_the_search_before_closing() {
        let mut app = app();
        run(&mut app, Do::Open(Tab::Bar));
        run(&mut app, Do::Query("lịch".into()));
        run(&mut app, Do::Pick(Some(intern("github"))));
        run(&mut app, Do::Escape);
        assert_eq!(app.settings.as_ref().unwrap().query, "");
        run(&mut app, Do::Escape);
        assert_eq!(app.settings.as_ref().unwrap().picked, None);
        run(&mut app, Do::Escape);
        assert!(app.settings.is_none());
    }

    #[test]
    fn a_calendar_address_is_a_secret_and_never_reaches_the_config() {
        let mut app = app();
        run(&mut app, Do::Open(Tab::Clock));
        run(&mut app, Do::Edit(Some(Slot::Calendar)));
        let fx = run(&mut app, Do::Typed("Lịch riêng webcal://x.example/abc.ics".into()));
        assert_eq!(
            fx,
            [
                Effect::Settings(Ask::Secret("lich".into(), "Lịch riêng".into(), "https://x.example/abc.ics".into())),
                Effect::EditConfig(Edit::Put("lich".into(), "nguon".into(), Value::List(vec!["Lịch riêng".into()]))),
            ]
        );
        assert_eq!(app.settings.as_ref().unwrap().editing, None);
    }

    #[test]
    fn a_calendar_without_a_name_never_replaces_another() {
        let mut app = app();
        app.config.lich.nguon = vec!["Lịch".into(), "Lịch 2".into()];
        run(&mut app, Do::Open(Tab::Clock));
        run(&mut app, Do::Edit(Some(Slot::Calendar)));
        let fx = run(&mut app, Do::Typed("https://x.example/moi.ics".into()));
        assert_eq!(fx[0], Effect::Settings(Ask::Secret("lich".into(), "Lịch 3".into(), "https://x.example/moi.ics".into())));
    }

    #[test]
    fn typed_rows_are_checked_before_they_are_kept() {
        let mut app = app();
        run(&mut app, Do::Open(Tab::Ai));
        for bad in ["", "api", "ftp://x"] {
            run(&mut app, Do::Edit(Some(Slot::Site)));
            assert!(run(&mut app, Do::Typed(bad.into())).is_empty(), "{bad}");
        }
        run(&mut app, Do::Edit(Some(Slot::Site)));
        let fx = run(&mut app, Do::Typed("https://api.example.com/health".into()));
        let [Effect::EditConfig(Edit::Sites(list))] = fx.as_slice() else { panic!("{fx:?}") };
        assert_eq!((list[0].ten.as_str(), list.len()), ("api.example.com", 1));
    }

    #[test]
    fn hello_tab_appears_only_until_settings_window_closes() {
        let mut app = app();
        assert!(!Tab::ALL.contains(&Tab::Hello), "--check dùng Tab::ALL nên không mở Hello");

        run(&mut app, Do::Open(Tab::Hello));
        let s = app.settings.as_ref().unwrap();
        assert_eq!(s.tab, Tab::Hello);
        assert!(s.hello);
        assert_eq!(s.tabs().first(), Some(&Tab::Hello));

        // Chuyển sang trang khác trong cùng cửa sổ thì trang Bắt đầu vẫn ở đầu cột trái.
        run(&mut app, Do::Open(Tab::Bar));
        let s = app.settings.as_ref().unwrap();
        assert_eq!(s.tab, Tab::Bar);
        assert!(s.hello);
        assert_eq!(s.tabs().first(), Some(&Tab::Hello));

        // Đóng cửa sổ rồi mở lại thì trang Bắt đầu không còn nữa.
        run(&mut app, Do::Close);
        assert!(app.settings.is_none());
        run(&mut app, Do::Open(Tab::Bar));
        let s = app.settings.as_ref().unwrap();
        assert!(!s.hello);
        assert!(!s.tabs().contains(&Tab::Hello));
    }

    #[test]
    fn world_clock_city_is_picked_from_the_list() {
        let mut app = app();
        app.config.gio_the_gioi.noi = vec!["Tokyo".into()];
        run(&mut app, Do::Open(Tab::Clock));
        let fx = run(&mut app, Do::Edit(Some(Slot::Zone)));
        assert_eq!(fx, [Effect::Widget(crate::widget::Ask::Time(crate::widget::time::Ask::Zones))]);
        // Gõ tên nước cũng ra, và ghi tên thật của thành phố.
        let fx = run(&mut app, Do::Typed("đức".into()));
        let list = |items: &[&str]| Value::List(items.iter().map(|s| s.to_string()).collect());
        assert_eq!(fx, [Effect::EditConfig(Edit::Put("gio_the_gioi".into(), "noi".into(), list(&["Tokyo", "Berlin"])))]);
        assert_eq!(app.settings.as_ref().unwrap().editing, None);

        // Gõ thứ không có, hay chưa gõ gì, thì ô vẫn mở và không thêm gì.
        for text in ["qqqq", ""] {
            run(&mut app, Do::Edit(Some(Slot::Zone)));
            assert_eq!(run(&mut app, Do::Typed(text.into())), []);
            assert_eq!(app.settings.as_ref().unwrap().editing, Some(Slot::Zone));
        }
    }

    #[test]
    fn weather_city_slot_searches_city() {
        let mut app = app();
        run(&mut app, Do::Open(Tab::Hello));
        run(&mut app, Do::Edit(Some(Slot::City)));
        let fx = run(&mut app, Do::Typed("Hà Nội".into()));
        assert_eq!(
            fx,
            [Effect::Widget(crate::widget::Ask::Online(crate::widget::online::Ask::SearchCity("Hà Nội".into())))]
        );
    }

    #[test]
    fn adding_mailbox_uses_two_steps_rejects_outlook_and_removes_secret() {
        let mut app = app();
        run(&mut app, Do::Open(Tab::Clock));

        // Outlook bị từ chối với đúng thông báo.
        run(&mut app, Do::Edit(Some(Slot::MailAddress)));
        let fx = run(&mut app, Do::Typed("an@outlook.com".into()));
        assert!(fx.is_empty());
        assert_eq!(
            app.settings.as_ref().unwrap().mail_err.as_deref(),
            Some(crate::widget::mail::MICROSOFT_UNSUPPORTED)
        );
        assert_eq!(app.settings.as_ref().unwrap().editing, Some(Slot::MailAddress));

        // Bước 1 hợp lệ -> chuyển sang bước 2 nhập mật khẩu.
        let fx = run(&mut app, Do::Typed("an@gmail.com".into()));
        assert!(fx.is_empty());
        assert_eq!(app.settings.as_ref().unwrap().mail_err, None);
        assert_eq!(
            app.settings.as_ref().unwrap().editing,
            Some(Slot::MailPassword { entry: "an@gmail.com".into(), email: "an@gmail.com".into() })
        );

        // Bước 2 lưu mật khẩu vào Credential Manager trước khi ghi [thu].hop.
        let fx = run(&mut app, Do::Typed("abcd efgh ijkl mnop".into()));
        assert!(matches!(&fx[..], [Effect::Settings(Ask::Secret(_, _, p))] if p == "abcdefghijklmnop"));
        assert_eq!(app.settings.as_ref().unwrap().editing, None);

        // Bỏ hòm thư phải xoá cả mật khẩu trong Credential Manager.
        app.config.thu.hop = vec!["an@gmail.com".into()];
        let fx = run(&mut app, Do::RemoveMail("an@gmail.com".into()));
        assert!(matches!(&fx[..], [Effect::Settings(Ask::Secret(_, _, p))] if p.is_empty()));
    }

    #[test]
    fn mailbox_password_keeps_spaces_and_binds_host() {
        let mut app = app();
        run(&mut app, Do::Open(Tab::Clock));
        run(&mut app, Do::Edit(Some(Slot::MailAddress)));
        run(&mut app, Do::Typed("  A@example.org IMAP.Example.org  ".into()));
        let fx = run(&mut app, Do::Typed("  test  ".into()));
        assert!(matches!(&fx[..], [Effect::Settings(Ask::Secret(_, entry, password))]
            if entry == "A@example.org imap.example.org" && password == "  test  "));
    }

    #[test]
    fn changing_motion_in_look_tab_pulses_preview_and_clears_after_deadline() {
        let mut app = app();
        run(&mut app, Do::Open(Tab::Look));
        assert_eq!(app.settings.as_ref().unwrap().motion_pulse_until, None);

        let mut cfg = app.config.clone();
        cfg.giao_dien.chuyen_dong = crate::config::MotionFeel::Em;
        let fx = app.on(100, Msg::Event(crate::msg::Event::Config(Box::new(cfg))));
        let until = app.settings.as_ref().unwrap().motion_pulse_until.expect("phải kích hoạt ô xem thử");
        assert!(until > 100);
        assert!(fx.iter().any(|e| matches!(e, Effect::Wake(Some(t)) if *t <= until)));

        app.on(until, Msg::Event(crate::msg::Event::Wake));
        assert_eq!(app.settings.as_ref().unwrap().motion_pulse_until, None);

        app.on(until + 50, Msg::Do(0, Action::Settings(Do::PreviewMotion)));
        assert!(app.settings.as_ref().unwrap().motion_pulse_until.is_some());
    }

    #[test]
    fn status_cluster_drags_between_corner_left_right_and_never_leaves_bar() {
        let mut app = app();
        // Đang mở Control Center -> kéo cụm trạng thái phải đóng Control Center trước.
        app.open = Some(Open {
            monitor: 0,
            place: Place::Card(crate::msg::Card::Control(crate::msg::ControlPage::Main)),
            held: true,
        });
        let step = |app: &mut App, step| run(app, Do::Sort { id: code(STATUS_ID), step, bar: true });

        assert_eq!(app.side_of(STATUS_ID), None);
        step(&mut app, Sorted::Start);
        assert!(app.open.is_none(), "kéo cụm trạng thái phải đóng Control Center trước");
        assert_eq!(app.sorting.as_ref().map(|s| s.id), Some(STATUS_ID));

        step(&mut app, Sorted::Near(code("may_tinh"), false));
        assert_eq!(app.side_of(STATUS_ID), Some(Side::Left));
        assert!(app.config.thanh.trai.contains(&STATUS_ID.to_string()));
        assert_eq!(step(&mut app, Sorted::Drop).len(), 2);

        // Kéo ra khỏi thanh rồi thả -> phải về đúng chỗ cũ, không mất khỏi thanh.
        let before_trai = app.config.thanh.trai.clone();
        step(&mut app, Sorted::Start);
        step(&mut app, Sorted::Near(code("ung_dung"), true));
        step(&mut app, Sorted::Away);
        assert!(!app.sorting.as_ref().unwrap().away);
        assert!(step(&mut app, Sorted::Drop).is_empty());
        assert_eq!(app.config.thanh.trai, before_trai);

        // Thả ở góc phải (`RIGHT_END`) -> gỡ khỏi cả hai danh sách để về góc phải mặc định.
        step(&mut app, Sorted::Start);
        step(&mut app, Sorted::Near(RIGHT_END, false));
        assert_eq!(app.side_of(STATUS_ID), None);
        assert_eq!(step(&mut app, Sorted::Drop).len(), 2);
        assert!(!app.config.thanh.trai.iter().any(|x| x == STATUS_ID));
        assert!(!app.config.thanh.phai.iter().any(|x| x == STATUS_ID));
    }

    #[test]
    fn find_jump_highlights_row_and_clears_on_wake_and_escape() {
        let mut app = app();
        run(&mut app, Do::Open(Tab::Bar));
        run(&mut app, Do::Find("kính".into()));
        assert_eq!(app.settings.as_ref().unwrap().find, "kính");

        // Esc lần đầu xoá ô tìm trước khi đóng cửa sổ Cài đặt.
        run(&mut app, Do::Escape);
        assert_eq!(app.settings.as_ref().unwrap().find, "");
        assert!(app.settings.is_some());

        // Bấm kết quả tìm -> nhảy tới đúng trang, xoá chữ tìm, bật sáng một nhịp rồi tự tắt.
        run(&mut app, Do::Find("am luong".into()));
        let fx = app.on(500, Msg::Do(0, Action::Settings(Do::Jump {
            tab: Tab::Start,
            row: "Phím âm lượng hiện trên pill".into(),
        })));
        let s = app.settings.as_ref().unwrap();
        assert_eq!(s.tab, Tab::Start);
        assert_eq!(s.find, "");
        assert_eq!(s.highlight.as_deref(), Some("Phím âm lượng hiện trên pill"));
        let until = s.highlight_until.expect("phải đặt hạn tắt sáng");
        assert!(until > 500);
        assert!(fx.iter().any(|e| matches!(e, Effect::Wake(Some(t)) if *t <= until)));

        app.on(until, Msg::Event(crate::msg::Event::Wake));
        assert_eq!(app.settings.as_ref().unwrap().highlight, None);
        assert_eq!(app.settings.as_ref().unwrap().highlight_until, None);
    }

    #[test]
    fn pill_mode_switches_sections_and_jump_opens_behavior_while_tiles_opens_arrange() {
        let mut app = app();
        run(&mut app, Do::Open(Tab::Pill));
        assert!(!app.settings.as_ref().unwrap().pill_behavior);

        run(&mut app, Do::PillMode(true));
        assert!(app.settings.as_ref().unwrap().pill_behavior);
        assert!(!app.settings.as_ref().unwrap().back);

        run(&mut app, Do::PillMode(false));
        assert!(!app.settings.as_ref().unwrap().pill_behavior);
        assert!(app.settings.as_ref().unwrap().back);

        // Nhảy từ ô tìm tới một dòng của trang Pill -> mở phần "Cách hoạt động" và làm sáng dòng đó.
        run(&mut app, Do::Open(Tab::Bar));
        run(&mut app, Do::Jump { tab: Tab::Pill, row: "Lời bài hát".into() });
        let s = app.settings.as_ref().unwrap();
        assert_eq!(s.tab, Tab::Pill);
        assert!(s.pill_behavior);
        assert_eq!(s.highlight.as_deref(), Some("Lời bài hát"));

        // Do::Tiles mở "Sắp xếp ô", chọn ô và đánh dấu cuộn tới nó.
        run(&mut app, Do::Tiles(Some("viec")));
        let s = app.settings.as_ref().unwrap();
        assert_eq!(s.tab, Tab::Pill);
        assert!(!s.pill_behavior);
        assert_eq!(s.picked, Some("viec"));
        assert_eq!(s.pill_reveal.map(|(id, _)| id), Some("viec"));
    }
}
