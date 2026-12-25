//! Kiểu dữ liệu dùng chung giữa nguồn, logic và giao diện.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

/// Mốc tăng dần tính bằng mili giây (`GetTickCount64`). Chỉ dùng để tính khoảng thời gian.
pub type Ms = u64;
/// Giây Unix.
pub type Unix = i64;
/// Vị trí màn hình trong danh sách hiện tại. 0 là màn chính.
pub type MonitorId = usize;
/// `HWND` ở dạng số.
pub type WindowId = isize;

/// Ảnh BGRA nhân sẵn alpha. Hai `Pic` bằng nhau khi cùng trỏ tới một ảnh, nên so sánh không tốn gì.
#[derive(Clone)]
pub struct Pic(pub Arc<Bitmap>);

pub struct Bitmap {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

impl Bitmap {
    /// Thu nhỏ cho cạnh dài nhất không quá `side`, lấy trung bình các pixel. Nhỏ sẵn thì chỉ chép lại.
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

/// Giờ địa phương.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    pub unix: Unix,
    pub year: i32,
    pub month: u8,
    pub day: u8,
    /// 0 là thứ hai, 6 là chủ nhật.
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
    /// Pixel thật.
    pub rect: Rect,
    /// 1.0 là 100%.
    pub scale: f32,
    pub hz: u32,
}

// ---- Ứng dụng ----

#[derive(Clone, Debug, PartialEq)]
pub struct AppEntry {
    /// AppUserModelID. App không có thì dùng đường dẫn exe viết thường.
    pub id: String,
    pub name: String,
    pub icon: Option<Pic>,
    /// Cửa sổ dùng gần nhất đứng trước. App đã ghim mà chưa mở thì trống.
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
    /// Lần dùng gần nhất, số lớn là mới. Chỉ để so các cửa sổ với nhau.
    pub used: u64,
}

// ---- Trạng thái ở góc phải ----

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Net {
    /// Số vạch sóng, 1 tới 4.
    Wifi(u8),
    Ethernet,
    Airplane,
    #[default]
    Offline,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Volume {
    /// 0 tới 100.
    pub level: u8,
    pub muted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

/// Tên các app đang dùng micro và camera.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Privacy {
    pub mic: Vec<String>,
    pub camera: Vec<String>,
}

// ---- Khay hệ thống ----

pub type TrayId = u64;

#[derive(Clone, Debug, PartialEq)]
pub struct TrayIcon {
    /// Chỉ có nghĩa trong lần chạy này.
    pub id: TrayId,
    /// Giữ nguyên qua các lần chạy, để nhớ ghim và thứ tự: `tên-exe:uid` hoặc GUID.
    pub key: String,
    pub tip: String,
    pub icon: Option<Pic>,
}

impl TrayIcon {
    /// Bộ gõ tiếng Việt đang bật (`true`) hay tắt, đọc từ lời nhắc của icon: UniKey ghi "Click to turn off Vietnamese
    /// mode" khi đang gõ tiếng Việt. `None` là icon khác, hoặc bộ gõ không nói rõ.
    pub fn vietnamese(&self) -> Option<bool> {
        let tip = crate::search::bare(&self.tip);
        let says = |words: [&str; 2]| words.iter().any(|w| tip.contains(w));
        if !tip.contains("viet") {
            None
        } else if says(["turn off", "de tat"]) {
            Some(true)
        } else if says(["turn on", "de bat"]) {
            Some(false)
        } else {
            None
        }
    }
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

// ---- Nhạc ----

#[derive(Clone, Debug, PartialEq)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub cover: Option<Pic>,
    pub playing: bool,
    /// Vị trí tại thời điểm `at`. Đang phát thì vị trí hiện tại là `position + (now - at)`.
    pub position: Ms,
    pub at: Ms,
    /// 0 là không biết.
    pub length: Ms,
    pub can_prev: bool,
    pub can_next: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKey {
    Prev,
    Toggle,
    Next,
}

// ---- Agent và hạn mức ----

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tool {
    Claude,
    Codex,
    Antigravity,
    OpenCode,
    Other,
}

impl Tool {
    /// Tên trong file cấu hình.
    pub fn key(self) -> &'static str {
        match self {
            Tool::Claude => "claude",
            Tool::Codex => "codex",
            Tool::Antigravity => "antigravity",
            Tool::OpenCode => "opencode",
            Tool::Other => "khac",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentState {
    /// Chờ duyệt một lệnh.
    WaitingCommand,
    /// Chờ trả lời câu hỏi.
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
    /// Tên hiện ra, lấy theo model, ví dụ "Astra".
    pub name: String,
    pub state: AgentState,
    /// Lúc vào trạng thái hiện tại.
    pub since: Unix,
    /// Do agent khác tạo ra.
    pub child: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuotaKind {
    FiveHours,
    Week,
    /// Antigravity tính Claude và GPT vào một hạn mức riêng, tách khỏi Gemini.
    ClaudeGptFiveHours,
    ClaudeGptWeek,
    Other(String),
}

impl QuotaKind {
    /// Cùng khoảng này nhưng thuộc nhóm Claude và GPT của Antigravity.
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
    /// Phần trăm đã dùng.
    pub used: u8,
    pub resets_at: Option<Unix>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuotaState {
    Ok,
    NotSignedIn,
    /// Công cụ trả lời không như mong đợi. Giữ số của lần trước.
    Unreadable,
    /// Số cũ, chưa hỏi lại được, ví dụ T3 Code đang tắt. Hiện mờ.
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
    /// Phân biệt các tài khoản của cùng một công cụ. Trống khi chỉ có một.
    pub account: String,
    pub plan: Option<String>,
    pub windows: Vec<QuotaWindow>,
    pub source: QuotaSource,
    pub state: QuotaState,
    pub read_at: Unix,
}

// ---- Máy tính ----

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ram {
    /// Byte.
    pub total: u64,
    pub used: u64,
    /// Danh sách chờ: Windows lấy lại được bất cứ lúc nào.
    pub cached: u64,
    pub free: u64,
}

impl Ram {
    pub fn percent(&self) -> u8 {
        (self.used * 100).checked_div(self.total).unwrap_or(0) as u8
    }
}

/// Một lần đọc, 2 giây một lần.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sample {
    pub cpu: u8,
    /// GPU bận nhất. `None` là máy không báo.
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
    /// `None` là đang ngủ.
    pub percent: Option<u8>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub temp: Option<u8>,
}

/// Phần chi tiết, chỉ đọc khi thẻ Máy tính đang mở.
#[derive(Clone, Debug, PartialEq)]
pub enum Detail {
    Cpu { cores: Vec<u8>, mhz: u32, temp: Option<u8>, top: Vec<TopApp> },
    Gpu { gpus: Vec<Gpu>, top: Vec<TopApp> },
    Ram { top: Vec<TopApp> },
    /// Dung lượng từng vùng đo được, theo thứ tự của [`Zone::ALL`].
    Clean { sizes: [Option<u64>; 8] },
}

/// Tám vùng dọn RAM, theo đúng thứ tự dọn.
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
    /// Chỉ vùng đầu tiên không cần quyền quản trị.
    pub fn needs_admin(self) -> bool {
        self != Zone::AppMemory
    }
    /// Hai vùng có thể làm máy khựng.
    pub fn may_stutter(self) -> bool {
        matches!(self, Zone::Modified | Zone::Standby)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cleaned {
    pub at: Unix,
    /// Byte lấy lại ngay lúc đó. Có thể âm.
    pub freed: i64,
    /// Byte còn lấy lại được sau 60 giây.
    pub freed_after: Option<i64>,
}

// ---- Thông báo ----

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub id: u32,
    pub app_id: String,
    pub app: String,
    pub icon: Option<Pic>,
    pub title: String,
    pub body: String,
    pub at: Unix,
}

// ---- Start ----

/// Một app cài trên máy. Icon nằm riêng ở `Start::icons`, vì có hàng trăm app mà chỉ vài cái đang hiện.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installed {
    /// Cùng cách đặt với [`AppEntry::id`].
    pub id: String,
    pub name: String,
    /// Tên file exe không có đuôi, để tìm được cả `code` lẫn `wt`. Trống khi không biết.
    pub exe: String,
    /// Lúc cài. `None` là đã có sẵn khi Pilune chạy lần đầu.
    pub since: Option<Unix>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repo {
    /// Đường dẫn đầy đủ của thư mục gốc.
    pub path: String,
    pub name: String,
    pub branch: String,
    /// Số file chưa commit.
    pub dirty: u32,
    /// Số commit chưa đẩy.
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
    /// Tên thư mục chứa nó, hoặc tên dự án.
    pub folder: String,
    pub kind: FileKind,
    pub used: Option<Unix>,
}

// ---- Control Center ----

/// `None` là máy không có loại sóng này.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Radios {
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wifi {
    /// Mạng đang nối. Windows không cho đọc tên khi quyền vị trí bị tắt, lúc đó là `None`.
    pub name: Option<String>,
    /// `false` khi Wi-Fi đang bật mà chưa nối mạng nào. Lúc đó chỉ có `others`.
    pub connected: bool,
    /// `None` khi Windows không cho biết.
    pub locked: Option<bool>,
    pub ip: Option<String>,
    /// Byte mỗi giây, chỉ đọc khi trang Wi-Fi mở.
    pub down: u64,
    pub up: u64,
    /// Mạng khác quanh đây, sóng mạnh đứng trước.
    pub others: Vec<WifiNet>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WifiNet {
    pub name: String,
    /// 1 tới 4.
    pub bars: u8,
    pub locked: bool,
    /// Windows đã lưu mật khẩu.
    pub known: bool,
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
    /// Phần trăm. `None` là thiết bị không báo.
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

/// Mọi phiên phát của cùng một app gộp làm một.
#[derive(Clone, Debug, PartialEq)]
pub struct AppSound {
    /// Chỉ có nghĩa trong lần chạy này.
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
    /// `None` khi chỉ có một màn hình.
    pub layout: Option<Layout>,
    /// Máy có màn hình liền, nên có lựa chọn [`Layout::Internal`].
    pub laptop: bool,
    /// Nền tối cho ứng dụng.
    pub dark: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub monitor: MonitorId,
    pub w: u32,
    pub h: u32,
    pub hz: u32,
    /// Các tần số quét chọn được ở độ phân giải này, từ thấp tới cao.
    pub rates: Vec<u32>,
    /// 0 tới 100. `None` là màn hình không nhận lệnh.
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
    /// Số phút pin còn dùng được, theo Windows ước tính.
    pub left: Option<u32>,
    /// `None` là không điều khiển được: nút mở trang cài đặt của Windows.
    pub quiet: Option<bool>,
    pub night: Option<bool>,
}

// ---- Việc của người dùng, lưu trong state.json ----

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimerKind {
    Timer,
    Focus,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timer {
    pub kind: TimerKind,
    pub ends_at: Unix,
    /// Giây.
    pub total: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Todo {
    pub id: u32,
    pub text: String,
    pub done: bool,
}

// ---- Đợt 3: việc coding và hình nền ----

/// Dự án đang làm: repo có file đổi gần nhất.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    pub repo: Repo,
    /// File chưa commit, file đổi gần nhất đứng trước, tối đa 6. Trống khi thẻ Git chưa mở lần nào.
    pub changes: Vec<Change>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// Đường dẫn tính từ thư mục gốc, dấu `/`.
    pub path: String,
    pub added: u32,
    pub removed: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ci {
    /// Repo không có kiểm tra tự động.
    None,
    Running,
    Passed,
    /// Số kiểm tra bị lỗi.
    Failed(u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pull {
    pub url: String,
    /// Tên repo, không kèm chủ.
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
    /// `gh` chưa đăng nhập.
    LoggedOut,
    /// Không đọc được, đang giữ số cũ.
    Unreadable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitHub {
    pub state: GitHubState,
    pub read_at: Unix,
    /// PR đang chờ người dùng xem.
    pub reviews: Vec<Pull>,
    /// PR đang mở của người dùng, mới nhất trước.
    pub mine: Vec<Pull>,
    /// Số đóng góp từng ngày, cũ nhất trước, phần tử cuối là hôm nay. Ít nhất 26 tuần.
    pub days: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    pub port: u16,
    pub pid: u32,
    /// Khoá logo trong bộ icon, ví dụ `i-vite`. `None` thì hiện icon của app.
    pub logo: Option<&'static str>,
    pub icon: Option<Pic>,
    /// Ví dụ "Vite".
    pub name: String,
    /// Tên dự án, hoặc "Docker".
    pub place: String,
    /// Trả lời HTTP nên mở được bằng trình duyệt.
    pub web: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Container {
    pub id: String,
    pub name: String,
    pub image: String,
    /// Lúc bắt đầu chạy, `None` là đã dừng.
    pub since: Option<Unix>,
    pub ports: Vec<u16>,
}

/// Một địa chỉ đang theo dõi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    pub name: String,
    pub url: String,
    /// Tên miền, để hiện.
    pub host: String,
    /// 16 lần hỏi gần nhất, mới nhất ở cuối: số mili giây, `None` là không trả lời.
    pub history: Vec<Option<u32>>,
    /// Lần đầu không trả lời, chỉ có khi đã hỏng từ hai lần liền.
    pub down: Option<Unix>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ClipKind {
    Text,
    /// Một dòng lệnh, ví dụ `npm run dev`.
    Command,
    Link,
    Color(crate::color::Color),
    /// Rộng, cao.
    Image(u32, u32),
    Files(u32),
}

/// Một mục trong kho tạm. Nội dung đầy đủ nằm ở `platform`, đây chỉ là phần để hiện.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub id: u32,
    pub kind: ClipKind,
    /// Một dòng, tối đa 200 ký tự.
    pub line: String,
    pub thumb: Option<Pic>,
    pub at: Unix,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WallTab {
    #[default]
    Art,
    Nature,
    Minimal,
    Mine,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Wall {
    pub id: String,
    /// Tên tranh, hoặc tên file.
    pub title: String,
    /// "Claude Monet, 1882", hoặc kích thước ảnh.
    pub by: String,
    pub thumb: Option<Pic>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallsState {
    Loading,
    Ok,
    /// Không có mạng và chưa có ảnh nào lưu sẵn.
    Offline,
    /// Thư mục "Của tôi" không có ảnh nào.
    Empty,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Walls {
    pub tab: WallTab,
    pub state: WallsState,
    /// Sáu ảnh.
    pub list: Vec<Wall>,
    /// Ảnh đang dùng ở từng màn hình, theo `Wall::id`.
    pub current: Vec<Option<String>>,
    /// Ảnh đang tải để đặt.
    pub busy: Option<String>,
    /// Có ảnh cũ để trả lại.
    pub undo: bool,
}

/// Token Claude hôm nay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tokens {
    /// Gửi vào và nhận về, gồm cả phần ghi vào bộ đệm.
    pub used: u64,
    pub cached: u64,
    /// Đầu ngày của nơi đếm. T3 Code tính ngày theo UTC.
    pub from: Unix,
}

/// Một công cụ có thể gắn để báo trạng thái agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hooked {
    pub tool: Tool,
    pub on: bool,
}

// ---- Việc 6: kệ file và tai nghe ----

/// Một file hoặc thư mục đang cất trên Kệ file.
#[derive(Clone, Debug, PartialEq)]
pub struct ShelfItem {
    pub path: String,
    pub name: String,
    /// Tên thư mục chứa file, để hiện.
    pub folder: String,
    /// Dung lượng theo byte. `None` là thư mục hoặc không đọc được.
    pub size: Option<u64>,
    pub exists: bool,
    pub icon: Option<Pic>,
}

/// Tai nghe hoặc loa Bluetooth vừa kết nối.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Headset {
    pub name: String,
    pub kind: DeviceKind,
    /// Phần trăm pin. `None` là thiết bị không báo.
    pub battery: Option<u8>,
}

/// Thời gian code trong một ngày. Chỉ có tên app và số giây.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeDay {
    /// Số ngày từ 1/1/1970 theo giờ địa phương.
    pub day: i64,
    /// Nhiều nhất đứng trước.
    pub apps: Vec<(String, u32)>,
}

/// Nội dung `%LOCALAPPDATA%\Pilune\state.json`. Không lưu thông báo, tiêu đề cửa sổ hay tiêu đề thread.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub timer: Option<Timer>,
    pub todos: Vec<Todo>,
    pub quotas: Vec<Quota>,
    pub cleaned: Option<Cleaned>,
    /// App và dự án hay mở, để xếp kết quả tìm. Không lưu từ khoá đã gõ.
    pub uses: Vec<Use>,
    /// Tám ngày gần nhất, cũ nhất trước.
    pub code: Vec<CodeDay>,
    pub layouts: Vec<crate::layout::Layout>,
    pub widgets: crate::widget::Kept,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Use {
    /// Mã băm của `Installed::id` hoặc `Repo::path`: file này không được chứa đường dẫn của người dùng.
    pub id: String,
    pub count: u32,
    pub last: Unix,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinks_by_averaging_and_keeps_the_shape() {
        // Bốn cột: hai cột đen, hai cột trắng.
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
