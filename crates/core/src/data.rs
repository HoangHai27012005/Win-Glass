use std::sync::Arc;

use serde::{Deserialize, Serialize};

pub type Ms = u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassBlock {
    Unsupported,
    Transparency,
    Saver,
    Remote,
}
pub type Unix = i64;
pub type MonitorId = usize;
pub type WindowId = isize;

#[derive(Clone)]
pub struct Pic(pub Arc<Bitmap>);

pub struct Bitmap {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

impl Bitmap {
    pub fn shrunk(&self, side: u32) -> Pic {
        let long = self.w.max(self.h);
        if long <= side || self.px.len() < self.w as usize * self.h as usize * 4 {
            return Pic(Arc::new(Bitmap { w: self.w, h: self.h, px: self.px.clone() }));
        }
        let fit = |v: u32| ((u64::from(v) * u64::from(side) / u64::from(long)) as u32).max(1);
        let (w, h) = (fit(self.w), fit(self.h));
        let edge = |i: u32, from: u32, to: u32| (u64::from(i) * u64::from(from) / u64::from(to)) as usize;
        let mut px = Vec::with_capacity(w as usize * h as usize * 4);
        for y in 0..h {
            let (top, bottom) = (edge(y, self.h, h), edge(y + 1, self.h, h));
            for x in 0..w {
                let (left, right) = (edge(x, self.w, w), edge(x + 1, self.w, w));
                let mut sum = [0_u32; 4];
                for row in top..bottom {
                    let at = row * self.w as usize * 4;
                    for p in self.px[at + left * 4..at + right * 4].as_chunks::<4>().0 {
                        for c in 0..4 {
                            sum[c] += u32::from(p[c]);
                        }
                    }
                }
                let n = ((bottom - top) * (right - left)) as u32;
                px.extend(sum.map(|s| ((s + n / 2) / n) as u8));
            }
        }
        Pic(Arc::new(Bitmap { w, h, px }))
    }
}

impl PartialEq for Pic {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}
impl std::fmt::Debug for Pic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pic({}x{})", self.0.w, self.0.h)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    pub unix: Unix,
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub weekday: u8,
    pub hour: u8,
    pub minute: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MonitorInfo {
    pub rect: Rect,
    pub scale: f32,
    pub hz: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub icon: Option<Pic>,
    pub windows: Vec<AppWindow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppWindow {
    pub id: WindowId,
    pub title: String,
    pub monitor: MonitorId,
    pub minimized: bool,
    pub active: bool,
    pub attention: bool,
    pub used: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Net {
    Wifi(u8),
    Ethernet,
    Airplane,
    #[default]
    Offline,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Volume {
    pub level: u8,
    pub muted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Privacy {
    pub mic: Vec<String>,
    pub camera: Vec<String>,
}

pub type TrayId = u64;

#[derive(Clone, Debug, PartialEq)]
pub struct TrayIcon {
    pub id: TrayId,
    pub key: String,
    pub app: String,
    pub tip: String,
    pub icon: Option<Pic>,
    pub can_kill: bool,
}

impl TrayIcon {
    pub fn is_vietnamese_ime(&self) -> bool {
        is_vietnamese_ime(&self.key) || is_vietnamese_ime(&self.app.to_lowercase())
    }
}

pub fn is_vietnamese_ime(name: &str) -> bool {
    ["unikey", "evkey", "openkey", "gotiengviet", "vietkey", "labankey", "winvnkey"].iter().any(|n| name.starts_with(n))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayClick {
    Left,
    Right,
    Middle,
    Double,
    KeySelect,
    KeyMenu,
    HoverIn,
    HoverOut,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover: Option<Pic>,
    pub backdrop: Option<Pic>,
    pub playing: bool,
    pub position: Ms,
    pub at: Ms,
    pub length: Ms,
    pub can_prev: bool,
    pub can_next: bool,
    pub can_seek: bool,
    pub video: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKey {
    Prev,
    Toggle,
    Next,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tool {
    Claude,
    Codex,
    Antigravity,
    Cursor,
    OpenCode,
    Other,
}

impl Tool {
    pub const PROVIDERS: [Self; 5] = [
        Self::Antigravity,
        Self::Cursor,
        Self::Claude,
        Self::Codex,
        Self::OpenCode,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Tool::Claude => "claude",
            Tool::Codex => "codex",
            Tool::Antigravity => "antigravity",
            Tool::Cursor => "cursor",
            Tool::OpenCode => "opencode",
            Tool::Other => "other",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentState {
    WaitingCommand,
    WaitingInput,
    Running,
    Done,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    pub id: String,
    pub title: String,
    pub project: String,
    pub tool: Tool,
    pub name: String,
    pub state: AgentState,
    pub since: Unix,
    pub child: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuotaKind {
    FiveHours,
    Week,
    ClaudeGptFiveHours,
    ClaudeGptWeek,
    Other(String),
}

impl QuotaKind {
    pub(crate) fn claude_gpt(self) -> Self {
        match self {
            Self::FiveHours => Self::ClaudeGptFiveHours,
            Self::Week => Self::ClaudeGptWeek,
            kind => kind,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuotaWindow {
    pub kind: QuotaKind,
    pub used: u8,
    pub resets_at: Option<Unix>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuotaState {
    Ok,
    NotSignedIn,
    Unreadable,
    Stale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuotaSource {
    Tool,
    T3Code,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quota {
    pub tool: Tool,
    pub account: String,
    pub plan: Option<String>,
    pub windows: Vec<QuotaWindow>,
    pub source: QuotaSource,
    pub state: QuotaState,
    pub read_at: Unix,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ram {
    pub total: u64,
    pub used: u64,
    pub cached: u64,
    pub free: u64,
}

impl Ram {
    pub fn percent(&self) -> u8 {
        (self.used * 100).checked_div(self.total).unwrap_or(0) as u8
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sample {
    pub cpu: u8,
    pub gpu: Option<u8>,
    pub ram: Ram,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Amount {
    Percent(f32),
    Bytes(u64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct TopApp {
    pub name: String,
    pub icon: Option<crate::widget::Glyph>,
    pub amount: Amount,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gpu {
    pub name: String,
    pub monitors: Vec<MonitorId>,
    pub percent: Option<u8>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub temp: Option<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Detail {
    Cpu { cores: Vec<u8>, mhz: u32, temp: Option<u8>, top: Vec<TopApp> },
    Gpu { gpus: Vec<Gpu>, top: Vec<TopApp> },
    Ram { top: Vec<TopApp> },
    Clean { sizes: [Option<u64>; 8] },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Zone {
    AppMemory = 1,
    FileCache,
    PendingWrites,
    Modified,
    Standby,
    LowStandby,
    Registry,
    Combine,
}

impl Zone {
    pub const ALL: [Zone; 8] = [
        Zone::AppMemory,
        Zone::FileCache,
        Zone::PendingWrites,
        Zone::Modified,
        Zone::Standby,
        Zone::LowStandby,
        Zone::Registry,
        Zone::Combine,
    ];
    pub fn needs_admin(self) -> bool {
        self != Zone::AppMemory
    }
    pub fn may_stutter(self) -> bool {
        matches!(self, Zone::Modified | Zone::Standby)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cleaned {
    pub at: Unix,
    pub freed: i64,
    pub freed_after: Option<i64>,
}

pub const PHONE_LINK_DEDUP_SECS: Unix = 10 * 60;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Toast {
    pub scenario: String,
    pub launch: Option<Activation>,
    pub buttons: Vec<ToastButton>,
    pub inputs: Vec<ToastInput>,
}

impl Toast {
    pub fn persistent(&self) -> bool {
        matches!(self.scenario.as_str(), "incomingCall" | "reminder" | "alarm")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Activation {
    Protocol(String),
    Callback { clsid: u128, args: String, background: bool },
    Dismiss,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToastButton {
    pub label: String,
    pub input: Option<String>,
    pub style: String,
    pub target: Activation,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToastInput {
    pub id: String,
    pub hint: String,
    pub choices: Vec<(String, String)>,
    pub initial: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub toast: std::sync::Arc<Toast>,
    pub id: u32,
    pub app_id: String,
    pub app: String,
    pub icon: Option<Pic>,
    pub title: String,
    pub body: String,
    pub at: Unix,
}

pub fn is_phone_link(app_id: &str, app: &str) -> bool {
    let id = app_id.to_lowercase();
    let name = app.trim().to_lowercase();
    id.contains("microsoft.yourphone")
        || id.contains("phonelink")
        || name == "phone link"
        || name == "your phone"
        || name == "liên kết điện thoại"
}

pub fn normalize_notice_text(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Notice {
    pub fn is_phone_link(&self) -> bool {
        is_phone_link(&self.app_id, &self.app)
    }

    pub fn phone_link_duplicate(&self, other: &Notice) -> bool {
        if !self.is_phone_link() && !other.is_phone_link() {
            return false;
        }
        if self.at.abs_diff(other.at) > PHONE_LINK_DEDUP_SECS as u64 {
            return false;
        }
        let t1 = normalize_notice_text(&self.title);
        let b1 = normalize_notice_text(&self.body);
        if t1.is_empty() && b1.is_empty() {
            return false;
        }
        t1 == normalize_notice_text(&other.title) && b1 == normalize_notice_text(&other.body)
    }
}

pub fn dedup_phone_link_notices(list: Vec<Notice>) -> Vec<Notice> {
    let mut kept: Vec<Notice> = Vec::with_capacity(list.len());
    for notice in list {
        if let Some(existing) = kept.iter_mut().find(|k| k.phone_link_duplicate(&notice)) {
            if existing.is_phone_link() && !notice.is_phone_link() {
                *existing = notice;
            }
        } else {
            kept.push(notice);
        }
    }
    kept
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub exe: String,
    pub since: Option<Unix>,
    #[serde(default)]
    pub loose: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repo {
    pub path: String,
    pub name: String,
    pub branch: String,
    pub dirty: u32,
    pub ahead: u32,
    pub used: Unix,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Folder,
    Code,
    Document,
    Image,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileHit {
    pub path: String,
    pub name: String,
    pub folder: String,
    pub kind: FileKind,
    pub used: Option<Unix>,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Secret(pub String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(…)")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Radios {
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WifiIssue {
    Location,
    Service,
    NoAdapter,
    Unavailable,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wifi {
    pub issue: Option<WifiIssue>,
    pub adapter: Option<u128>,
    pub name: Option<String>,
    pub connected: bool,
    pub locked: Option<bool>,
    pub ip: Option<String>,
    pub down: u64,
    pub up: u64,
    pub others: Vec<WifiNet>,
    pub about: Option<Box<WifiAbout>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WifiAbout {
    pub security: &'static str,
    pub standard: &'static str,
    pub mhz: Option<u32>,
    pub rx: u32,
    pub tx: u32,
    pub quality: u8,
    pub dbm: Option<i32>,
    pub bssid: String,
    pub mac: String,
    pub prefix: Option<u8>,
    pub ipv6: Option<String>,
    pub gateway: Option<String>,
    pub dns: Vec<String>,
    pub saved: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WifiNet {
    pub name: String,
    pub bars: u8,
    pub locked: bool,
    pub known: bool,
    pub account: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeviceKind {
    Speaker,
    Headphones,
    Laptop,
    Monitor,
    Mouse,
    Keyboard,
    Phone,
    Gamepad,
    #[default]
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BtDevice {
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    pub connected: bool,
    pub battery: Option<u8>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sound {
    pub outputs: Vec<Output>,
    pub apps: Vec<AppSound>,
    pub mic: Option<Mic>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppSound {
    pub id: u64,
    pub name: String,
    pub icon: Option<Pic>,
    pub level: u8,
    pub muted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mic {
    pub name: String,
    pub level: u8,
    pub muted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Internal,
    Clone,
    Extend,
    External,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Displays {
    pub list: Vec<Display>,
    pub layout: Option<Layout>,
    pub laptop: bool,
    pub dark: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub monitor: MonitorId,
    pub w: u32,
    pub h: u32,
    pub hz: u32,
    pub rates: Vec<u32>,
    pub brightness: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerMode {
    Saver,
    Balanced,
    Performance,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Power {
    pub mode: Option<PowerMode>,
    pub left: Option<u32>,
    pub quiet: Option<bool>,
    pub night: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PowerPlan {
    pub id: String,
    pub name: String,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimerKind {
    Timer,
    Focus,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timer {
    pub kind: TimerKind,
    pub ends_at: Unix,
    pub total: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Todo {
    pub id: u32,
    pub text: String,
    pub done: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    pub repo: Repo,
    pub changes: Vec<Change>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub path: String,
    pub added: u32,
    pub removed: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ci {
    None,
    Running,
    Passed,
    Failed(u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pull {
    pub url: String,
    pub repo: String,
    pub number: u32,
    pub title: String,
    pub branch: String,
    pub updated: Unix,
    pub ci: Ci,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitHubState {
    Ok,
    LoggedOut,
    Unreadable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitHub {
    pub state: GitHubState,
    pub read_at: Unix,
    pub reviews: Vec<Pull>,
    pub mine: Vec<Pull>,
    pub days: Vec<u32>,
    pub last_day: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalCommits {
    pub days: Vec<u32>,
    pub last_day: Option<i64>,
    pub top: std::collections::BTreeMap<i64, Vec<(String, u32)>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    pub port: u16,
    pub pid: u32,
    pub logo: Option<&'static str>,
    pub icon: Option<Pic>,
    pub name: String,
    pub place: String,
    pub web: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Container {
    pub id: String,
    pub name: String,
    pub image: String,
    pub since: Option<Unix>,
    pub ports: Vec<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    pub name: String,
    pub url: String,
    pub host: String,
    pub history: Vec<Option<u32>>,
    pub down: Option<Unix>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ClipKind {
    Text,
    Command,
    Code,
    Json,
    Link,
    Color(crate::color::Color),
    Image(u32, u32),
    Files(u32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub id: u32,
    pub kind: ClipKind,
    pub line: String,
    pub thumb: Option<Pic>,
    pub at: Unix,
    pub pinned: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ClipBody {
    Text { text: String, cut: bool },
    Image(Pic),
    Files(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WallTab {
    #[default]
    Art,
    Nature,
    Minimal,
    Mine,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WallAsk {
    pub tab: WallTab,
    pub big: bool,
}

impl From<WallTab> for WallAsk {
    fn from(tab: WallTab) -> Self {
        Self { tab, big: false }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Wall {
    pub id: String,
    pub title: String,
    pub by: String,
    pub thumb: Option<Pic>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallsState {
    Loading,
    Ok,
    Offline,
    Empty,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Walls {
    pub ask: WallAsk,
    pub state: WallsState,
    pub list: Vec<Wall>,
    pub current: Vec<Option<String>>,
    pub busy: Option<String>,
    pub undo: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tokens {
    pub used: u64,
    pub cached: u64,
    pub from: Unix,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hooked {
    pub tool: Tool,
    pub on: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShelfItem {
    pub path: String,
    pub name: String,
    pub folder: String,
    pub size: Option<u64>,
    pub exists: bool,
    pub icon: Option<Pic>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Headset {
    pub name: String,
    pub kind: DeviceKind,
    pub battery: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveDownload {
    pub name: String,
    pub bytes: u64,
    pub speed: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadDone {
    pub name: String,
    pub path: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeDay {
    pub day: i64,
    pub apps: Vec<(String, u32)>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    #[serde(skip)]
    pub recovered: bool,
    #[serde(
        default,
        deserialize_with = "crate::focus::read",
        skip_serializing_if = "Option::is_none"
    )]
    pub focus: Option<Box<crate::focus::Focus>>,
    pub timer: Option<Timer>,
    pub todos: Vec<Todo>,
    pub quotas: Vec<Quota>,
    pub quota_tool: Option<Tool>,
    pub active_quota_account: std::collections::BTreeMap<String, String>,
    pub cleaned: Option<Cleaned>,
    pub uses: Vec<Use>,
    pub code: Vec<CodeDay>,
    pub layouts: Vec<crate::layout::Layout>,
    pub widgets: crate::widget::Kept,
    pub notices_read: Unix,
    pub taskmgr_pos: Option<(i32, i32)>,
}

impl Saved {
    pub fn recover(&mut self, mut old: Self) {
        if self.recovered { return; }
        if self.focus.is_none() { self.focus=old.focus.take(); }
        macro_rules! merge_ids {
            ($new:expr, $old:expr) => {{
                let mut ids: std::collections::HashSet<_> = $new.iter().chain(&$old).map(|x| x.id).collect();
                let mut next = 0u32;
                for item in &mut $old {
                    if $new.iter().any(|x| x.id == item.id) {
                        loop {
                            next = next.wrapping_add(1);
                            if ids.insert(next) { break; }
                        }
                        item.id = next;
                    }
                }
                $old.append(&mut $new);
                $new = $old;
            }};
        }
        merge_ids!(self.todos, old.todos);
        merge_ids!(self.layouts, old.layouts);
        merge_ids!(self.widgets.time.events, old.widgets.time.events);
        merge_ids!(self.widgets.time.plans, old.widgets.time.plans);
        merge_ids!(self.widgets.time.countdowns, old.widgets.time.countdowns);
        for u in old.uses {
            if let Some(v) = self.uses.iter_mut().find(|v| v.id == u.id) {
                v.count = v.count.saturating_add(u.count);
                v.last = v.last.max(u.last);
            } else {
                self.uses.push(u);
            }
        }
        for q in old.quotas {
            if let Some(v) = self.quotas.iter_mut().find(|v| v.tool == q.tool && v.account == q.account) {
                if v.read_at < q.read_at { *v = q; }
            } else {
                self.quotas.push(q);
            }
        }
        if self.quota_tool.is_none() {
            self.quota_tool = old.quota_tool;
        }
        for (k, v) in old.active_quota_account {
            self.active_quota_account.entry(k).or_insert(v);
        }
        fn merge_apps(apps: &mut Vec<(String, u32)>, old: Vec<(String, u32)>) {
            for (name, seconds) in old {
                if let Some((_, s)) = apps.iter_mut().find(|(n, _)| *n == name) {
                    *s = s.saturating_add(seconds);
                } else {
                    apps.push((name, seconds));
                }
            }
            apps.sort_by_key(|a| std::cmp::Reverse(a.1));
        }
        for day in old.code {
            if let Some(d) = self.code.iter_mut().find(|d| d.day == day.day) {
                merge_apps(&mut d.apps, day.apps);
            } else {
                self.code.push(day);
            }
        }
        self.code.sort_by_key(|d| d.day);
        let usage = &mut self.widgets.machine.usage;
        for day in old.widgets.machine.usage {
            if let Some(d) = usage.iter_mut().find(|d| d.day == day.day) {
                merge_apps(&mut d.apps, day.apps);
                for (s, extra) in d.hours.iter_mut().zip(day.hours) { *s = s.saturating_add(extra); }
            } else {
                usage.push(day);
            }
        }
        usage.sort_by_key(|d| d.day);
        self.widgets.tools.notes.extend(old.widgets.tools.notes);
        for color in old.widgets.tools.colors {
            if !self.widgets.tools.colors.contains(&color) { self.widgets.tools.colors.push(color); }
        }
        self.widgets.tools.colors.truncate(8);
        let time = &mut self.widgets.time;
        let default = crate::widget::time::Kept::default();
        if time.stopwatch == default.stopwatch { time.stopwatch = old.widgets.time.stopwatch; }
        if time.break_every == default.break_every { time.break_every = old.widgets.time.break_every; }
        self.timer = self.timer.take().or(old.timer);
        self.taskmgr_pos = self.taskmgr_pos.or(old.taskmgr_pos);
        self.cleaned = self.cleaned.take().into_iter().chain(old.cleaned).max_by_key(|c| c.at);
        self.notices_read = self.notices_read.max(old.notices_read);
        self.recovered = true;
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Use {
    pub id: String,
    pub count: u32,
    pub last: Unix,
}

pub type Contexts = std::collections::HashMap<String, (u64, Option<u64>)>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Worktree {
    pub path: String,
    pub branch: String,
    pub head: String,
    pub dirty: Option<usize>,
    pub delta: Option<(u32, u32)>,
    pub merged: bool,
    pub changed: Unix,
    pub bytes: Option<u64>,
    pub block: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TreeJob {
    #[default]
    Read,
    Create(String),
    Remove(Vec<Worktree>),
}

#[derive(Default)]
pub struct Trees {
    pub root: Option<String>,
    pub rows: Vec<Worktree>,
    pub confirm: Vec<Worktree>,
    pub counts: std::collections::HashMap<String, usize>,
    pub projects: Vec<String>,
    pub busy: bool,
    pub error: bool,
    pub seq: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinks_by_averaging_and_keeps_the_shape() {
        let row: Vec<u8> = [0, 0, 255, 255].iter().flat_map(|&v| [v, v, v, 255]).collect();
        let b = Bitmap { w: 4, h: 2, px: row.repeat(2) };
        let parts = |p: Pic| (p.0.w, p.0.h, p.0.px.clone());
        assert_eq!(parts(b.shrunk(2)), (2, 1, vec![0, 0, 0, 255, 255, 255, 255, 255]));
        assert_eq!(b.shrunk(1).0.px, [128, 128, 128, 255]);
        assert_eq!(parts(b.shrunk(8)), (4, 2, b.px.clone()));
        let odd = Bitmap { w: 1000, h: 3, px: vec![9; 12_000] };
        assert_eq!((odd.shrunk(128).0.w, odd.shrunk(128).0.h), (128, 1));
        assert!(odd.shrunk(128).0.px.iter().all(|&v| v == 9));
    }
}
