//! File cấu hình `%APPDATA%\Pilune\config.toml`. Tên mục và khoá bằng tiếng Việt không dấu, vì người dùng sửa tay.

pub mod page;

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::data::Zone;
use crate::look::{Corners, Material, WALLPAPER_ID};

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub thanh: BarConfig,
    pub giao_dien: LookConfig,
    pub may_tinh: MachineBar,
    pub han_muc: QuotaBar,
    pub mau: ColorConfig,
    pub pill: PillConfig,
    pub dock: DockConfig,
    pub nhac: MusicConfig,
    pub thoi_tiet: WeatherConfig,
    pub lich: CalendarConfig,
    pub dong_ho: ClockConfig,
    pub gio_the_gioi: ClocksConfig,
    pub tien_te: MoneyConfig,
    pub tin: NewsConfig,
    pub thu: MailConfig,
    pub nut_nhanh: QuickConfig,
    pub t3code: T3Config,
    pub ung_dung: AppsConfig,
    pub start: StartConfig,
    pub terminal: TerminalConfig,
    pub quyen: RightsConfig,
    pub phim: KeysConfig,
    pub chup: SnapConfig,
    pub tro_chuyen: ChatConfig,
    pub khay: TrayConfig,
    pub don_may: crate::sweep::Config,
    pub don_ram: CleanConfig,
    pub github: Switch,
    pub cong_dev: PortsConfig,
    pub theo_doi: SitesConfig,
    pub kho_tam: Switch,
    pub thoi_gian_code: CodeConfig,
    pub thoi_gian_may: Switch,
    pub hinh_nen: WallsConfig,
    pub tai_xuong: DownloadsConfig,
    pub tac_vu: TaskMgrConfig,
    pub cap_nhat: UpdateConfig,
    /// Ô người dùng điền cho từng plugin, theo tên thư mục của nó. Khoá bí mật không nằm ở đây.
    pub plugin: BTreeMap<String, BTreeMap<String, String>>,
}

/// Cụm nào nằm ở đâu trên thanh. Tên cụm là [`crate::widget::Info::id`] hoặc tên thư mục của plugin.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BarConfig {
    pub vi_tri: Edge,
    /// Màn hình phụ cũng có thanh.
    pub man_phu: bool,
    pub goc_desktop: bool,
    pub cach_mep: u8,
    pub bong: u8,
    pub an_man: Vec<String>,
    pub an_cum: Vec<String>,
    pub app_theo_man: bool,
    pub tin_tren: NoticeScreen,
    /// Khi có app toàn màn hình: `"an"` (ẩn hẳn) hoặc `"cham_mep"` (chạm mép 300 ms thì trượt ra).
    pub toan_man_hinh: FullscreenBar,
    /// Thanh trượt khỏi màn hình khi không dùng, chạm mép thì hiện lại. Cửa sổ phóng to được cả màn hình.
    #[serde(deserialize_with = "hide_mode")]
    pub tu_an: AutoHide,
    pub tre_hien: u64,
    pub truot: u16,
    pub lan_chuot: bool,
    pub bam_doi: BlankAction,
    pub bam_giua: BlankAction,
    pub chieu_cao: u8,
    pub co_icon: u8,
    pub an_trang_thai: Vec<String>,
    /// Bên trái pill, từ trái sang phải. `hinh_nen` luôn nằm ở góc.
    pub trai: Vec<String>,
    /// Bên phải pill, từ trái sang phải. Cụm trạng thái mặc định ở góc phải, kéo vào đây để đổi chỗ.
    pub phai: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlankAction {
    #[default]
    Khong,
    Desktop,
    TacVu,
    TatTieng,
    Chup,
    Start,
    AnThanh,
}

impl BlankAction {
    pub const ALL: [Self; 7] = [
        Self::Khong,
        Self::Desktop,
        Self::TacVu,
        Self::TatTieng,
        Self::Chup,
        Self::Start,
        Self::AnThanh,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Khong => "khong",
            Self::Desktop => "desktop",
            Self::TacVu => "tac_vu",
            Self::TatTieng => "tat_tieng",
            Self::Chup => "chup",
            Self::Start => "start",
            Self::AnThanh => "an_thanh",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Khong => crate::t!("Không làm gì", "Do nothing"),
            Self::Desktop => crate::t!("Hiện desktop", "Show desktop"),
            Self::TacVu => crate::t!("Trình quản lý tác vụ", "Task manager"),
            Self::TatTieng => crate::t!("Tắt tiếng", "Mute"),
            Self::Chup => crate::t!("Chụp màn hình", "Screenshot"),
            Self::Start => crate::t!("Mở Start", "Open Start"),
            Self::AnThanh => crate::t!("Ẩn thanh", "Hide bar"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeScreen { TatCa, Chinh, DangDung }

impl BarConfig {
    pub fn enabled_for(&self, i: usize, key: &str) -> bool {
        self.enabled_on(i) && (key.is_empty() || !self.an_man.iter().any(|s| s == key))
    }

    pub fn enabled_on(&self, i: usize) -> bool {
        (i == 0 || self.man_phu) && !self.an_man.iter().any(|s| s.parse::<usize>() == Ok(i + 1))
    }

    pub fn cluster_on(&self, i: usize, id: &str) -> bool {
        !self.an_cum.iter().any(|s| s.split_once(':').is_some_and(|(n, key)| key == id && n.parse::<usize>() == Ok(i + 1)))
    }

    pub fn shows(&self, id: &str) -> bool {
        !self.an_trang_thai.iter().any(|item| item == id)
    }
}

impl Default for BarConfig {
    fn default() -> Self {
        let list = |v: &[&str]| v.iter().map(|s| s.to_string()).collect();
        Self {
            vi_tri: Edge::Tren,
            man_phu: true,
            goc_desktop: true,
            cach_mep: 10,
            bong: 18,
            an_man: vec![],
            an_cum: vec![],
            app_theo_man: false,
            tin_tren: NoticeScreen::TatCa,
            toan_man_hinh: FullscreenBar::An,
            tu_an: AutoHide::Khong,
            tre_hien: 200,
            truot: 100,
            lan_chuot: true,
            bam_doi: BlankAction::Khong,
            bam_giua: BlankAction::Khong,
            chieu_cao: 34,
            co_icon: 22,
            an_trang_thai: vec![],
            trai: list(&["hinh_nen", "du_an", "may_tinh", "han_muc"]),
            phai: list(&["ung_dung", "github"]),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoHide {
    #[default]
    Khong,
    Luon,
    PhongTo,
    Cham,
}

impl AutoHide {
    pub fn enabled(self) -> bool { self != Self::Khong }
    pub fn smart(self) -> bool { matches!(self, Self::PhongTo | Self::Cham) }
}

// Tệp cũ lưu tu_an dưới dạng đúng/sai.
fn hide_mode<'de, D: serde::Deserializer<'de>>(d: D) -> Result<AutoHide, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Setting { Old(bool), Mode(AutoHide) }
    Ok(match Setting::deserialize(d)? {
        Setting::Old(false) => AutoHide::Khong,
        Setting::Old(true) => AutoHide::Luon,
        Setting::Mode(mode) => mode,
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FullscreenBar {
    #[default]
    An,
    ChamMep,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LookConfig {
    pub ngon_ngu: Language,
    pub co: UiSize,
    pub chu: FontWeight,
    pub chuyen_dong: MotionFeel,
    pub toc_do: MotionSpeed,
    /// Giữ tương thích với file cấu hình cũ (`kinh = true` tương đương `chat_lieu = "kinh_mo"`).
    pub kinh: bool,
    /// Chủ đề đang dùng: `"hinh_nen"`, `"den_tuyen"`, tên bộ có sẵn, `"kho:<id>"` hoặc `"rieng:<id>"`.
    pub chu_de: String,
    /// Chất liệu nền độc lập với chủ đề: `"theo_hinh_nen"`, `"hinh_nen_dam"`, `"kinh_mo"`, `"mau_don"` (chừa `"kinh_long"`).
    pub chat_lieu: Material,
    /// Chỉnh thêm màu nền trên (`#RRGGBB`), trống là theo chủ đề.
    pub nen_tren: String,
    /// Chỉnh thêm màu nền dưới (`#RRGGBB`), trống là theo chủ đề.
    pub nen_duoi: String,
    /// Mức bo góc khung: `"vuong_van"`, `"vua"`, `"tron"`.
    pub bo_goc: Corners,
    /// Viền mảnh 1 px quanh các khung nổi.
    pub vien_manh: bool,
    /// Ba thanh kéo khi dùng Kính mờ (0–100): độ mờ, độ phủ màu, độ đậm màu.
    pub kinh_mo: u8,
    pub kinh_phu: u8,
    pub kinh_dam: u8,
}

impl Default for LookConfig {
    fn default() -> Self {
        Self {
            ngon_ngu: Language::default(),
            co: UiSize::default(),
            chu: FontWeight::default(),
            chuyen_dong: MotionFeel::default(),
            toc_do: MotionSpeed::default(),
            kinh: false,
            chu_de: WALLPAPER_ID.into(),
            chat_lieu: Material::TheoHinhNen,
            nen_tren: String::new(),
            nen_duoi: String::new(),
            bo_goc: Corners::Vua,
            vien_manh: false,
            kinh_mo: 60,
            kinh_phu: 65,
            kinh_dam: 50,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiSize {
    Nho,
    #[default]
    Vua,
    Lon,
    RatLon,
}

impl UiSize {
    pub const fn factor(self) -> f32 {
        match self {
            Self::Nho => 0.9,
            Self::Vua => 1.0,
            Self::Lon => 1.12,
            Self::RatLon => 1.25,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FontWeight {
    Manh,
    #[default]
    Thuong,
    Dam,
}

impl FontWeight {
    pub const fn delta(self) -> i32 {
        match self {
            Self::Manh => -100,
            Self::Thuong => 0,
            Self::Dam => 100,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotionFeel {
    #[default]
    Nay,
    Em,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotionSpeed {
    Cham,
    #[default]
    Vua,
    Nhanh,
}

impl MotionSpeed {
    pub const fn factor(self) -> f32 {
        match self {
            Self::Cham => 1.35,
            Self::Vua => 1.0,
            Self::Nhanh => 0.72,
        }
    }
}

/// Số nào hiện trên cụm Máy tính: `cpu`, `gpu`, `ram`. Thẻ của cụm luôn có đủ cả ba.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MachineBar {
    pub hien: Vec<String>,
}

impl Default for MachineBar {
    fn default() -> Self {
        Self { hien: vec!["cpu".into()] }
    }
}

/// Công cụ AI nào hiện trên cụm Hạn mức, theo [`crate::data::Tool::key`]. Trống là hai công cụ đầu tiên.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct QuotaBar {
    pub hien: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    #[default]
    Tren,
    Duoi,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ColorConfig {
    pub theo_ung_dung: bool,
    /// Màu nhấn dạng `#8ab4ff`. Trống là lấy theo hình nền.
    pub nhan: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DockConfig {
    pub phong_to: Magnify,
    pub giua_dong: bool,
    pub hien_ten: bool,
    pub tach_cua_so: bool,
    /// Dừng chuột trên app thì hiện hình các cửa sổ của nó.
    pub xem_truoc: bool,
}

impl Default for DockConfig {
    fn default() -> Self {
        Self { phong_to: Magnify::Lon, xem_truoc: true, giua_dong: false, hien_ten: false, tach_cua_so: false }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Magnify {
    #[default]
    Lon,
    Vua,
    Tat,
}

/// Độ nét bìa album động tải từ Apple Music.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverQuality {
    /// 360 px.
    TietKiem,
    /// 486 px.
    #[default]
    Vua,
    /// 768 px.
    Net,
}

impl CoverQuality {
    pub const fn height(self) -> u32 {
        match self {
            Self::TietKiem => 360,
            Self::Vua => 486,
            Self::Net => 768,
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::TietKiem => "tiet_kiem",
            Self::Vua => "vua",
            Self::Net => "net",
        }
    }
}

/// Ngôn ngữ giao diện, xem [`crate::lang`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    /// Tiếng Việt khi Windows có tiếng Việt trong danh sách ngôn ngữ, còn lại là tiếng Anh.
    #[default]
    TuDong,
    Vi,
    En,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlbumBackground {
    Tat,
    QuanhO,
    #[default]
    CaBang,
}

fn album_background<'de, D: serde::Deserializer<'de>>(d: D) -> Result<AlbumBackground, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Setting { Old(bool), Mode(AlbumBackground) }
    Ok(match Setting::deserialize(d)? {
        Setting::Old(false) => AlbumBackground::Tat,
        Setting::Old(true) => AlbumBackground::CaBang,
        Setting::Mode(mode) => mode,
    })
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MusicConfig {
    /// Lời bài hát chạy trên pill. Tên bài và ca sĩ được gửi tới LRCLIB để tìm lời.
    pub loi: bool,
    /// Hiện bìa album động từ Apple Music trong ô Nhạc.
    pub bia_dong: bool,
    #[serde(deserialize_with = "album_background")]
    pub nen_nhac: AlbumBackground,
    /// Độ nét bìa động: `"tiet_kiem"` (360), `"vua"` (486), `"net"` (768).
    pub do_net: CoverQuality,
}

impl Default for MusicConfig {
    fn default() -> Self {
        Self {
            loi: true,
            bia_dong: true,
            nen_nhac: AlbumBackground::CaBang,
            do_net: CoverQuality::Vua,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WeatherConfig {
    /// Tên nơi xem thời tiết, để hiện. Trống là chưa chọn.
    pub noi: String,
    pub vi_do: f64,
    pub kinh_do: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeekStart {
    #[default]
    ThuHai,
    ChuNhat,
}

impl WeekStart {
    /// Số ngày kể từ đầu tuần cho một thứ chuẩn (`0 = Thứ 2 .. 6 = Chủ nhật`).
    pub const fn offset(self, weekday_mon0: u8) -> u8 {
        let w = weekday_mon0 % 7;
        match self {
            Self::ThuHai => w,
            Self::ChuNhat => (w + 1) % 7,
        }
    }

    pub fn names(self) -> [&'static str; 7] {
        if crate::lang::english() {
            return match self {
                Self::ThuHai => ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
                Self::ChuNhat => ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"],
            };
        }
        match self {
            Self::ThuHai => ["T2", "T3", "T4", "T5", "T6", "T7", "CN"],
            Self::ChuNhat => ["CN", "T2", "T3", "T4", "T5", "T6", "T7"],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClockConfig {
    pub muoi_hai: bool,
    pub giay: bool,
    pub thu: bool,
    pub hai_dong: bool,
    pub ngay: DateStyle,
    pub mau: String,
}

impl Default for ClockConfig {
    fn default() -> Self {
        Self { muoi_hai: false, giay: false, thu: true, hai_dong: false, ngay: DateStyle::So, mau: String::new() }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DateStyle { #[default] So, Chu, Nam }

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CalendarConfig {
    pub nhac_som: u8,
    pub nhac_sat: u8,
    pub chuong: bool,
    /// Hiện ngày âm lịch.
    pub am_lich: bool,
    /// Ngày đầu tuần: `"thu_hai"` hoặc `"chu_nhat"`.
    pub dau_tuan: WeekStart,
    /// Tên các lịch đã nối. Địa chỉ của chúng là bí mật nên nằm trong Credential Manager.
    pub nguon: Vec<String>,
}

impl Default for CalendarConfig {
    fn default() -> Self {
        Self { nhac_som:5, nhac_sat:1, chuong:true, am_lich: true, dau_tuan: WeekStart::ThuHai, nguon: vec![] }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClocksConfig {
    /// Tên thành phố trong [`crate::widget::zones::CITIES`].
    pub noi: Vec<String>,
}

impl Default for ClocksConfig {
    fn default() -> Self {
        Self { noi: ["San Francisco", "London", "Tokyo"].map(str::to_string).into() }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MoneyConfig {
    pub tu: String,
    pub sang: String,
}

impl Default for MoneyConfig {
    fn default() -> Self {
        Self { tu: "USD".into(), sang: "VND".into() }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NewsConfig {
    /// Địa chỉ RSS hoặc Atom.
    pub nguon: Vec<String>,
}

impl Default for NewsConfig {
    fn default() -> Self {
        Self { nguon: vec!["https://hnrss.org/frontpage".into()] }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MailConfig {
    /// Địa chỉ hòm thư, ví dụ `"ten@gmail.com"` hoặc `"ten@congty.vn imap.congty.vn"`.
    /// Mật khẩu ứng dụng nằm trong Credential Manager, chủ là `thu`, khoá gồm địa chỉ thư và máy chủ.
    pub hop: Vec<String>,
    pub microsoft_client_id: Option<String>,
    pub google_client_id: Option<String>,
    pub google_client_secret: Option<String>,
}

impl MailConfig {
    // Chỉ là thông tin định danh ứng dụng Desktop. Chuỗi rỗng tắt cả mã có sẵn khi biên dịch.
    pub fn microsoft(&self) -> Option<&str> {
        self.microsoft_client_id.as_deref().or(option_env!("PILUNE_MICROSOFT_CLIENT_ID"))
            .map(str::trim).filter(|id| !id.is_empty())
    }

    pub fn google(&self) -> Option<(&str, &str)> {
        let id = self.google_client_id.as_deref().or(option_env!("PILUNE_GOOGLE_CLIENT_ID"))?.trim();
        let secret = self.google_client_secret.as_deref().or(option_env!("PILUNE_GOOGLE_CLIENT_SECRET"))?.trim();
        (!id.is_empty() && !secret.is_empty()).then_some((id, secret))
    }
}

/// Lệnh riêng trong tiện ích Nút nhanh.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct QuickConfig {
    /// Mỗi dòng dạng `Tên = lệnh`. `{du_an}` trong lệnh là thư mục của dự án đang mở.
    pub lenh: Vec<String>,
}

impl QuickConfig {
    /// Tên và lệnh. Dòng thiếu một trong hai thì bỏ qua.
    pub fn commands(&self) -> impl Iterator<Item = (&str, &str)> {
        let part = |l| str::split_once(l, '=').map(|(a, b): (&str, &str)| (a.trim(), b.trim()));
        self.lenh.iter().filter_map(move |l| part(l.as_str())).filter(|(a, b)| !a.is_empty() && !b.is_empty())
    }
}

/// Một phần chỉ có bật và tắt.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Switch {
    pub bat: bool,
}

impl Default for Switch {
    fn default() -> Self {
        Self { bat: true }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PortsConfig {
    /// Tên file exe hiện thêm trong Cổng dev.
    pub them: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SitesConfig {
    pub server: Vec<SiteConfig>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteConfig {
    pub ten: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CodeConfig {
    pub bat: bool,
    /// Tên app tính thêm vào thời gian code.
    pub app: Vec<String>,
}

impl Default for CodeConfig {
    fn default() -> Self {
        Self { bat: true, app: vec![] }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WallsConfig {
    /// Thư mục của nhóm "Của tôi". Trống là thư mục Ảnh của Windows.
    pub thu_muc: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DownloadsConfig {
    /// Thư mục lưu file tải về. Trống là thư mục Tải về của Windows.
    pub thu_muc: String,
    /// Bật thì liên kết http/https thường cũng giao cho hyperdownload khi đang chạy.
    pub qua_hyperdownload: bool,
}

fn default_true() -> bool {
    true
}

fn default_giay_tin() -> u8 {
    6
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PillConfig {
    pub ten: String,
    #[serde(default)]
    pub trang: Vec<PillPage>,
    /// Phân biệt người đã xoá trang lời với cấu hình cũ chưa có trang này.
    pub bo_trang_loi: bool,
    pub dang: Shape,
    pub mo_bang: OpenBy,
    /// Mép màn hình của pill.
    #[serde(default)]
    pub mep: PillEdge,
    /// Pill nằm khác mép với thanh thì luôn hiện và có chỗ riêng. Tắt thì nó đè lên app rồi tự thu vào mép.
    #[serde(default)]
    pub chua_cho: bool,
    /// Pill tự ẩn thì thu vào mép sau chừng này giây.
    #[serde(default = "default_hide")]
    pub an_sau: u8,
    /// Đang phát nhạc thì không thu vào.
    #[serde(default = "default_true")]
    pub giu_nhac: bool,
    /// Các ô trong bảng chính, theo thứ tự. Xem [`crate::app::App::tiles`].
    #[serde(default = "default_tiles")]
    pub o: Vec<String>,
    /// Hiện thẻ Hôm nay, là ô `lich` trong bảng chính.
    #[serde(default = "default_true")]
    pub hom_nay: bool,
    /// Thời gian một tin nằm trên pill (giây), 3 tới 15.
    #[serde(default = "default_giay_tin")]
    pub giay_tin: u8,
    /// Báo trên pill khi trình duyệt đang tải file và lúc tải xong.
    #[serde(default = "default_true")]
    pub tai_file: bool,
    /// Tắt banner của Windows để một tin chỉ hiện trên pill.
    #[serde(default = "default_true")]
    pub an_banner: bool,
    /// AppUserModelID hoặc tên app không được hiện thông báo trên pill.
    pub bo_qua_app: Vec<String>,
}

pub const MAX_PAGES: usize = 6;

#[derive(Clone, Default, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PillPage {
    pub ten: String,
    pub o: Vec<String>,
    /// Rỗng là lưới ô thông thường, "loi" dành cho lời bài hát.
    pub id: String,
}

fn default_hide() -> u8 {
    5
}

fn default_tiles() -> Vec<String> {
    [
        "nhac", "thoi_tiet", "agent", "du_an", "han_muc", "hen_gio", "tap_trung", "viec", "thong_bao", "cong_dev",
        "kho_tam", "ke", "bo_cuc", "thoi_gian_code", "server", "lich",
    ]
    .map(String::from)
    .into()
}

impl Default for PillConfig {
    fn default() -> Self {
        Self {
            dang: Shape::default(),
            mo_bang: OpenBy::default(),
            mep: PillEdge::default(),
            chua_cho: false,
            an_sau: default_hide(),
            giu_nhac: true,
            o: default_tiles(),
            ten: String::new(),
            trang: vec![PillPage { id: "loi".into(), ..Default::default() }],
            bo_trang_loi: false,
            hom_nay: true,
            giay_tin: default_giay_tin(),
            tai_file: true,
            an_banner: true,
            bo_qua_app: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PillEdge {
    #[default]
    TheoThanh,
    Tren,
    Duoi,
}

impl Config {
    pub fn bar_height_reserved(&self) -> f32 {
        let h = f32::from(self.thanh.chieu_cao);
        if self.pill.dang == Shape::Notch { h } else { h + f32::from(self.thanh.cach_mep.min(24)) + 4. }
    }

    /// Thanh nằm ở mép dưới màn hình.
    pub fn bar_below(&self) -> bool {
        self.thanh.vi_tri == Edge::Duoi
    }

    /// Pill nằm ở mép kia của màn hình, không ở giữa thanh.
    pub fn pill_apart(&self) -> bool {
        self.pill_below() != self.bar_below()
    }

    /// Pill tự thu vào mép khi không có gì mới. Nằm giữa thanh thì nó đi theo thanh.
    pub fn pill_hides(&self) -> bool {
        if self.pill_apart() { !self.pill.chua_cho } else { self.thanh.tu_an.enabled() }
    }

    /// Pill nằm ở mép dưới màn hình.
    pub fn pill_below(&self) -> bool {
        match self.pill.mep {
            PillEdge::TheoThanh => self.bar_below(),
            edge => edge == PillEdge::Duoi,
        }
    }
}

impl PillConfig {
    /// Thời gian một tin nằm trên pill theo mili giây (luôn kẹp trong 3 tới 15 giây).
    pub fn notice_ms(&self) -> crate::data::Ms {
        crate::data::Ms::from(self.giay_tin.clamp(3, 15)) * 1_000
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// Viên bo tròn cách mép trên 10 px.
    #[default]
    Noi,
    /// Dính mép trên như MacBook.
    Notch,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenBy {
    /// Trỏ chuột vào pill là bảng tự bung.
    #[default]
    ReChuot,
    /// Chỉ mở khi bấm.
    Bam,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct T3Config {
    pub enabled: bool,
}

pub const GROUP_PREFIX: &str = "nhom:";

pub fn group_key(index: usize) -> String {
    format!("{GROUP_PREFIX}{index}")
}

pub fn parse_group_key(key: &str) -> Option<usize> {
    key.strip_prefix(GROUP_PREFIX)?.parse().ok()
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppGroup {
    pub ten: String,
    pub app: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppsConfig {
    /// `None` là chưa chạy lần nào: chép từ taskbar của Windows.
    pub ghim: Option<Vec<String>>,
    /// Thứ tự các app và nhóm (`nhom:<số>`) trên thanh, gồm cả app chưa ghim.
    pub thu_tu: Vec<String>,
    /// Các nhóm app trên thanh.
    pub nhom: Vec<AppGroup>,
    /// App ẩn khỏi thanh (vẫn có trong Start và Alt+Tab).
    pub an: Vec<String>,
    /// Icon riêng theo `id = "tên file"` trong `%LOCALAPPDATA%\Pilune\icon\`.
    pub icon: BTreeMap<String, String>,
}

impl AppsConfig {
    /// Mọi mã app cần nạp tên và icon sẵn: app ghim và app trong các nhóm.
    pub fn meta_ids(&self) -> Vec<String> {
        let mut out = Vec::new();
        for id in self.ghim.iter().flatten().chain(self.nhom.iter().flat_map(|g| &g.app)) {
            if !id.is_empty() && !out.iter().any(|x| x == id) {
                out.push(id.clone());
            }
        }
        out
    }

    pub fn sanitize_groups(&mut self) {
        enum Outcome {
            Drop,
            Single(String),
            Keep(usize),
        }
        let mut seen_apps = std::collections::HashSet::new();
        let mut outcomes = Vec::with_capacity(self.nhom.len());
        let mut new_groups = Vec::with_capacity(self.nhom.len());
        let mut app_to_new_group = std::collections::HashMap::new();

        for mut g in std::mem::take(&mut self.nhom) {
            let mut cleaned = Vec::with_capacity(g.app.len());
            for id in g.app {
                if !id.is_empty() && seen_apps.insert(id.clone()) {
                    cleaned.push(id);
                }
            }
            g.ten = g.ten.trim().to_string();
            match cleaned.len() {
                0 => outcomes.push(Outcome::Drop),
                1 => outcomes.push(Outcome::Single(cleaned.pop().unwrap())),
                _ => {
                    let new_idx = new_groups.len();
                    for id in &cleaned {
                        app_to_new_group.insert(id.clone(), new_idx);
                    }
                    new_groups.push(AppGroup { ten: g.ten, app: cleaned });
                    outcomes.push(Outcome::Keep(new_idx));
                }
            }
        }
        self.nhom = new_groups;

        let mut explicit_groups = std::collections::HashSet::new();
        for tok in &self.thu_tu {
            if let Some(old_idx) = parse_group_key(tok)
                && let Some(Outcome::Keep(new_idx)) = outcomes.get(old_idx)
            {
                explicit_groups.insert(*new_idx);
            }
        }

        let mut new_order = Vec::with_capacity(self.thu_tu.len());
        let mut placed = std::collections::HashSet::new();
        for tok in std::mem::take(&mut self.thu_tu) {
            if let Some(rest) = tok.strip_prefix(GROUP_PREFIX) {
                if let Ok(old_idx) = rest.parse::<usize>() {
                    match outcomes.get(old_idx) {
                        Some(Outcome::Keep(new_idx)) => {
                            let key = group_key(*new_idx);
                            if placed.insert(key.clone()) {
                                new_order.push(key);
                            }
                        }
                        Some(Outcome::Single(app_id)) if placed.insert(app_id.clone()) => {
                            new_order.push(app_id.clone());
                        }
                        _ => {}
                    }
                }
                continue;
            }
            if let Some(&new_idx) = app_to_new_group.get(&tok) {
                if !explicit_groups.contains(&new_idx) {
                    let key = group_key(new_idx);
                    if placed.insert(key.clone()) {
                        new_order.push(key);
                    }
                }
                continue;
            }
            if !tok.is_empty() && placed.insert(tok.clone()) {
                new_order.push(tok);
            }
        }
        self.thu_tu = new_order;
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TerminalConfig {
    pub quan_tri: bool,
    pub bat: bool,
    pub phim: String,
    pub vo: String,
    pub cao: f32,
    pub chu: String,
    pub co_chu: u16,
}

impl Default for TerminalConfig {
    fn default() -> Self {
        Self {
            bat: true,
            quan_tri: false,
            phim: "win+`".into(),
            vo: String::new(),
            cao: 0.45,
            chu: "Cascadia Mono".into(),
            co_chu: 13,
        }
    }
}

impl TerminalConfig {
    pub fn hotkey(&self) -> u16 {
        if !self.bat { return 0; }
        match self.phim.to_ascii_uppercase().strip_prefix("WIN+").map(str::as_bytes) {
            Some(b"`") => 192,
            Some([key @ b'A'..=b'Z']) => u16::from(*key),
            _ => 0,
        }
    }
}

impl Config {
    pub fn pilune_terminal(&self) -> bool {
        self.terminal.bat && self.start.terminal == "pilune"
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StartConfig {
    pub terminal: String,
    /// `None` là chưa chạy lần nào: chép từ Start của Windows.
    pub ghim: Option<Vec<String>>,
    /// App ẩn khỏi danh sách "Tất cả" và tìm kiếm trong Start.
    pub an: Vec<String>,
    /// Trang chính của Start chỉ hiện app đã ghim, bỏ dự án và file gần đây.
    pub chi_ghim: bool,
    /// Thư mục chứa các dự án. Trống thì tự tìm từ lịch sử của VS Code và T3 Code.
    pub du_an: Vec<String>,
    /// Pilune nhận phím Win. Tắt thì Start của Windows mở như cũ.
    pub phim_win: bool,
    pub alt_tab: bool,
    pub alt_man_chuot: bool,
    pub alt_tre: u64,
    /// Địa chỉ tìm trên web, `{}` là từ khoá.
    pub web: String,
    pub cong_cu: Vec<String>,
}

pub const ENGINES: [(&str, &str, &str); 6] = [
    ("g", "Google", "https://www.google.com/search?q={}"),
    ("b", "Bing", "https://www.bing.com/search?q={}"),
    ("ddg", "DuckDuckGo", "https://duckduckgo.com/?q={}"),
    ("cc", "Cốc Cốc", "https://coccoc.com/search?query={}"),
    ("q", "Qwant", "https://www.qwant.com/?q={}"),
    ("k", "Kagi", "https://kagi.com/search?q={}"),
];

pub fn engine(line: &str) -> Option<(&str, &str, &str)> {
    let (prefix, rest) = line.trim().split_once(' ')?;
    let (name, url) = rest.trim().rsplit_once(' ')?;
    let host = url.strip_prefix("https://")?.split_once('/')?.0;
    (!host.is_empty() && !host.contains(['@', '{', '}', '\\']) && !url.contains(char::is_whitespace)
        && url.contains("{}") && !name.trim().is_empty() && !prefix.is_empty()
        && prefix.chars().all(char::is_alphanumeric)).then_some((prefix, name, url))
}

impl StartConfig {
    pub fn web_target<'a>(&'a self, query: &'a str) -> (&'a str, &'a str) {
        if let Some((p, q)) = query.strip_prefix('!').and_then(|s| s.split_once(' '))
            && !q.trim().is_empty()
            && let Some((_, _, url)) = ENGINES.into_iter().chain(self.cong_cu.iter().filter_map(|s| engine(s)))
                .find(|e| e.0.eq_ignore_ascii_case(p))
        {
            return (url, q.trim());
        }
        (&self.web, query)
    }
}

impl Default for StartConfig {
    fn default() -> Self {
        Self {
            terminal: "windows".into(),
            ghim: None,
            an: vec![],
            chi_ghim: false,
            du_an: vec![],
            phim_win: true,
            alt_tab: true,
            alt_man_chuot: false,
            alt_tre: 0,
            cong_cu: vec![],
            web: "https://www.google.com/search?q={}".into(),
        }
    }
}

/// Phím tắt bổ sung của Pilune.
/// Một công tắc cho mọi việc cần quyền quản trị. Tắt thì Windows hỏi quyền từng lần.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RightsConfig {
    pub quan_tri: bool,
}

impl RightsConfig {
    /// Chỉ lưu khi Windows đã cho phép cài hoặc gỡ trợ thủ.
    pub fn change(&mut self, enable: bool, approved: bool) -> Option<Edit> {
        if !approved { return None; }
        self.quan_tri = enable;
        Some(Edit::Put("quyen".into(), "quan_tri".into(), Value::Bool(enable)))
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct KeysConfig {
    /// Bỏ qua Win riêng lẻ khi ứng dụng đang dùng chiếm toàn màn hình.
    pub tat_win_khi_choi_game: bool,
    /// `Win+A` mở hoặc đóng Control Center.
    pub win_a: bool,
    /// `Win+B` mở bảng biểu tượng khay và đi bằng phím mũi tên.
    pub win_b: bool,
    /// `Win+V` mở kho tạm thay cho bảng clipboard của Windows.
    pub win_v: bool,
    /// `Win+N` mở thông báo của Pilune.
    pub win_n: bool,
    /// `Win+S` và `Win+Q` mở Start để tìm.
    pub win_s: bool,
    /// `Win+X` mở menu nhanh của nút Windows.
    pub win_x: bool,
    /// `Ctrl+Shift+Esc` mở Trình quản lý tác vụ của Pilune thay cho của Windows.
    pub ctrl_shift_esc: bool,
    /// Pilune nhận phím âm lượng và hiện mức trên pill thay cho ô của Windows.
    pub am_luong: bool,
}

impl Default for KeysConfig {
    fn default() -> Self {
        Self {
            tat_win_khi_choi_game: false,
            win_a: true,
            win_b: true,
            win_v: true,
            win_n: true,
            win_s: true,
            win_x: true,
            ctrl_shift_esc: true,
            am_luong: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapTool {
    #[default]
    Pilune,
    Windows,
}

/// Chụp màn hình tích hợp trong Pilune.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SnapConfig {
    pub tu_dat_ten: bool,
    /// `"pilune"` dùng chụp của Pilune, `"windows"` mở công cụ của Windows như trước.
    pub dung: SnapTool,
    /// Bật thì phím Print Screen mở chụp của Pilune qua hook đang có.
    pub phim_prtsc: bool,
    /// Phím tắt riêng để chụp, ví dụ `"Ctrl+Shift+S"`. Trống là tắt.
    pub phim: String,
    /// Thư mục lưu ảnh chụp. Trống là `Ảnh\Pilune`.
    pub thu_muc: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TrayConfig {
    pub an: Vec<String>,
    /// Khoá của icon luôn hiện trên thanh, theo thứ tự. `None` là chưa chạy lần nào.
    pub ghim: Option<Vec<String>>,
    /// Thứ tự các icon ẩn.
    pub thu_tu: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CleanConfig {
    /// Số thứ tự vùng, 1 tới 8, xem [`Zone::ALL`].
    pub vung: Vec<u8>,
    /// Tên file exe không bị dọn.
    pub loai_tru: Vec<String>,
    pub tu_don: bool,
    /// Khoá cũ, nay là `[quyen] quan_tri`. Giữ lại để đọc được file cấu hình đang có.
    pub khong_hoi_quyen: bool,
    /// Đặt chế độ tiết kiệm cho Start, Tìm kiếm và Widgets của Windows khi Pilune đang ẩn taskbar.
    pub windows_nam_im: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TaskMgrConfig {
    /// Ghi lịch sử CPU, RAM, ổ đĩa, GPU mỗi phút vào `%LOCALAPPDATA%\Pilune`. Tắt là dừng ghi hẳn.
    pub lich_su: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UpdateConfig {
    /// Mỗi ngày hỏi GitHub một lần, có bản mới thì tải ở nền và cài khi mở Pilune lần sau.
    pub tu_dong: bool,
}

impl Default for UpdateConfig {
    fn default() -> Self {
        Self { tu_dong: true }
    }
}

impl Default for TaskMgrConfig {
    fn default() -> Self {
        Self { lich_su: true }
    }
}

impl Default for CleanConfig {
    fn default() -> Self {
        Self {
            vung: vec![1, 2, 3, 6, 7, 8],
            loai_tru: vec![],
            tu_don: false,
            khong_hoi_quyen: false,
            windows_nam_im: false,
        }
    }
}

impl CleanConfig {
    pub fn zones(&self) -> Vec<Zone> {
        Zone::ALL.into_iter().filter(|z| self.vung.contains(&(*z as u8))).collect()
    }
}

/// Một thay đổi Pilune tự ghi vào file cấu hình. Phần còn lại của file, kể cả ghi chú, phải giữ nguyên.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    Page(crate::settings::Tab, page::PageReset, bool),
    PillPages { first: Vec<String>, pages: Vec<PillPage>, removed: Option<usize> },
    PinnedApps(Vec<String>),
    AppOrder(Vec<String>),
    AppGroups { groups: Vec<AppGroup>, order: Vec<String> },
    HiddenApps(Vec<String>),
    AppIcon(String, Option<String>),
    StartPins(Vec<String>),
    StartHidden(Vec<String>),
    Tray { pinned: Vec<String>, order: Vec<String> },
    CleanZones(Vec<u8>),
    AutoClean(bool),
    Sites(Vec<SiteConfig>),
    /// Một khoá bất kỳ, từ cửa sổ Cài đặt: tên mục, tên khoá, giá trị. Mục con viết `plugin.ten`.
    Put(String, String, Value),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Bool(bool),
    Text(String),
    Int(i64),
    Number(f64),
    List(Vec<String>),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    #[default]
    ClaudeCode,
    Codex,
    Khoa,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Api {
    #[default]
    Openai,
    Anthropic,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ChatConfig {
    pub bat: bool,
    pub phim: String,
    pub nguon: Provider,
    pub api: Api,
    pub dia_chi: String,
    pub model: String,
}
impl Default for ChatConfig {
    fn default() -> Self {
        Self {
            bat: false,
            phim: "Alt+C".into(),
            nguon: Provider::default(),
            api: Api::default(),
            dia_chi: String::new(),
            model: String::new(),
        }
    }
}

pub const DEFAULT: &str = "\
# File cấu hình của Pilune (%APPDATA%\\Pilune\\config.toml).
# Lưu file để áp dụng ngay. Nếu sửa sai, Pilune giữ bản cũ và báo dòng lỗi.
# Mọi thứ ở đây cũng chỉnh được trong cửa sổ Cài đặt: bấm phải vào pill rồi chọn Cài đặt.

[thanh]
# \"tren\" hoặc \"duoi\".
vi_tri = \"tren\"
# Màn hình phụ cũng có thanh.
man_phu = true
# Bấm góc phải thanh để hiện hoặc trả lại cửa sổ.
goc_desktop = true
# Khoảng hở thanh nổi theo px và độ đậm bóng theo phần trăm.
cach_mep = 10
bong = 18
# Mã màn hình đã băm, vẫn nhận số thứ tự tính từ 1.
an_man = []
# Ẩn riêng từng cụm, ví dụ [\"2:may_tinh\"].
an_cum = []
# Chỉ hiện ứng dụng trên màn hình chứa cửa sổ.
app_theo_man = false
# Thông báo trên tat_ca, chinh hoặc dang_dung.
tin_tren = \"tat_ca\"
# Khi app chiếm toàn màn hình: \"an\" (ẩn hẳn) hoặc \"cham_mep\" (chạm mép 300 ms thì trượt ra).
toan_man_hinh = \"an\"
# Tự ẩn: false hoặc true như trước, hoặc \"khong\", \"luon\", \"phong_to\", \"cham\".
tu_an = false
# Chờ ở mép trước khi hiện, theo mili giây.
tre_hien = 200
# Thời gian trượt theo phần trăm mặc định, 0 là tức thì.
truot = 100
# Lăn chỉnh âm lượng, giữ Ctrl chỉnh độ sáng, Shift chỉnh từng 1%.
lan_chuot = true
# Bấm đôi vào chỗ trống trên thanh.
bam_doi = \"khong\"
# Bấm giữa vào chỗ trống trên thanh.
bam_giua = \"khong\"
# Chiều cao thanh nổi, theo px ở 100%. Notch thấp hơn 2 px.
chieu_cao = 34
# Cỡ icon ứng dụng, tự thu khi thanh quá thấp.
co_icon = 22
# Biểu tượng đã ẩn ở cụm trạng thái.
an_trang_thai = []
# Cụm ở mỗi bên của pill, từ trái sang phải. Cụm trạng thái mặc định ở góc phải.
trai = [\"hinh_nen\", \"du_an\", \"may_tinh\", \"han_muc\"]
phai = [\"ung_dung\", \"github\"]

[giao_dien]
# Ngôn ngữ / Language: tu_dong (theo Windows), vi, en.
ngon_ngu = \"tu_dong\"
# Chủ đề giao diện: \"hinh_nen\" (mặc định), \"den_tuyen\", tên bộ có sẵn, \"kho:<id>\" hoặc \"rieng:<id>\".
chu_de = \"hinh_nen\"
# Chất liệu nền: \"theo_hinh_nen\", \"hinh_nen_dam\", \"kinh_mo\" hoặc \"mau_don\".
chat_lieu = \"theo_hinh_nen\"
# Chỉnh thêm màu nền trên và dưới (#RRGGBB), để trống là theo chủ đề.
nen_tren = \"\"
nen_duoi = \"\"
# Bo góc khung: \"vuong_van\", \"vua\" hoặc \"tron\".
bo_goc = \"vua\"
# Viền mảnh 1 px quanh các khung nổi.
vien_manh = false
# Ba mức của Kính mờ (0–100): độ mờ, độ phủ màu và độ đậm màu.
kinh_mo = 60
kinh_phu = 65
kinh_dam = 50
# Cỡ giao diện: \"nho\" (0,9), \"vua\" (1), \"lon\" (1,12), \"rat_lon\" (1,25).
co = \"vua\"
# Độ đậm chữ: \"manh\", \"thuong\", \"dam\".
chu = \"thuong\"
# Kiểu chuyển động: \"nay\" (lò xo) hoặc \"em\" (không nảy quá đích).
chuyen_dong = \"nay\"
# Tốc độ chuyển động: \"cham\", \"vua\", \"nhanh\".
toc_do = \"vua\"
# Giữ để đọc file cấu hình cũ (kinh = true tương đương chat_lieu = \"kinh_mo\").
kinh = false

[may_tinh]
# Số hiện trên cụm Máy tính: \"cpu\", \"gpu\", \"ram\". Bấm vào cụm thì thẻ vẫn có đủ.
hien = [\"cpu\"]

[han_muc]
# AI hiện trên cụm Hạn mức: \"claude\", \"codex\", \"antigravity\", \"opencode\". Để trống là hai AI đầu tiên.
hien = []

[mau]
# Đổi màu thanh theo icon ứng dụng ở trước trên từng màn hình.
theo_ung_dung = false
# Màu nhấn, ví dụ \"#8ab4ff\". Để trống là lấy theo hình nền.
nhan = \"\"

[dock]
# Bấm giữa để đóng cửa sổ dùng gần nhất thay vì mở thêm.
giua_dong = false
# Tên bên cạnh icon app đang mở khi đủ chỗ.
hien_ten = false
# Mỗi cửa sổ dùng một ô trên thanh.
tach_cua_so = false
# Icon phóng to theo chuột: \"lon\", \"vua\" hoặc \"tat\".
phong_to = \"lon\"
# Dừng chuột trên app thì hiện hình các cửa sổ của nó.
xem_truoc = true

[nhac]
# Lời bài hát chạy trên pill. Tên bài và ca sĩ được gửi tới lrclib.net để tìm lời.
loi = true
# Bìa album động từ Apple Music trong ô Nhạc.
bia_dong = true
# Bìa album làm nền: tat, quanh_o hoặc ca_bang.
nen_nhac = \"ca_bang\"
# Độ nét bìa động: \"tiet_kiem\" (360), \"vua\" (486), \"net\" (768).
do_net = \"vua\"

[dong_ho]
# Định dạng 12 giờ thay cho 24 giờ.
muoi_hai = false
# Hiện giây khi thanh đang nhìn thấy.
giay = false
# Thêm thứ trước ngày.
thu = true
# Giờ ở trên, ngày ở dưới.
hai_dong = false
# Kiểu ngày: so, chu hoặc nam.
ngay = \"so\"
# Mẫu ngày riêng: %a thứ, %d ngày, %m tháng, %Y năm.
mau = \"\"

[lich]
# Hiện ngày âm lịch trong thẻ Lịch.
am_lich = true
# Ngày đầu tuần: \"thu_hai\" hoặc \"chu_nhat\".
dau_tuan = \"thu_hai\"

[pill]
# Dáng thanh: \"noi\" (viên nổi) hoặc \"notch\" (dính liền mép màn hình kiểu MacBook).
dang = \"noi\"
# Cách mở bảng chính: \"re_chuot\" (trỏ chuột vào pill) hoặc \"bam\" (chỉ mở khi bấm).
mo_bang = \"re_chuot\"
# Mép màn hình của pill: \"theo_thanh\" (nằm giữa thanh), \"tren\" hoặc \"duoi\".
mep = \"theo_thanh\"
# Khi pill nằm khác mép với thanh: false thì nó hiện đè lên app rồi tự thu vào mép, chạm mép để hiện lại;
# true thì nó luôn hiện và có chỗ riêng, cửa sổ phóng to không bị che.
chua_cho = false
# Thu vào mép sau chừng này giây, từ 2 tới 60.
an_sau = 5
# Đang phát nhạc thì pill luôn hiện, nhạc dừng mới thu vào.
giu_nhac = true
# Các ô trong bảng chính, theo thứ tự. Ngoài tên tiện ích và plugin còn có: nhac, agent, thong_bao, bo_cuc.
# Ô chưa có gì để hiện thì tự ẩn.
o = [\"nhac\", \"thoi_tiet\", \"agent\", \"du_an\", \"han_muc\", \"hen_gio\", \"tap_trung\", \"viec\", \"thong_bao\", \"cong_dev\", \"kho_tam\", \"ke\", \"bo_cuc\", \"thoi_gian_code\", \"server\", \"lich\"]
# Hiện thẻ Hôm nay, là ô \"lich\" trong bảng chính.
hom_nay = true
# Thời gian một tin nằm trên pill (giây), từ 3 tới 15.
giay_tin = 6
# Báo trên pill khi trình duyệt đang tải file và lúc tải xong.
tai_file = true
# Tắt banner thông báo của Windows để một tin chỉ hiện trên pill. Vẫn có tiếng và danh sách thông báo.
an_banner = true
# AppUserModelID hoặc tên app không hiện thông báo trên pill.
bo_qua_app = []

# Trang 2 mặc định hiện lời. Đặt bo_trang_loi = true để bỏ trang mặc định.
# Tối đa 5 trang sau trang chính. Một ô chỉ nằm ở một trang.
# [[pill.trang]]
# id = \"loi\"
#
# [[pill.trang]]
# ten = \"Máy tính\"
# o = [\"may_tinh\", \"mang\", \"o_dia\"]

[t3code]
# Bật để đọc hạn mức AI và trạng thái agent từ T3 Code.
enabled = false

[ung_dung]
# Danh sách app ghim trên thanh (AppUserModelID hoặc đường dẫn exe viết thường).
# Bỏ ghi khoá này ở lần chạy đầu để Pilune tự chép từ taskbar của Windows.
# ghim = []
# Thứ tự các app và nhóm (nhom:0, nhom:1, ...) trên thanh, gồm cả app chưa ghim.
thu_tu = []
# Các nhóm app trên thanh, ví dụ: nhom = [{ ten = \"Làm việc\", app = [\"code\", \"terminal\"] }]
nhom = []
# App ẩn khỏi thanh (vẫn có trong Start và Alt+Tab).
an = []

[ung_dung.icon]
# Icon riêng theo từng app (tên file trong %LOCALAPPDATA%\\Pilune\\icon\\).

[terminal]
quan_tri = false
# Bật terminal trượt và phím mở nhanh (Win kèm dấu huyền hoặc một chữ cái).
bat = true
phim = \"win+`\"
# Trống chọn PowerShell 7 hoặc Windows PowerShell. Có thể chọn cmd, git-bash, wsl.
vo = \"\"
# Phần chiều cao màn hình, tên phông và cỡ chữ.
cao = 0.45
chu = \"Cascadia Mono\"
co_chu = 13

[start]
# Mở Terminal từ Dự án và Start bằng windows hoặc pilune.
terminal = \"windows\"
# App ghim trong Start. Bỏ ghi ở lần chạy đầu để lấy từ Start của Windows.
# ghim = []
# App ẩn khỏi danh sách và tìm kiếm trong Start.
an = []
# Bật để trang chính của Start chỉ hiện app đã ghim, bỏ dự án và file gần đây.
chi_ghim = false
# Thư mục chứa các dự án. Để trống thì Pilune tự tìm từ lịch sử của VS Code và T3 Code.
du_an = []
# Phím Win mở Start của Pilune. Tắt thì mở Start của Windows.
phim_win = true
# Alt+Tab của Pilune.
alt_tab = true
# Chỉ liệt kê cửa sổ trên màn hình có chuột khi bắt đầu Alt+Tab.
alt_man_chuot = false
# Độ trễ hiện bảng Alt+Tab, theo mili giây.
alt_tre = 0
# Mỗi dòng gồm tiền tố, tên và địa chỉ HTTPS có {}.
cong_cu = []
# Địa chỉ tìm trên web, {} là từ khoá.
web = \"https://www.google.com/search?q={}\"

[quyen]
# Phím tắt trong game chạy quyền quản trị, đóng app quản trị và dọn RAM sâu mà không hỏi lại.
# Bật từ Cài đặt để Windows hỏi quyền cài trợ thủ.
quan_tri = false

[phim]
# Chặn Win riêng lẻ khi ứng dụng đang dùng chiếm toàn màn hình.
tat_win_khi_choi_game = false
# Win+A mở hoặc đóng Control Center.
win_a = true
# Win+B mở bảng biểu tượng khay để đi bằng phím mũi tên.
win_b = true
# Win+V mở kho tạm của Pilune thay cho bảng clipboard của Windows. Cần bật [kho_tam].
win_v = true
# Win+N mở thông báo của Pilune.
win_n = true
# Win+S và Win+Q mở Start để tìm.
win_s = true
# Win+X mở menu nhanh của nút Windows.
win_x = true
# Ctrl+Shift+Esc mở Trình quản lý tác vụ của Pilune thay cho của Windows.
ctrl_shift_esc = true
# Phím âm lượng do Pilune nhận và hiện mức trên pill thay cho ô của Windows.
am_luong = true

[tro_chuyen]
# Tắt sẵn. Phím trống để bỏ phím tắt. Nguồn: claude_code, codex hoặc khoa.
bat = false
phim = \"Alt+C\"
nguon = \"claude_code\"
# Khi dùng khoá: openai hoặc anthropic, địa chỉ HTTPS đầy đủ và tên model.
api = \"openai\"
dia_chi = \"\"
model = \"\"

[chup]
# Công cụ chụp màn hình: \"pilune\" hoặc \"windows\".
dung = \"pilune\"
# Bật thì phím Print Screen mở chụp của Pilune.
phim_prtsc = false
# Phím tắt mở chụp, ví dụ \"Ctrl+Shift+S\". Để trống là tắt.
phim = \"\"
# Thư mục lưu ảnh chụp. Để trống là Ảnh\\Pilune.
thu_muc = \"\"

[khay]
# Icon ẩn cả khỏi bảng khay, có thể hiện lại trong Ứng dụng.
an = []
# Khoá của các icon khay luôn hiện trên thanh. Bỏ ghi ở lần chạy đầu để lấy từ Windows.
# ghim = []
# Thứ tự các icon ẩn trong khay.
thu_tu = []

[don_may]
# Số ngày dự án không hoạt động, thư mục loại trừ và các lựa chọn khác mặc định.
ngay_du_an = 30
bo_qua = []
chon = []

[don_ram]
# Các vùng dọn RAM (1 tới 8). Vùng 4 và 5 tắt mặc định vì có thể làm máy khựng.
vung = [1, 2, 3, 6, 7, 8]
# Tên file exe bỏ qua khi dọn vùng 1.
loai_tru = []
# Tự dọn khi RAM vượt 90% (luôn bỏ qua vùng 4 và 5).
tu_don = false
# Đặt chế độ tiết kiệm cho Start, Tìm kiếm và Widgets của Windows khi Pilune đang ẩn taskbar.
windows_nam_im = false

[github]
# Cần có lệnh gh đã đăng nhập.
bat = true

[cong_dev]
# Tên file exe hiện thêm trong Cổng dev, ngoài node, python, java, postgres và các công cụ quen thuộc.
them = []

[theo_doi]
# Server cần theo dõi, mỗi phút hỏi một lần. Ví dụ:
# server = [{ ten = \"api\", url = \"https://api.example.com/health\" }]
server = []

[kho_tam]
# Nhớ 30 mục vừa chép trong RAM; mục đã ghim (tối đa 50 đoạn chữ) lưu mã hoá trên máy này.
bat = true

[thoi_gian_code]
bat = true
# Tên app tính thêm vào thời gian code.
app = []

[thoi_gian_may]
# Đếm mỗi app được dùng bao lâu. Chỉ lưu tên app và số giây trên máy này, giữ tám ngày.
bat = true

[hinh_nen]
# Thư mục ảnh của nhóm Của tôi. Để trống là thư mục Ảnh của Windows.
thu_muc = \"\"

[tai_xuong]
# Thư mục lưu file tải về. Để trống là thư mục Tải về của Windows.
thu_muc = \"\"
# Bật để giao cả liên kết thường cho hyperdownload khi chương trình đang chạy.
qua_hyperdownload = false

[tac_vu]
# Ghi lịch sử CPU, RAM, ổ đĩa, GPU mỗi phút trong tối đa 30 ngày. Chỉ lưu tên app và số liệu trên máy này.
lich_su = true

[cap_nhat]
# Mỗi ngày hỏi GitHub một lần. Có bản mới thì tải ở nền và cài khi mở Pilune lần sau.
tu_dong = true
";

/// Đọc cấu hình từ chuỗi TOML. Mọi lỗi đều kèm số dòng để báo trên pill.
pub fn parse(text: &str) -> Result<Config, String> {
    let src = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut cfg = toml_edit::de::from_str::<Config>(src).map_err(|err| {
        let line = err
            .span()
            .map(|r| line_of(src, r.start))
            .or_else(|| find_unknown_field_line(src, err.message()))
            .unwrap_or(1);
        crate::tf!("dòng {line}: {}", "line {line}: {}", err.message())
    })?;
    let mut keys = std::collections::HashSet::new();
    cfg.thu.hop.retain(|entry| keys.insert(crate::widget::mail::entry_key(entry)));
    let t = &cfg.terminal;
    if !matches!(cfg.start.terminal.as_str(), "windows" | "pilune")
        || !matches!(t.vo.as_str(), "" | "cmd" | "git-bash" | "wsl")
        || !(0.15..=0.9).contains(&t.cao) || !(8..=40).contains(&t.co_chu)
        || t.chu.trim().is_empty() || t.chu.contains(char::is_control)
        || (t.bat && t.hotkey() == 0)
    {
        return Err(crate::t!("Kiểm tra vỏ, phím Win, phông, cỡ chữ (8–40), chiều cao (0.15–0.9) và cách mở terminal.", "Check shell, Win key, font, size (8–40), height (0.15–0.9) and terminal command.").into());
    }
    cfg.thanh.chieu_cao = cfg.thanh.chieu_cao.clamp(30, 50);
    cfg.thanh.co_icon = cfg.thanh.co_icon.clamp(16, 32);
    cfg.thanh.tre_hien = cfg.thanh.tre_hien.min(5000);
    cfg.thanh.truot = cfg.thanh.truot.min(300);
    cfg.pill.trang.truncate(MAX_PAGES - 1);
    let mut lyrics = false;
    cfg.pill.trang.retain(|p| p.id.is_empty() || (p.id == "loi" && !std::mem::replace(&mut lyrics, true)));
    if lyrics {
        cfg.pill.bo_trang_loi = false;
    } else if !cfg.pill.bo_trang_loi && cfg.pill.trang.len() < MAX_PAGES - 1 {
        cfg.pill.trang.insert(0, PillPage { id: "loi".into(), ..Default::default() });
    }
    cfg.pill.giay_tin = cfg.pill.giay_tin.clamp(3, 15);
    cfg.giao_dien.kinh_mo = cfg.giao_dien.kinh_mo.min(100);
    cfg.giao_dien.kinh_phu = cfg.giao_dien.kinh_phu.min(100);
    cfg.giao_dien.kinh_dam = cfg.giao_dien.kinh_dam.min(100);
    // File cấu hình cũ chỉ có `kinh = true` thì tự hiểu thành chất liệu Kính mờ.
    if cfg.giao_dien.kinh && cfg.giao_dien.chat_lieu == Material::TheoHinhNen {
        cfg.giao_dien.chat_lieu = Material::KinhMo;
    }
    cfg.ung_dung.sanitize_groups();
    Ok(cfg)
}

/// Sửa một mục trong chuỗi TOML mà giữ nguyên ghi chú, thứ tự và các khoá lạ.
pub fn edit(text: &str, e: &Edit) -> Result<String, String> {
    let (bom, src) = match text.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", text),
    };
    let mut doc = src.parse::<toml_edit::DocumentMut>().map_err(|err| {
        let line = err.span().map(|r| line_of(src, r.start)).unwrap_or(1);
        crate::tf!("dòng {line}: {}", "line {line}: {}", err.message())
    })?;

    match e {
        Edit::Page(tab, backup, undo) => backup.apply(&mut doc, *tab, *undo)?,
        Edit::PillPages { first, pages, removed } => {
            let pill = table_mut(&mut doc, "pill")?;
            // Khi chỉ đổi tên hay thêm trang, giữ cả ghi chú giữa các phần tử của mảng cũ.
            let update_tiles = |t: &mut toml_edit::Table, ids: &[String]| {
                let same = t.get("o").and_then(toml_edit::Item::as_array).is_some_and(|arr| {
                    arr.iter().map(toml_edit::Value::as_str).eq(ids.iter().map(|s| Some(s.as_str())))
                });
                if !same {
                    set_value(t, "o", str_array(ids));
                }
            };
            update_tiles(pill, first);
            let mut tables = pill.remove("trang").and_then(|i| i.into_array_of_tables().ok()).unwrap_or_default();
            // Khớp chỉ số với trang mặc định vừa chèn khi đọc file cũ, giữ ghi chú theo đúng trang.
            let implicit = tables.len() < MAX_PAGES - 1
                && pill.get("bo_trang_loi").and_then(toml_edit::Item::as_bool) != Some(true)
                && !tables.iter().any(|t| t.get("id").and_then(toml_edit::Item::as_str) == Some("loi"));
            if implicit {
                let mut first = toml_edit::Table::new();
                if let Some(pos) = tables.get(0).and_then(toml_edit::Table::position) {
                    first.set_position(pos);
                }
                tables = std::iter::once(first).chain(tables).collect();
            }
            if pages.iter().any(|p| p.id == "loi") {
                pill.remove("bo_trang_loi");
            } else {
                set_value(pill, "bo_trang_loi", true.into());
            }
            if let Some(i) = *removed && i < tables.len() {
                tables.remove(i);
            }
            for (i, page) in pages.iter().enumerate() {
                if i == tables.len() {
                    tables.push(toml_edit::Table::new());
                }
                let table = tables.get_mut(i).unwrap();
                set_value(table, "ten", page.ten.as_str().into());
                update_tiles(table, &page.o);
                if page.id.is_empty() {
                    table.remove("id");
                } else {
                    set_value(table, "id", page.id.as_str().into());
                }
            }
            while tables.len() > pages.len() {
                tables.remove(tables.len() - 1);
            }
            if !tables.is_empty() {
                pill.insert("trang", toml_edit::Item::ArrayOfTables(tables));
            }
        }
        Edit::PinnedApps(apps) => {
            let t = table_mut(&mut doc, "ung_dung")?;
            set_value(t, "ghim", str_array(apps));
        }
        Edit::AppOrder(order) => {
            let t = table_mut(&mut doc, "ung_dung")?;
            set_value(t, "thu_tu", str_array(order));
        }
        Edit::AppGroups { groups, order } => {
            let rows = groups.iter().map(|g| {
                let mut row = toml_edit::InlineTable::new();
                row.insert("ten", g.ten.as_str().into());
                row.insert("app", str_array(&g.app));
                row
            });
            let t = table_mut(&mut doc, "ung_dung")?;
            set_value(t, "nhom", toml_edit::Value::Array(toml_edit::Array::from_iter(rows)));
            set_value(t, "thu_tu", str_array(order));
        }
        Edit::HiddenApps(hidden) => {
            let t = table_mut(&mut doc, "ung_dung")?;
            set_value(t, "an", str_array(hidden));
        }
        Edit::AppIcon(id, file) => {
            let t = table_mut(&mut doc, "ung_dung")?;
            match file {
                Some(file) => {
                    let item = t.entry("icon").or_insert_with(|| toml_edit::Item::Table(toml_edit::Table::new()));
                    let icons = as_table(item).ok_or_else(|| crate::t!("mục [ung_dung.icon] không phải bảng", "[ung_dung.icon] must be a table").to_string())?;
                    set_value(icons, id, file.as_str().into());
                }
                None => {
                    if let Some(icons) = t.get_mut("icon").and_then(as_table) {
                        icons.remove(id);
                    }
                }
            }
        }
        Edit::StartPins(apps) => {
            let t = table_mut(&mut doc, "start")?;
            set_value(t, "ghim", str_array(apps));
        }
        Edit::StartHidden(apps) => {
            let t = table_mut(&mut doc, "start")?;
            set_value(t, "an", str_array(apps));
        }
        Edit::Tray { pinned, order } => {
            let t = table_mut(&mut doc, "khay")?;
            set_value(t, "ghim", str_array(pinned));
            set_value(t, "thu_tu", str_array(order));
        }
        Edit::CleanZones(zones) => {
            let t = table_mut(&mut doc, "don_ram")?;
            set_value(t, "vung", u8_array(zones));
        }
        Edit::AutoClean(on) => {
            let t = table_mut(&mut doc, "don_ram")?;
            set_value(t, "tu_don", toml_edit::Value::from(*on));
        }
        Edit::Sites(list) => {
            let rows = list.iter().map(|s| {
                let mut row = toml_edit::InlineTable::new();
                row.insert("ten", s.ten.as_str().into());
                row.insert("url", s.url.as_str().into());
                row
            });
            let t = table_mut(&mut doc, "theo_doi")?;
            set_value(t, "server", toml_edit::Value::Array(toml_edit::Array::from_iter(rows)));
        }
        Edit::Put(section, key, value) => {
            let value = match value {
                Value::Bool(v) => (*v).into(),
                Value::Text(v) => v.as_str().into(),
                Value::Int(v) => (*v).into(),
                Value::Number(v) => (*v).into(),
                Value::List(v) => str_array(v),
            };
            let (first, rest) = section.split_once('.').map_or((section.as_str(), None), |(a, b)| (a, Some(b)));
            let mut t = table_mut(&mut doc, first)?;
            if let Some(name) = rest {
                t.set_implicit(true);
                let item = t.entry(name).or_insert_with(|| toml_edit::Item::Table(toml_edit::Table::new()));
                t = as_table(item).ok_or_else(|| crate::tf!("mục [{section}] không phải bảng", "[{section}] must be a table"))?;
            }
            set_value(t, key, value);
        }
    }

    Ok(format!("{bom}{doc}"))
}

/// Kết quả xuất cấu hình sang máy khác (`.pilune`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportReport {
    /// Nội dung TOML đã bỏ thông tin riêng của máy hiện tại.
    pub toml: String,
    /// Danh sách các mục đã bỏ khi xuất để báo rõ cho người dùng.
    pub stripped: Vec<String>,
}

impl ExportReport {
    /// Tóm tắt gọn những gì đã bỏ để hiện ngay trên trang Giới thiệu.
    pub fn summary(&self) -> String {
        if self.stripped.is_empty() {
            crate::t!("Đã xuất cấu hình. Khoá bí mật nằm trong Credential Manager nên không có trong file xuất.", "Settings exported. Secrets stay in Credential Manager.").into()
        } else {
            crate::tf!(
                "Đã xuất cấu hình. Đã bỏ: {}. Khoá bí mật trong Credential Manager không được xuất.", "Settings exported. Skipped: {}. Secrets stay in Credential Manager.",
                self.stripped.join(", ")
            )
        }
    }
}

/// Chuỗi là đường dẫn tuyệt đối gắn với máy này (ổ đĩa hoặc UNC), không phải AUMID hay `%LOCALAPPDATA%`.
fn is_machine_path(s: &str) -> bool {
    let b = s.as_bytes();
    s.starts_with("\\\\")
        || s.starts_with('/')
        || (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/'))
}

/// Lọc bỏ các phần tử là đường dẫn tuyệt đối của máy này trong một mảng TOML. Trả `true` nếu có bỏ bớt.
fn strip_paths_in_array(doc: &mut toml_edit::DocumentMut, section: &str, key: &str) -> bool {
    let Some(table) = doc.get_mut(section).and_then(as_table) else { return false };
    let Some(arr) = table.get_mut(key).and_then(|i| i.as_array_mut()) else { return false };
    let before = arr.len();
    arr.retain(|v| v.as_str().is_none_or(|s| !is_machine_path(s)));
    arr.len() != before
}

/// Tạo bản TOML mang sang máy khác: bỏ địa chỉ thư, lịch đã nối, thư mục riêng, icon riêng và đường dẫn ổ đĩa.
pub fn export_portable(text: &str) -> Result<ExportReport, String> {
    // Kiểm tra bản gốc bằng đúng bộ đọc cấu hình trước khi xuất.
    parse(text)?;
    let (bom, src) = match text.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", text),
    };
    let mut doc = src.parse::<toml_edit::DocumentMut>().map_err(|err| {
        let line = err.span().map(|r| line_of(src, r.start)).unwrap_or(1);
        crate::tf!("dòng {line}: {}", "line {line}: {}", err.message())
    })?;
    let mut stripped = Vec::new();

    if let Some(t) = doc.get_mut("thu").and_then(as_table) {
        for key in ["microsoft_client_id", "google_client_id", "google_client_secret"] {
            t.remove(key);
        }
    }
    if let Some(t) = doc.get_mut("thu").and_then(as_table)
        && t.get("hop").and_then(|i| i.as_array()).is_some_and(|a| !a.is_empty())
    {
        set_value(t, "hop", str_array(&[]));
        stripped.push(crate::t!("địa chỉ thư ([thu].hop)", "email addresses ([thu].hop)").into());
    }

    if let Some(t) = doc.get_mut("lich").and_then(as_table)
        && t.get("nguon").and_then(|i| i.as_array()).is_some_and(|a| !a.is_empty())
    {
        set_value(t, "nguon", str_array(&[]));
        stripped.push(crate::t!("lịch đã nối ([lich].nguon)", "linked calendars ([lich].nguon)").into());
    }

    for (section, name) in [("hinh_nen", crate::t!("hình nền", "wallpapers")), ("chup", crate::t!("ảnh chụp", "screenshots")), ("tai_xuong", crate::t!("file tải xuống", "downloads"))] {
        if let Some(t) = doc.get_mut(section).and_then(as_table)
            && t.get("thu_muc").and_then(|i| i.as_str()).is_some_and(|s| !s.trim().is_empty())
        {
            set_value(t, "thu_muc", "".into());
            stripped.push(crate::tf!("thư mục {name} ([{section}].thu_muc)", "{name} folder ([{section}].thu_muc)"));
        }
    }

    if let Some(t) = doc.get_mut("start").and_then(as_table)
        && t.get("du_an").and_then(|i| i.as_array()).is_some_and(|a| !a.is_empty())
    {
        set_value(t, "du_an", str_array(&[]));
        stripped.push(crate::t!("thư mục dự án ([start].du_an)", "project folder ([start].du_an)").into());
    }

    if let Some(t) = doc.get_mut("ung_dung").and_then(as_table)
        && let Some(icons) = t.get_mut("icon").and_then(as_table)
        && !icons.is_empty()
    {
        icons.clear();
        stripped.push(crate::t!("icon riêng của app ([ung_dung.icon])", "custom app icons ([ung_dung.icon])").into());
    }

    let mut dropped_app_paths = false;
    for (sec, key) in [
        ("ung_dung", "ghim"),
        ("ung_dung", "thu_tu"),
        ("ung_dung", "an"),
        ("start", "ghim"),
        ("start", "an"),
    ] {
        dropped_app_paths |= strip_paths_in_array(&mut doc, sec, key);
    }
    if let Some(t) = doc.get_mut("ung_dung").and_then(as_table) {
        if let Some(arr) = t.get_mut("nhom").and_then(|i| i.as_array_mut()) {
            for v in arr.iter_mut() {
                if let Some(tbl) = v.as_inline_table_mut()
                    && let Some(apps) = tbl.get_mut("app").and_then(|i| i.as_array_mut())
                {
                    let before = apps.len();
                    apps.retain(|x| x.as_str().is_none_or(|s| !is_machine_path(s)));
                    dropped_app_paths |= apps.len() != before;
                }
            }
        } else if let Some(arr) = t.get_mut("nhom").and_then(|i| i.as_array_of_tables_mut()) {
            for tbl in arr.iter_mut() {
                if let Some(apps) = tbl.get_mut("app").and_then(|i| i.as_array_mut()) {
                    let before = apps.len();
                    apps.retain(|x| x.as_str().is_none_or(|s| !is_machine_path(s)));
                    dropped_app_paths |= apps.len() != before;
                }
            }
        }
    }
    if dropped_app_paths {
        stripped.push(crate::t!("đường dẫn app riêng trên máy này ([ung_dung], [start])", "local app paths ([ung_dung], [start])").into());
    }

    if let Some(plugins) = doc.get_mut("plugin").and_then(as_table) {
        let mut dropped_plugin_paths = false;
        for (_, item) in plugins.iter_mut() {
            if let Some(sub) = as_table(item) {
                for (_, val) in sub.iter_mut() {
                    if val.as_str().is_some_and(is_machine_path) {
                        *val = toml_edit::Item::Value("".into());
                        dropped_plugin_paths = true;
                    }
                }
            }
        }
        if dropped_plugin_paths {
            stripped.push(crate::t!("đường dẫn riêng trong cài đặt plugin ([plugin])", "local paths in plugin settings ([plugin])").into());
        }
    }

    let toml = format!("{bom}{doc}");
    parse(&toml)?;
    Ok(ExportReport { toml, stripped })
}

fn line_of(text: &str, byte_offset: usize) -> usize {
    let end = byte_offset.min(text.len());
    text[..end].bytes().filter(|&b| b == b'\n').count() + 1
}

/// Dự phòng khi lỗi từ `serde` (`deny_unknown_fields`) không trả về vị trí trong file.
fn find_unknown_field_line(src: &str, msg: &str) -> Option<usize> {
    let rest = msg.strip_prefix("unknown field `")?;
    let field = rest.split('`').next()?;
    for (i, line) in src.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            continue;
        }
        if let Some(after) = trimmed.strip_prefix(field) {
            let after = after.trim_start();
            if after.starts_with('=') || after.starts_with('.') {
                return Some(i + 1);
            }
        }
        if trimmed == format!("[{field}]") || trimmed.starts_with(&format!("[{field}.")) {
            return Some(i + 1);
        }
    }
    None
}

fn table_mut<'a>(doc: &'a mut toml_edit::DocumentMut, name: &str) -> Result<&'a mut toml_edit::Table, String> {
    if !doc.contains_key(name) {
        doc.insert(name, toml_edit::Item::Table(toml_edit::Table::new()));
    }
    doc.get_mut(name).and_then(as_table).ok_or_else(|| crate::tf!("mục [{name}] không phải bảng", "[{name}] must be a table"))
}

/// Bảng để sửa. Bảng viết gọn trên một dòng (`thoi_tiet = { noi = "Huế" }`) được đổi thành bảng thường.
fn as_table(item: &mut toml_edit::Item) -> Option<&mut toml_edit::Table> {
    if item.is_inline_table() {
        *item = toml_edit::Item::Table(std::mem::take(item).into_table().ok()?);
    }
    item.as_table_mut()
}

fn set_value(table: &mut toml_edit::Table, key: &str, mut val: toml_edit::Value) {
    if let Some(toml_edit::Item::Value(existing)) = table.get_mut(key) {
        // Giữ nguyên khoảng trắng và ghi chú cuối dòng đang gắn trên giá trị cũ.
        *val.decor_mut() = existing.decor().clone();
        *existing = val;
    } else {
        table.insert(key, toml_edit::Item::Value(val));
    }
}

fn str_array(items: &[String]) -> toml_edit::Value {
    toml_edit::Value::Array(toml_edit::Array::from_iter(items.iter().map(String::as_str)))
}

fn u8_array(items: &[u8]) -> toml_edit::Value {
    toml_edit::Value::Array(toml_edit::Array::from_iter(items.iter().map(|&n| i64::from(n))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn don_ram_windows_nam_im_defaults_false_and_keeps_old_config_valid() {
        assert!(!Config::default().don_ram.windows_nam_im);
        assert!(!parse("[don_ram]\ntu_don = true\n").unwrap().don_ram.windows_nam_im);
        assert!(!parse(DEFAULT).unwrap().don_ram.windows_nam_im);
        assert!(DEFAULT.contains("windows_nam_im = false"));
        let edited = edit(DEFAULT, &Edit::Put("don_ram".into(), "windows_nam_im".into(), Value::Bool(true))).unwrap();
        assert!(parse(&edited).unwrap().don_ram.windows_nam_im);
    }

    #[test]
    fn terminal_defaults_and_choices(){
        let old=parse("[start]\nphim_win = false").unwrap();
        assert_eq!(old.start.terminal,"windows");
        assert_eq!(old.terminal.phim,"win+\x60");
        assert_eq!(old.terminal.hotkey(),192);
        assert_eq!(parse(DEFAULT).unwrap().terminal,old.terminal);
        let c=parse("[terminal]\nvo='cmd'\nphim='win+t'\ncao=0.6\nco_chu=16\n[start]\nterminal='pilune'").unwrap();
        assert!(!c.terminal.quan_tri);
        assert!(parse("[terminal]\nquan_tri=true").unwrap().terminal.quan_tri);
        assert_eq!(c.terminal.hotkey(),84);
        assert_eq!(c.start.terminal,"pilune");
        assert!(parse("[terminal]\nvo='cmd /c echo'").is_err());
        assert!(parse("[terminal]\ncao=nan").is_err());
        assert!(parse("[terminal]\nla=true").is_err());
    }
    #[test]
    fn the_pill_follows_the_bar_unless_it_has_its_own_edge() {
        let edges = |text: &str| parse(text).map(|c| (c.bar_below(), c.pill_below())).unwrap();
        assert_eq!(edges(""), (false, false));
        assert_eq!(edges(DEFAULT), (false, false));
        assert_eq!(edges("[thanh]\nvi_tri = \"duoi\"\n"), (true, true));
        assert_eq!(edges("[thanh]\nvi_tri = \"duoi\"\n[pill]\nmep = \"tren\"\n"), (true, false));
        assert_eq!(edges("[pill]\nmep = \"duoi\"\n"), (false, true));
        for text in ["", DEFAULT] {
            let pill = parse(text).unwrap().pill;
            assert_eq!((pill.chua_cho, pill.an_sau, pill.giu_nhac), (false, 5, true));
        }
    }

    #[test]
    fn pill_hom_nay_defaults_true_and_can_be_turned_off() {
        assert!(Config::default().pill.hom_nay);
        assert!(parse("").unwrap().pill.hom_nay);
        assert!(parse(DEFAULT).unwrap().pill.hom_nay);
        assert!(!parse("[pill]\nhom_nay = false\n").unwrap().pill.hom_nay);
    }

    #[test]
    fn win_game_default_and_opt_in() {
        assert!(!parse("").unwrap().phim.tat_win_khi_choi_game);
        assert!(parse("[phim]\ntat_win_khi_choi_game = true").unwrap().phim.tat_win_khi_choi_game);
        assert!(DEFAULT.contains("tat_win_khi_choi_game = false"));
    }

    #[test]
    fn admin_switch_stays_off_on_denial() {
        let mut config = parse("").unwrap().quyen;
        assert!(!config.quan_tri);
        assert!(parse("[quyen]\nquan_tri = true").unwrap().quyen.quan_tri);
        assert!(parse("[don_ram]\nkhong_hoi_quyen = true").is_ok(), "file cấu hình cũ vẫn phải đọc được");
        assert!(config.change(true, false).is_none());
        assert!(!config.quan_tri);
        assert!(config.change(true, true).is_some());
        assert!(config.quan_tri);
    }

    #[test]
    fn phim_defaults_true_and_keeps_old_config_working() {
        let def = Config::default();
        assert!((def.phim.win_a, def.phim.win_b, def.phim.am_luong) == (true, true, true));
        let empty = parse("").unwrap();
        assert_eq!(empty.phim, def.phim);
        let from_default = parse(DEFAULT).unwrap();
        assert_eq!(from_default.phim, def.phim);
        assert!(DEFAULT.contains("[phim]"));
        let partial = parse("[phim]\nwin_a = false\nam_luong = false\n").unwrap();
        assert!(!partial.phim.win_a && partial.phim.win_b && !partial.phim.am_luong);
    }

    #[test]
    fn chup_defaults_and_preserves_old_configs() {
        let def = Config::default();
        assert_eq!(def.chup.dung, SnapTool::Pilune);
        assert!(!def.chup.phim_prtsc);
        assert!(def.chup.phim.is_empty() && def.chup.thu_muc.is_empty());
        assert_eq!(parse("").unwrap().chup, def.chup);
        assert_eq!(parse(DEFAULT).unwrap().chup, def.chup);
        assert!(DEFAULT.contains("[chup]"));
        let custom = parse("[chup]\ndung = \"windows\"\nphim_prtsc = true\nphim = \"Ctrl+Shift+S\"\nthu_muc = \"D:\\\\Anh\"\n").unwrap();
        assert_eq!(custom.chup.dung, SnapTool::Windows);
        assert!(custom.chup.phim_prtsc);
        assert_eq!(custom.chup.phim, "Ctrl+Shift+S");
        assert_eq!(custom.chup.thu_muc, "D:\\Anh");
    }

    #[test]
    fn start_hidden_and_pinned_only_parse_and_round_trip() {
        // Cấu hình cũ không có `an` và `chi_ghim` vẫn đọc bình thường.
        let old = parse("[start]\nphim_win = true\n").unwrap();
        assert!(old.start.an.is_empty());
        assert!(!old.start.chi_ghim);
        assert!(!parse(DEFAULT).unwrap().start.chi_ghim);

        let edited = edit(DEFAULT, &Edit::StartHidden(vec!["discord".into()])).unwrap();
        assert_eq!(parse(&edited).unwrap().start.an, vec!["discord"]);
        let pinned = parse("[start]\nchi_ghim = true\nan = [\"a\", \"b\"]\n").unwrap();
        assert!(pinned.start.chi_ghim);
        assert_eq!(pinned.start.an, vec!["a", "b"]);
    }

    #[test]
    fn app_order_hidden_and_custom_icons_roundtrip_and_keep_old_configs_valid() {
        let old = "[ung_dung]\nghim = [\"code\"]\n";
        let parsed = parse(old).unwrap();
        assert_eq!(parsed.ung_dung.ghim, Some(vec!["code".into()]));
        assert!(parsed.ung_dung.thu_tu.is_empty());
        assert!(parsed.ung_dung.an.is_empty());
        assert!(parsed.ung_dung.icon.is_empty());

        let s1 = edit(DEFAULT, &Edit::AppOrder(vec!["discord".into(), "code".into()])).unwrap();
        let s2 = edit(&s1, &Edit::HiddenApps(vec!["spotify".into()])).unwrap();
        let id = r"%LOCALAPPDATA%\programs\code\code.exe";
        let s3 = edit(&s2, &Edit::AppIcon(id.into(), Some("abcd1234.png".into()))).unwrap();
        let cfg = parse(&s3).unwrap();
        assert_eq!(cfg.ung_dung.thu_tu, ["discord", "code"]);
        assert_eq!(cfg.ung_dung.an, ["spotify"]);
        assert_eq!(cfg.ung_dung.icon.get(id).map(String::as_str), Some("abcd1234.png"));

        let s4 = edit(&s3, &Edit::AppIcon(id.into(), None)).unwrap();
        assert!(parse(&s4).unwrap().ung_dung.icon.is_empty());
    }

    #[test]
    fn pill_giay_tin_defaults_6_clamps_3_to_15_and_edits_as_integer() {
        assert_eq!(Config::default().pill.giay_tin, 6);
        assert_eq!(parse("").unwrap().pill.giay_tin, 6);
        assert_eq!(parse(DEFAULT).unwrap().pill.giay_tin, 6);
        assert!(DEFAULT.contains("giay_tin = 6"));
        assert_eq!(parse("[pill]\ngiay_tin = 1\n").unwrap().pill.giay_tin, 3);
        assert_eq!(parse("[pill]\ngiay_tin = 3\n").unwrap().pill.giay_tin, 3);
        assert_eq!(parse("[pill]\ngiay_tin = 15\n").unwrap().pill.giay_tin, 15);
        assert_eq!(parse("[pill]\ngiay_tin = 99\n").unwrap().pill.giay_tin, 15);

        let edited = edit(DEFAULT, &Edit::Put("pill".into(), "giay_tin".into(), Value::Int(11))).unwrap();
        assert!(edited.contains("giay_tin = 11"), "{edited}");
        assert_eq!(parse(&edited).unwrap().pill.giay_tin, 11);
    }

    #[test]
    fn pill_tai_file_defaults_true_and_can_be_disabled() {
        assert!(Config::default().pill.tai_file);
        assert!(parse("").unwrap().pill.tai_file);
        assert!(parse(DEFAULT).unwrap().pill.tai_file);
        assert!(DEFAULT.contains("tai_file = true"));
        assert!(!parse("[pill]\ntai_file = false\n").unwrap().pill.tai_file);
    }

    #[test]
    fn giao_dien_defaults_and_old_config_still_parses() {
        let def = Config::default();
        assert_eq!(def.giao_dien.co, UiSize::Vua);
        assert_eq!(def.giao_dien.chu, FontWeight::Thuong);
        assert_eq!(def.giao_dien.chuyen_dong, MotionFeel::Nay);
        assert_eq!(def.giao_dien.toc_do, MotionSpeed::Vua);
        assert_eq!(parse("").unwrap().giao_dien, def.giao_dien);
        assert_eq!(parse(DEFAULT).unwrap().giao_dien, def.giao_dien);
        assert!(DEFAULT.contains("[giao_dien]"));

        assert_eq!(UiSize::Nho.factor(), 0.9);
        assert_eq!(UiSize::Vua.factor(), 1.0);
        assert_eq!(UiSize::Lon.factor(), 1.12);
        assert_eq!(UiSize::RatLon.factor(), 1.25);

        assert_eq!(FontWeight::Manh.delta(), -100);
        assert_eq!(FontWeight::Thuong.delta(), 0);
        assert_eq!(FontWeight::Dam.delta(), 100);

        assert_eq!(MotionSpeed::Cham.factor(), 1.35);
        assert_eq!(MotionSpeed::Vua.factor(), 1.0);
        assert_eq!(MotionSpeed::Nhanh.factor(), 0.72);

        let custom = parse(
            "[giao_dien]\nco = \"rat_lon\"\nchu = \"dam\"\nchuyen_dong = \"em\"\ntoc_do = \"nhanh\"\nkinh = true\n",
        )
        .unwrap();
        assert_eq!(custom.giao_dien.co, UiSize::RatLon);
        assert_eq!(custom.giao_dien.chu, FontWeight::Dam);
        assert_eq!(custom.giao_dien.chuyen_dong, MotionFeel::Em);
        assert_eq!(custom.giao_dien.toc_do, MotionSpeed::Nhanh);
        assert!(!def.giao_dien.kinh);
        assert!(custom.giao_dien.kinh);
        assert_eq!(custom.giao_dien.chat_lieu, Material::KinhMo);
        assert!(DEFAULT.contains("kinh = false"));
        assert!(DEFAULT.contains("chu_de = \"hinh_nen\""));

        // Chất liệu Kính lỏng (chừa cho việc 27) đọc được mà không lỗi.
        let liquid = parse("[giao_dien]\nchat_lieu = \"kinh_long\"\nbo_goc = \"vuong_van\"\nvien_manh = true\n").unwrap();
        assert_eq!(liquid.giao_dien.chat_lieu, Material::KinhLong);
        assert_eq!(liquid.giao_dien.bo_goc, Corners::VuongVan);
        assert!(liquid.giao_dien.vien_manh);
    }

    #[test]
    fn fullscreen_bar_and_week_start_defaults_and_parse() {
        let def = Config::default();
        assert_eq!(def.thanh.toan_man_hinh, FullscreenBar::An);
        assert_eq!(def.lich.dau_tuan, WeekStart::ThuHai);
        assert_eq!(parse("").unwrap().thanh.toan_man_hinh, FullscreenBar::An);
        assert_eq!(parse("").unwrap().lich.dau_tuan, WeekStart::ThuHai);
        assert_eq!(parse(DEFAULT).unwrap().thanh.toan_man_hinh, FullscreenBar::An);
        assert_eq!(parse(DEFAULT).unwrap().lich.dau_tuan, WeekStart::ThuHai);
        assert!(DEFAULT.contains("toan_man_hinh = \"an\""));
        assert!(DEFAULT.contains("dau_tuan = \"thu_hai\""));

        let cfg = parse("[thanh]\ntoan_man_hinh = \"cham_mep\"\n[lich]\ndau_tuan = \"chu_nhat\"\n").unwrap();
        assert_eq!(cfg.thanh.toan_man_hinh, FullscreenBar::ChamMep);
        assert_eq!(cfg.lich.dau_tuan, WeekStart::ChuNhat);

        assert_eq!((0..7).map(|w| WeekStart::ThuHai.offset(w)).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5, 6]);
        assert_eq!((0..7).map(|w| WeekStart::ChuNhat.offset(w)).collect::<Vec<_>>(), [1, 2, 3, 4, 5, 6, 0]);
        assert_eq!(WeekStart::ChuNhat.names()[0], "CN");
        assert_eq!(WeekStart::ThuHai.names()[0], "T2");
    }

    #[test]
    fn export_portable_strips_emails_machine_paths_and_lists_what_was_removed() {
        let src = r#"
[giao_dien]
co = "lon"
kinh = true

[thu]
hop = ["an@gmail.com", "bi@congty.vn imap.congty.vn"]
microsoft_client_id = "sample-client"
google_client_id = "sample-client"
google_client_secret = "sample-secret"

[lich]
dau_tuan = "chu_nhat"
nguon = ["Lịch việc"]

[hinh_nen]
thu_muc = "D:\\Anh\\Nen"

[chup]
thu_muc = "D:\\Anh\\Chup"

[tai_xuong]
thu_muc = "D:\\Tai"

[start]
du_an = ["E:\\code\\alpha", "C:\\Users\\demo\\work"]
ghim = ["Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "D:\\Tools\\custom.exe"]

[ung_dung]
ghim = ["%LOCALAPPDATA%\\programs\\code\\code.exe", "E:\\portable\\tool.exe", "Discord"]
an = ["C:\\Games\\game.exe"]

[ung_dung.icon]
"Discord" = "abc123.png"
"#;
        let report = export_portable(src).expect("cấu hình hợp lệ phải xuất được");
        let parsed = parse(&report.toml).expect("file xuất ra phải đọc lại hợp lệ");

        // Cài đặt chung giữ nguyên.
        assert_eq!(parsed.giao_dien.co, UiSize::Lon);
        assert!(parsed.giao_dien.kinh);
        assert_eq!(parsed.lich.dau_tuan, WeekStart::ChuNhat);

        // Địa chỉ thư, lịch đã nối, thư mục riêng, icon riêng và đường dẫn ổ đĩa riêng đều bị bỏ.
        assert!(parsed.thu.hop.is_empty());
        assert_eq!(parsed.thu.microsoft_client_id, None);
        assert_eq!(parsed.thu.google_client_id, None);
        assert_eq!(parsed.thu.google_client_secret, None);
        assert!(parsed.lich.nguon.is_empty());
        assert!(parsed.hinh_nen.thu_muc.is_empty());
        assert!(parsed.chup.thu_muc.is_empty() && parsed.tai_xuong.thu_muc.is_empty());
        assert!(parsed.start.du_an.is_empty());
        assert!(parsed.ung_dung.icon.is_empty());
        assert_eq!(parsed.start.ghim.as_deref(), Some(&["Microsoft.WindowsTerminal_8wekyb3d8bbwe!App".to_string()][..]));
        assert_eq!(
            parsed.ung_dung.ghim.as_deref(),
            Some(&["%LOCALAPPDATA%\\programs\\code\\code.exe".to_string(), "Discord".to_string()][..])
        );
        assert!(parsed.ung_dung.an.is_empty());

        // Không còn sót email hay đường dẫn ổ đĩa trong văn bản xuất ra.
        assert!(!report.toml.contains("gmail.com"));
        assert!(!report.toml.contains("D:\\Anh\\Nen"));
        assert!(!report.toml.contains("E:\\code\\alpha"));
        assert!(!report.toml.contains("abc123.png"));

        // Ghi rõ đã bỏ những gì.
        assert!(report.stripped.len() >= 5, "phải liệt kê đủ các mục đã bỏ: {:?}", report.stripped);
        let summary = report.summary();
        assert!(summary.contains("Credential Manager"), "{summary}");
        assert!(!summary.contains('—'), "không dùng gạch ngang dài: {summary}");
    }

    #[test]
    fn tai_xuong_config_defaults_and_preserves_old_configs() {
        let def = Config::default();
        assert_eq!(def.tai_xuong.thu_muc, "");
        assert!(!def.tai_xuong.qua_hyperdownload);
        assert_eq!(parse("").unwrap().tai_xuong, def.tai_xuong);
        assert_eq!(parse(DEFAULT).unwrap().tai_xuong, def.tai_xuong);
        assert!(DEFAULT.contains("[tai_xuong]"));

        let custom = parse("[tai_xuong]\nthu_muc = \"D:/Tai\"\nqua_hyperdownload = true\n").unwrap();
        assert_eq!(custom.tai_xuong.thu_muc, "D:/Tai");
        assert!(custom.tai_xuong.qua_hyperdownload);
    }

    #[test]
    fn app_groups_old_config_parses_and_roundtrips() {
        let old = parse("[ung_dung]\nghim = [\"code\"]\nthu_tu = [\"code\"]\n").unwrap();
        assert!(old.ung_dung.nhom.is_empty());
        assert!(DEFAULT.contains("nhom = []"));
        assert!(parse(DEFAULT).unwrap().ung_dung.nhom.is_empty());

        let groups = vec![
            AppGroup { ten: "Làm việc".into(), app: vec!["code".into(), "term".into()] },
            AppGroup { ten: "".into(), app: vec!["edge".into(), "slack".into()] },
        ];
        let order = vec!["nhom:0".into(), "discord".into(), "nhom:1".into()];
        let edited = edit(DEFAULT, &Edit::AppGroups { groups: groups.clone(), order: order.clone() }).unwrap();
        let parsed = parse(&edited).unwrap();
        assert_eq!(parsed.ung_dung.nhom, groups);
        assert_eq!(parsed.ung_dung.thu_tu, order);
    }

    #[test]
    fn app_groups_sanitizes_duplicates_empty_and_single_groups_without_failing() {
        let broken = r#"
[ung_dung]
thu_tu = ["nhom:0", "nhom:1", "nhom:2", "nhom:3", "nhom:99", "nhom:abc", "code"]
nhom = [
  { ten = "Trong", app = [] },
  { ten = "G1", app = ["code", "term", "code", ""] },
  { ten = "G2", app = ["term", "edge"] },
  { ten = "G3", app = ["code", "slack", "figma"] },
]
"#;
        let cfg = parse(broken).expect("file sửa tay bị sai một phần không được lỗi cả file");
        assert_eq!(
            cfg.ung_dung.nhom,
            vec![
                AppGroup { ten: "G1".into(), app: vec!["code".into(), "term".into()] },
                AppGroup { ten: "G3".into(), app: vec!["slack".into(), "figma".into()] },
            ]
        );
        // nhom:0 (trống) bị bỏ, nhom:1 -> nhom:0, nhom:2 còn 1 app ("edge") tự tan thành "edge",
        // nhom:3 -> nhom:1, nhom:99 & nhom:abc bị bỏ, "code" đã nằm trong nhom:0 nên không lặp ở thu_tu.
        assert_eq!(cfg.ung_dung.thu_tu, vec!["nhom:0", "edge", "nhom:1"]);
    }
}
