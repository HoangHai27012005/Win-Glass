//! Việc coding: dự án, GitHub, cổng dev, Docker, server, kho tạm, thời gian code, và thẻ hình nền.

use std::collections::HashMap;

use crate::app::{App, Open};
use crate::data::*;
use crate::msg::{Action, Card, Effect, Event, Look, Page, Place};
use crate::pill::{ERROR_MS, News};

const CONFIRM_MS: Ms = 3_000;
/// Giờ được báo mỗi phút. Lâu hơn mức này mà không có tin nào thì máy vừa ngủ dậy, không tính vào thời gian code.
const SLEPT_MS: Ms = 90_000;
/// Số phút giữa hai lần ghi thời gian code ra file.
const SAVE_MINUTES: u8 = 5;
const CODE_DAYS: usize = 8;

/// Có trong mã app (chữ thường) thì là app viết code.
const CODE_APPS: [&str; 27] = [
    "visualstudiocode",
    "\\code.exe",
    "\\code - insiders.exe",
    "\\cursor.exe",
    "anysphere.cursor",
    "\\windsurf.exe",
    "\\zed.exe",
    "\\devenv.exe",
    "\\idea64.exe",
    "\\pycharm64.exe",
    "\\webstorm64.exe",
    "\\rustrover64.exe",
    "\\clion64.exe",
    "\\goland64.exe",
    "\\rider64.exe",
    "\\phpstorm64.exe",
    "\\studio64.exe",
    "\\sublime_text.exe",
    "\\nvim-qt.exe",
    "\\neovide.exe",
    "windowsterminal",
    "\\wezterm-gui.exe",
    "\\alacritty.exe",
    "\\githubdesktop.exe",
    "t3code",
    "t3 code",
    "antigravity",
];

#[derive(Default)]
pub struct Coding {
    pub project: Option<Project>,
    pub github: Option<GitHub>,
    /// Số commit mỗi ngày của người dùng trong các dự án trên máy, cũ nhất trước, phần tử cuối là hôm nay.
    pub commits: Vec<u32>,
    pub ports: Vec<Port>,
    pub containers: Option<Vec<Container>>,
    pub sites: Vec<Site>,
    pub clips: Vec<Clip>,
    pub walls: Option<Walls>,
    pub tokens: Option<Tokens>,
    pub hooks: Vec<Hooked>,
    /// Cổng đã bấm tắt một lần kèm tiến trình giữ nó lúc đó, đang chờ bấm lần nữa.
    pub confirm: Option<(u16, u32)>,
    pub(crate) private: Private,
}

#[derive(Default)]
pub(crate) struct Private {
    confirm_until: Ms,
    pub(crate) look: Look,
    /// Kết quả CI đã biết của từng PR. `None` là chưa đọc lần nào, để lần đầu không báo tin cũ.
    ci: Option<HashMap<String, Ci>>,
    /// App viết code đang dùng, và mốc đã tính tới.
    code: Option<(String, Ms)>,
}

impl Coding {
    /// Số đóng góp mỗi ngày, phần tử cuối là hôm nay. GitHub bỏ qua kho riêng, nhánh phụ, và tính chậm tới một ngày,
    /// nên lấy số lớn hơn giữa GitHub và commit đếm được trên máy.
    pub fn days(&self) -> Vec<u32> {
        let hub = self.github.as_ref().map_or(&[][..], |g| &g.days);
        let n = hub.len().max(self.commits.len());
        let at = |v: &[u32], back: usize| v.len().checked_sub(back).map_or(0, |i| v[i]);
        (1..=n).rev().map(|back| at(hub, back).max(at(&self.commits, back))).collect()
    }
}

/// Những gì cần đọc cho nơi đang mở và cho các cụm trên thanh.
fn look(open: Option<&Open>, ports: bool) -> Look {
    let none = Look { ports, containers: ports, ..Look::default() };
    match open.map(|o| &o.place) {
        Some(Place::Panel(Page::Home)) => Look { project: true, ports: true, containers: true, ..none },
        Some(Place::Panel(Page::Project) | Place::Card(Card::Project)) => Look { project: true, changes: true, ..none },
        Some(Place::Panel(Page::Ports)) => Look { ports: true, containers: true, ..none },
        Some(Place::Panel(Page::Quota) | Place::Card(Card::Quota)) => Look { tokens: true, ..none },
        Some(Place::Card(Card::GitHub)) => Look { github: true, ..none },
        Some(Place::Card(Card::Walls(tab))) => Look { walls: Some(*tab), ..none },
        _ => none,
    }
}

fn day_number(c: &Clock) -> i64 {
    crate::widget::time::day_number(c.year, c.month, c.day)
}

impl App {
    /// Bảy ngày gần nhất, hôm nay ở cuối: thứ trong tuần (0 là thứ hai) và số giây viết code.
    pub fn code_week(&self) -> [(u8, u32); 7] {
        let today = day_number(&self.clock);
        std::array::from_fn(|i| {
            let back = 6 - i as i64;
            let total = self.saved.code.iter().filter(|d| d.day == today - back).flat_map(|d| &d.apps).map(|a| a.1).sum();
            ((i64::from(self.clock.weekday) - back).rem_euclid(7) as u8, total)
        })
    }

    /// Thời gian code hôm nay của từng app, nhiều nhất đứng trước.
    pub fn code_today(&self) -> &[(String, u32)] {
        let today = day_number(&self.clock);
        self.saved.code.iter().find(|d| d.day == today).map_or(&[], |d| &d.apps)
    }

    /// Cộng thời gian từ lần trước cho app viết code đang dùng. Gọi trước khi xử lý mỗi tin.
    pub(crate) fn code_count(&mut self, now: Ms) {
        let Some((name, since)) = &mut self.coding.private.code else { return };
        let spent = now.saturating_sub(*since);
        if spent < 1_000 {
            return;
        }
        *since += spent / 1_000 * 1_000;
        if spent > SLEPT_MS {
            return;
        }
        let (name, secs, day) = (name.clone(), (spent / 1_000) as u32, day_number(&self.clock));
        let days = &mut self.saved.code;
        if days.last().is_none_or(|d| d.day < day) {
            days.push(CodeDay { day, apps: vec![] });
            let extra = days.len().saturating_sub(CODE_DAYS);
            days.drain(..extra);
        }
        let Some(today) = days.iter_mut().find(|d| d.day == day) else { return };
        match today.apps.iter_mut().find(|a| a.0 == name) {
            Some(a) => a.1 += secs,
            None => today.apps.push((name, secs)),
        }
        today.apps.sort_by_key(|a| std::cmp::Reverse(a.1));
        self.unsaved = true;
    }

    fn code_app(&self) -> Option<String> {
        let c = &self.config.thoi_gian_code;
        if !c.bat || self.away || self.idle || self.clock.year == 0 {
            return None;
        }
        let app = self.apps.iter().find(|a| a.windows.iter().any(|w| w.active))?;
        let (id, name) = (app.id.to_lowercase(), app.name.to_lowercase());
        let extra = c.app.iter().map(|a| a.to_lowercase()).any(|a| !a.is_empty() && (name == a || id.contains(&a)));
        (extra || CODE_APPS.iter().any(|a| id.contains(a))).then(|| app.name.clone())
    }

    /// Ghi thời gian code ra file nếu có phần chưa ghi.
    pub(crate) fn code_save(&mut self, fx: &mut Vec<Effect>) {
        if std::mem::take(&mut self.unsaved) {
            fx.push(Effect::Save(Box::new(self.saved.clone())));
        }
    }

    /// Gọi sau khi xử lý mỗi tin: đổi app đang tính giờ, và báo những nguồn cần đọc.
    pub(crate) fn coding_after(&mut self, now: Ms, fx: &mut Vec<Effect>) {
        let app = self.code_app();
        if self.coding.private.code.as_ref().map(|c| &c.0) != app.as_ref() {
            self.coding.private.code = app.map(|a| (a, now));
        }
        let look = if self.away { Look::default() } else { look(self.open.as_ref(), self.side_of("cong_dev").is_some()) };
        if look != self.coding.private.look {
            if look.walls != self.coding.private.look.walls {
                // Ảnh của nhóm trước không được nháy lên dưới tên nhóm mới, và thẻ đóng thì trả bộ nhớ.
                self.coding.walls = None;
            }
            self.coding.private.look = look;
            fx.push(Effect::Look(look));
        }
        if !matches!(self.open, Some(Open { place: Place::Panel(Page::Ports), .. })) {
            self.coding.confirm = None;
        }
    }

    pub(crate) fn coding_tick(&mut self, now: Ms) {
        if now >= self.coding.private.confirm_until {
            self.coding.confirm = None;
        }
    }

    pub(crate) fn coding_wake(&self) -> Option<Ms> {
        self.coding.confirm.map(|_| self.coding.private.confirm_until)
    }

    pub(crate) fn coding_clock(&mut self, fx: &mut Vec<Effect>) {
        if self.clock.minute.is_multiple_of(SAVE_MINUTES) {
            self.code_save(fx);
        }
    }

    pub(crate) fn coding_event(&mut self, now: Ms, ev: Event) {
        let focus = self.is_focus();
        let c = &mut self.coding;
        match ev {
            Event::Project(p) => c.project = p,
            Event::Commits(days) => c.commits = days,
            Event::GitHub(github) => {
                if let Some(g) = github.as_ref().filter(|g| g.state == GitHubState::Ok) {
                    let ci = g.mine.iter().map(|p| (p.url.clone(), p.ci)).collect();
                    if let Some(before) = c.private.ci.replace(ci) {
                        for p in &g.mine {
                            let was = before.get(&p.url);
                            // PR lần đầu thấy đã lỗi sẵn thì không phải tin mới.
                            if matches!(p.ci, Ci::Failed(_)) && was.is_some_and(|w| !matches!(w, Ci::Failed(_))) {
                                self.state.pill.push(now, News::Ci(p.clone()), focus);
                            }
                        }
                    }
                }
                c.github = github;
            }
            Event::Ports(ports) => {
                // Cổng vừa đổi chủ thì phải hỏi lại, không thì tắt nhầm tiến trình mới.
                c.confirm = c.confirm.filter(|&p| ports.iter().any(|x| (x.port, x.pid) == p));
                c.ports = ports;
            }
            Event::Containers(list) => c.containers = list,
            Event::Sites(sites) => {
                for s in sites.iter().filter(|s| s.down.is_some()) {
                    if c.sites.iter().any(|o| o.url == s.url && o.down.is_none()) {
                        self.state.pill.push(now, News::Site(s.clone()), focus);
                    }
                }
                c.sites = sites;
            }
            Event::Clips(clips) => c.clips = clips,
            // Trả lời tới muộn của nhóm đã đóng thì bỏ.
            Event::Walls(walls) if c.private.look.walls == Some(walls.tab) => c.walls = Some(walls),
            Event::Tokens(tokens) => c.tokens = tokens,
            Event::Hooks(hooks) => c.hooks = hooks,
            Event::Idle(idle) => self.idle = idle,
            Event::Say(text) => self.state.pill.show_said(now, text, ERROR_MS),
            _ => {}
        }
    }

    pub(crate) fn coding_action(&mut self, now: Ms, mon: MonitorId, action: Action, fx: &mut Vec<Effect>) {
        let c = &mut self.coding;
        match action {
            Action::PortOpen(port) => fx.push(Effect::OpenUrl(format!("http://localhost:{port}"))),
            Action::PortKill(port) => {
                let Some(pid) = c.ports.iter().find(|p| p.port == port).map(|p| p.pid) else { return };
                if c.confirm == Some((port, pid)) {
                    c.confirm = None;
                    fx.push(Effect::KillPort(port, pid));
                } else {
                    c.confirm = Some((port, pid));
                    c.private.confirm_until = now + CONFIRM_MS;
                }
            }
            Action::ContainerRun(id, on) => fx.push(Effect::ContainerRun(id, on)),
            Action::Url(url) => fx.push(Effect::OpenUrl(url)),
            Action::Copy(text) => {
                fx.push(Effect::Copy(text));
                self.state.pill.show_said(now, "Đã chép".into(), crate::pill::FEEDBACK_MS);
            }
            Action::ClipCopy(id) => {
                fx.push(Effect::ClipCopy(id));
                self.state.pill.show_said(now, "Đã chép".into(), crate::pill::FEEDBACK_MS);
                self.set_open(None, fx);
            }
            Action::ClipDrop(id) => {
                c.clips.retain(|x| x.id != id);
                fx.push(Effect::ClipDrop(id));
            }
            Action::ClipClear => {
                c.clips.clear();
                fx.push(Effect::ClipClear);
            }
            Action::WallSet(id) => {
                if let Some(w) = &mut c.walls {
                    w.busy = Some(id.clone());
                }
                fx.push(Effect::WallSet(mon, id));
            }
            Action::WallRandom => {
                if let Some(tab) = c.private.look.walls {
                    fx.push(Effect::WallRandom(mon, tab));
                }
            }
            Action::WallUndo => fx.push(Effect::WallUndo(mon)),
            Action::Hook(tool, on) => {
                // Công tắc đổi ngay. Không ghi được thì nguồn gửi lại trạng thái thật.
                if let Some(h) = c.hooks.iter_mut().find(|h| h.tool == tool) {
                    h.on = on;
                }
                fx.push(Effect::Hook(tool, on));
            }
            Action::GitHubLogin => {
                self.set_open(None, fx);
                fx.push(Effect::GitHubLogin);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Pill;
    use crate::config::Config;
    use crate::msg::Msg;

    fn app() -> App {
        let mut app = App::new(Config::default(), Saved::default());
        app.on(0, Msg::Event(Event::Clock(clock(24, 10, 1))));
        app
    }

    fn clock(day: u8, hour: u8, minute: u8) -> Clock {
        let unix = i64::from(day) * 86_400 + i64::from(hour) * 3_600 + i64::from(minute) * 60;
        Clock { unix, year: 2026, month: 12, day, weekday: (day - 21) % 7, hour, minute }
    }

    fn using(id: &str, name: &str) -> Event {
        let window = AppWindow { id: 1, title: String::new(), monitor: 0, minimized: false, active: true, attention: false, used: 1 };
        Event::Apps(vec![AppEntry { id: id.into(), name: name.into(), icon: None, windows: vec![window] }])
    }

    fn pull(url: &str, ci: Ci) -> Pull {
        Pull {
            url: url.into(),
            repo: "api".into(),
            number: 1,
            title: "x".into(),
            branch: "b".into(),
            updated: 0,
            ci,
        }
    }

    fn github(mine: Vec<Pull>) -> Event {
        Event::GitHub(Some(GitHub { state: GitHubState::Ok, read_at: 0, reviews: vec![], mine, days: vec![] }))
    }

    fn site(url: &str, down: Option<Unix>) -> Site {
        Site { name: url.into(), url: url.into(), host: url.into(), history: vec![], down }
    }

    #[test]
    fn todays_count_uses_local_commits_when_github_lags() {
        let mut app = app();
        assert!(app.coding.days().is_empty());
        app.on(1, Msg::Event(Event::Commits(vec![0, 40])));
        assert_eq!(app.coding.days(), [0, 40]);
        let hub = GitHub { state: GitHubState::Ok, read_at: 0, reviews: vec![], mine: vec![], days: vec![3, 7, 9, 0] };
        app.on(2, Msg::Event(Event::GitHub(Some(hub))));
        assert_eq!(app.coding.days(), [3, 7, 9, 40]);
    }

    #[test]
    fn day_numbers() {
        let day = |year, month, day| day_number(&Clock { year, month, day, ..Clock::default() });
        assert_eq!((day(1970, 1, 1), day(2000, 3, 1), day(2026, 12, 24)), (0, 11_017, 20_811));
        assert_eq!(day(2024, 3, 1) - day(2024, 2, 28), 2);
    }

    #[test]
    fn only_code_apps_count_and_not_while_away_idle_or_asleep() {
        let mut app = app();
        app.on(1_000, Msg::Event(using("c:\\x\\code.exe", "Visual Studio Code")));
        app.on(31_000, Msg::Event(using("c:\\x\\chrome.exe", "Chrome")));
        assert_eq!(app.code_today(), [("Visual Studio Code".to_string(), 30)]);
        app.on(60_000, Msg::Event(using("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal")));
        app.on(100_000, Msg::Event(Event::Idle(true)));
        app.on(150_000, Msg::Event(Event::Idle(false)));
        app.on(160_000, Msg::Event(Event::Away(true)));
        app.on(200_000, Msg::Event(Event::Away(false)));
        // Máy ngủ một tiếng mà không báo khoá.
        app.on(3_800_000, Msg::Event(Event::Clock(clock(24, 11, 4))));
        app.on(3_810_000, Msg::Event(using("c:\\x\\chrome.exe", "Chrome")));
        assert_eq!(app.code_today(), [("Terminal".to_string(), 60), ("Visual Studio Code".to_string(), 30)]);
    }

    #[test]
    fn code_time_is_kept_by_day_and_saved_every_five_minutes() {
        let mut app = app();
        app.config.thoi_gian_code.app = vec!["Blender".into()];
        app.saved.code = vec![CodeDay { day: 1, apps: vec![("Cũ".into(), 9)] }];
        app.on(0, Msg::Event(using("c:\\x\\blender.exe", "Blender")));
        assert!(!app.on(60_000, Msg::Event(Event::Clock(clock(24, 10, 2)))).iter().any(|f| matches!(f, Effect::Save(_))));
        assert!(app.on(120_000, Msg::Event(Event::Clock(clock(24, 10, 5)))).iter().any(|f| matches!(f, Effect::Save(_))));
        // Qua ngày thì sang cột mới, và chỉ giữ tám ngày.
        for (i, day) in (25..=31).enumerate() {
            app.on(180_000 + i as Ms * 60_000, Msg::Event(Event::Clock(clock(day, 0, 1))));
        }
        app.on(600_000, Msg::Event(Event::Clock(clock(31, 0, 2))));
        assert_eq!((app.saved.code.len(), app.saved.code[0].day), (8, 20_811));
        let week = app.code_week();
        assert_eq!(week[6].0, app.clock.weekday);
        assert_eq!(week[5].1, 60);
        app.config.thoi_gian_code.bat = false;
        app.on(601_000, Msg::Event(Event::Wake));
        let before = app.saved.code.clone();
        app.on(640_000, Msg::Event(Event::Wake));
        assert_eq!(app.saved.code, before);
    }

    #[test]
    fn sources_are_read_only_where_they_show() {
        let mut app = app();
        let mut go = |now, place| app.on(now, Msg::Do(0, Action::Open(place)));
        let home = go(10, Place::Panel(Page::Home));
        assert!(home.contains(&Effect::Look(Look { project: true, ports: true, containers: true, ..Look::default() })));
        let ports = go(20, Place::Panel(Page::Ports));
        assert!(ports.contains(&Effect::Look(Look { ports: true, containers: true, ..Look::default() })));
        let walls = go(30, Place::Card(Card::Walls(WallTab::Nature)));
        assert!(walls.contains(&Effect::Look(Look { walls: Some(WallTab::Nature), ..Look::default() })));
        assert!(app.on(40, Msg::Event(Event::Away(true))).contains(&Effect::Look(Look::default())));
        assert!(app.on(50, Msg::Event(Event::Away(false))).iter().any(|f| matches!(f, Effect::Look(l) if l.walls.is_some())));
        assert!(app.on(60, Msg::Do(0, Action::Dismiss)).contains(&Effect::Look(Look::default())));
    }

    #[test]
    fn walls_of_another_tab_are_dropped() {
        let mut app = app();
        let walls = |tab| Walls { tab, state: WallsState::Ok, list: vec![], current: vec![], busy: None, undo: false };
        app.on(10, Msg::Do(0, Action::Open(Place::Card(Card::Walls(WallTab::Art)))));
        app.on(20, Msg::Event(Event::Walls(walls(WallTab::Nature))));
        assert!(app.coding.walls.is_none());
        app.on(30, Msg::Event(Event::Walls(walls(WallTab::Art))));
        assert!(app.coding.walls.is_some());
        app.on(40, Msg::Do(0, Action::Dismiss));
        assert!(app.coding.walls.is_none());
    }

    #[test]
    fn a_test_that_breaks_is_news_only_once() {
        let mut app = app();
        // Lần đọc đầu và PR mới thấy lần đầu không phải tin.
        app.on(10, Msg::Event(github(vec![pull("a", Ci::Failed(1)), pull("b", Ci::Running)])));
        assert_eq!(app.pill, Pill::Date);
        app.on(20, Msg::Event(github(vec![pull("b", Ci::Failed(2)), pull("c", Ci::Failed(1))])));
        assert_eq!(app.pill, Pill::Ci(pull("b", Ci::Failed(2))));
        assert!(app.on(30, Msg::Do(0, Action::PillClick)).contains(&Effect::OpenUrl("b".into())));
        app.on(40, Msg::Event(github(vec![pull("b", Ci::Failed(3))])));
        assert_eq!(app.pill, Pill::Date);
    }

    #[test]
    fn a_server_going_down_is_news_and_opens_its_page() {
        let mut app = app();
        app.on(10, Msg::Event(Event::Sites(vec![site("a", Some(5)), site("b", None)])));
        assert_eq!(app.pill, Pill::Date);
        app.on(20, Msg::Event(Event::Sites(vec![site("a", Some(5)), site("b", Some(15))])));
        assert_eq!(app.pill, Pill::Site(site("b", Some(15))));
        app.on(30, Msg::Do(0, Action::PillClick));
        assert_eq!(app.open.as_ref().map(|o| o.place.clone()), Some(Place::Panel(Page::Sites)));
    }

    #[test]
    fn closing_a_port_needs_two_presses_within_3_seconds() {
        let mut app = app();
        let port = Port { port: 5173, pid: 9, logo: None, icon: None, name: "Vite".into(), place: "web".into(), web: true };
        app.on(0, Msg::Do(0, Action::Open(Place::Panel(Page::Ports))));
        app.on(0, Msg::Event(Event::Ports(vec![port.clone()])));
        let kill = |app: &mut App, now| app.on(now, Msg::Do(0, Action::PortKill(5173))).contains(&Effect::KillPort(5173, 9));
        assert!(!kill(&mut app, 10));
        assert_eq!(app.coding.confirm, Some((5173, 9)));
        app.on(3_010, Msg::Event(Event::Wake));
        assert_eq!(app.coding.confirm, None);
        assert!(!kill(&mut app, 4_000));
        assert!(kill(&mut app, 5_000));
        // Cổng đã tự đóng, hoặc rời trang, thì lần bấm trước không còn giá trị.
        assert!(!kill(&mut app, 6_000));
        app.on(6_100, Msg::Event(Event::Ports(vec![])));
        assert_eq!(app.coding.confirm, None);
        app.on(6_200, Msg::Event(Event::Ports(vec![port.clone()])));
        assert!(!kill(&mut app, 6_300));
        // Trong lúc chờ, tiến trình khác giành mất cổng: lần bấm thứ hai không được tắt nó.
        app.on(6_350, Msg::Event(Event::Ports(vec![Port { pid: 77, ..port }])));
        assert_eq!(app.coding.confirm, None);
        assert!(!app.on(6_380, Msg::Do(0, Action::PortKill(5173))).iter().any(|e| matches!(e, Effect::KillPort(..))));
        app.on(6_400, Msg::Do(0, Action::Back));
        assert_eq!(app.coding.confirm, None);
    }

    #[test]
    fn a_new_config_asks_the_open_place_to_be_read_again() {
        let mut app = app();
        let opened = app.on(0, Msg::Do(0, Action::Open(Place::Panel(Page::Ports))));
        let look = Effect::Look(Look { ports: true, containers: true, ..Look::default() });
        assert!(opened.contains(&look));
        // Đổi cấu hình thì nguồn được tạo lại, và nguồn mới chưa biết đang mở gì.
        assert!(app.on(10, Msg::Event(Event::Config(Box::new(app.config.clone())))).contains(&look));
        assert!(!app.on(20, Msg::Event(Event::Wake)).contains(&look));
    }
}
