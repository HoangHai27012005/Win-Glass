//! Cửa sổ Cài đặt: đang mở trang nào, và đổi từng khoá trong file cấu hình.
//!
//! Mọi thay đổi đi qua [`Edit::Put`]: ghi vào file rồi cấu hình mới quay lại bằng [`crate::msg::Event::Config`],
//! nên sửa bằng tay hay bằng cửa sổ này đều cho cùng kết quả.

use crate::app::App;
use crate::config::{Edit, Value};
use crate::data::{MonitorId, Tool};
use crate::msg::Effect;
use crate::widget::{Group, WidgetId, find, intern};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tab {
    Hello,
    #[default]
    Bar,
    Look,
    Pill,
    Widgets,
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
    pub const ALL: [Tab; 12] = [
        Tab::Bar,
        Tab::Look,
        Tab::Pill,
        Tab::Widgets,
        Tab::Plugins,
        Tab::Apps,
        Tab::Start,
        Tab::Ai,
        Tab::Clock,
        Tab::Memory,
        Tab::Privacy,
        Tab::About,
    ];

    pub const ALL_WITH_HELLO: [Tab; 13] = [
        Tab::Hello,
        Tab::Bar,
        Tab::Look,
        Tab::Pill,
        Tab::Widgets,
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
            Tab::Bar => "Thanh",
            Tab::Look => "Giao diện",
            Tab::Pill => "Pill",
            Tab::Widgets => "Tiện ích",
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
    /// Nhóm đang lọc trong trang Tiện ích.
    pub group: Option<Group>,
    /// Plugin đang xem chi tiết.
    pub plugin: Option<WidgetId>,
    /// Ô đang gõ, chữ trong ô, và số lần mở ô để ô biết lúc nào phải lấy chữ mới.
    pub editing: Option<Slot>,
    pub text: String,
    pub turn: u32,
    /// Thông báo lỗi ngắn khi thêm hòm thư (ví dụ Outlook không còn hỗ trợ).
    pub mail_err: Option<String>,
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
    /// Bước 1 thêm hòm thư: địa chỉ (kèm máy chủ IMAP nếu tên miền riêng).
    MailAddress,
    /// Bước 2 thêm hoặc đổi mật khẩu ứng dụng của hòm thư.
    MailPassword { entry: String, email: String },
    /// Khoá bí mật của plugin.
    Secret(WidgetId, String),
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
    /// Thả cụm có mã `carried` vào trước cụm có mã `slot`. Hai mã đặc biệt [`LEFT_END`] và [`RIGHT_END`] là cuối mỗi bên.
    Move(u64, u64),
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
    /// Xoá khoá đã lưu của plugin.
    Forget(WidgetId, String),
}

/// Việc `platform` phải làm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Cất vào Credential Manager. Trống là xoá.
    Secret(String, String, String),
    Folder,
    Reload,
    Minimize,
}

pub const LEFT_END: u64 = 0;
pub const RIGHT_END: u64 = 1;

/// Mã số của một cụm, dùng khi kéo thả.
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
                self.settings = Some(Settings {
                    monitor: old.as_ref().map_or(mon, |s| s.monitor),
                    back: old.as_ref().is_some_and(|s| tab < s.tab),
                    tab,
                    hello,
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
                if let Some(s) = &mut self.settings {
                    s.back = id.is_none();
                    s.plugin = id;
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
            Do::Move(carried, slot) => self.move_cluster(carried, slot, fx),
            Do::Edit(slot) => {
                let text = slot.as_ref().map(|s| self.text_of(s)).unwrap_or_default();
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
                Some(s) if s.plugin.is_some() => (s.plugin, s.back) = (None, true),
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
            Do::PluginFolder => fx.push(Effect::Settings(Ask::Folder)),
            Do::PluginReload => fx.push(Effect::Settings(Ask::Reload)),
            Do::Forget(id, key) => fx.push(Effect::Settings(Ask::Secret(id.into(), key, String::new()))),
        }
    }

    /// Chữ đang có của một ô. Khoá bí mật không bao giờ được đọc lại để hiện.
    fn text_of(&self, slot: &Slot) -> String {
        let Slot::Text(section, key) = slot else { return String::new() };
        let c = &self.config;
        match (section.as_str(), key.as_str()) {
            ("mau", "nhan") => c.mau.nhan.clone(),
            ("start", "web") => c.start.web.clone(),
            ("hinh_nen", "thu_muc") => c.hinh_nen.thu_muc.clone(),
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

    fn move_cluster(&mut self, carried: u64, slot: u64, fx: &mut Vec<Effect>) {
        let c = &mut self.config.thanh;
        let Some(id) = c.trai.iter().chain(&c.phai).find(|x| code(x) == carried).cloned() else { return };
        if carried == slot {
            return;
        }
        c.trai.retain(|x| *x != id);
        c.phai.retain(|x| *x != id);
        let at = |list: &[String]| list.iter().position(|x| code(x) == slot);
        match (slot, at(&c.trai), at(&c.phai)) {
            (LEFT_END, ..) => c.trai.push(id),
            (_, Some(i), _) => c.trai.insert(i, id),
            (_, _, Some(i)) => c.phai.insert(i, id),
            _ => c.phai.push(id),
        }
        self.put_bar(fx);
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
        let plugin = || self.widgets.plugins.iter().find(|p| p.id == id).map(|p| p.name.as_str());
        find(id).map(|i| i.name).or_else(plugin).unwrap_or(id)
    }

    /// Mọi cụm trên thanh theo thứ tự đang hiện.
    pub fn bar_order(&self) -> (Vec<WidgetId>, Vec<WidgetId>) {
        let ids = |v: &[String]| v.iter().map(|x| intern(x)).collect();
        (ids(&self.config.thanh.trai), ids(&self.config.thanh.phai))
    }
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
    fn dragging_puts_a_cluster_before_the_one_it_lands_on() {
        let mut app = app();
        run(&mut app, Do::Move(code("github"), code("may_tinh")));
        assert_eq!(app.config.thanh.trai, ["hinh_nen", "du_an", "github", "may_tinh", "han_muc"]);
        assert_eq!(app.config.thanh.phai, ["ung_dung"]);
        run(&mut app, Do::Move(code("github"), RIGHT_END));
        assert_eq!(app.config.thanh.phai, ["ung_dung", "github"]);
        run(&mut app, Do::Move(code("du_an"), LEFT_END));
        assert_eq!(app.config.thanh.trai, ["hinh_nen", "may_tinh", "han_muc", "du_an"]);
        assert!(run(&mut app, Do::Move(code("du_an"), code("du_an"))).is_empty());
        assert!(run(&mut app, Do::Move(12, code("du_an"))).is_empty(), "mã lạ thì bỏ qua");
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
}
