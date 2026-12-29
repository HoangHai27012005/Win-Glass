#![allow(unpredictable_function_pointer_comparisons)]

use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::app::App;
use crate::color::Color;
use crate::data::{Ms, Pic, TimerKind, Unix};
use crate::fmt;
use crate::msg::{Action, Card, Effect, Page, Place};

pub mod chat;
pub mod billing;
pub mod services;
pub mod days;
pub mod downloads;
pub mod ics;
pub mod lunar;
pub mod machine;
pub mod mail;
pub mod online;
pub mod quote;
pub mod time;
pub mod tools;
pub use time::zones;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Face {
    pub chip: Vec<Bit>,
    pub card: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Glyph {
    Icon(&'static str),
    Pic(Pic),
    Swatch(Color),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Plain,
    Muted,
    Accent,
    Good,
    Warn,
    Bad,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Bit {
    Glyph(Glyph),
    Text(String, Tone),
    Number(String),
    Meter(f32),
    Ring(f32),
    Line(Vec<f32>, Tone),
    Bars(Vec<f32>),
    Dots(Vec<Tone>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Hero(Hero),
    Tiles(Vec<Tile>),
    Section(String),
    Lines(Vec<Line>),
    Chart(Chart),
    Heat(Vec<u32>),
    Strip(Vec<Cell>),
    Month(Month),
    Clock(u8, u8),
    Picture(Pic),
    Note(String),
    Buttons(Vec<Button>),
    Choices(Vec<Choice>),
    Field(Field),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hero {
    pub mark: Mark,
    pub value: String,
    pub unit: String,
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Mark {
    #[default]
    None,
    Glyph(Glyph),
    Ring(f32, String),
    Bars(u8),
    Arc(f32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tile {
    pub value: String,
    pub label: String,
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub mark: Option<Glyph>,
    pub title: String,
    pub sub: String,
    pub value: String,
    pub tone: Tone,
    pub spark: Vec<f32>,
    pub badge: Option<Glyph>,
    pub track: Track,
    pub end: End,
    pub action: Option<Action>,
    pub dim: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Track {
    #[default]
    None,
    Under(f32),
    Side(f32),
    Span(f32, f32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum End {
    Button(&'static str, Action),
    #[default]
    None,
    Switch(bool, Action),
    Remove(Action),
    Check(bool, Action),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    pub points: Vec<f32>,
    pub bars: bool,
    pub labels: Vec<String>,
    pub picked: Option<usize>,
    pub actions: Option<Vec<Action>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cell {
    pub top: String,
    pub mark: Option<Glyph>,
    pub bottom: String,
    pub on: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Month {
    pub title: String,
    pub days: Vec<Day>,
    pub back: Action,
    pub next: Action,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    pub day: u8,
    pub sub: String,
    pub dim: bool,
    pub today: bool,
    pub picked: bool,
    pub dot: bool,
    pub action: Action,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub label: String,
    pub action: Action,
    pub main: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub label: String,
    pub on: bool,
    pub action: Action,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub hint: String,
    pub make: fn(String) -> Action,
}

impl Hero {
    pub fn new(value: impl Into<String>, note: impl Into<String>) -> Self {
        Self { value: value.into(), note: note.into(), ..Self::default() }
    }
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }
    pub fn mark(mut self, mark: Mark) -> Self {
        self.mark = mark;
        self
    }
}

impl Tile {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self { value: value.into(), label: label.into(), note: String::new() }
    }
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = note.into();
        self
    }
}

impl Line {
    pub fn new(title: impl Into<String>, value: impl Into<String>) -> Self {
        Self { title: title.into(), value: value.into(), ..Self::default() }
    }
    pub fn under(mut self, sub: impl Into<String>) -> Self {
        self.sub = sub.into();
        self
    }
    pub fn mark(mut self, mark: Glyph) -> Self {
        self.mark = Some(mark);
        self
    }
    pub fn badge(mut self, badge: Option<Glyph>) -> Self {
        self.badge = badge;
        self
    }
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
    pub fn track(mut self, track: Track) -> Self {
        self.track = track;
        self
    }
    pub fn end(mut self, end: End) -> Self {
        self.end = end;
        self
    }
    pub fn action(mut self, action: Action) -> Self {
        self.action = Some(action);
        self
    }
}

impl Button {
    pub fn new(label: impl Into<String>, action: Action) -> Self {
        Self { label: label.into(), action, main: false }
    }
    pub fn main(mut self) -> Self {
        self.main = true;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Code,
    Machine,
    Time,
    Weather,
    Work,
    Online,
}

impl Group {
    pub const ALL: [Group; 6] =
        [Group::Code, Group::Machine, Group::Time, Group::Weather, Group::Work, Group::Online];

    pub fn name(self) -> &'static str {
        self.with_label(crate::lang::label)
    }

    pub(crate) fn localized(self, english: bool) -> &'static str {
        self.with_label(|vi, en| if english { en } else { vi })
    }

    fn with_label(self, label: impl FnOnce(&'static str, &'static str) -> &'static str) -> &'static str {
        match self {
            Group::Code => label("Viết code", "Code"),
            Group::Machine => label("Máy tính", "PC"),
            Group::Time => label("Ngày giờ", "Date and time"),
            Group::Weather => label("Thời tiết", "Weather"),
            Group::Work => label("Công việc", "Work"),
            Group::Online => label("Trên mạng", "Online"),
        }
    }
}

pub type WidgetId = &'static str;

pub struct Info {
    pub id: WidgetId,
    pub name: &'static str,
    pub group: Group,
    pub icon: &'static str,
    pub about: &'static str,
    pub net: &'static str,
    pub page: Option<Page>,
}

const fn info(id: WidgetId, name: &'static str, group: Group, icon: &'static str, about: &'static str) -> Info {
    Info { id, name, group, icon, about, net: "", page: None }
}

impl Info {
    const fn net(self, net: &'static str) -> Self {
        Self { net, ..self }
    }
    const fn page(self, page: Page) -> Self {
        Self { page: Some(page), ..self }
    }
}

pub static ALL: crate::lang::Table<Info> = crate::lang::table!(label, [
    info("wallpaper", label("Hình nền", "Wallpaper"), Group::Work, "k-image", label("Đổi hình nền từng màn hình", "Change wallpaper on each display")).net(label("openaccess-api.clevelandart.org, wallhaven.cc và máy chủ ảnh của hai trang này", "openaccess-api.clevelandart.org, wallhaven.cc and their image servers")),
    info("project", label("Dự án", "Projects"), Group::Code, "k-branch", label("Nhánh và file chưa commit của repo đang làm", "Current branch and uncommitted files")),
    info("machine", label("Máy tính", "PC"), Group::Machine, "k-cpu", label("CPU, GPU, RAM đang chạy thế nào và nút dọn RAM", "CPU, GPU and RAM usage. Free up RAM")),
    info("quota", label("Hạn mức AI", "AI usage"), Group::Code, "k-bot-sparkle", label("Claude, Codex và Antigravity còn bao nhiêu", "Remaining Claude, Codex and Antigravity usage")),
    info("apps", label("Ứng dụng", "Apps"), Group::Work, "k-apps", label("App ghim và app đang mở", "Pinned and open apps")),
    info("github", "GitHub", Group::Code, "m-github", label("PR, review và CI của bạn", "Your PRs, reviews and CI")).net(label("api.github.com, qua lệnh gh", "api.github.com via gh")),
    info("dev_ports", label("Cổng dev", "Dev ports"), Group::Code, "f-plug-connected", label("Server đang chạy trên máy và container", "Local servers and containers")).page(Page::Ports),
    info("server", label("Server", "Servers"), Group::Code, "f-server", label("Các địa chỉ đang theo dõi còn sống không", "Check if your sites are up"))
        .page(Page::Sites)
        .net(label("các địa chỉ bạn thêm", "sites you add")),
    info("coding_time", label("Thời gian code", "Coding time"), Group::Code, "f-code", label("Hôm nay viết code bao lâu", "Time spent coding today")).page(Page::Code),
    info("dev_tools", label("Đồ nghề", "Tools"), Group::Code, "k-wrench-screwdriver", label("JSON, Base64, URL, băm, UUID, giờ Unix, hệ cơ số", "JSON, Base64, URL, hashes, UUID, Unix time and bases")),
    info("color_picker", label("Lấy màu", "Color picker"), Group::Code, "k-paint-brush", label("Lấy màu ở bất kỳ đâu trên màn hình rồi chép mã", "Pick a screen color and copy its code")),
    info("network", label("Mạng", "Network"), Group::Machine, "k-data-trending", label("Tốc độ tải và địa chỉ IP", "Transfer speed and IP address")).net(label("ipwho.is, khi bấm xem địa chỉ ngoài", "ipwho.is when you check your public IP")),
    info("ping", label("Độ trễ", "Latency"), Group::Machine, "k-heart", label("Mạng phản hồi nhanh hay chậm", "Network response time")).net("1.1.1.1"),
    info("cleanup", label("Dọn máy", "Clean up PC"), Group::Machine, "f-broom", label("Quét file rác trên ổ đĩa", "Scan for junk files")).page(Page::Sweep),
    info("disks", label("Ổ đĩa", "Drives"), Group::Machine, "f-hard-drive", label("Còn trống bao nhiêu, đang đọc ghi thế nào", "Free space and read/write speeds")),
    info("recycle_bin", label("Thùng rác", "Recycle bin"), Group::Machine, "f-delete", label("Mở và dọn thùng rác", "Open or empty the recycle bin")),
    info("battery", label("Pin", "Battery"), Group::Machine, "f-battery-8", label("Chỉ dùng cho máy có pin", "Requires a system battery")),
    info("device_batteries", label("Pin thiết bị", "Device batteries"), Group::Machine, "k-headphones", label("Tai nghe, chuột và bàn phím không dây", "Wireless headphones, mice and keyboards")),
    info("uptime", label("Máy chạy được", "Uptime"), Group::Machine, "k-history", label("Từ lúc bật máy tới giờ", "Time since startup")),
    info("screen_time", label("Thời gian dùng máy", "Screen time"), Group::Machine, "k-data-line", label("Hôm nay dùng app nào bao lâu", "Time spent in each app today")),
    info("quick_commands", label("Nút nhanh", "Shortcuts"), Group::Machine, "k-lightbulb", label("Chụp màn hình, hiện desktop, bàn phím ảo và các việc hay làm", "Screenshots, desktop, on-screen keyboard and more")),
    info("subscriptions", label("Gói đăng ký", "Subscriptions"), Group::Time, "k-calendar-clock", label("Kỳ thanh toán và tổng chi tháng này", "Renewals and spending this month")),
    info("calendar", label("Lịch", "Calendar"), Group::Time, "k-calendar", label("Lịch tháng có âm lịch, sự kiện từ Google hoặc Outlook", "Lunar dates and events from Google or Outlook")).net(label("địa chỉ lịch bạn thêm", "calendar URLs you add")),
    info("world_clock", label("Giờ thế giới", "World clock"), Group::Time, "k-globe", label("Giờ ở các thành phố khác", "Time in other cities")),
    info("timer", label("Hẹn giờ", "Timer"), Group::Time, "k-clock", label("Đếm lùi rồi kêu", "Count down and ring")).page(Page::Timer),
    info("focus", label("Tập trung", "Focus timer"), Group::Time, "f-beaker", label("25 phút làm việc không bị báo tin", "Mute notifications for 25 minutes")).page(Page::Focus),
    info("stopwatch", label("Bấm giờ", "Stopwatch"), Group::Time, "k-clock-alarm", label("Đo thời gian và ghi từng vòng", "Track time and laps")),
    info("countdown", label("Đếm ngược", "Countdown"), Group::Time, "k-calendar-clock", label("Còn bao nhiêu ngày tới một ngày", "Days until a date")),
    info("breaks", label("Nghỉ mắt", "Eye breaks"), Group::Time, "f-drink-coffee", label("Nhắc đứng dậy sau một lúc ngồi máy", "Reminders to stand up and move")),
    info("progress", label("Ngày, tháng, năm", "Time progress"), Group::Time, "k-data-pie", label("Hôm nay, tháng này và năm nay đã qua bao nhiêu", "How much of the day, month and year has passed")),
    info("weather", label("Thời tiết", "Weather"), Group::Weather, "k-w-partly-cloudy-day", label("Bây giờ, từng giờ và bảy ngày tới", "Now, hourly and the next seven days"))
        .net(label("api.open-meteo.com, geocoding-api.open-meteo.com khi tìm nơi", "api.open-meteo.com, geocoding-api.open-meteo.com for location search")),
    info("air_quality", label("Không khí", "Air quality"), Group::Weather, "k-w-wind", label("Chỉ số AQI và từng chất", "AQI and pollutants")).net("air-quality-api.open-meteo.com"),
    info("sun", label("Mặt trời", "Sun"), Group::Weather, "k-w-sunrise", label("Giờ mọc, giờ lặn và tia UV", "Sunrise, sunset and UV")).net("api.open-meteo.com"),
    info("moon", label("Mặt trăng", "Moon"), Group::Weather, "k-w-moon-waxing-crescent", label("Trăng đêm nay và rằm sắp tới", "Tonight’s moon and the next full moon")),
    info("todos", label("Việc cần làm", "To-do"), Group::Work, "f-task-list-square-ltr", label("Việc chưa xong", "Open tasks")).page(Page::Todos),
    info("teleprompter", label("Nhắc lời", "Teleprompter"), Group::Work, "k-document-text", label("Cuộn kịch bản dưới webcam", "Scroll a script below the camera")),
    info("notes", label("Ghi chú", "Notes"), Group::Work, "k-document-text", label("Vài dòng để đó, bấm vào là chép", "Click a note to copy it")),
    info("clipboard", label("Kho tạm", "Clipboard"), Group::Work, "k-clipboard", label("30 thứ vừa chép", "Last 30 items")).page(Page::Clips),
    info("shelf", label("Kệ file", "File shelf"), Group::Work, "f-folder", label("File thả vào pill, để đó dùng sau", "Drop files on the pill for later")).page(Page::Shelf),
    info("file_sort", label("Sắp xếp file", "Sort files"), Group::Work, "f-layer", label("Sắp xếp file vào thư mục theo luật", "Move files into folders by rule")).page(Page::Sort),
    info("screenshot", label("Ảnh chụp", "Screenshots"), Group::Work, "f-screenshot", label("Chụp màn hình, vẽ, lấy chữ và 20 ảnh gần nhất", "Capture, draw, extract text and see recent shots")),
    info("downloads", label("Tải xuống", "Downloads"), Group::Work, "f-arrow-download", label("Tải nhiều kết nối, tạm dừng và nối tiếp, dùng chung với hyperdownload", "Parallel downloads, pause and resume with hyperdownload"))
        .net(label("các địa chỉ bạn tải", "download URLs")),
    info("unit_converter", label("Đổi đơn vị", "Unit converter"), Group::Work, "f-scales", label("Dài, nặng, dung lượng, nhiệt độ và hơn thế", "Length, weight, storage, temperature and more")),
    info("quote", label("Mỗi ngày một câu", "Daily quote"), Group::Work, "f-sparkle", label("Ca dao, tục ngữ và danh ngôn mỗi ngày", "A proverb or quote each day")),
    info("currency", label("Tỷ giá", "Exchange rates"), Group::Online, "k-coin-multiple", label("Đổi tiền, có đồng Việt Nam", "Convert currencies including VND")).net("cdn.jsdelivr.net"),
    info("news", label("Tin tức", "News"), Group::Online, "k-news", label("Tin mới từ các trang RSS bạn chọn", "Latest stories from your RSS feeds")).net(label("các trang bạn chọn", "feeds you choose")),
    info("mail", label("Thư", "Mail"), Group::Online, "k-mail", label("Số thư chưa đọc và thư mới nhất", "Unread count and latest mail"))
        .net(label("dịch vụ thư đã thêm", "Mail services for your accounts")),
    info("messages", label("Tin nhắn", "Messages"), Group::Online, "f-chat", label("Tin mới từ Zalo, Messenger, WhatsApp, Telegram và các app chat", "New messages from Zalo, Messenger, WhatsApp, Telegram and more")),
]);

pub fn find(id: &str) -> Option<&'static Info> {
    ALL.iter().find(|i| i.id == id)
}

pub static PILL_ONLY: crate::lang::Table<Info> = crate::lang::table!(label, [
    info("music", label("Nhạc đang phát", "Now playing"), Group::Work, "f-play", label("Bìa, tên bài và nút chuyển bài, khi có nhạc", "Cover art, song title and playback controls")),
    info("agent", label("Agent", "Agents"), Group::Code, "f-bot", label("Agent đang chạy và agent chờ bạn duyệt", "Running agents and pending approvals")).page(Page::Agents),
    info("notifications", label("Thông báo", "Notifications"), Group::Work, "f-alert", label("Thông báo mới từ các app", "New app notifications")).page(Page::Notices),
    info("layouts", label("Bố cục", "Layouts"), Group::Work, "f-layout-column-two-split-right", label("Xếp cửa sổ và mở lại bố cục đã lưu", "Arrange windows and restore saved layouts"))
        .page(Page::Layouts),
]);

pub fn find_tile(id: &str) -> Option<&'static Info> {
    find(id).or_else(|| PILL_ONLY.iter().find(|i| i.id == id))
}

pub fn place(id: WidgetId) -> Place {
    match id {
        "wallpaper" => Place::Card(Card::Walls(Default::default())),
        "project" => Place::Card(Card::Project),
        "machine" => Place::Card(Card::Machine(crate::msg::Tab::Cpu)),
        "quota" => Place::Card(Card::Quota),
        "github" => Place::Card(Card::GitHub),
        _ => find_tile(id).and_then(|i| i.page).map_or(Place::Card(Card::Widget(id)), Place::Panel),
    }
}

pub fn intern(id: &str) -> WidgetId {
    static OTHER: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    if let Some(i) = find_tile(id) {
        return i.id;
    }
    let mut other = OTHER.lock().unwrap();
    if let Some(known) = other.get(id) {
        return known;
    }
    let id: &'static str = Box::leak(id.into());
    other.insert(id);
    id
}

#[derive(Default)]
pub struct Widgets {
    pub downloads: downloads::State,
    pub machine: machine::State,
    pub mail: mail::State,
    pub online: online::State,
    pub quote: quote::State,
    pub time: time::State,
    pub tools: tools::State,
    pub plugins: Vec<Plugin>,
    pub tab: HashMap<WidgetId, usize>,
    pub(crate) wanted: (Vec<WidgetId>, Option<WidgetId>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plugin {
    pub id: WidgetId,
    pub name: String,
    pub about: String,
    pub group: String,
    pub icon: Option<Glyph>,
    pub bundled: bool,
    pub hosts: Vec<String>,
    pub command: String,
    pub steps: Vec<crate::plugin::SetupStep>,
    pub fields: Vec<PluginField>,
    pub login: Option<(String, LoginState)>,
    pub help: String,
    pub key_page: Option<String>,
    pub state: PluginState,
    pub face: Face,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginState {
    Local { tool: &'static str, connected: bool },
    Ready,
    Waiting,
    Connected,
    SigningOut,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginField {
    pub detail: String,
    pub key: String,
    pub name: String,
    pub hint: String,
    pub secret: bool,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PluginState {
    Off,
    NeedsSetup,
    Loading,
    Ok(Unix),
    Failed(String),
}

#[derive(Clone, Debug)]
pub enum Data {
    Downloads(downloads::Data),
    Machine(machine::Data),
    Mail(mail::Data),
    Online(online::Data),
    Time(time::Data),
    Color(Option<Color>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Tab(WidgetId, usize),
    Downloads(downloads::Do),
    Machine(machine::Do),
    Online(online::Do),
    Quote(quote::Do),
    Time(time::Do),
    Tools(tools::Do),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Downloads(downloads::Ask),
    Machine(machine::Ask),
    Online(online::Ask),
    Time(time::Ask),
    PickColor,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub machine: machine::Kept,
    pub time: time::Kept,
    pub tools: tools::Kept,
}

impl App {
    pub fn face(&self, id: &str) -> Option<Face> {
        if let Some(p) = self.widgets.plugins.iter().find(|p| p.id == id) {
            return Some(p.face.clone());
        }
        find(id)?;
        if id == "screenshot" {
            return Some(crate::snap::face(self));
        }
        downloads::face(self, id)
            .or_else(|| machine::face(self, id))
            .or_else(|| mail::face(self, id))
            .or_else(|| chat::face(self, id))
            .or_else(|| online::face(self, id))
            .or_else(|| quote::face(self, id))
            .or_else(|| time::face(self, id))
            .or_else(|| days::face(self, id))
            .or_else(|| tools::face(self, id))
            .or_else(|| self.page_face(id))
    }

    fn page_face(&self, id: &str) -> Option<Face> {
        let muted = |s: String| Bit::Text(s, Tone::Muted);
        let plain = |s: String| Bit::Text(s, Tone::Plain);
        let left = |kind: TimerKind| match &self.saved.timer {
            Some(t) if t.kind == kind => vec![plain(fmt::until(self.unix(), t.ends_at))],
            _ => vec![],
        };
        let chip = match id {
            "dev_ports" => match self.coding.ports.as_slice() {
                [] => vec![muted(crate::t!("không có", "none").into())],
                [one] => vec![Bit::Number(one.port.to_string()), muted(one.name.clone())],
                many => vec![Bit::Number(many.len().to_string()), muted(crate::t!("cổng", "ports").into())],
            },
            "server" => {
                let sites = &self.coding.sites;
                let dots = sites.iter().take(6).map(|s| if s.down.is_some() { Tone::Bad } else { Tone::Good });
                let up = sites.iter().filter(|s| s.down.is_none()).count();
                if sites.is_empty() {
                    vec![muted(crate::t!("chưa có", "none yet").into())]
                } else {
                    vec![Bit::Number(format!("{up}/{}", sites.len())), Bit::Dots(dots.collect())]
                }
            }
            "coding_time" => {
                let secs: u32 = self.code_today().iter().map(|a| a.1).sum();
                vec![Bit::Number(format!("{}:{:02}", secs / 3_600, secs / 60 % 60))]
            }
            "timer" => left(TimerKind::Timer),
            "focus" => left(TimerKind::Focus),
            "todos" => {
                let mut todo = self.saved.todos.iter().filter(|t| !t.done);
                match todo.next() {
                    Some(first) => vec![Bit::Number((1 + todo.count()).to_string()), muted(first.text.clone())],
                    None => vec![muted(crate::t!("xong hết", "all done").into())],
                }
            }
            "clipboard" => vec![Bit::Number(self.coding.clips.len().to_string())],
            "shelf" => vec![Bit::Number(self.shelf.len().to_string())],
            "file_sort" => {
                let n = self.sort.pending_total();
                if n > 0 {
                    vec![Bit::Number(n.to_string()), muted(crate::t!("file chờ xếp", "pending").into())]
                } else {
                    vec![]
                }
            }
            _ => return None,
        };
        Some(Face { chip, card: vec![] })
    }

    pub fn tab(&self, id: &str) -> usize {
        self.widgets.tab.get(id).copied().unwrap_or(0)
    }

    pub fn on_bar(&self) -> impl Iterator<Item = WidgetId> {
        let c = &self.config.bar;
        c.left.iter().chain(&c.right).map(|id| intern(id))
    }

    fn panel_home(&self) -> bool {
        !self.away
            && (matches!(self.open.as_ref().map(|o| &o.place), Some(Place::Panel(Page::Home)))
                || self.pill_preview_open())
    }

    pub(crate) fn tile_visible(&self, id: &str) -> bool {
        self.panel_home() && self.tile_page(id) == Some(self.page_index())
    }

    pub(crate) fn widget_event(&mut self, now: Ms, data: Data, fx: &mut Vec<Effect>) {
        match data {
            Data::Downloads(d) => downloads::event(self, now, d, fx),
            Data::Machine(d) => machine::event(self, now, d, fx),
            Data::Mail(d) => mail::event(self, now, d, fx),
            Data::Online(d) => online::event(self, now, d, fx),
            Data::Time(d) => time::event(self, now, d, fx),
            Data::Color(c) => tools::color(self, now, c, fx),
        }
    }

    pub(crate) fn widget_do(&mut self, now: Ms, what: Do, fx: &mut Vec<Effect>) {
        match what {
            Do::Tab(id, n) => {
                self.back = n < self.tab(id);
                self.widgets.tab.insert(id, n);
            }
            Do::Downloads(d) => downloads::act(self, now, d, fx),
            Do::Machine(d) => machine::act(self, now, d, fx),
            Do::Online(d) => online::act(self, now, d, fx),
            Do::Quote(d) => quote::act(self, now, d, fx),
            Do::Time(d) => time::act(self, now, d, fx),
            Do::Tools(d) => tools::act(self, now, d, fx),
        }
    }

    pub(crate) fn widgets_after(&mut self, fx: &mut Vec<Effect>) {
        machine::after(self, fx);
        let mut on: Vec<WidgetId> = if self.away { vec![] } else { self.on_bar().collect() };
        if self.tile_visible("file_sort") {
            on.push("file_sort");
        }
        if !self.away && !self.config.calendar.sources.is_empty() {
            on.push(intern("calendar"));
        }
        if !self.away && self.config.home.enabled {
            for src in crate::home::HomeState::active_widget_sources(&self.config.home, self.home.page) {
                match src {
                    "weather" => {
                        if !self.config.weather.place.trim().is_empty() {
                            on.push(intern("weather"));
                        }
                    }
                    "calendar" => on.push(intern("calendar")),
                    "machine" | "quota" | "music" => {}
                    other => on.push(intern(other)),
                }
            }
        }
        on.sort_unstable();
        on.dedup();
        let open = match self.open.as_ref().map(|o| &o.place) {
            Some(Place::Panel(Page::Sweep)) => Some("cleanup"),
            Some(Place::Panel(Page::Sort)) => Some("file_sort"),
            Some(Place::Card(Card::Widget(id))) if !self.away => Some(*id),
            _ if self.tile_visible("weather") && !self.config.weather.place.trim().is_empty() => {
                Some(intern("weather"))
            }
            _ => None,
        };
        if self.panel_home() {
            on.extend(self.tiles().into_iter().filter(|id| !matches!(*id, "weather" | "calendar")));
            on.sort_unstable();
            on.dedup();
        }
        if !self.away && matches!(self.control_page(), Some(crate::msg::ControlPage::Main | crate::msg::ControlPage::Batteries))
            && !on.contains(&"device_batteries")
        {
            on.push("device_batteries");
        }
        let mut open = open;
        if self.battery.is_none() {
            on.retain(|&id| id != "battery");
            open = open.filter(|&id| id != "battery");
        }
        if (&on, &open) != (&self.widgets.wanted.0, &self.widgets.wanted.1) {
            let was_sort = self.widgets.wanted.0.contains(&"file_sort") || self.widgets.wanted.1 == Some("file_sort");
            let now_sort = on.contains(&"file_sort") || open == Some("file_sort");
            if self.widgets.wanted.1 == Some("dev_tools") && open != Some("dev_tools") {
                tools::closed(self);
            }
            if !on.contains(&"device_batteries") && open != Some("device_batteries")
                && (self.widgets.wanted.0.contains(&"device_batteries") || self.widgets.wanted.1 == Some("device_batteries"))
            {
                self.widgets.machine.bt_batteries = None;
                self.widgets.machine.receiver_batteries = None;
            }
            self.widgets.wanted = (on.clone(), open);
            fx.push(Effect::Widgets(on, open));
            if !was_sort && now_sort && open != Some("file_sort") {
                self.sort_count(fx);
            }
        }
    }

    pub(crate) fn widgets_wake(&self, now: Ms) -> Option<Ms> {
        [time::wake(self, now), machine::wake(self, now)].into_iter().flatten().min()
    }

    pub(crate) fn widgets_tick(&mut self, now: Ms, fx: &mut Vec<Effect>) {
        time::tick(self, now, fx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_interned_once() {
        for (i, a) in ALL.iter().enumerate() {
            assert!(ALL[i + 1..].iter().all(|b| b.id != a.id), "trùng {}", a.id);
        }
        let name = String::from("coin-price");
        assert!(std::ptr::eq(intern(&name), intern("coin-price")));
        assert!(std::ptr::eq(intern("network"), find("network").unwrap().id));
    }

    #[test]
    fn opening_home_panel_activates_weather_source_only_when_city_is_set() {
        use crate::config::Config;
        use crate::data::Saved;
        use crate::msg::Msg;

        let mut app = App::new(Config::default(), Saved::default());
        let fx = app.on(10, Msg::Do(0, Action::Open(Place::Panel(Page::Home))));
        assert!(!fx.iter().any(|e| matches!(e, Effect::Widgets(_, Some("weather")))));
        app.on(20, Msg::Do(0, Action::Dismiss));

        app.config.weather.place = "Hà Nội".into();
        let fx = app.on(30, Msg::Do(0, Action::Open(Place::Panel(Page::Home))));
        assert!(fx.iter().any(|e| matches!(e, Effect::Widgets(_, Some("weather")))));
        let fx = app.on(40, Msg::Do(0, Action::Dismiss));
        assert!(fx.iter().any(|e| matches!(e, Effect::Widgets(_, None))));
    }
}
