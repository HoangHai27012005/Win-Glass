//! Lõi sắp xếp file thuần của Pilune, không chạm ổ đĩa.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, Value};

use crate::app::{App, Pill};
use crate::data::Ms;
use crate::msg::Effect;
use crate::pill::{ERROR_MS, FEEDBACK_MS};
use crate::search::bare;

/// Số lần xếp giữ tối đa trong lịch sử.
pub const MAX_HISTORY: usize = 50;
/// Số ngày tối đa giữ sổ lịch sử.
pub const MAX_HISTORY_DAYS: i64 = 90;

const DAY_SECS: i64 = 86_400;

const HEADER_COMMENT: &str = "\
# Luật sắp xếp file của Pilune. Có thể sửa bằng tay.
# Luật nằm trên thắng luật nằm dưới. File không khớp luật nào thì ở yên.
#
# Trong mỗi [[thu_muc.luat]]:
#   ten       = \"Tên luật\"
#   bat       = true                # false để tắt tạm
#   bat_ky    = false               # true = khớp một điều kiện là đủ; false = khớp tất cả
#   loai      = [\"tai_lieu\"]        # tai_lieu, anh, video, nhac, nen, bo_cai, ma_nguon
#   ten_chua  = [\"hóa đơn\"]         # tên có chứa một trong các từ (bỏ dấu, không phân biệt hoa thường)
#   ten_dau   = [\"IMG_\"]            # tên bắt đầu bằng
#   ten_cuoi  = [\".pdf\"]            # tên kết thúc bằng
#   ten_la    = [\"README.md\"]       # tên khớp đúng nguyên văn
#   cu_hon    = 30                  # cũ hơn N ngày (tính từ lúc tới thư mục hoặc sửa cuối, lấy cái muộn hơn)
#   moi_hon   = 7                   # mới hơn N ngày
#   lon_hon   = 10485760            # lớn hơn N byte (hoặc chuỗi như \"10 MB\", \"500 KB\")
#   nho_hon   = 1048576             # nhỏ hơn N byte
#   tu_trang  = [\"github.com\"]      # tên miền tải file (Zone.Identifier), khớp cả tên miền con
#   khong     = [{ ten_dau = [\"nháp\"] }] # điều kiện phủ định
#   den       = \"Tài liệu/{năm}\"    # thư mục đích (hỗ trợ {năm}, {tháng}, {ngày})
#   thung_rac = true                # chuyển vào Thùng rác thay cho `den`

";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    pub path: String,
    pub watch: bool,
    pub rules: Vec<Rule>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub name: String,
    pub on: bool,
    pub any: bool,
    pub when: Vec<Cond>,
    pub to: To,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cond {
    Name(Match, Vec<String>),
    Kind(Vec<Kind>),
    Older(u32),
    Newer(u32),
    Larger(u64),
    Smaller(u64),
    From(Vec<String>),
    Not(Box<Cond>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Match {
    Has,
    Starts,
    Ends,
    Is,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Document,
    Image,
    Video,
    Music,
    Archive,
    Installer,
    Code,
}

impl Kind {
    pub const ALL: [Kind; 7] = [
        Kind::Document,
        Kind::Image,
        Kind::Video,
        Kind::Music,
        Kind::Archive,
        Kind::Installer,
        Kind::Code,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Kind::Document => "tai_lieu",
            Kind::Image => "anh",
            Kind::Video => "video",
            Kind::Music => "nhac",
            Kind::Archive => "nen",
            Kind::Installer => "bo_cai",
            Kind::Code => "ma_nguon",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match bare(s.trim()).as_str() {
            "tai_lieu" | "tai lieu" | "document" | "documents" => Some(Kind::Document),
            "anh" | "image" | "images" => Some(Kind::Image),
            "video" | "videos" => Some(Kind::Video),
            "nhac" | "music" | "audio" => Some(Kind::Music),
            "nen" | "file nen" | "file_nen" | "archive" | "archives" => Some(Kind::Archive),
            "bo_cai" | "bo cai" | "installer" | "installers" => Some(Kind::Installer),
            "ma_nguon" | "ma nguon" | "code" => Some(Kind::Code),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Kind::Document => "Tài liệu",
            Kind::Image => "Ảnh",
            Kind::Video => "Video",
            Kind::Music => "Nhạc",
            Kind::Archive => "File nén",
            Kind::Installer => "Bộ cài",
            Kind::Code => "Mã nguồn",
        }
    }

    pub const fn extensions(self) -> &'static [&'static str] {
        match self {
            Kind::Document => &[
                "pdf", "doc", "docx", "odt", "rtf", "txt", "md", "epub", "xls", "xlsx", "ods",
                "csv", "ppt", "pptx", "odp", "pages", "numbers", "key",
            ],
            Kind::Image => &[
                "jpg", "jpeg", "png", "gif", "webp", "heic", "heif", "svg", "tif", "tiff", "bmp",
                "ico", "avif", "raw", "dng", "cr2", "cr3", "nef", "nrw", "arw", "raf", "orf",
                "rw2", "pef", "srw", "3fr", "psd", "ai",
            ],
            Kind::Video => &[
                "mp4", "mov", "mkv", "avi", "webm", "m4v", "wmv", "flv", "mts", "m2ts", "ts",
                "mpg", "mpeg", "3gp",
            ],
            Kind::Music => &[
                "mp3", "m4a", "wav", "flac", "aac", "ogg", "opus", "wma", "aiff", "mid", "midi",
            ],
            Kind::Archive => &[
                "zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "zst", "cab", "lz4",
            ],
            Kind::Installer => &[
                "exe", "msi", "msix", "appx", "appxbundle", "dmg", "deb", "rpm", "appimage",
                "iso", "img",
            ],
            Kind::Code => &[
                "rs", "py", "js", "jsx", "mjs", "cjs", "ts", "tsx", "go", "c", "h", "cc", "cpp",
                "hpp", "cs", "java", "kt", "swift", "rb", "php", "lua", "zig", "dart", "ex", "exs",
                "sh", "ps1", "bat", "cmd", "html", "htm", "xhtml", "css", "scss", "sql", "json",
                "toml", "yaml", "yml", "xml", "vue", "svelte",
            ],
        }
    }

    pub fn of_name(name: &str) -> Option<Self> {
        let (_, ext) = split_ext(name);
        let ext = ext.strip_prefix('.')?;
        if ext.is_empty() {
            return None;
        }
        let lower = ext.to_ascii_lowercase();
        Kind::ALL.into_iter().find(|k| k.extensions().contains(&lower.as_str()))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum To {
    Folder(String),
    Trash,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    ByKind,
    ByMonth,
}

/// Một luật hoặc đoạn cấu hình viết sai trong `sap-xep.toml`, bị tắt nhưng giữ nguyên chữ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrokenRule {
    pub folder: Option<usize>,
    pub line: usize,
    pub reason: String,
    pub raw: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SortConfig {
    /// Các mẫu file "Không đụng tới" dùng chung (hỗ trợ `*` và `?`).
    pub ignore: Vec<String>,
    pub folders: Vec<Folder>,
    pub broken: Vec<BrokenRule>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FileId {
    pub volume: u32,
    pub index: u64,
}

/// Thông tin một file (hoặc thư mục `<tên>_files` đi kèm trang web) đưa vào bộ lập kế hoạch thuần.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub created: i64,
    pub modified: i64,
    /// `(năm, tháng, ngày)` địa phương. Nếu `(0, 0, 0)`, lõi suy theo ngày UTC của `created.max(modified)`.
    pub date: (i32, u8, u8),
    pub from: Vec<String>,
    pub file_id: FileId,
}

impl Entry {
    /// Thời điểm tới thư mục hoặc sửa lần cuối, lấy cái muộn hơn.
    pub fn arrived(&self) -> i64 {
        if self.created > 0 { self.created.max(self.modified) } else { self.modified }
    }

    pub fn effective_date(&self) -> (i32, u8, u8) {
        if self.date != (0, 0, 0) { self.date } else { unix_to_ymd(self.arrived()) }
    }
}

pub struct PlanInput<'a> {
    pub folder: &'a Folder,
    pub entries: &'a [Entry],
    /// Tên (chữ thường) đã có ở từng thư mục đích (khoá là đường dẫn đích đã chuẩn hoá chữ thường).
    pub existing: &'a HashMap<String, HashSet<String>>,
    /// Đường dẫn tuyệt đối đã tồn tại sẵn trên đĩa (chữ thường), dùng cho đích ngoài thư mục người dùng.
    pub existing_dirs: &'a HashSet<String>,
    pub home_dir: &'a str,
    pub now_unix: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanItem {
    pub id: String,
    pub source: String,
    pub from: String,
    /// Nhóm đích để hiển thị (tương đối trong thư mục nguồn, đường dẫn đầy đủ nếu ở nơi khác, hoặc `"Thùng rác"`).
    pub group: String,
    pub to: String,
    pub trash: bool,
    pub is_dir: bool,
    /// Tên file chính nếu là file đi chung.
    pub leader: Option<String>,
    pub rule_index: usize,
    pub rule_name: String,
    pub size: u64,
    pub created: i64,
    pub modified: i64,
    pub file_id: FileId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skipped {
    pub name: String,
    pub reason: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub folder: String,
    pub items: Vec<PlanItem>,
    /// Các file không khớp luật nào ("Chưa có luật").
    pub unmatched: Vec<String>,
    pub skipped: Vec<Skipped>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissedRule {
    pub index: usize,
    pub name: String,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Explain {
    pub matched: Option<usize>,
    pub rule_name: Option<String>,
    pub missed: Vec<MissedRule>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveRecord {
    pub from: String,
    pub to: String,
    pub trash: bool,
    #[serde(default)]
    pub trashed: String,
    #[serde(default)]
    pub is_dir: bool,
    pub size: u64,
    pub modified: i64,
    pub file_id: FileId,
    #[serde(default)]
    pub undone: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Pending,
    Done,
    RolledBack,
    Dismissed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub folder: String,
    pub at: i64,
    pub auto: bool,
    pub undo_of: Option<String>,
    pub status: RunStatus,
    pub moves: Vec<MoveRecord>,
    #[serde(default)]
    pub created_dirs: Vec<String>,
    #[serde(default)]
    pub skipped: Vec<Skipped>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Do {
    SelectFolder(usize),
    Scan,
    ToggleFile(String),
    ToggleGroup(String),
    Apply,
    Undo(String),
    UndoFile { run_id: String, to: String },
    RecoverUndo(String),
    RecoverKeep(String),
    AddFolder(String),
    RemoveFolder(usize),
    SetWatch(usize, bool),
    AddRule { folder: usize, rule: Rule },
    UpdateRule { folder: usize, index: usize, rule: Rule },
    RemoveRule { folder: usize, index: usize },
    MoveRule { folder: usize, from: usize, to: usize },
    ToggleRule { folder: usize, index: usize },
    ApplyPreset { folder: usize, preset: Preset },
    SetIgnore(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    Load,
    SaveConfig(SortConfig),
    Scan { generation: u64, folder: Folder, ignore: Vec<String> },
    Apply { generation: u64, plan: Plan, selected_ids: Vec<String> },
    Undo { generation: u64, run_id: String, only_to: Option<String> },
    Recover { generation: u64, run_id: String, rollback: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Batch {
    Loaded {
        config: SortConfig,
        history: Vec<HistoryEntry>,
        interrupted: Vec<HistoryEntry>,
        notices: HashMap<String, String>,
    },
    Scanned {
        generation: u64,
        plan: Option<Plan>,
        error: Option<String>,
    },
    Progress {
        generation: u64,
        text: String,
    },
    Applied {
        generation: u64,
        entry: HistoryEntry,
        auto: bool,
        history: Vec<HistoryEntry>,
    },
    Recovered {
        generation: u64,
        run_id: String,
        entry: Option<HistoryEntry>,
        history: Vec<HistoryEntry>,
        error: Option<String>,
    },
    WatchNotice {
        folder: String,
        message: Option<String>,
    },
    Error {
        generation: u64,
        message: String,
    },
}

#[derive(Clone, Debug, Default)]
pub struct State {
    pub config: SortConfig,
    pub selected: usize,
    pub plan: Option<Plan>,
    pub unticked: HashSet<String>,
    pub busy: bool,
    pub progress: String,
    pub last: Option<HistoryEntry>,
    pub history: Vec<HistoryEntry>,
    pub interrupted: Vec<HistoryEntry>,
    pub notices: HashMap<String, String>,
    pub error: Option<String>,
    pub generation: u64,
    pub pill_undo: Option<(String, Ms)>,
}

// ---- Bộ luật có sẵn ----

pub fn preset_by_kind() -> Vec<Rule> {
    [
        (Kind::Document, "Tài liệu"),
        (Kind::Image, "Ảnh"),
        (Kind::Video, "Video"),
        (Kind::Music, "Nhạc"),
        (Kind::Archive, "File nén"),
        (Kind::Installer, "Bộ cài"),
    ]
    .into_iter()
    .map(|(kind, label)| Rule {
        name: label.into(),
        on: true,
        any: false,
        when: vec![Cond::Kind(vec![kind])],
        to: To::Folder(label.into()),
    })
    .collect()
}

pub fn preset_by_month() -> Vec<Rule> {
    vec![Rule {
        name: "Theo tháng".into(),
        on: true,
        any: false,
        when: vec![],
        to: To::Folder("{năm}-{tháng}".into()),
    }]
}

pub fn preset_rules(preset: Preset) -> Vec<Rule> {
    match preset {
        Preset::ByKind => preset_by_kind(),
        Preset::ByMonth => preset_by_month(),
    }
}

// ---- Tiện ích tên, ngày, glob và đường dẫn ----

/// Tách `ten.pdf` thành `("ten", ".pdf")`. File không có đuôi trả `(name, "")`.
pub fn split_ext(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(dot) if dot > 0 => (&name[..dot], &name[dot..]),
        _ => (name, ""),
    }
}

/// Đổi giây Unix sang `(năm, tháng, ngày)` UTC theo thuật toán Howard Hinnant.
pub fn unix_to_ymd(secs: i64) -> (i32, u8, u8) {
    let z = secs.div_euclid(DAY_SECS) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    (year as i32, m as u8, d as u8)
}

/// So khớp mẫu `*` và `?` không phân biệt hoa thường, an toàn với mọi ký tự UTF-8.
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star: Option<(usize, usize)> = None;
    while ti < t.len() {
        if pi < p.len() && p[pi] == '*' {
            star = Some((pi + 1, ti));
            pi += 1;
        } else if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if let Some((after_star, from_t)) = star {
            let next_t = from_t + 1;
            star = Some((after_star, next_t));
            pi = after_star;
            ti = next_t;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Kiểm tra một thành phần tên file/thư mục có hợp lệ trên Windows không.
pub fn valid_win_segment(seg: &str) -> bool {
    if seg.is_empty() || seg == "." || seg == ".." {
        return false;
    }
    if seg.ends_with(['.', ' ']) {
        return false;
    }
    if seg.chars().any(|c| c < ' ' || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')) {
        return false;
    }
    let stem = seg.split('.').next().unwrap_or(seg).trim_end().to_ascii_uppercase();
    let numbered = |prefix: &str| {
        stem.strip_prefix(prefix)
            .is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit() && n.as_bytes()[0] != b'0')
    };
    !(matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum DestKind {
    Relative(Vec<String>),
    Home(Vec<String>),
    Drive(char, Vec<String>),
}

fn parse_dest(raw: &str) -> Result<DestKind, String> {
    if raw.is_empty() || raw.trim().is_empty() {
        return Err("Thư mục đích không được để trống".into());
    }
    if raw.contains('\0') {
        return Err("Đường dẫn đích chứa ký tự NUL".into());
    }
    if raw.starts_with(char::is_whitespace) || raw.ends_with(['.', ' ']) {
        return Err("Thư mục đích không được kết thúc bằng dấu chấm hay khoảng trắng".into());
    }
    let unified = raw.replace('/', "\\");
    if unified.starts_with(r"\\") {
        return Err("Không hỗ trợ đường dẫn mạng UNC làm thư mục đích".into());
    }
    let (kind_tag, rest): (u8, &str) = if unified == "~" {
        (1, "")
    } else if let Some(after) = unified.strip_prefix(r"~\") {
        (1, after)
    } else if unified.starts_with('\\') {
        return Err("Đường dẫn đích thiếu tên ổ đĩa".into());
    } else if let Some(drive) = drive_letter_prefix(&unified) {
        let after = &unified[3..];
        (2 + drive as u8, after)
    } else if unified.as_bytes().get(1) == Some(&b':') {
        return Err("Đường dẫn ổ đĩa phải bắt đầu bằng dấu \\".into());
    } else {
        (0, unified.as_str())
    };

    let mut segs = Vec::new();
    for part in rest.split('\\') {
        if part.is_empty() {
            continue;
        }
        if part == ".." {
            return Err("Thư mục đích không được chứa '..'".into());
        }
        if !valid_win_segment(part) {
            return Err(format!("Tên thư mục đích không hợp lệ: {part}"));
        }
        segs.push(part.to_string());
    }
    if kind_tag == 0 && segs.is_empty() {
        return Err("Thư mục đích tương đối không được rỗng".into());
    }
    Ok(match kind_tag {
        0 => DestKind::Relative(segs),
        1 => DestKind::Home(segs),
        n => DestKind::Drive((n - 2) as char, segs),
    })
}

fn drive_letter_prefix(s: &str) -> Option<char> {
    let b = s.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\')
        .then(|| (b[0] as char).to_ascii_uppercase())
}

fn has_date_placeholder(seg: &str) -> bool {
    seg.contains("{năm}") || seg.contains("{tháng}") || seg.contains("{ngày}")
}

fn expand_placeholders(seg: &str, (y, m, d): (i32, u8, u8)) -> String {
    if !has_date_placeholder(seg) {
        return seg.to_string();
    }
    seg.replace("{năm}", &format!("{y:04}"))
        .replace("{tháng}", &format!("{m:02}"))
        .replace("{ngày}", &format!("{d:02}"))
}

/// Chuẩn hoá và kiểm tra chuỗi `To::Folder` (tương đối hoặc tuyệt đối).
pub fn validate_dest_template(raw: &str) -> Result<String, String> {
    match parse_dest(raw)? {
        DestKind::Relative(segs) => Ok(segs.join("\\")),
        DestKind::Home(segs) => {
            if segs.is_empty() {
                Ok("~".into())
            } else {
                Ok(format!("~\\{}", segs.join("\\")))
            }
        }
        DestKind::Drive(drive, segs) => {
            if segs.is_empty() {
                Err("Không xếp trực tiếp vào gốc ổ đĩa".into())
            } else {
                Ok(format!("{drive}:\\{}", segs.join("\\")))
            }
        }
    }
}

/// Chuẩn hoá đường dẫn Windows (thay `/` thành `\`, bỏ `\` cuối trừ gốc ổ).
pub fn normalize_path(path: &str) -> String {
    let s = path.trim().replace('/', "\\");
    let stripped = s.strip_prefix(r"\\?\").unwrap_or(&s);
    if stripped.len() == 3 && drive_letter_prefix(stripped).is_some() {
        return stripped.to_string();
    }
    stripped.trim_end_matches('\\').to_string()
}

fn is_inside_home(path: &str, home_dir: &str) -> bool {
    if home_dir.is_empty() {
        return false;
    }
    let p = normalize_path(path).to_lowercase();
    let h = normalize_path(home_dir).to_lowercase();
    p == h || p.strip_prefix(&h).is_some_and(|rest| rest.starts_with('\\'))
}

struct ResolvedDest {
    /// Đường dẫn đầy đủ của thư mục đích.
    dir: String,
    /// Nhãn nhóm đích (tương đối nếu trong thư mục nguồn, đầy đủ nếu ở ngoài).
    group: String,
    /// Phần tĩnh đứng trước `{năm}`/`{tháng}`/`{ngày}` nếu nằm ngoài thư mục người dùng.
    outside_base: Option<String>,
}

fn resolve_dest(folder_path: &str, template: &str, date: (i32, u8, u8), home_dir: &str) -> Result<ResolvedDest, String> {
    let parsed = parse_dest(template)?;
    let root = normalize_path(folder_path);
    match parsed {
        DestKind::Relative(segs) => {
            let expanded: Vec<String> = segs.iter().map(|s| expand_placeholders(s, date)).collect();
            for s in &expanded {
                if !valid_win_segment(s) {
                    return Err(format!("Tên thư mục sau khi thay ngày không hợp lệ: {s}"));
                }
            }
            let rel = expanded.join("\\");
            let dir = format!("{root}\\{rel}");
            Ok(ResolvedDest { dir, group: rel, outside_base: None })
        }
        DestKind::Home(segs) => {
            if home_dir.is_empty() {
                return Err("Không xác định được thư mục người dùng".into());
            }
            let expanded: Vec<String> = segs.iter().map(|s| expand_placeholders(s, date)).collect();
            for s in &expanded {
                if !valid_win_segment(s) {
                    return Err(format!("Tên thư mục sau khi thay ngày không hợp lệ: {s}"));
                }
            }
            let home = normalize_path(home_dir);
            let dir = if expanded.is_empty() { home } else { format!("{home}\\{}", expanded.join("\\")) };
            let group = relative_to_root(&root, &dir).unwrap_or_else(|| dir.clone());
            Ok(ResolvedDest { dir, group, outside_base: None })
        }
        DestKind::Drive(drive, segs) => {
            if segs.is_empty() {
                return Err("Không xếp trực tiếp vào gốc ổ đĩa".into());
            }
            let static_segs: Vec<&str> = segs.iter().take_while(|s| !has_date_placeholder(s)).map(String::as_str).collect();
            let expanded: Vec<String> = segs.iter().map(|s| expand_placeholders(s, date)).collect();
            for s in &expanded {
                if !valid_win_segment(s) {
                    return Err(format!("Tên thư mục sau khi thay ngày không hợp lệ: {s}"));
                }
            }
            let dir = format!("{drive}:\\{}", expanded.join("\\"));
            let base = if static_segs.is_empty() {
                format!("{drive}:\\")
            } else {
                format!("{drive}:\\{}", static_segs.join("\\"))
            };
            let outside_base = (!is_inside_home(&base, home_dir) && relative_to_root(&root, &dir).is_none()).then_some(base);
            let group = relative_to_root(&root, &dir).unwrap_or_else(|| dir.clone());
            Ok(ResolvedDest { dir, group, outside_base })
        }
    }
}

fn relative_to_root(root: &str, dir: &str) -> Option<String> {
    let r = root.to_lowercase();
    let d = dir.to_lowercase();
    if d == r {
        return Some(String::new());
    }
    if d.starts_with(&r) && d.as_bytes().get(r.len()) == Some(&b'\\') {
        // Cả `root` và `dir` đều đã chuẩn hoá nên độ dài UTF-8 của tiền tố khớp nhau theo từng ký tự.
        let skip = root.chars().count() + 1;
        let rel: String = dir.chars().skip(skip).collect();
        return Some(rel);
    }
    None
}

/// Danh sách các thư mục gốc ngoài thư mục người dùng mà luật tuyệt đối đòi hỏi phải có sẵn.
pub fn outside_bases(folder: &Folder, home_dir: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for rule in &folder.rules {
        if !rule.on {
            continue;
        }
        if let To::Folder(tmpl) = &rule.to
            && let Ok(res) = resolve_dest(&folder.path, tmpl, (2026, 1, 1), home_dir)
            && let Some(base) = res.outside_base
            && seen.insert(base.to_lowercase())
        {
            out.push(base);
        }
    }
    out
}

/// Danh sách mọi thư mục đích thực tế có thể nhận file trong đợt quét này, để `platform` đọc trước tên file đang có.
pub fn candidate_dest_dirs(folder: &Folder, entries: &[Entry], home_dir: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let dates: Vec<(i32, u8, u8)> = {
        let mut set = HashSet::new();
        for e in entries {
            set.insert(e.effective_date());
        }
        set.into_iter().collect()
    };
    for rule in &folder.rules {
        if !rule.on {
            continue;
        }
        let To::Folder(tmpl) = &rule.to else { continue };
        let needs_date = has_date_placeholder(tmpl);
        if needs_date {
            for &d in &dates {
                if let Ok(res) = resolve_dest(&folder.path, tmpl, d, home_dir)
                    && seen.insert(res.dir.to_lowercase())
                {
                    out.push(res.dir);
                }
            }
        } else if let Ok(res) = resolve_dest(&folder.path, tmpl, (2026, 1, 1), home_dir)
            && seen.insert(res.dir.to_lowercase())
        {
            out.push(res.dir);
        }
    }
    out
}

// ---- Khớp tên miền từ Zone.Identifier ----

fn extract_host(url: &str) -> Option<String> {
    let s = url.trim().to_ascii_lowercase();
    let s = s.strip_prefix("blob:").unwrap_or(&s);
    let (_, rest) = s.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host_port = authority.rsplit('@').next()?;
    let host = if host_port.starts_with('[') {
        host_port.split(']').next()?.trim_start_matches('[')
    } else {
        host_port.split(':').next()?
    };
    let host = host.trim_end_matches('.');
    (!host.is_empty()).then(|| host.to_string())
}

fn normalize_domain(pat: &str) -> Option<String> {
    let s = pat.trim().to_ascii_lowercase();
    if s.is_empty() {
        return None;
    }
    let host = if s.contains("://") {
        extract_host(&s)?
    } else {
        let h = s.split(['/', '?', '#']).next().unwrap_or(&s);
        h.split(':').next().unwrap_or(h).to_string()
    };
    let host = host.trim_start_matches("*.").trim_start_matches('.').trim_end_matches('.');
    let host = host.strip_prefix("www.").unwrap_or(host);
    (!host.is_empty()).then(|| host.to_string())
}

fn domain_matches(urls: &[String], patterns: &[String]) -> bool {
    if urls.is_empty() || patterns.is_empty() {
        return false;
    }
    urls.iter().filter_map(|u| extract_host(u)).any(|host| {
        patterns.iter().filter_map(|p| normalize_domain(p)).any(|pat| {
            host == pat || host.strip_suffix(&pat).is_some_and(|pre| pre.ends_with('.'))
        })
    })
}

// ---- Nhóm file đi chung ----

const PHOTOS: [&str; 4] = [".heic", ".heif", ".jpg", ".jpeg"];
const RAW_EXTS: [&str; 12] = [
    ".dng", ".cr2", ".cr3", ".nef", ".nrw", ".arw", ".raf", ".orf", ".rw2", ".pef", ".srw", ".3fr",
];
const VIDEOS: [&str; 8] = [".mp4", ".mov", ".mkv", ".avi", ".webm", ".m4v", ".mts", ".wmv"];
const SUBTITLES: [&str; 6] = [".srt", ".ass", ".ssa", ".sub", ".idx", ".vtt"];
const SIDECARS: [&str; 3] = [".aae", ".xmp", ".thm"];
const WEB_PAGES: [&str; 3] = [".html", ".htm", ".xhtml"];

fn is_camera_stem(stem_lower: &str) -> bool {
    let digits_only = |s: &str, min: usize| s.len() >= min && s.bytes().all(|b| b.is_ascii_digit());
    if let Some(rest) = stem_lower.strip_prefix("img_") {
        let rest = rest.strip_prefix('e').unwrap_or(rest);
        return digits_only(rest, 4);
    }
    if let Some(rest) = stem_lower.strip_prefix("dsc_").or_else(|| stem_lower.strip_prefix("dsc")) {
        return digits_only(rest, 4);
    }
    if let Some(rest) = stem_lower.strip_prefix("pxl_").or_else(|| stem_lower.strip_prefix("mvimg_")) {
        let body: String = rest.chars().filter(|&c| c != '_').collect();
        return digits_only(&body, 8);
    }
    false
}

fn archive_first_ext(ext: &str) -> Option<&'static [&'static str]> {
    let rest = ext.strip_prefix('.')?;
    if (3..=4).contains(&rest.len()) && rest.as_bytes()[1..].iter().all(u8::is_ascii_digit) {
        match rest.as_bytes()[0] {
            b'r' => return Some(&[".rar"]),
            b'z' => return Some(&[".zip"]),
            _ => {}
        }
    }
    if rest.len() == 3 && rest.bytes().all(|b| b.is_ascii_digit()) {
        return Some(&[".7z", ".zip", ".rar"]);
    }
    None
}

fn leader_of_lower<'a>(
    name_lower: &str,
    is_dir: bool,
    files: &'a HashMap<String, &'a str>,
) -> Option<&'a str> {
    let find = |stem: &str, exts: &[&str]| -> Option<&'a str> {
        exts.iter().find_map(|ext| files.get(&format!("{stem}{ext}")).copied())
    };

    if is_dir {
        let stem = name_lower.strip_suffix("_files").or_else(|| name_lower.strip_suffix(".files"))?;
        return find(stem, &WEB_PAGES);
    }

    let (stem, ext) = split_ext(name_lower);
    if RAW_EXTS.contains(&ext) {
        return find(stem, &PHOTOS);
    }
    if ext == ".mov" {
        return find(stem, &PHOTOS[..2])
            .or_else(|| is_camera_stem(stem).then(|| find(stem, &PHOTOS[2..])).flatten());
    }
    if let Some(firsts) = archive_first_ext(ext) {
        if let Some(found) = find(stem, firsts) {
            return Some(found);
        }
        // Dạng tách mảnh `archive.7z.001`, `archive.7z.002`: mảnh sau đi theo `.001`.
        if ext != ".001"
            && ext.len() == 4
            && ext.as_bytes()[1..].iter().all(u8::is_ascii_digit)
            && let Some(first) = files.get(&format!("{stem}.001")).copied()
        {
            return Some(first);
        }
        return None;
    }
    if SIDECARS.contains(&ext) {
        if let Some(&exact) = files.get(stem) {
            let (_, e2) = split_ext(stem);
            if PHOTOS.contains(&e2) || RAW_EXTS.contains(&e2) || VIDEOS.contains(&e2) {
                return Some(exact);
            }
        }
        return [&RAW_EXTS[..], &PHOTOS, &VIDEOS].iter().find_map(|exts| find(stem, exts));
    }
    if SUBTITLES.contains(&ext) {
        // Hỗ trợ `Film.en.forced.srt` (tối đa 2 thẻ ngôn ngữ trước đuôi phụ đề).
        let mut cur = stem;
        for _ in 0..3 {
            if let Some(found) = find(cur, &VIDEOS) {
                return Some(found);
            }
            let (next, _) = split_ext(cur);
            if next == cur {
                break;
            }
            cur = next;
        }
    }
    None
}

/// Tìm file đi chung: ánh xạ `tên file phụ -> tên file chính`.
pub fn group_together(entries: &[Entry]) -> HashMap<String, String> {
    let mut files: HashMap<String, &str> = HashMap::with_capacity(entries.len());
    for e in entries {
        if !e.is_dir {
            files.insert(e.name.to_lowercase(), &e.name);
        }
    }
    let mut out = HashMap::new();
    for e in entries {
        let mut cur_lower = e.name.to_lowercase();
        let mut cur_dir = e.is_dir;
        let mut leader: Option<&str> = None;
        for _ in 0..4 {
            let Some(next) = leader_of_lower(&cur_lower, cur_dir, &files) else { break };
            if next.eq_ignore_ascii_case(&e.name) {
                break;
            }
            leader = Some(next);
            cur_lower = next.to_lowercase();
            cur_dir = false;
        }
        if let Some(lead) = leader
            && ending_after(lead, &e.name).is_some()
        {
            out.insert(e.name.clone(), lead.to_string());
        }
    }
    out
}

/// Phần đuôi đứng sau phần gốc tên của file chính (ví dụ `.vi.srt`, `_files`, `.MOV`).
pub fn ending_after<'a>(leader: &str, member: &'a str) -> Option<&'a str> {
    let (lead_stem, _) = split_ext(leader);
    let stem_chars = lead_stem.chars().count();
    let split_byte = member
        .char_indices()
        .nth(stem_chars)
        .map_or(member.len(), |(idx, _)| idx);
    let (head, tail) = member.split_at(split_byte);
    if head.to_lowercase() != lead_stem.to_lowercase() {
        return None;
    }
    if tail.starts_with('.') || tail.to_lowercase() == "_files" {
        Some(tail)
    } else {
        None
    }
}

// ---- Đánh giá luật & giải thích ----

enum CompiledCond {
    Name(Match, Vec<String>),
    Kind(Vec<Kind>),
    Older(u32),
    Newer(u32),
    Larger(u64),
    Smaller(u64),
    From(Vec<String>),
    Not(Box<CompiledCond>),
}

impl CompiledCond {
    fn compile(c: &Cond) -> Self {
        match c {
            Cond::Name(Match::Is, words) => CompiledCond::Name(Match::Is, words.clone()),
            Cond::Name(m, words) => CompiledCond::Name(*m, words.iter().map(|w| bare(w)).collect()),
            Cond::Kind(ks) => CompiledCond::Kind(ks.clone()),
            Cond::Older(d) => CompiledCond::Older(*d),
            Cond::Newer(d) => CompiledCond::Newer(*d),
            Cond::Larger(b) => CompiledCond::Larger(*b),
            Cond::Smaller(b) => CompiledCond::Smaller(*b),
            Cond::From(sites) => CompiledCond::From(sites.iter().filter_map(|s| normalize_domain(s)).collect()),
            Cond::Not(inner) => CompiledCond::Not(Box::new(Self::compile(inner))),
        }
    }

    fn eval(&self, entry: &Entry, name_bare: &str, kind: Option<Kind>, hosts: &[String], now_unix: i64) -> bool {
        match self {
            CompiledCond::Name(m, words) => match m {
                Match::Has => words.iter().any(|w| !w.is_empty() && name_bare.contains(w.as_str())),
                Match::Starts => words.iter().any(|w| !w.is_empty() && name_bare.starts_with(w.as_str())),
                Match::Ends => words.iter().any(|w| !w.is_empty() && name_bare.ends_with(w.as_str())),
                Match::Is => words.contains(&entry.name),
            },
            CompiledCond::Kind(ks) => kind.is_some_and(|k| ks.contains(&k)),
            CompiledCond::Older(days) => {
                let age = now_unix.saturating_sub(entry.arrived()).max(0) as u64;
                age >= u64::from(*days) * (DAY_SECS as u64)
            }
            CompiledCond::Newer(days) => {
                let age = now_unix.saturating_sub(entry.arrived()).max(0) as u64;
                age < u64::from(*days) * (DAY_SECS as u64)
            }
            CompiledCond::Larger(bytes) => entry.size > *bytes,
            CompiledCond::Smaller(bytes) => entry.size < *bytes,
            CompiledCond::From(pats) => {
                !pats.is_empty()
                    && hosts.iter().any(|h| {
                        pats.iter().any(|p| h == p || h.strip_suffix(p.as_str()).is_some_and(|pre| pre.ends_with('.')))
                    })
            }
            CompiledCond::Not(inner) => !inner.eval(entry, name_bare, kind, hosts, now_unix),
        }
    }
}

struct CompiledRule<'a> {
    index: usize,
    rule: &'a Rule,
    when: Vec<CompiledCond>,
}

impl<'a> CompiledRule<'a> {
    fn compile(index: usize, rule: &'a Rule) -> Self {
        Self {
            index,
            rule,
            when: rule.when.iter().map(CompiledCond::compile).collect(),
        }
    }

    fn matches(&self, entry: &Entry, name_bare: &str, kind: Option<Kind>, hosts: &[String], now_unix: i64) -> bool {
        if !self.rule.on {
            return false;
        }
        if self.when.is_empty() {
            return true;
        }
        if self.rule.any {
            self.when.iter().any(|c| c.eval(entry, name_bare, kind, hosts, now_unix))
        } else {
            self.when.iter().all(|c| c.eval(entry, name_bare, kind, hosts, now_unix))
        }
    }
}

fn eval_cond(c: &Cond, entry: &Entry, name_bare: &str, now_unix: i64) -> bool {
    match c {
        Cond::Name(Match::Has, words) => words.iter().any(|w| {
            let w = bare(w);
            !w.is_empty() && name_bare.contains(&w)
        }),
        Cond::Name(Match::Starts, words) => words.iter().any(|w| {
            let w = bare(w);
            !w.is_empty() && name_bare.starts_with(&w)
        }),
        Cond::Name(Match::Ends, words) => words.iter().any(|w| {
            let w = bare(w);
            !w.is_empty() && name_bare.ends_with(&w)
        }),
        Cond::Name(Match::Is, words) => words.contains(&entry.name),
        Cond::Kind(ks) => Kind::of_name(&entry.name).is_some_and(|k| ks.contains(&k)),
        Cond::Older(days) => {
            let age = now_unix.saturating_sub(entry.arrived()).max(0) as u64;
            age >= u64::from(*days) * (DAY_SECS as u64)
        }
        Cond::Newer(days) => {
            let age = now_unix.saturating_sub(entry.arrived()).max(0) as u64;
            age < u64::from(*days) * (DAY_SECS as u64)
        }
        Cond::Larger(bytes) => entry.size > *bytes,
        Cond::Smaller(bytes) => entry.size < *bytes,
        Cond::From(sites) => domain_matches(&entry.from, sites),
        Cond::Not(inner) => !eval_cond(inner, entry, name_bare, now_unix),
    }
}

fn cond_miss_reason(c: &Cond) -> String {
    match c {
        Cond::Name(Match::Has, _) => "Tên không chứa từ khóa".into(),
        Cond::Name(Match::Starts, _) => "Tên không bắt đầu đúng mẫu".into(),
        Cond::Name(Match::Ends, _) => "Tên không kết thúc đúng mẫu".into(),
        Cond::Name(Match::Is, _) => "Tên không khớp nguyên văn".into(),
        Cond::Kind(_) => "Không đúng loại file".into(),
        Cond::Older(d) => format!("Chưa cũ quá {d} ngày"),
        Cond::Newer(d) => format!("Cũ hơn {d} ngày"),
        Cond::Larger(_) => "Nhỏ hơn ngưỡng dung lượng".into(),
        Cond::Smaller(_) => "Lớn hơn ngưỡng dung lượng".into(),
        Cond::From(_) => "Không tải từ trang web này".into(),
        Cond::Not(_) => "Khớp điều kiện loại trừ".into(),
    }
}

/// Giải thích với một file: luật nào nhận nó và vì sao từng luật đứng trên không nhận.
pub fn explain(rules: &[Rule], entry: &Entry, now_unix: i64) -> Explain {
    let name_bare = bare(&entry.name);
    let mut missed = Vec::new();
    for (idx, rule) in rules.iter().enumerate() {
        if !rule.on {
            missed.push(MissedRule {
                index: idx,
                name: rule.name.clone(),
                reason: "Luật đang tắt".into(),
            });
            continue;
        }
        if rule.when.is_empty() {
            return Explain { matched: Some(idx), rule_name: Some(rule.name.clone()), missed };
        }
        if rule.any {
            if rule.when.iter().any(|c| eval_cond(c, entry, &name_bare, now_unix)) {
                return Explain { matched: Some(idx), rule_name: Some(rule.name.clone()), missed };
            }
            missed.push(MissedRule {
                index: idx,
                name: rule.name.clone(),
                reason: "Không khớp điều kiện nào".into(),
            });
        } else if let Some(failed) = rule.when.iter().find(|c| !eval_cond(c, entry, &name_bare, now_unix)) {
            missed.push(MissedRule {
                index: idx,
                name: rule.name.clone(),
                reason: cond_miss_reason(failed),
            });
        } else {
            return Explain { matched: Some(idx), rule_name: Some(rule.name.clone()), missed };
        }
    }
    Explain { matched: None, rule_name: None, missed }
}

// ---- Bộ lập kế hoạch thuần ----

/// Lập kế hoạch sắp xếp thuần từ danh sách file và tên đã có ở đích (không chạm ổ đĩa).
pub fn plan(input: &PlanInput<'_>) -> Plan {
    let root = normalize_path(&input.folder.path);
    let root_lower = root.to_lowercase();
    let compiled: Vec<CompiledRule<'_>> = input
        .folder
        .rules
        .iter()
        .enumerate()
        .map(|(i, r)| CompiledRule::compile(i, r))
        .collect();

    let together = group_together(input.entries);
    let mut followers_of: HashMap<&str, Vec<&Entry>> = HashMap::new();
    let mut leaders: Vec<&Entry> = Vec::new();
    for e in input.entries {
        if let Some(lead) = together.get(&e.name) {
            followers_of.entry(lead.as_str()).or_default().push(e);
        } else {
            leaders.push(e);
        }
    }

    let mut out = Plan { folder: root.clone(), ..Default::default() };
    // Đích -> tập tên chữ thường đã chiếm chỗ trong kế hoạch này.
    let mut used: HashMap<String, HashSet<String>> = HashMap::new();
    // (đích chữ thường, tên chính chữ thường) -> số thứ tự gần nhất đã cấp, để 10.000 file trùng tên vẫn O(1).
    let mut last_num: HashMap<(String, String), usize> = HashMap::new();

    for leader in leaders {
        let followers = followers_of.remove(leader.name.as_str()).unwrap_or_default();
        let name_bare = bare(&leader.name);
        let kind = Kind::of_name(&leader.name);
        let hosts: Vec<String> = leader.from.iter().filter_map(|u| extract_host(u)).collect();

        let Some(matched) = compiled.iter().find(|r| r.matches(leader, &name_bare, kind, &hosts, input.now_unix))
        else {
            out.unmatched.push(leader.name.clone());
            for f in followers {
                out.unmatched.push(f.name.clone());
            }
            continue;
        };

        let mut members: Vec<&Entry> = Vec::with_capacity(1 + followers.len());
        members.push(leader);
        members.extend(followers);

        match &matched.rule.to {
            To::Trash => {
                for m in members {
                    // Không tự đưa thư mục đi kèm (như `<tên>_files`) vào Thùng rác chỉ vì trùng tên.
                    if m.is_dir {
                        out.skipped.push(Skipped {
                            name: m.name.clone(),
                            reason: "Không tự đưa thư mục đi kèm vào Thùng rác".into(),
                        });
                        continue;
                    }
                    let from = format!("{root}\\{}", m.name);
                    let is_lead = m.name == leader.name;
                    out.items.push(PlanItem {
                        id: make_item_id(&m.name, "trash"),
                        source: m.name.clone(),
                        from,
                        group: "Thùng rác".into(),
                        to: String::new(),
                        trash: true,
                        is_dir: m.is_dir,
                        leader: (!is_lead).then(|| leader.name.clone()),
                        rule_index: matched.index,
                        rule_name: matched.rule.name.clone(),
                        size: m.size,
                        created: m.created,
                        modified: m.modified,
                        file_id: m.file_id,
                    });
                }
            }
            To::Folder(tmpl) => {
                let resolved = match resolve_dest(&root, tmpl, leader.effective_date(), input.home_dir) {
                    Ok(r) => r,
                    Err(reason) => {
                        for m in members {
                            out.skipped.push(Skipped { name: m.name.clone(), reason: reason.clone() });
                        }
                        continue;
                    }
                };
                if let Some(base) = &resolved.outside_base
                    && !input.existing_dirs.contains(&base.to_lowercase())
                {
                    let reason = format!("Thư mục đích chưa tồn tại: {base}");
                    for m in members {
                        out.skipped.push(Skipped { name: m.name.clone(), reason: reason.clone() });
                    }
                    continue;
                }
                let dest_lower = resolved.dir.to_lowercase();
                // Đã nằm đúng thư mục đích thì ở yên.
                if dest_lower == root_lower {
                    continue;
                }

                let existing_in_dest = input.existing.get(&dest_lower);
                let used_in_dest = used.entry(dest_lower.clone()).or_default();
                let is_free = |cand: &str, used_set: &HashSet<String>| {
                    let k = cand.to_lowercase();
                    !used_set.contains(&k) && !existing_in_dest.is_some_and(|s| s.contains(&k))
                };

                let (lead_stem, lead_ext) = if leader.is_dir {
                    (leader.name.as_str(), "")
                } else {
                    split_ext(&leader.name)
                };
                let endings: Vec<&str> = members
                    .iter()
                    .enumerate()
                    .map(|(idx, m)| {
                        if idx == 0 {
                            lead_ext
                        } else {
                            ending_after(&leader.name, &m.name).unwrap_or_else(|| split_ext(&m.name).1)
                        }
                    })
                    .collect();

                let mut chosen: Vec<String> = members.iter().map(|m| m.name.clone()).collect();
                if chosen.iter().any(|c| !is_free(c, used_in_dest)) {
                    let key = (dest_lower.clone(), leader.name.to_lowercase());
                    let start = *last_num.get(&key).unwrap_or(&1) + 1;
                    let mut found = None;
                    for n in start..start.saturating_add(100_000) {
                        let cands: Vec<String> =
                            endings.iter().map(|end| format!("{lead_stem} {n}{end}")).collect();
                        if cands.iter().all(|c| is_free(c, used_in_dest)) {
                            last_num.insert(key, n);
                            found = Some(cands);
                            break;
                        }
                    }
                    let Some(cands) = found else {
                        for m in members {
                            out.skipped.push(Skipped {
                                name: m.name.clone(),
                                reason: "Quá nhiều file trùng tên ở thư mục đích".into(),
                            });
                        }
                        continue;
                    };
                    chosen = cands;
                }

                for (m, dest_name) in members.into_iter().zip(chosen) {
                    used_in_dest.insert(dest_name.to_lowercase());
                    let from = format!("{root}\\{}", m.name);
                    let to = format!("{}\\{dest_name}", resolved.dir);
                    let is_lead = m.name == leader.name;
                    out.items.push(PlanItem {
                        id: make_item_id(&m.name, &to),
                        source: m.name.clone(),
                        from,
                        group: resolved.group.clone(),
                        to,
                        trash: false,
                        is_dir: m.is_dir,
                        leader: (!is_lead).then(|| leader.name.clone()),
                        rule_index: matched.index,
                        rule_name: matched.rule.name.clone(),
                        size: m.size,
                        created: m.created,
                        modified: m.modified,
                        file_id: m.file_id,
                    });
                }
            }
        }
    }

    out
}

fn make_item_id(source: &str, dest: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in source.bytes().chain([0]).chain(dest.bytes()) {
        h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

// ---- Đọc và ghi `%APPDATA%\Pilune\sap-xep.toml` ----

fn line_of(src: &str, byte_offset: usize) -> usize {
    let end = byte_offset.min(src.len());
    src.as_bytes()[..end].iter().filter(|&&b| b == b'\n').count() + 1
}

fn parse_size_item(item: &Item) -> Result<u64, String> {
    if let Some(n) = item.as_integer() {
        return u64::try_from(n).map_err(|_| "Dung lượng phải lớn hơn hoặc bằng 0".into());
    }
    let Some(text) = item.as_str() else {
        return Err("Dung lượng phải là số byte hoặc chuỗi như \"10 MB\"".into());
    };
    let text = text.trim();
    let end = text.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(text.len());
    let num: f64 = text[..end].parse().map_err(|_| format!("Dung lượng không hợp lệ: {text}"))?;
    let unit = text[end..].trim().to_ascii_lowercase();
    let scale: f64 = match unit.as_str() {
        "" | "b" | "byte" | "bytes" => 1.0,
        "k" | "kb" => 1_000.0,
        "kib" => 1_024.0,
        "m" | "mb" => 1_000_000.0,
        "mib" => 1_048_576.0,
        "g" | "gb" => 1_000_000_000.0,
        "gib" => 1_073_741_824.0,
        "t" | "tb" => 1_000_000_000_000.0,
        _ => return Err(format!("Đơn vị dung lượng không hợp lệ: {unit}")),
    };
    if !num.is_finite() || num < 0.0 || num * scale > u64::MAX as f64 {
        return Err(format!("Dung lượng ngoài phạm vi: {text}"));
    }
    Ok((num * scale).round() as u64)
}

fn parse_str_list(item: &Item, field: &str) -> Result<Vec<String>, String> {
    let arr = item.as_array().ok_or_else(|| format!("Trường `{field}` phải là danh sách chuỗi"))?;
    let mut out = Vec::with_capacity(arr.len());
    for v in arr {
        let s = v.as_str().ok_or_else(|| format!("Phần tử của `{field}` phải là chuỗi"))?;
        out.push(s.to_string());
    }
    Ok(out)
}

fn parse_cond_table<'a, I>(entries: I) -> Result<Vec<Cond>, String>
where
    I: IntoIterator<Item = (&'a str, &'a Item)>,
{
    let mut out = Vec::new();
    for (k, v) in entries {
        match k {
            "loai" => {
                let raw = parse_str_list(v, "loai")?;
                let mut ks = Vec::with_capacity(raw.len());
                for s in raw {
                    let kind = Kind::from_key(&s).ok_or_else(|| format!("Loại file không hợp lệ: {s}"))?;
                    ks.push(kind);
                }
                out.push(Cond::Kind(ks));
            }
            "ten_chua" => out.push(Cond::Name(Match::Has, parse_str_list(v, "ten_chua")?)),
            "ten_dau" => out.push(Cond::Name(Match::Starts, parse_str_list(v, "ten_dau")?)),
            "ten_cuoi" => out.push(Cond::Name(Match::Ends, parse_str_list(v, "ten_cuoi")?)),
            "ten_la" => out.push(Cond::Name(Match::Is, parse_str_list(v, "ten_la")?)),
            "cu_hon" => {
                let n = v.as_integer().ok_or("Trường `cu_hon` phải là số ngày nguyên")?;
                let d = u32::try_from(n).map_err(|_| "Số ngày `cu_hon` không hợp lệ")?;
                out.push(Cond::Older(d));
            }
            "moi_hon" => {
                let n = v.as_integer().ok_or("Trường `moi_hon` phải là số ngày nguyên")?;
                let d = u32::try_from(n).map_err(|_| "Số ngày `moi_hon` không hợp lệ")?;
                out.push(Cond::Newer(d));
            }
            "lon_hon" => out.push(Cond::Larger(parse_size_item(v)?)),
            "nho_hon" => out.push(Cond::Smaller(parse_size_item(v)?)),
            "tu_trang" => out.push(Cond::From(parse_str_list(v, "tu_trang")?)),
            "khong" => {
                if let Some(arr) = v.as_array() {
                    for elem in arr {
                        let tbl = elem
                            .as_inline_table()
                            .ok_or("Mỗi phần tử trong `khong` phải là bảng điều kiện `{ ... }`")?;
                        let sub = parse_cond_inline(tbl)?;
                        if sub.len() != 1 {
                            return Err("Mỗi mục trong `khong` phải chứa đúng một điều kiện".into());
                        }
                        out.push(Cond::Not(Box::new(sub.into_iter().next().unwrap())));
                    }
                } else if let Some(tbl) = v.as_inline_table() {
                    let sub = parse_cond_inline(tbl)?;
                    if sub.len() != 1 {
                        return Err("Trường `khong` phải chứa đúng một điều kiện".into());
                    }
                    out.push(Cond::Not(Box::new(sub.into_iter().next().unwrap())));
                } else if let Some(tbl) = v.as_table() {
                    let sub = parse_cond_table(tbl.iter())?;
                    if sub.len() != 1 {
                        return Err("Trường `khong` phải chứa đúng một điều kiện".into());
                    }
                    out.push(Cond::Not(Box::new(sub.into_iter().next().unwrap())));
                } else {
                    return Err("Trường `khong` phải là bảng hoặc danh sách bảng điều kiện".into());
                }
            }
            other => return Err(format!("Không nhận ra khóa điều kiện `{other}`")),
        }
    }
    Ok(out)
}

fn parse_cond_inline(tbl: &InlineTable) -> Result<Vec<Cond>, String> {
    let mut items: Vec<(&str, Item)> = Vec::with_capacity(tbl.len());
    for (k, v) in tbl.iter() {
        items.push((k, Item::Value(v.clone())));
    }
    parse_cond_table(items.iter().map(|(k, v)| (*k, v)))
}

fn parse_rule_table(tbl: &Table) -> Result<Rule, String> {
    let mut name = String::new();
    let mut on = true;
    let mut any = false;
    let mut to_folder: Option<String> = None;
    let mut to_trash = false;
    let mut when = Vec::new();
    let mut flat_conds: Vec<(&str, &Item)> = Vec::new();

    for (k, v) in tbl.iter() {
        match k {
            "ten" => name = v.as_str().ok_or("Trường `ten` phải là chuỗi")?.to_string(),
            "bat" => on = v.as_bool().ok_or("Trường `bat` phải là true/false")?,
            "bat_ky" => any = v.as_bool().ok_or("Trường `bat_ky` phải là true/false")?,
            "den" => {
                let raw = v.as_str().ok_or("Trường `den` phải là chuỗi đường dẫn")?;
                to_folder = Some(validate_dest_template(raw)?);
            }
            "thung_rac" => to_trash = v.as_bool().ok_or("Trường `thung_rac` phải là true/false")?,
            "dieu_kien" => {
                let arr = v.as_array().ok_or("Trường `dieu_kien` phải là danh sách bảng")?;
                for elem in arr {
                    let sub = elem
                        .as_inline_table()
                        .ok_or("Mỗi phần tử `dieu_kien` phải là bảng `{ ... }`")?;
                    when.extend(parse_cond_inline(sub)?);
                }
            }
            _ => flat_conds.push((k, v)),
        }
    }
    when.extend(parse_cond_table(flat_conds)?);

    let to = match (to_folder, to_trash) {
        (Some(_), true) => return Err("Không thể đặt cả `den` và `thung_rac = true` cùng lúc".into()),
        (None, false) => return Err("Luật thiếu đích `den` hoặc `thung_rac = true`".into()),
        (Some(dir), false) => To::Folder(dir),
        (None, true) => To::Trash,
    };
    if name.trim().is_empty() {
        name = match &to {
            To::Folder(dir) => dir.clone(),
            To::Trash => "Thùng rác".into(),
        };
    }
    Ok(Rule { name, on, any, when, to })
}

/// Đọc `sap-xep.toml`. Luật viết sai được ghi vào `SortConfig::broken` (tắt và giữ nguyên chữ), các luật khác vẫn chạy.
pub fn parse_toml(src: &str) -> SortConfig {
    let clean = src.strip_prefix('\u{feff}').unwrap_or(src);
    let doc = match clean.parse::<DocumentMut>() {
        Ok(d) => d,
        Err(err) => {
            let line = err.span().map(|r| line_of(clean, r.start)).unwrap_or(1);
            return SortConfig {
                ignore: vec![],
                folders: vec![],
                broken: vec![BrokenRule {
                    folder: None,
                    line,
                    reason: format!("Lỗi cú pháp TOML ở dòng {line}: {}", err.message()),
                    raw: clean.to_string(),
                }],
            };
        }
    };

    let mut cfg = SortConfig::default();
    if let Some(item) = doc.get("khong_dung_toi") {
        match parse_str_list(item, "khong_dung_toi") {
            Ok(list) => cfg.ignore = list,
            Err(reason) => cfg.broken.push(BrokenRule {
                folder: None,
                line: item.span().map(|r| line_of(clean, r.start)).unwrap_or(1),
                reason,
                raw: item.to_string(),
            }),
        }
    }

    if let Some(folders_item) = doc.get("thu_muc") {
        let Some(folders) = folders_item.as_array_of_tables() else {
            cfg.broken.push(BrokenRule {
                folder: None,
                line: folders_item.span().map(|r| line_of(clean, r.start)).unwrap_or(1),
                reason: "Mục `thu_muc` phải là danh sách bảng `[[thu_muc]]`".into(),
                raw: folders_item.to_string(),
            });
            return cfg;
        };

        for f_tbl in folders.iter() {
            let path = match f_tbl.get("duong_dan").and_then(Item::as_str) {
                Some(p) if !p.trim().is_empty() => normalize_path(p),
                _ => {
                    let line = f_tbl.span().map(|r| line_of(clean, r.start)).unwrap_or(1);
                    cfg.broken.push(BrokenRule {
                        folder: None,
                        line,
                        reason: "Thư mục thiếu `duong_dan` hợp lệ".into(),
                        raw: format!("[[thu_muc]]\n{}", f_tbl),
                    });
                    continue;
                }
            };
            let watch = f_tbl.get("theo_doi").and_then(Item::as_bool).unwrap_or(false);
            let folder_idx = cfg.folders.len();
            let mut rules = Vec::new();
            if let Some(luat_item) = f_tbl.get("luat") {
                if let Some(luat_arr) = luat_item.as_array_of_tables() {
                    for r_tbl in luat_arr.iter() {
                        match parse_rule_table(r_tbl) {
                            Ok(rule) => rules.push(rule),
                            Err(reason) => {
                                let line = r_tbl.span().map(|r| line_of(clean, r.start)).unwrap_or(1);
                                let raw = format!("[[thu_muc.luat]]\n{}", r_tbl.to_string().trim());
                                cfg.broken.push(BrokenRule {
                                    folder: Some(folder_idx),
                                    line,
                                    reason,
                                    raw,
                                });
                            }
                        }
                    }
                } else {
                    let line = luat_item.span().map(|r| line_of(clean, r.start)).unwrap_or(1);
                    cfg.broken.push(BrokenRule {
                        folder: Some(folder_idx),
                        line,
                        reason: "Mục `luat` phải là danh sách `[[thu_muc.luat]]`".into(),
                        raw: luat_item.to_string(),
                    });
                }
            }
            cfg.folders.push(Folder { path, watch, rules });
        }
    }
    cfg
}

fn str_array_val(items: &[String]) -> Value {
    let mut arr = Array::new();
    for s in items {
        arr.push(s.as_str());
    }
    Value::Array(arr)
}

fn cond_key_tag(c: &Cond) -> u8 {
    match c {
        Cond::Kind(_) => 1,
        Cond::Name(Match::Has, _) => 2,
        Cond::Name(Match::Starts, _) => 3,
        Cond::Name(Match::Ends, _) => 4,
        Cond::Name(Match::Is, _) => 5,
        Cond::Older(_) => 6,
        Cond::Newer(_) => 7,
        Cond::Larger(_) => 8,
        Cond::Smaller(_) => 9,
        Cond::From(_) => 10,
        Cond::Not(_) => 11,
    }
}

fn cond_to_inline(c: &Cond) -> InlineTable {
    let mut t = InlineTable::new();
    match c {
        Cond::Kind(ks) => {
            let keys: Vec<String> = ks.iter().map(|k| k.key().to_string()).collect();
            t.insert("loai", str_array_val(&keys));
        }
        Cond::Name(Match::Has, ws) => {
            t.insert("ten_chua", str_array_val(ws));
        }
        Cond::Name(Match::Starts, ws) => {
            t.insert("ten_dau", str_array_val(ws));
        }
        Cond::Name(Match::Ends, ws) => {
            t.insert("ten_cuoi", str_array_val(ws));
        }
        Cond::Name(Match::Is, ws) => {
            t.insert("ten_la", str_array_val(ws));
        }
        Cond::Older(d) => {
            t.insert("cu_hon", Value::from(i64::from(*d)));
        }
        Cond::Newer(d) => {
            t.insert("moi_hon", Value::from(i64::from(*d)));
        }
        Cond::Larger(b) => {
            t.insert("lon_hon", size_to_val(*b));
        }
        Cond::Smaller(b) => {
            t.insert("nho_hon", size_to_val(*b));
        }
        Cond::From(sites) => {
            t.insert("tu_trang", str_array_val(sites));
        }
        Cond::Not(inner) => {
            t.insert("khong", Value::InlineTable(cond_to_inline(inner)));
        }
    }
    t
}

fn size_to_val(bytes: u64) -> Value {
    if let Ok(i) = i64::try_from(bytes) {
        Value::from(i)
    } else {
        Value::from(format!("{bytes} B"))
    }
}

fn format_rule_toml(rule: &Rule) -> String {
    let mut t = Table::new();
    t["ten"] = toml_edit::value(rule.name.as_str());
    t["bat"] = toml_edit::value(rule.on);
    if rule.any {
        t["bat_ky"] = toml_edit::value(true);
    }

    // Dùng khóa phẳng khi không có điều kiện trùng loại (trừ nhiều mục `khong` được gộp thành mảng).
    let mut seen_tags = HashSet::new();
    let can_flatten = rule.when.iter().all(|c| match c {
        Cond::Not(_) => true,
        _ => seen_tags.insert(cond_key_tag(c)),
    });

    if can_flatten {
        let mut nots = Array::new();
        for c in &rule.when {
            match c {
                Cond::Kind(ks) => {
                    let keys: Vec<String> = ks.iter().map(|k| k.key().to_string()).collect();
                    t["loai"] = Item::Value(str_array_val(&keys));
                }
                Cond::Name(Match::Has, ws) => t["ten_chua"] = Item::Value(str_array_val(ws)),
                Cond::Name(Match::Starts, ws) => t["ten_dau"] = Item::Value(str_array_val(ws)),
                Cond::Name(Match::Ends, ws) => t["ten_cuoi"] = Item::Value(str_array_val(ws)),
                Cond::Name(Match::Is, ws) => t["ten_la"] = Item::Value(str_array_val(ws)),
                Cond::Older(d) => t["cu_hon"] = toml_edit::value(i64::from(*d)),
                Cond::Newer(d) => t["moi_hon"] = toml_edit::value(i64::from(*d)),
                Cond::Larger(b) => t["lon_hon"] = Item::Value(size_to_val(*b)),
                Cond::Smaller(b) => t["nho_hon"] = Item::Value(size_to_val(*b)),
                Cond::From(sites) => t["tu_trang"] = Item::Value(str_array_val(sites)),
                Cond::Not(inner) => nots.push(Value::InlineTable(cond_to_inline(inner))),
            }
        }
        if !nots.is_empty() {
            t["khong"] = Item::Value(Value::Array(nots));
        }
    } else {
        let mut arr = Array::new();
        for c in &rule.when {
            arr.push(Value::InlineTable(cond_to_inline(c)));
        }
        t["dieu_kien"] = Item::Value(Value::Array(arr));
    }

    match &rule.to {
        To::Folder(dir) => t["den"] = toml_edit::value(dir.as_str()),
        To::Trash => t["thung_rac"] = toml_edit::value(true),
    }

    format!("[[thu_muc.luat]]\n{}", t)
}

/// Xuất cấu hình ra chuỗi `sap-xep.toml` có ghi chú tiếng Việt và giữ nguyên các luật sai đã ghi nhận.
pub fn format_toml(cfg: &SortConfig) -> String {
    let mut out = String::from(HEADER_COMMENT);
    let mut head = DocumentMut::new();
    head["khong_dung_toi"] = Item::Value(str_array_val(&cfg.ignore));
    out.push_str(&head.to_string());

    for (idx, folder) in cfg.folders.iter().enumerate() {
        out.push('\n');
        let mut ft = Table::new();
        ft["duong_dan"] = toml_edit::value(folder.path.as_str());
        ft["theo_doi"] = toml_edit::value(folder.watch);
        out.push_str("[[thu_muc]]\n");
        out.push_str(&ft.to_string());

        for rule in &folder.rules {
            out.push('\n');
            out.push_str(&format_rule_toml(rule));
        }
        for broken in cfg.broken.iter().filter(|b| b.folder == Some(idx)) {
            out.push('\n');
            out.push_str(&format!("# Luật viết sai (đã tắt): {}\n", broken.reason.replace('\n', " ")));
            out.push_str(broken.raw.trim());
            out.push('\n');
        }
    }
    out
}

// ---- Trạng thái trong App ----

impl State {
    pub fn current_folder(&self) -> Option<&Folder> {
        self.config.folders.get(self.selected)
    }

    fn group_ids_for_file(&self, id: &str) -> Vec<String> {
        let Some(plan) = &self.plan else { return vec![id.to_string()] };
        let Some(item) = plan.items.iter().find(|i| i.id == id) else {
            return vec![id.to_string()];
        };
        let lead = item.leader.as_deref().unwrap_or(&item.source);
        plan.items
            .iter()
            .filter(|i| i.source == lead || i.leader.as_deref() == Some(lead))
            .map(|i| i.id.clone())
            .collect()
    }
}

impl App {
    pub(crate) fn sort_event(&mut self, now: Ms, batch: Batch) {
        match batch {
            Batch::Loaded { config, history, interrupted, notices } => {
                self.sort.config = config;
                if self.sort.selected >= self.sort.config.folders.len() {
                    self.sort.selected = 0;
                }
                self.sort.last = history.first().cloned();
                self.sort.history = history;
                self.sort.interrupted = interrupted;
                self.sort.notices = notices;
                self.sort.busy = false;
                self.sort.progress.clear();
            }
            Batch::Scanned { generation, plan, error } => {
                if generation != self.sort.generation {
                    return;
                }
                self.sort.busy = false;
                self.sort.progress.clear();
                self.sort.plan = plan;
                self.sort.unticked.clear();
                self.sort.error = error;
            }
            Batch::Progress { generation, text } => {
                if generation == self.sort.generation {
                    self.sort.progress = text;
                }
            }
            Batch::Applied { generation, entry, auto, history } => {
                if !auto && generation != self.sort.generation {
                    return;
                }
                if !auto {
                    self.sort.busy = false;
                    self.sort.progress.clear();
                    self.sort.plan = None;
                    self.sort.unticked.clear();
                }
                self.sort.error = None;
                self.sort.last = Some(entry.clone());
                self.sort.history = history;

                if entry.undo_of.is_none() && !entry.moves.is_empty() {
                    let count = entry.moves.len();
                    let dur = self.config.pill.notice_ms();
                    self.state.pill.show_said(now, format!("Đã xếp {count} file · Hoàn tác"), dur);
                    self.sort.pill_undo = Some((entry.id, now.saturating_add(dur)));
                } else if entry.undo_of.is_some() {
                    if !entry.moves.is_empty() {
                        self.state.pill.show_said(
                            now,
                            format!("Đã hoàn tác {} file", entry.moves.len()),
                            FEEDBACK_MS,
                        );
                    } else if let Some(skip) = entry.skipped.first() {
                        self.state.pill.show_said(now, skip.reason.clone(), ERROR_MS);
                    }
                }
            }
            Batch::Recovered { generation, run_id, entry, history, error } => {
                if generation != self.sort.generation {
                    return;
                }
                self.sort.busy = false;
                self.sort.progress.clear();
                self.sort.error = error;
                self.sort.interrupted.retain(|r| r.id != run_id);
                if let Some(e) = entry {
                    self.sort.last = Some(e);
                }
                self.sort.history = history;
            }
            Batch::WatchNotice { folder, message } => {
                let key = normalize_path(&folder);
                match message {
                    Some(msg) => {
                        self.sort.notices.insert(key, msg);
                    }
                    None => {
                        self.sort.notices.remove(&key);
                    }
                }
            }
            Batch::Error { generation, message } => {
                if generation == 0 || generation == self.sort.generation {
                    self.sort.busy = false;
                    self.sort.progress.clear();
                    self.sort.error = Some(message);
                }
            }
        }
    }

    pub(crate) fn sort_do(&mut self, d: Do, fx: &mut Vec<Effect>) {
        match d {
            Do::SelectFolder(idx) => {
                if idx < self.sort.config.folders.len() {
                    self.sort.selected = idx;
                    self.sort.plan = None;
                    self.sort.unticked.clear();
                    self.sort.error = None;
                    self.sort_scan(fx);
                }
            }
            Do::Scan => self.sort_scan(fx),
            Do::ToggleFile(id) => {
                let ids = self.sort.group_ids_for_file(&id);
                let untick = !self.sort.unticked.contains(&id);
                for x in ids {
                    if untick {
                        self.sort.unticked.insert(x);
                    } else {
                        self.sort.unticked.remove(&x);
                    }
                }
            }
            Do::ToggleGroup(group) => {
                let ids: Vec<String> = self
                    .sort
                    .plan
                    .as_ref()
                    .map(|p| p.items.iter().filter(|i| i.group == group).map(|i| i.id.clone()).collect())
                    .unwrap_or_default();
                let any_unticked = ids.iter().any(|id| self.sort.unticked.contains(id));
                for id in ids {
                    for x in self.sort.group_ids_for_file(&id) {
                        if any_unticked {
                            self.sort.unticked.remove(&x);
                        } else {
                            self.sort.unticked.insert(x);
                        }
                    }
                }
            }
            Do::Apply => {
                if self.sort.busy {
                    return;
                }
                let Some(plan) = self.sort.plan.clone() else { return };
                let selected_ids: Vec<String> = plan
                    .items
                    .iter()
                    .filter(|i| !self.sort.unticked.contains(&i.id))
                    .map(|i| i.id.clone())
                    .collect();
                if selected_ids.is_empty() {
                    return;
                }
                self.sort.busy = true;
                self.sort.generation += 1;
                self.sort.error = None;
                fx.push(Effect::Sort(Ask::Apply {
                    generation: self.sort.generation,
                    plan,
                    selected_ids,
                }));
            }
            Do::Undo(run_id) => {
                if self.sort.busy {
                    return;
                }
                self.sort.busy = true;
                self.sort.generation += 1;
                self.sort.error = None;
                fx.push(Effect::Sort(Ask::Undo {
                    generation: self.sort.generation,
                    run_id,
                    only_to: None,
                }));
            }
            Do::UndoFile { run_id, to } => {
                if self.sort.busy {
                    return;
                }
                self.sort.busy = true;
                self.sort.generation += 1;
                self.sort.error = None;
                fx.push(Effect::Sort(Ask::Undo {
                    generation: self.sort.generation,
                    run_id,
                    only_to: Some(to),
                }));
            }
            Do::RecoverUndo(run_id) => {
                if self.sort.busy {
                    return;
                }
                self.sort.busy = true;
                self.sort.generation += 1;
                self.sort.error = None;
                fx.push(Effect::Sort(Ask::Recover {
                    generation: self.sort.generation,
                    run_id,
                    rollback: true,
                }));
            }
            Do::RecoverKeep(run_id) => {
                if self.sort.busy {
                    return;
                }
                self.sort.busy = true;
                self.sort.generation += 1;
                self.sort.error = None;
                fx.push(Effect::Sort(Ask::Recover {
                    generation: self.sort.generation,
                    run_id,
                    rollback: false,
                }));
            }
            Do::AddFolder(path) => {
                let norm = normalize_path(&path);
                if norm.is_empty() {
                    return;
                }
                if let Some(pos) = self
                    .sort
                    .config
                    .folders
                    .iter()
                    .position(|f| f.path.eq_ignore_ascii_case(&norm))
                {
                    self.sort.selected = pos;
                    self.sort_scan(fx);
                    return;
                }
                self.sort.config.folders.push(Folder {
                    path: norm,
                    watch: false,
                    rules: preset_by_kind(),
                });
                self.sort.selected = self.sort.config.folders.len() - 1;
                fx.push(Effect::Sort(Ask::SaveConfig(self.sort.config.clone())));
                self.sort_scan(fx);
            }
            Do::RemoveFolder(idx) => {
                if idx >= self.sort.config.folders.len() {
                    return;
                }
                let removed = self.sort.config.folders.remove(idx);
                self.sort.notices.remove(&removed.path);
                // Cập nhật lại chỉ mục thư mục trên các luật lỗi còn giữ lại.
                self.sort.config.broken.retain_mut(|b| match b.folder {
                    Some(f) if f == idx => false,
                    Some(f) if f > idx => {
                        b.folder = Some(f - 1);
                        true
                    }
                    _ => true,
                });
                if self.sort.selected >= self.sort.config.folders.len() {
                    self.sort.selected = self.sort.config.folders.len().saturating_sub(1);
                }
                self.sort.plan = None;
                self.sort.unticked.clear();
                fx.push(Effect::Sort(Ask::SaveConfig(self.sort.config.clone())));
            }
            Do::SetWatch(idx, on) => {
                let Some(f) = self.sort.config.folders.get_mut(idx) else { return };
                f.watch = on;
                if !on {
                    self.sort.notices.remove(&f.path);
                }
                fx.push(Effect::Sort(Ask::SaveConfig(self.sort.config.clone())));
            }
            Do::AddRule { folder, rule } => {
                let Some(f) = self.sort.config.folders.get_mut(folder) else { return };
                f.rules.insert(0, rule);
                fx.push(Effect::Sort(Ask::SaveConfig(self.sort.config.clone())));
                if folder == self.sort.selected && self.sort.plan.is_some() {
                    self.sort_scan(fx);
                }
            }
            Do::UpdateRule { folder, index, rule } => {
                let Some(f) = self.sort.config.folders.get_mut(folder) else { return };
                let Some(slot) = f.rules.get_mut(index) else { return };
                *slot = rule;
                fx.push(Effect::Sort(Ask::SaveConfig(self.sort.config.clone())));
                if folder == self.sort.selected && self.sort.plan.is_some() {
                    self.sort_scan(fx);
                }
            }
            Do::RemoveRule { folder, index } => {
                let Some(f) = self.sort.config.folders.get_mut(folder) else { return };
                if index >= f.rules.len() {
                    return;
                }
                f.rules.remove(index);
                fx.push(Effect::Sort(Ask::SaveConfig(self.sort.config.clone())));
                if folder == self.sort.selected && self.sort.plan.is_some() {
                    self.sort_scan(fx);
                }
            }
            Do::MoveRule { folder, from, to } => {
                let Some(f) = self.sort.config.folders.get_mut(folder) else { return };
                if from >= f.rules.len() || to >= f.rules.len() || from == to {
                    return;
                }
                let rule = f.rules.remove(from);
                f.rules.insert(to, rule);
                fx.push(Effect::Sort(Ask::SaveConfig(self.sort.config.clone())));
                if folder == self.sort.selected && self.sort.plan.is_some() {
                    self.sort_scan(fx);
                }
            }
            Do::ToggleRule { folder, index } => {
                let Some(f) = self.sort.config.folders.get_mut(folder) else { return };
                let Some(rule) = f.rules.get_mut(index) else { return };
                rule.on = !rule.on;
                fx.push(Effect::Sort(Ask::SaveConfig(self.sort.config.clone())));
                if folder == self.sort.selected && self.sort.plan.is_some() {
                    self.sort_scan(fx);
                }
            }
            Do::ApplyPreset { folder, preset } => {
                let Some(f) = self.sort.config.folders.get_mut(folder) else { return };
                f.rules = preset_rules(preset);
                fx.push(Effect::Sort(Ask::SaveConfig(self.sort.config.clone())));
                if folder == self.sort.selected && self.sort.plan.is_some() {
                    self.sort_scan(fx);
                }
            }
            Do::SetIgnore(ignore) => {
                self.sort.config.ignore = ignore;
                fx.push(Effect::Sort(Ask::SaveConfig(self.sort.config.clone())));
                if self.sort.plan.is_some() {
                    self.sort_scan(fx);
                }
            }
        }
    }

    fn sort_scan(&mut self, fx: &mut Vec<Effect>) {
        let Some(folder) = self.sort.config.folders.get(self.sort.selected).cloned() else {
            return;
        };
        self.sort.busy = true;
        self.sort.generation += 1;
        self.sort.error = None;
        self.sort.progress.clear();
        fx.push(Effect::Sort(Ask::Scan {
            generation: self.sort.generation,
            folder,
            ignore: self.sort.config.ignore.clone(),
        }));
    }

    pub(crate) fn sort_after(&mut self) {
        if self.sort.pill_undo.as_ref().is_some_and(|(_, end)| self.now >= *end) {
            self.sort.pill_undo = None;
        }
    }

    pub(crate) fn sort_pill_click(&mut self, now: Ms, fx: &mut Vec<Effect>) -> bool {
        if self.open.as_ref().is_some_and(|o| matches!(o.place, crate::msg::Place::Panel(_))) {
            return false;
        }
        let Some((id, until)) = self.sort.pill_undo.clone() else {
            return false;
        };
        if now >= until || !matches!(&self.pill, Pill::Said(s) if s.starts_with("Đã xếp ")) {
            return false;
        }
        self.sort.pill_undo = None;
        self.state.pill.clear_said();
        self.sort_do(Do::Undo(id), fx);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::msg::{Action, Event, Msg};

    const DAY: i64 = 86_400;
    const NOW: i64 = 1_798_243_200; // 2026-12-26 00:00:00 UTC

    fn entry(name: &str) -> Entry {
        Entry {
            name: name.into(),
            size: 1024,
            created: NOW - DAY,
            modified: NOW - DAY,
            date: (2026, 12, 25),
            ..Default::default()
        }
    }

    fn folder(rules: Vec<Rule>) -> Folder {
        Folder { path: r"C:\Users\demo\Downloads".into(), watch: false, rules }
    }

    #[test]
    fn conditions_and_or_any_not_empty_and_vietnamese_bare() {
        let rules = vec![
            Rule {
                name: "Đang tắt".into(),
                on: false,
                any: false,
                when: vec![],
                to: To::Folder("Tắt".into()),
            },
            Rule {
                name: "Hoá đơn PDF".into(),
                on: true,
                any: false,
                when: vec![
                    Cond::Name(Match::Has, vec!["hóa đơn".into(), "invoice".into()]),
                    Cond::Kind(vec![Kind::Document]),
                    Cond::Not(Box::new(Cond::Name(Match::Starts, vec!["nháp".into()]))),
                ],
                to: To::Folder("Kế toán".into()),
            },
            Rule {
                name: "Tên chính xác".into(),
                on: true,
                any: false,
                when: vec![Cond::Name(Match::Is, vec!["Đọc.txt".into()])],
                to: To::Folder("Chính xác".into()),
            },
            Rule {
                name: "Ảnh hoặc lớn".into(),
                on: true,
                any: true,
                when: vec![Cond::Kind(vec![Kind::Image]), Cond::Larger(10_000)],
                to: To::Folder("Lớn hoặc ảnh".into()),
            },
            Rule {
                name: "Còn lại".into(),
                on: true,
                any: false,
                when: vec![],
                to: To::Folder("Khác".into()),
            },
        ];

        // Bỏ dấu và chữ hoa/thường cho Has, cả dựng sẵn và tổ hợp (NFD).
        let mut e1 = entry("HOA DON thang 12.pdf");
        assert_eq!(explain(&rules, &e1, NOW).matched, Some(1));
        e1.name = "Ho\u{0301}a Đo\u{031b}n 2026.pdf".into();
        assert_eq!(explain(&rules, &e1, NOW).matched, Some(1));

        // Phủ định Not: bắt đầu bằng "nháp" thì luật 1 không nhận, rơi xuống "Còn lại".
        let e_draft = entry("Nháp hóa đơn.pdf");
        assert_eq!(explain(&rules, &e_draft, NOW).matched, Some(4));

        // Is phải khớp nguyên văn có dấu và hoa/thường.
        assert_eq!(explain(&rules, &entry("Đọc.txt"), NOW).matched, Some(2));
        assert_eq!(explain(&rules, &entry("doc.txt"), NOW).matched, Some(4));
        assert_eq!(explain(&rules, &entry("đọc.txt"), NOW).matched, Some(4));

        // any = true: file thường nhưng lớn hơn 10_000 byte vẫn khớp luật 3.
        let mut big = entry("du-lieu.bin");
        big.size = 20_000;
        assert_eq!(explain(&rules, &big, NOW).matched, Some(3));
    }

    #[test]
    fn age_uses_later_of_created_and_modified() {
        let rules = vec![
            Rule {
                name: "Cũ".into(),
                on: true,
                any: false,
                when: vec![Cond::Older(30)],
                to: To::Folder("Cũ".into()),
            },
            Rule {
                name: "Mới".into(),
                on: true,
                any: false,
                when: vec![Cond::Newer(7)],
                to: To::Folder("Mới".into()),
            },
        ];

        // File tải về mang giờ sửa từ 2 năm trước nhưng mới tới thư mục hôm qua -> tuổi là 1 ngày.
        let downloaded = Entry {
            name: "old-content.pdf".into(),
            size: 100,
            created: NOW - DAY,
            modified: NOW - 700 * DAY,
            date: (2026, 12, 25),
            ..Default::default()
        };
        assert_eq!(explain(&rules, &downloaded, NOW).matched, Some(1));

        // File tạo 60 ngày trước, sửa 45 ngày trước -> tuổi là 45 ngày (>= 30).
        let aged = Entry {
            name: "aged.pdf".into(),
            size: 100,
            created: NOW - 60 * DAY,
            modified: NOW - 45 * DAY,
            date: (2026, 11, 10),
            ..Default::default()
        };
        assert_eq!(explain(&rules, &aged, NOW).matched, Some(0));

        // File tạo 60 ngày trước nhưng mới sửa 2 ngày trước -> tuổi là 2 ngày.
        let edited = Entry {
            name: "edited.pdf".into(),
            size: 100,
            created: NOW - 60 * DAY,
            modified: NOW - 2 * DAY,
            date: (2026, 12, 24),
            ..Default::default()
        };
        assert_eq!(explain(&rules, &edited, NOW).matched, Some(1));
    }

    #[test]
    fn from_matches_domain_and_subdomains_only() {
        let rules = vec![Rule {
            name: "GitHub".into(),
            on: true,
            any: false,
            when: vec![Cond::From(vec!["github.com".into()])],
            to: To::Folder("GitHub".into()),
        }];
        for ok in [
            "https://github.com/a/b.zip",
            "https://objects.github.com:443/x?y=1",
            "blob:https://release-assets.github.com/123",
        ] {
            let mut e = entry("a.zip");
            e.from = vec![ok.into()];
            assert_eq!(explain(&rules, &e, NOW).matched, Some(0), "{ok}");
        }
        for bad in [
            "https://notgithub.com/a.zip",
            "https://evil.com/github.com",
            "https://github.com@evil.com/a.zip",
            "",
        ] {
            let mut e = entry("a.zip");
            e.from = vec![bad.into()];
            assert_eq!(explain(&rules, &e, NOW).matched, None, "{bad}");
        }
    }

    #[test]
    fn destination_placeholders_validation_and_outside_home_check() {
        for bad in [
            "",
            ".",
            "..",
            "a/../b",
            "CON",
            "con.txt",
            "LPT1",
            "aux.log",
            "a<b",
            "a|b",
            "a?",
            "a*",
            "a.",
            "a ",
            "C:rel",
            r"\\server\share",
        ] {
            assert!(validate_dest_template(bad).is_err(), "{bad:?}");
        }
        for good in ["Tài liệu", "Ảnh/{năm}/{tháng}", "{năm}-{tháng}-{ngày}", r"D:\Kho\{năm}", r"~\Pictures"] {
            assert!(validate_dest_template(good).is_ok(), "{good:?}");
        }

        let rules = vec![
            Rule {
                name: "Theo ngày".into(),
                on: true,
                any: false,
                when: vec![Cond::Kind(vec![Kind::Image])],
                to: To::Folder("{năm}/{tháng}-{ngày}".into()),
            },
            Rule {
                name: "Ổ ngoài".into(),
                on: true,
                any: false,
                when: vec![Cond::Kind(vec![Kind::Video])],
                to: To::Folder(r"D:\KhoVideo\{năm}".into()),
            },
        ];
        let f = folder(rules);
        let entries = vec![entry("anh.jpg"), entry("phim.mp4")];
        let existing = HashMap::new();
        let existing_dirs = HashSet::new();
        let p = plan(&PlanInput {
            folder: &f,
            entries: &entries,
            existing: &existing,
            existing_dirs: &existing_dirs,
            home_dir: r"C:\Users\demo",
            now_unix: NOW,
        });
        assert_eq!(p.items.len(), 1);
        assert_eq!(p.items[0].to, r"C:\Users\demo\Downloads\2026\12-25\anh.jpg");
        assert_eq!(p.skipped.len(), 1);
        assert_eq!(p.skipped[0].name, "phim.mp4");

        // Khi D:\KhoVideo đã tồn tại thì phim.mp4 được lập kế hoạch.
        let mut dirs = HashSet::new();
        dirs.insert(r"d:\khovideo".into());
        let p2 = plan(&PlanInput {
            folder: &f,
            entries: &entries,
            existing: &existing,
            existing_dirs: &dirs,
            home_dir: r"C:\Users\demo",
            now_unix: NOW,
        });
        assert_eq!(p2.items.len(), 2);
        assert_eq!(p2.items[1].to, r"D:\KhoVideo\2026\phim.mp4");
    }

    #[test]
    fn collisions_and_together_groups_share_number() {
        let f = folder(preset_by_kind());
        let entries = vec![
            entry("bao-cao.pdf"),
            entry("IMG_2041.JPG"),
            entry("IMG_2041.MOV"),
            entry("DSC_1000.jpg"),
            entry("DSC_1000.NEF"),
            entry("phim.mkv"),
            entry("phim.vi.srt"),
            entry("nen.rar"),
            entry("nen.r00"),
            entry("trang.html"),
            Entry { name: "trang_files".into(), is_dir: true, ..entry("trang_files") },
            entry("Demo.jpg"),
            entry("Demo.mov"),
            entry("la.xyz"),
        ];
        let mut existing: HashMap<String, HashSet<String>> = HashMap::new();
        existing.insert(
            r"c:\users\demo\downloads\tài liệu".into(),
            ["BAO-CAO.PDF".to_lowercase()].into_iter().collect(),
        );
        existing.insert(
            r"c:\users\demo\downloads\ảnh".into(),
            ["img_2041.mov".into()].into_iter().collect(),
        );
        let p = plan(&PlanInput {
            folder: &f,
            entries: &entries,
            existing: &existing,
            existing_dirs: &HashSet::new(),
            home_dir: r"C:\Users\demo",
            now_unix: NOW,
        });
        let dest = |name: &str| p.items.iter().find(|i| i.source == name).map(|i| i.to.as_str());
        assert_eq!(dest("bao-cao.pdf"), Some(r"C:\Users\demo\Downloads\Tài liệu\bao-cao 2.pdf"));
        // IMG_2041.MOV trùng ở đích -> cả JPG và MOV cùng nhận số 2 và cùng vào Ảnh.
        assert_eq!(dest("IMG_2041.JPG"), Some(r"C:\Users\demo\Downloads\Ảnh\IMG_2041 2.JPG"));
        assert_eq!(dest("IMG_2041.MOV"), Some(r"C:\Users\demo\Downloads\Ảnh\IMG_2041 2.MOV"));
        // RAW đi theo JPEG vào Ảnh.
        assert_eq!(dest("DSC_1000.NEF"), Some(r"C:\Users\demo\Downloads\Ảnh\DSC_1000.NEF"));
        // Phụ đề đi theo phim vào Video.
        assert_eq!(dest("phim.vi.srt"), Some(r"C:\Users\demo\Downloads\Video\phim.vi.srt"));
        // .r00 đi theo .rar vào File nén.
        assert_eq!(dest("nen.r00"), Some(r"C:\Users\demo\Downloads\File nén\nen.r00"));
        // Demo.mov không phải tên máy ảnh -> đi theo luật Video, KHÔNG đi theo Demo.jpg.
        assert_eq!(dest("Demo.jpg"), Some(r"C:\Users\demo\Downloads\Ảnh\Demo.jpg"));
        assert_eq!(dest("Demo.mov"), Some(r"C:\Users\demo\Downloads\Video\Demo.mov"));
        // trang.html thuộc Code (không nằm trong preset_by_kind) -> ở yên cùng trang_files.
        assert!(p.unmatched.contains(&"la.xyz".to_string()));
        assert!(p.unmatched.contains(&"trang.html".to_string()));
        assert!(p.unmatched.contains(&"trang_files".to_string()));
    }

    #[test]
    fn saved_web_page_and_split_001_move_together_when_leader_matches() {
        let mut rules = preset_by_kind();
        rules.push(Rule {
            name: "Trang web".into(),
            on: true,
            any: false,
            when: vec![Cond::Name(Match::Ends, vec![".html".into()])],
            to: To::Folder("Web".into()),
        });
        let f = folder(rules);
        let entries = vec![
            entry("bai-viet.html"),
            Entry { name: "bai-viet_files".into(), is_dir: true, ..entry("bai-viet_files") },
            entry("backup.7z"),
            entry("backup.001"),
            entry("data.zip"),
            entry("data.z01"),
        ];
        let p = plan(&PlanInput {
            folder: &f,
            entries: &entries,
            existing: &HashMap::new(),
            existing_dirs: &HashSet::new(),
            home_dir: r"C:\Users\demo",
            now_unix: NOW,
        });
        let dest = |name: &str| p.items.iter().find(|i| i.source == name).map(|i| i.to.as_str());
        assert_eq!(dest("bai-viet.html"), Some(r"C:\Users\demo\Downloads\Web\bai-viet.html"));
        assert_eq!(dest("bai-viet_files"), Some(r"C:\Users\demo\Downloads\Web\bai-viet_files"));
        assert_eq!(dest("backup.001"), Some(r"C:\Users\demo\Downloads\File nén\backup.001"));
        assert_eq!(dest("data.z01"), Some(r"C:\Users\demo\Downloads\File nén\data.z01"));
    }

    #[test]
    fn presets_and_explain_report_missed_reasons() {
        let by_kind = preset_by_kind();
        assert_eq!(by_kind.len(), 6);
        let by_month = preset_by_month();
        assert_eq!(by_month.len(), 1);
        assert_eq!(by_month[0].to, To::Folder("{năm}-{tháng}".into()));

        let ex = explain(&by_kind, &entry("nhac.mp3"), NOW);
        assert_eq!(ex.matched, Some(3));
        assert_eq!(ex.rule_name.as_deref(), Some("Nhạc"));
        assert_eq!(ex.missed.len(), 3);
        assert!(ex.missed.iter().all(|m| !m.reason.is_empty()));
    }

    #[test]
    fn toml_roundtrip_and_broken_rule_kept_disabled() {
        let cfg = SortConfig {
            ignore: vec!["*.bak".into(), "bi-mat-?.txt".into()],
            folders: vec![Folder {
                path: r"C:\Users\demo\Downloads".into(),
                watch: true,
                rules: vec![
                    Rule {
                        name: "Hóa đơn cũ".into(),
                        on: true,
                        any: false,
                        when: vec![
                            Cond::Kind(vec![Kind::Document]),
                            Cond::Name(Match::Has, vec!["hóa đơn".into()]),
                            Cond::Older(30),
                            Cond::Larger(1024),
                            Cond::From(vec!["github.com".into()]),
                            Cond::Not(Box::new(Cond::Name(Match::Starts, vec!["nháp".into()]))),
                        ],
                        to: To::Folder("Kế toán\\{năm}".into()),
                    },
                    Rule {
                        name: "Bỏ rác".into(),
                        on: false,
                        any: true,
                        when: vec![Cond::Smaller(10), Cond::Newer(1)],
                        to: To::Trash,
                    },
                ],
            }],
            broken: vec![],
        };
        let text = format_toml(&cfg);
        assert!(text.starts_with("# "));
        let back = parse_toml(&text);
        assert_eq!(back, cfg);

        // Chèn một luật viết sai: các luật khác vẫn đọc, luật sai bị tắt và giữ nguyên chữ.
        let with_broken = format!(
            "{text}\n[[thu_muc.luat]]\nten = \"Luật hỏng\"\nloai = [\"khong_co_loai_nay\"]\nden = \"../thoat\"\n"
        );
        let parsed = parse_toml(&with_broken);
        assert_eq!(parsed.folders.len(), 1);
        assert_eq!(parsed.folders[0].rules.len(), 2);
        assert_eq!(parsed.broken.len(), 1);
        assert_eq!(parsed.broken[0].folder, Some(0));
        assert!(parsed.broken[0].raw.contains("khong_co_loai_nay"));
        // Lưu lại không làm mất chữ của luật hỏng.
        let saved = format_toml(&parsed);
        assert!(saved.contains("khong_co_loai_nay"));
    }

    #[test]
    fn app_sort_lifecycle_untick_together_and_pill_undo() {
        let mut app = App::new(Default::default(), Default::default());
        let cfg = SortConfig {
            ignore: vec![],
            folders: vec![folder(preset_by_kind())],
            broken: vec![],
        };
        app.on(
            100,
            Msg::Event(Event::Sort(Batch::Loaded {
                config: cfg,
                history: vec![],
                interrupted: vec![],
                notices: HashMap::new(),
            })),
        );

        let fx = app.on(110, Msg::Do(0, Action::Sort(Do::Scan)));
        assert!(matches!(fx.first(), Some(Effect::Sort(Ask::Scan { generation: 1, .. }))));

        let entries = vec![entry("IMG_2041.JPG"), entry("IMG_2041.MOV"), entry("doc.pdf")];
        let p = plan(&PlanInput {
            folder: &app.sort.config.folders[0],
            entries: &entries,
            existing: &HashMap::new(),
            existing_dirs: &HashSet::new(),
            home_dir: r"C:\Users\demo",
            now_unix: NOW,
        });
        let jpg_id = p.items.iter().find(|i| i.source == "IMG_2041.JPG").unwrap().id.clone();
        let mov_id = p.items.iter().find(|i| i.source == "IMG_2041.MOV").unwrap().id.clone();
        let pdf_id = p.items.iter().find(|i| i.source == "doc.pdf").unwrap().id.clone();
        app.on(120, Msg::Event(Event::Sort(Batch::Scanned { generation: 1, plan: Some(p), error: None })));

        // Bỏ tick một file trong nhóm đi chung sẽ bỏ tick cả nhóm.
        app.on(130, Msg::Do(0, Action::Sort(Do::ToggleFile(jpg_id.clone()))));
        assert!(app.sort.unticked.contains(&jpg_id));
        assert!(app.sort.unticked.contains(&mov_id));
        assert!(!app.sort.unticked.contains(&pdf_id));

        // Bấm Xếp chỉ gửi file còn được tick.
        let fx = app.on(140, Msg::Do(0, Action::Sort(Do::Apply)));
        assert!(fx.iter().any(|e| matches!(
            e,
            Effect::Sort(Ask::Apply { selected_ids, .. }) if selected_ids == &vec![pdf_id.clone()]
        )));

        // Hoàn tất lần xếp thủ công trước đó (generation 2), rồi nhận tin tự động xếp 3 file.
        let manual_rec = HistoryEntry {
            id: "run-0".into(),
            folder: r"C:\Users\demo\Downloads".into(),
            at: NOW,
            auto: false,
            undo_of: None,
            status: RunStatus::Done,
            moves: vec![],
            created_dirs: vec![],
            skipped: vec![],
        };
        app.on(
            180,
            Msg::Event(Event::Sort(Batch::Applied {
                generation: 2,
                entry: manual_rec,
                auto: false,
                history: vec![],
            })),
        );

        // Khi tự động xếp xong 3 file, pill hiện "Đã xếp 3 file · Hoàn tác" và bấm pill thì Hoàn tác.
        let entry_rec = HistoryEntry {
            id: "run-1".into(),
            folder: r"C:\Users\demo\Downloads".into(),
            at: NOW,
            auto: true,
            undo_of: None,
            status: RunStatus::Done,
            moves: vec![
                MoveRecord {
                    from: "a".into(),
                    to: "b".into(),
                    trash: false,
                    trashed: String::new(),
                    is_dir: false,
                    size: 1,
                    modified: NOW,
                    file_id: FileId { volume: 1, index: 1 },
                    undone: false,
                };
                3
            ],
            created_dirs: vec![],
            skipped: vec![],
        };
        app.on(
            200,
            Msg::Event(Event::Sort(Batch::Applied {
                generation: 0,
                entry: entry_rec.clone(),
                auto: true,
                history: vec![entry_rec],
            })),
        );
        assert!(matches!(&app.pill, Pill::Said(s) if s.contains("Đã xếp 3 file") && s.contains("Hoàn tác")));
        let fx = app.on(250, Msg::Do(0, Action::PillClick));
        assert!(fx.iter().any(|e| matches!(
            e,
            Effect::Sort(Ask::Undo { run_id, only_to: None, .. }) if run_id == "run-1"
        )));

        // Thêm thư mục mới bắt đầu bằng bộ luật "Theo loại", đổi thứ tự và bật/tắt luật.
        let fx = app.on(300, Msg::Do(0, Action::Sort(Do::AddFolder(r"D:\DuAnTam".into()))));
        assert_eq!(app.sort.config.folders.len(), 2);
        assert_eq!(app.sort.config.folders[1].rules, preset_by_kind());
        assert!(fx.iter().any(|e| matches!(e, Effect::Sort(Ask::SaveConfig(_)))));

        app.on(310, Msg::Do(0, Action::Sort(Do::MoveRule { folder: 1, from: 0, to: 2 })));
        assert_eq!(app.sort.config.folders[1].rules[2].name, "Tài liệu");
        app.on(320, Msg::Do(0, Action::Sort(Do::ToggleRule { folder: 1, index: 2 })));
        assert!(!app.sort.config.folders[1].rules[2].on);
        app.on(330, Msg::Do(0, Action::Sort(Do::SetWatch(1, true))));
        assert!(app.sort.config.folders[1].watch);
        app.on(340, Msg::Do(0, Action::Sort(Do::RemoveFolder(1))));
        assert_eq!(app.sort.config.folders.len(), 1);
    }

    #[test]
    fn glob_handles_unicode_stars_and_question_marks() {
        assert!(glob_match("*.tmp", "báo cáo.TMP"));
        assert!(glob_match("ảnh-?.png", "Ảnh-1.png"));
        assert!(!glob_match("ảnh-?.png", "Ảnh-12.png"));
        assert!(glob_match("*hóa*đơn*", "2026_Hóa_Đơn_01.pdf"));
        assert!(!glob_match("abc", "abcd"));
    }

    #[test]
    fn plan_ten_thousand_files_is_fast() {
        let exts = ["pdf", "jpg", "mp4", "mp3", "zip", "exe"];
        let entries: Vec<Entry> = (0..10_000usize)
            .map(|i| entry(&format!("f{i:05}.{}", exts[i % exts.len()])))
            .collect();
        let f = folder(preset_by_kind());
        let p = plan(&PlanInput {
            folder: &f,
            entries: &entries,
            existing: &HashMap::new(),
            existing_dirs: &HashSet::new(),
            home_dir: r"C:\Users\demo",
            now_unix: NOW,
        });
        assert_eq!(p.items.len(), 10_000);
        assert!(p.skipped.is_empty());
        assert!(p.unmatched.is_empty());
    }
}
