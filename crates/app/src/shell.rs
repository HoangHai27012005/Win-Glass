//! Vòng chạy của thanh: nguồn báo sự kiện vào hàng đợi, luồng giao diện lấy hết một lượt, đưa qua
//! [`App::on`], làm các [`Effect`] rồi dựng lại một lần.

use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};

use pilune_core::app::{App, EdgePeek, Open, Pill};
use pilune_core::config::{Config, Edit, FullscreenBar, MotionFeel, SnapTool};
use pilune_core::data::{MonitorId, Ms, Rect, TrayClick, TrayId, WindowId};
use pilune_core::msg::{Action, Card, Effect, Emit, Event, Hot, Menu, Msg, Place, Why};
use pilune_core::{layout, procs, settings, snap as core_snap, widget};
use pilune_platform::agents::T3;
use pilune_platform::apps::{self, Apps};
use pilune_platform::arrange::Arrange;
use pilune_platform::catalog::{self, Catalog};
use pilune_platform::clips::Clips;
use pilune_platform::control::{self, ControlCenter};
use pilune_platform::dev::Dev;
use pilune_platform::downloads::Downloads;
use pilune_platform::files::Files;
use pilune_platform::find::Finder;
use pilune_platform::github::GitHubSource;
use pilune_platform::hooks::Hooks;
use pilune_platform::keys::{Keys, Want};
use pilune_platform::lyrics::LyricsSource;
use pilune_platform::machine::Machine;
use pilune_platform::media::MediaSource;
use pilune_platform::notices::Notices;
use pilune_platform::picker::{self, Pick, Picker};
use pilune_platform::plugins::Plugins;
use pilune_platform::procs::{self as platform_procs, Procs, QuietWindows};
use pilune_platform::quota::Quotas;
use pilune_platform::repos::{self, Repos};
use pilune_platform::screens::{self, Screen};
use pilune_platform::shelf::{self, Shelf};
use pilune_platform::sites::Sites;
use pilune_platform::status::{self, Status};
use pilune_platform::taskbar::Hidden;
use pilune_platform::tokens::TokenCount;
use pilune_platform::tray::{self, MenuWatch, Step, Tray};
use pilune_platform::wallpaper::Wallpaper;
use pilune_platform::walls::WallLibrary;
use pilune_platform::widgets::{Ctx, Widgets};
use pilune_platform::worker::{self, PollHandle, Worker};
use pilune_platform::{autostart, clean, desktop, icons, idle, secrets, system};
use pilune_ui::node::Key;
use pilune_ui::win::FileDrop;
use pilune_ui::{Frame, Input, RectF, Ui, Win};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, AllowSetForegroundWindow, GetCursorPos, GetForegroundWindow, GetWindowRect, HWND_TOP, HWND_TOPMOST,
    KillTimer, PostMessageW, PostQuitMessage, RegisterClassExW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SetForegroundWindow, SetTimer, SetWindowPos, WM_APP, WM_POWERBROADCAST, WM_SETTINGCHANGE, WM_TIMER,
    WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::w;

use crate::check::Check;
use crate::frames;
use crate::snap::{PinEvent, PinnedSnap, SnapOut, SnapOverlay};
use crate::view::{self, ARROW, Cluster, Cx, LYRIC_W, lyric_room, tray_key};

#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// Ẩn taskbar của Windows, nhận khay hệ thống và phím `Win`+số. Tắt để thử mà không đụng tới máy.
    pub take_over: bool,
    /// Tự mở mọi trang và thẻ, đo bộ nhớ rồi thoát.
    pub check: bool,
}

const WM_QUEUE: u32 = WM_APP + 1;
const TIMER_WAKE: usize = 1;
const TIMER_WAVE: usize = 2;
const TIMER_POP: usize = 3;
const TIMER_CHECK: usize = 4;
const TIMER_FS_EDGE: usize = 5;
pub(crate) const TIMER_TERM: usize = 6;
const TIMER_TRAY: usize = 7;
/// Nhịp xem menu của app khay còn mở không, chỉ chạy trong lúc nó mở.
const TRAY_MENU_MS: u32 = 100;
/// Thẻ khay mất quyền gõ trong chừng này sau cú bấm phải là do app mở menu.
const TRAY_MENU_OPENS: Ms = 3_000;
/// Mười lần mỗi giây. Đợt 0 đo được 15 lần làm `dwm.exe` tăng sát trần 0,5%.
const WAVE_MS: u32 = 100;
/// Chỉ chạy khi có app toàn màn hình ở chế độ `cham_mep`.
const FS_EDGE_MS: u32 = 50;

/// Cửa sổ nào của Pilune: thanh không bao giờ nhận phím, còn pill và thẻ thì có khi mở bằng cách bấm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Pill(MonitorId),
    Pop(MonitorId),
    /// Cửa sổ Cài đặt: tự nhận phím như mọi cửa sổ thường, nên không nằm trong phần giành và trả quyền gõ.
    Settings,
}

#[path = "term.rs"]
mod term;

enum Item {
    Term(term::Event),
    Shells(Vec<String>),
    MailSaved(Result<(), &'static str>),
    ConfigIo { text: String, error: bool },
    Msg(Msg),
    Pick(Pick),
    Snap(SnapOut),
    SnapReopen(pilune_core::data::Bitmap),
    Pin(PinEvent),
    OcrDone(Result<pilune_platform::snap::OcrOut, pilune_platform::snap::OcrError>),
    FocusLost(Role),
    Activated(Role),
    WantKeys(Role),
    ScreensChanged,
    GlassCheck,
}

/// Hàng đợi từ mọi luồng về luồng giao diện. Nhiều tin dồn lại chỉ gửi một thông điệp Windows.
#[derive(Default)]
struct Queue {
    items: Mutex<Vec<Item>>,
    posted: AtomicBool,
    host: AtomicIsize,
}

impl Queue {
    fn push(&self, item: Item) {
        self.items.lock().unwrap().push(item);
        self.post();
    }
    fn post(&self) {
        let host = self.host.load(Ordering::Acquire);
        if host != 0 && !self.posted.swap(true, Ordering::AcqRel) {
            // SAFETY: Chỉ gửi mã tin. Cửa sổ đã đóng thì Windows trả lỗi, không sao.
            if unsafe { PostMessageW(Some(HWND(host as _)), WM_QUEUE, WPARAM(0), LPARAM(0)) }.is_err() {
                self.posted.store(false, Ordering::Release);
            }
        }
    }
    fn take(&self) -> Vec<Item> {
        self.posted.store(false, Ordering::Release);
        std::mem::take(&mut self.items.lock().unwrap())
    }
}

thread_local! {
    static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
}

struct Monitor {
    screen: Screen,
    bar: Win<Action>,
    pill: Win<Action>,
    clusters: Vec<(Cluster, RectF)>,
    pill_rect: RectF,
    bar_frames: Vec<Frame<Action>>,
    pill_frames: Vec<Frame<Action>>,
    lyric_room: f32,
    fs_peek: EdgePeek,
}

/// Các nguồn dữ liệu. Thứ tự khai báo là thứ tự dừng: trả phím và khay trước, taskbar sau cùng.
struct Sources {
    keys: Option<Keys>,
    tray: Option<Tray>,
    _status: Status,
    wallpaper: Wallpaper,
    apps: Apps,
    media: MediaSource,
    notices: Notices,
    machine: Machine,
    procs: Procs,
    quotas: Quotas,
    sessions: pilune_platform::tokens::SessionWatch,
    trees: pilune_platform::worktrees::Browser,
    t3: Option<T3>,
    catalog: Catalog,
    repos: Repos,
    finder: Finder,
    control: ControlCenter,
    github: GitHubSource,
    dev: Dev,
    _sites: Sites,
    /// `None` khi người dùng tắt kho tạm.
    clips: Option<Clips>,
    walls: WallLibrary,
    widgets: Widgets,
    plugins: Plugins,
    tokens: TokenCount,
    hooks: Hooks,
    shelf: Shelf,
    lyrics: LyricsSource,
    /// `None` khi người dùng tắt báo tải file trên pill.
    downloads: Option<Downloads>,
    _idle: PollHandle,
    quiet: Option<QuietWindows>,
    hidden: Option<Hidden>,
}

struct Shell {
    term: term::Terminal,
    app: App,
    src: Sources,
    files: Files,
    worker: Worker,
    emit: Emit,
    arrange: Arc<Arrange>,
    queue: Arc<Queue>,
    host: HWND,
    ui: Rc<Ui>,
    /// Danh sách màn hình gốc theo DPI của Windows, trước khi nhân hệ số `[giao_dien] co`.
    raw_screens: Vec<Screen>,
    monitors: Vec<Monitor>,
    pop: Win<Action>,
    pop_on: Option<MonitorId>,
    /// Chỗ thẻ đang mở chảy ra, chốt từ lúc mở.
    pop_anchor: Option<(Place, RectF)>,
    pop_frames: Vec<Frame<Action>>,
    /// Alt+Tab. Cửa sổ riêng vì ảnh trực tiếp đè lên mọi thứ khác trong cùng cửa sổ.
    switch: Win<Action>,
    switch_frames: Vec<Frame<Action>>,
    /// Cửa sổ Cài đặt, chỉ tạo khi mở lần đầu rồi dùng lại.
    settings: Option<Win<Action>>,
    settings_frames: Vec<Frame<Action>>,
    /// Đang lấy màu: cửa sổ nhận chuột, và cửa sổ của kính lúp.
    picking: Option<(Picker, Win<Action>)>,
    chat: Option<pilune_platform::ask::Run>,
    /// Lớp phủ chụp màn hình đang mở; thả ra là trả ngay bộ nhớ ảnh các màn hình.
    snapping: Option<SnapOverlay>,
    /// Các ảnh đã ghim nổi lên màn hình.
    pinned_snaps: Vec<PinnedSnap>,
    /// Cửa sổ đang giữ quyền gõ, và cửa sổ của app khác để trả lại khi đóng.
    typing: Option<Role>,
    /// Mạng Wi-Fi đang có ô mật khẩu.
    asking: Option<String>,
    /// Màn hình đang mở danh sách Kho tạm có ô tìm cần tự nhận tiêu điểm.
    clips_focus: Option<MonitorId>,
    /// Lần bấm phải gần nhất vào icon trong thẻ khay, và menu của app đang mở từ đó.
    tray_right: Option<(Ms, MenuWatch)>,
    tray_menu: Option<MenuWatch>,
    focus_back: HWND,
    placed: Vec<(TrayId, Rect)>,
    wave: [f32; 4],
    wave_step: usize,
    wave_on: bool,
    fs_edge_on: bool,
    opt: Options,
    check: Option<Check>,
}

fn now() -> u64 {
    // SAFETY: Không có tham số. Cùng đồng hồ với `Media::at`.
    unsafe { GetTickCount64() }
}

/// Chạy thanh tới khi người dùng thoát.
pub fn run(opt: Options) -> ExitCode {
    match start(opt) {
        Ok(()) => {}
        Err(e) => {
            eprintln!("Không mở được Pilune: {e}");
            return ExitCode::FAILURE;
        }
    }
    let queue = SHELL.with_borrow(|s| s.as_ref().map(|s| s.queue.clone())).unwrap_or_default();
    let result = pilune_ui::run(move || queue.push(Item::ScreensChanged));
    let mut shell = SHELL.with_borrow_mut(Option::take);
    let failed = shell.as_mut().and_then(|s| s.check.take()).map(Check::finish).unwrap_or_default();
    drop(shell);
    for f in &failed {
        println!("LỖI: {f}");
    }
    if result.is_ok() && failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn start(opt: Options) -> windows::core::Result<()> {
    let queue = Arc::new(Queue::default());
    let emit: Emit = {
        let queue = queue.clone();
        Arc::new(move |ev| queue.push(Item::Msg(Msg::Event(ev))))
    };
    let ui = Ui::new()?;
    let host = host_window()?;
    let raw_screens = screens::screens()?;
    let worker = Worker::start();
    let (files, mut config, saved) = Files::open(emit.clone());
    let first_open = files.config_created();
    first_run(&files, &mut config, !opt.check);
    apply_look_ui(&ui, &config);
    let screens = scale_screens(&raw_screens, &config);

    // Ẩn taskbar trước rồi mới nhận khay, để icon khay không nháy trên taskbar cũ.
    let hidden = opt.take_over.then(|| Hidden::start(with_bar(&screens, &config), &frames::reserved(&config), emit.clone()));
    let hidden = match hidden {
        Some(Err(reason)) => {
            files.log("taskbar", &reason);
            emit(Event::TaskbarBusy(reason));
            None
        }
        other => other.and_then(Result::ok),
    };
    let log = |what: &str, e: String| files.log(what, &e);
    let tray = opt.take_over.then(|| Tray::start(emit.clone()).map_err(|e| log("khay", e)).ok()).flatten();
    let keys = opt
        .take_over
        .then(|| hot_keys(&queue, &config, hidden.is_some()).map_err(|e| log("phim", e.to_string())).ok())
        .flatten();
    let t3 = config.t3code.enabled.then(|| T3::start(&worker, emit.clone())).flatten();
    let src = Sources {
        keys,
        tray,
        _status: Status::start(&worker, emit.clone()),
        wallpaper: Wallpaper::start(
            &worker,
            &screens,
            |path, max| pilune_ui::load(path, max).ok(),
            pilune_ui::backdrop,
            emit.clone(),
        ),
        apps: Apps::start(&worker, emit.clone()),
        media: MediaSource::start(emit.clone(), pilune_ui::load_cover),
        notices: Notices::start(&worker, emit.clone()),
        machine: Machine::start(&worker, emit.clone()),
        procs: Procs::start(&worker, emit.clone()),
        quotas: Quotas::start(&worker, config.t3code.enabled, saved.quotas.clone(), emit.clone()),
        sessions: pilune_platform::tokens::SessionWatch::start(&worker, emit.clone()),
        trees: Default::default(),
        t3,
        catalog: Catalog::start(&worker, files.local().into(), emit.clone()),
        repos: Repos::start(&worker, config.start.du_an.clone(), emit.clone()),
        finder: Finder::start(emit.clone()),
        control: ControlCenter::start(&worker, &screens, emit.clone()),
        github: GitHubSource::start(&worker, config.github.bat, emit.clone()),
        dev: Dev::start(&worker, config.cong_dev.them.clone(), emit.clone()),
        _sites: Sites::start(&worker, config.theo_doi.server.clone(), emit.clone()),
        clips: config.kho_tam.bat.then(|| Clips::start(files.local().into(), emit.clone())),
        walls: walls(&worker, &files, &config, &screens, &emit),
        widgets: Widgets::new(Ctx {
            worker: worker.clone(),
            emit: emit.clone(),
            local: files.local().into(),
            config: config.clone(),
        }),
        plugins: Plugins::start(&worker, files.config_path().with_file_name("plugin"), &config, emit.clone(), Box::new(files.logger())),
        tokens: TokenCount::start(&worker, config.t3code.enabled, emit.clone()),
        hooks: Hooks::start(&worker, !config.t3code.enabled, emit.clone()),
        shelf: Shelf::start(&worker, files.local().join("ke.json"), emit.clone()),
        lyrics: LyricsSource::start(emit.clone()),
        downloads: config.pill.tai_file.then(|| Downloads::start(emit.clone())),
        _idle: idle::watch(&worker, emit.clone()),
        quiet: (!opt.check && config.don_ram.windows_nam_im && hidden.is_some())
            .then(|| QuietWindows::start(platform_procs::quiet_state_path(files.local()))),
        hidden,
    };
    src.apps.pinned(&config.ung_dung.meta_ids());
    if !config.ung_dung.icon.is_empty() {
        let icon_dir = files.local().join("icon");
        let entries = config.ung_dung.icon.clone();
        let emit_icons = emit.clone();
        worker.run(move || {
            let loaded = icons::load_custom_icons(&icon_dir, &entries, 48);
            emit_icons(Event::CustomIcons(loaded));
        });
    }
    src.quotas.refresh(Why::Idle);

    let pop = {
        let queue = queue.clone();
        Win::new(&ui, true, move |input| {
            // Thẻ chỉ mở ở một màn hình, nên màn hình thật được điền lúc lấy khỏi hàng đợi.
            queue.push(item(input, Role::Pop(MonitorId::MAX), MonitorId::MAX));
        })?
    };
    if let Err(e) = pop.accept_files() {
        files.log("tien-trinh", &e.to_string());
    }
    let switch = {
        let queue = queue.clone();
        Win::new(&ui, false, move |input| queue.push(item(input, Role::Pop(MonitorId::MAX), MonitorId::MAX)))?
    };
    let mut app = App::new(config, saved);
    app.name = desktop::display_name();
    app.home_dir = std::env::var("USERPROFILE").unwrap_or_default();
    app.taskbar_shown = src.hidden.is_none();
    app.autostart = autostart::enabled();
    app.glass_block = pilune_ui::win::glass_block();
    if first_open && !opt.check {
        app.settings = Some(settings::Settings {
            tab: settings::Tab::Hello,
            hello: true,
            ..settings::Settings::default()
        });
        app.settings_up = true;
    }
    src.repos.count_commits(app.config.github.bat);
    let mut shell = Shell {
        term: Default::default(),
        app,
        src,
        files,
        worker,
        emit,
        arrange: Arc::default(),
        queue: queue.clone(),
        host,
        ui,
        raw_screens,
        monitors: Vec::new(),
        pop,
        pop_on: None,
        pop_anchor: None,
        pop_frames: Vec::new(),
        switch,
        switch_frames: Vec::new(),
        settings: None,
        settings_frames: Vec::new(),
        picking: None,
        chat: None,
        snapping: None,
        pinned_snaps: Vec::new(),
        typing: None,
        asking: None,
        clips_focus: None,
        tray_right: None,
        tray_menu: None,
        focus_back: HWND::default(),
        placed: Vec::new(),
        wave: [0.0; 4],
        wave_step: 0,
        wave_on: false,
        fs_edge_on: false,
        opt,
        check: opt.check.then(Check::new),
    };
    let mut effects = Vec::new();
    shell.set_screens(screens, &mut effects)?;
    shell.render();
    for effect in effects {
        shell.perform(effect);
    }
    if opt.check {
        shell.timer(TIMER_CHECK, Some(500));
    }
    SHELL.set(Some(shell));
    queue.host.store(host.0 as isize, Ordering::Release);
    queue.post();
    Ok(())
}

/// Áp độ đậm chữ, kiểu chuyển động và hệ số cỡ giao diện vào `Ui`.
fn apply_look_ui(ui: &Ui, c: &Config) {
    ui.set_ui_scale(c.giao_dien.co.factor());
    ui.set_weight_shift(c.giao_dien.chu.delta());
    ui.set_motion(c.giao_dien.chuyen_dong == MotionFeel::Em, c.giao_dien.toc_do.factor());
}

/// Nhân cỡ giao diện vào tỉ lệ DPI của từng màn hình ở một chỗ duy nhất.
fn scale_screens(raw: &[Screen], c: &Config) -> Vec<Screen> {
    let factor = c.giao_dien.co.factor();
    raw.iter()
        .map(|s| {
            let mut s = s.clone();
            s.info.scale *= factor;
            s
        })
        .collect()
}

/// Những màn hình có thanh.
fn with_bar<'a>(screens: &'a [Screen], c: &Config) -> &'a [Screen] {
    if c.thanh.man_phu { screens } else { &screens[..screens.len().min(1)] }
}

fn walls(worker: &Worker, files: &Files, config: &Config, screens: &[Screen], emit: &Emit) -> WallLibrary {
    let folder = config.hinh_nen.thu_muc.clone();
    WallLibrary::start(worker, files.local(), folder, screens, |path, max| pilune_ui::load(path, max).ok(), emit.clone())
}

/// Lần chạy đầu: chép app ghim và icon khay đang hiện từ taskbar của Windows vào file cấu hình.
fn first_run(files: &Files, config: &mut Config, write: bool) {
    if config.ung_dung.ghim.is_none() {
        let pins = apps::taskbar_pins();
        if write {
            files.edit(&Edit::PinnedApps(pins.clone()));
        }
        config.ung_dung.ghim = Some(pins);
    }
    if config.khay.ghim.is_none() {
        let pinned = tray::default_pins();
        if write {
            files.edit(&Edit::Tray { pinned: pinned.clone(), order: config.khay.thu_tu.clone() });
        }
        config.khay.ghim = Some(pinned);
    }
    if config.start.ghim.is_none() {
        let pins = catalog::start_pins();
        if write {
            files.edit(&Edit::StartPins(pins.clone()));
        }
        config.start.ghim = Some(pins);
    }
}

fn keys_want(config: &Config, hidden: bool) -> Want {
    let pilune_snap = config.chup.dung == SnapTool::Pilune;
    Want {
        win: config.start.phim_win,
        tab: config.start.alt_tab,
        win_a: config.phim.win_a,
        win_b: config.phim.win_b,
        win_v: config.phim.win_v && config.kho_tam.bat,
        win_n: config.phim.win_n,
        win_s: config.phim.win_s,
        win_x: config.phim.win_x,
        volume: config.phim.am_luong,
        numbers: hidden,
        prtsc: pilune_snap && config.chup.phim_prtsc,
        chat: config
            .tro_chuyen
            .bat
            .then(|| core_snap::parse_shortcut(&config.tro_chuyen.phim))
            .flatten(),
        snap: pilune_snap
            .then(|| core_snap::parse_shortcut(&config.chup.phim))
            .flatten(),
        terminal: config.terminal.hotkey(),
    }
}

fn hot_keys(queue: &Arc<Queue>, config: &Config, hidden: bool) -> std::io::Result<Keys> {
    let queue = queue.clone();
    let want = keys_want(config, hidden);
    // Màn hình thật được điền lúc lấy khỏi hàng đợi.
    Keys::start(want, move |key| queue.push(Item::Msg(Msg::Do(0, Action::Hot(key)))))
}

fn item(input: Input<Action>, role: Role, monitor: MonitorId) -> Item {
    match input {
        Input::Do(Action::TrayClick(id, TrayClick::Right, _))
            if {
                // SAFETY: Đọc trạng thái phím Shift ngay trong callback WM_RBUTTONUP (cả trên thanh không giữ bàn phím).
                unsafe { GetAsyncKeyState(i32::from(VK_SHIFT.0)) < 0 }
            } =>
        {
            Item::Msg(Msg::Do(monitor, Action::Open(Place::Menu(Menu::Tray(id)))))
        }
        Input::Do(a) => Item::Msg(Msg::Do(monitor, a)),
        Input::Escape if role == Role::Settings => Item::Msg(Msg::Do(0, Action::Settings(settings::Do::Escape))),
        Input::Close => Item::Msg(Msg::Do(0, Action::Settings(settings::Do::Close))),
        Input::Escape => Item::Msg(Msg::Do(monitor, Action::Back)),
        Input::Activated => Item::Activated(role),
        Input::FocusLost => Item::FocusLost(role),
        Input::WantKeys => Item::WantKeys(role),
        Input::FileDrop(FileDrop::Enter) if matches!(role, Role::Pop(_)) => {
            Item::Msg(Msg::Do(monitor, Action::Procs(procs::Do::Drag(true))))
        }
        Input::FileDrop(FileDrop::Leave) if matches!(role, Role::Pop(_)) => {
            Item::Msg(Msg::Do(monitor, Action::Procs(procs::Do::Drag(false))))
        }
        Input::FileDrop(FileDrop::Drop(paths)) if matches!(role, Role::Pop(_)) => {
            Item::Msg(Msg::Do(monitor, Action::Procs(procs::Do::Drop(paths))))
        }
        Input::FileDrop(FileDrop::Enter) => Item::Msg(Msg::Do(monitor, Action::ShelfDrag(true))),
        Input::FileDrop(FileDrop::Leave) => Item::Msg(Msg::Do(monitor, Action::ShelfDrag(false))),
        Input::FileDrop(FileDrop::Drop(paths)) => Item::Msg(Msg::Do(monitor, Action::ShelfDrop(paths))),
    }
}

impl Shell {
    fn pump(&mut self) {
        loop {
            let items = self.queue.take();
            if items.is_empty() {
                break;
            }
            let alert = self.app.terminal_alert;
            let only_term = items.iter().all(|item| matches!(item, Item::Term(_)));
            let mut effects = Vec::new();
            for item in items {
                match item {
                    Item::Shells(list) => self.app.terminal_shells = Some(list),
                    Item::Term(e) => self.term_event(e),
                    Item::MailSaved(result) => {
                        if let Some(s) = &mut self.app.settings {
                            s.mail_err = result.err().map(String::from);
                        }
                    }
                    Item::ConfigIo { text, error } => {
                        if let Some(s) = &mut self.app.settings {
                            s.io_note = Some((text, error));
                        }
                    }
                    Item::Msg(msg) => self.feed(msg, &mut effects),
                    Item::Pick(Pick::Move { x, y, area }) => self.loupe(x, y, &area),
                    Item::Pick(Pick::Done(color)) => {
                        self.picking = None;
                        self.feed(Msg::Event(Event::Widget(widget::Data::Color(color))), &mut effects);
                    }
                    Item::Snap(out) => {
                        self.snapping = None;
                        self.on_snap_out(out);
                    }
                    Item::SnapReopen(bmp) => self.open_snap_reopen(bmp),
                    Item::Pin(PinEvent::Close(id)) => {
                        self.pinned_snaps.retain(|p| p.id != id);
                    }
                    Item::Pin(PinEvent::Copy(bmp)) => {
                        self.on_snap_out(SnapOut::Copy(bmp));
                    }
                    Item::OcrDone(res) => match res {
                        Ok(out) => {
                            if out.words > 0 {
                                self.try_to("clipboard", desktop::copy(self.host, &out.text));
                            }
                            self.feed(
                                Msg::Event(Event::Snap(core_snap::SnapEvent::OcrDone { words: out.words })),
                                &mut effects,
                            );
                        }
                        Err(e) => {
                            if let pilune_platform::snap::OcrError::Failed(ref msg) = e {
                                self.files.log("chup-ocr", msg);
                            }
                            self.feed(
                                Msg::Event(Event::Snap(core_snap::SnapEvent::Notice(e.user_message()))),
                                &mut effects,
                            );
                        }
                    },
                    // Đổi từ thẻ sang bảng cũng làm thẻ mất quyền gõ: chỉ đóng khi đúng nơi đang mở bị mất.
                    Item::Activated(Role::Settings) => self.clipboard_key(false),
                    Item::Activated(_) => {}
                    Item::FocusLost(role) => {
                        let role = match role {
                            Role::Pop(_) => Role::Pop(self.pop_on.unwrap_or(0)),
                            role => role,
                        };
                        if self.wants_typing() == Some(role) && !self.tray_menu_opens() {
                            self.feed(Msg::Do(0, Action::Dismiss), &mut effects);
                        }
                    }
                    // Bấm ô gõ trong bảng mở bằng rê chuột: giữ bảng lại để `move_typing` cấp quyền gõ ngay.
                    Item::WantKeys(Role::Pill(mon)) => {
                        if matches!(
                            self.app.open,
                            Some(Open { monitor: m, place: Place::Panel(_), held: false }) if m == mon
                        ) {
                            self.feed(Msg::Do(mon, Action::PillClick), &mut effects);
                        }
                    }
                    Item::WantKeys(_) => {}
                    Item::ScreensChanged => {
                        self.sync_glass();
                        if let Ok(raw) = screens::screens() {
                            self.raw_screens = raw;
                            let screens = scale_screens(&self.raw_screens, &self.app.config);
                            if let Err(e) = self.set_screens(screens, &mut effects) {
                                self.files.log("man-hinh", &e.to_string());
                            }
                        }
                    }
                    Item::GlassCheck => self.sync_glass(),
                }
            }
            // Dựng lại trước, để thẻ trả quyền gõ rồi mới đưa cửa sổ khác lên.
            if !only_term || alert != self.app.terminal_alert { self.render(); }
            for effect in effects {
                self.perform(effect);
            }
        }
    }

    fn feed(&mut self, msg: Msg, effects: &mut Vec<Effect>) {
        let msg = match msg {
            Msg::Do(MonitorId::MAX, action) => Msg::Do(self.pop_on.unwrap_or(0), action),
            msg => msg,
        };
        let msg = match msg {
            Msg::Do(m, Action::TrayClick(id, click, _)) => {
                Msg::Do(m, Action::TrayClick(id, click, self.tray_rect(m, id)))
            }
            Msg::Do(_, Action::Hot(key)) => Msg::Do(self.under_cursor(), Action::Hot(key)),
            msg => msg,
        };
        match &msg {
            Msg::Event(Event::ReducedMotion(on)) => {
                self.ui.reduced_motion(*on);
                self.sync_glass();
            }
            Msg::Event(Event::Battery(_)) => self.sync_glass(),
            Msg::Do(_, Action::Hot(Hot::Terminal)) => return self.term_event(term::Event::Cmd(pilune_core::term::Cmd::Toggle)),
            Msg::Do(_, Action::Term(c)) => return self.term_event(term::Event::Cmd(*c)),
            Msg::Event(Event::Agents(list)) => {
                use pilune_core::data::AgentState;
                self.src.dev.agents(
                    list.iter()
                        .flatten()
                        .any(|a| !matches!(a.state, AgentState::Done | AgentState::Failed)),
                );
                if let Some(agents) = list {
                    self.term_agents(agents);
                }
            }
            Msg::Event(Event::Away(on)) => self.worker.pause(*on),
            _ => {}
        }
        let old = matches!(msg, Msg::Event(Event::Config(_))).then(|| self.app.config.clone());
        effects.extend(self.app.on(now(), msg));
        let visible = matches!(
            self.app.open.as_ref().map(|o| &o.place),
            Some(Place::Panel(pilune_core::msg::Page::Agents))
        ) || self.app.side_of("agent").is_some();
        self.src.sessions.look(if visible {
            self.app.agents.as_deref().unwrap_or_default()
        } else {
            &[]
        });
        if let Some(old) = old {
            self.config_changed(&old, effects);
        }
    }

    /// Màn hình đang chứa tâm của một cửa sổ thuộc Pilune.
    fn monitor_of_hwnd(&self, hwnd: HWND) -> Option<MonitorId> {
        let mut r = windows::Win32::Foundation::RECT::default();
        // SAFETY: `hwnd` là cửa sổ của chính tiến trình, `r` là vùng ghi hợp lệ.
        unsafe { GetWindowRect(hwnd, &mut r).ok()? };
        let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        self.monitors.iter().position(|m| {
            let mr = m.screen.info.rect;
            (mr.x..mr.x + mr.w).contains(&cx) && (mr.y..mr.y + mr.h).contains(&cy)
        })
    }

    /// Màn hình đang có con trỏ chuột.
    fn under_cursor(&self) -> MonitorId {
        if self.app.config.thanh.man_phu { self.cursor_monitor() } else { 0 }
    }

    fn cursor_monitor(&self) -> MonitorId {
        let mut at = POINT::default();
        // SAFETY: `at` là vùng ghi hợp lệ.
        let _ = unsafe { GetCursorPos(&mut at) };
        let inside = |r: &Rect| (r.x..r.x + r.w).contains(&at.x) && (r.y..r.y + r.h).contains(&at.y);
        self.monitors.iter().position(|m| inside(&m.screen.info.rect)).unwrap_or(0)
    }

    fn clipboard_key(&mut self, confirmed: bool) {
        let Some(s) = &mut self.app.settings else { return };
        let Some(before) = (if confirmed { s.key_offer.take() } else { s.key_watch.take() }) else { return };
        let Some(p) = self.app.widgets.plugins.iter().find(|p| Some(p.id) == s.plugin) else { return };
        let Some(win) = &self.settings else { return };
        let Some(field) = p.fields.iter().find(|f| f.secret && f.hint.ends_with(['…', '.'])) else { return };
        // SAFETY: Chỉ đọc bộ đếm của Windows, không mở hay sửa clipboard.
        let sequence = || unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() };
        let current = sequence();
        if current == 0 || (current == before) != confirmed {
            return;
        }
        let Some(text) = pilune_ui::win::clipboard_text(win.hwnd()) else { return };
        if sequence() != current || !settings::key_matches(&field.hint, text.trim()) {
            return;
        }
        if confirmed {
            self.src.plugins.ask(&settings::Ask::Secret(p.id.into(), field.key.clone(), text.trim().into()));
        } else {
            s.key_offer = Some(current);
        }
    }

    fn sync_glass(&mut self) {
        self.app.glass_block = pilune_ui::win::glass_block();
        if !self.app.glass() {
            self.ui.release_glass();
        }
    }

    fn config_changed(&mut self, old: &Config, effects: &mut Vec<Effect>) {
        if old.terminal != self.app.config.terminal || old.thanh.vi_tri != self.app.config.thanh.vi_tri { self.term_config_changed(); }
        let hidden = self.src.hidden.is_some();
        if self.app.config.giao_dien != old.giao_dien {
            apply_look_ui(&self.ui, &self.app.config);
            if self.app.config.giao_dien.kinh != old.giao_dien.kinh {
                self.sync_glass();
            }
            if self.app.config.giao_dien.chu != old.giao_dien.chu {
                for m in &mut self.monitors {
                    m.bar_frames.clear();
                    m.pill_frames.clear();
                }
                self.pop_frames.clear();
                self.switch_frames.clear();
                self.settings_frames.clear();
            }
            if self.app.config.giao_dien.co != old.giao_dien.co {
                self.apply_scale(effects);
            }
        }
        let c = &self.app.config;
        if keys_want(c, hidden) != keys_want(old, hidden) && self.opt.take_over {
            self.src.keys = None;
            self.src.keys = hot_keys(&self.queue, c, hidden).map_err(|e| self.files.log("phim", &e.to_string())).ok();
        }
        if c.start.du_an != old.start.du_an {
            self.src.repos = Repos::start(&self.worker, c.start.du_an.clone(), self.emit.clone());
            self.src.repos.count_commits(c.github.bat);
        }
        self.src.apps.pinned(&c.ung_dung.meta_ids());
        if c.ung_dung.icon != old.ung_dung.icon {
            let icon_dir = self.files.local().join("icon");
            let entries = c.ung_dung.icon.clone();
            let emit = self.emit.clone();
            self.worker.run(move || {
                let loaded = icons::load_custom_icons(&icon_dir, &entries, 48);
                emit(Event::CustomIcons(loaded));
            });
        }
        if c.github != old.github {
            self.src.github = GitHubSource::start(&self.worker, c.github.bat, self.emit.clone());
            self.src.repos.count_commits(c.github.bat);
        }
        if c.cong_dev != old.cong_dev {
            self.src.dev = Dev::start(&self.worker, c.cong_dev.them.clone(), self.emit.clone());
        }
        if c.theo_doi != old.theo_doi {
            self.src._sites = Sites::start(&self.worker, c.theo_doi.server.clone(), self.emit.clone());
        }
        if c.kho_tam != old.kho_tam {
            self.src.clips = c.kho_tam.bat.then(|| Clips::start(self.files.local().into(), self.emit.clone()));
            if !c.kho_tam.bat {
                (self.emit)(Event::Clips(vec![]));
            }
        }
        if c.pill.tai_file != old.pill.tai_file {
            self.src.downloads = c.pill.tai_file.then(|| Downloads::start(self.emit.clone()));
            if !c.pill.tai_file {
                (self.emit)(Event::Downloads(vec![]));
            }
        }
        if c.hinh_nen != old.hinh_nen {
            let screens: Vec<Screen> = self.monitors.iter().map(|m| m.screen.clone()).collect();
            self.src.walls = walls(&self.worker, &self.files, c, &screens, &self.emit);
        }
        let kept = |c: &Config| (c.thanh.vi_tri, c.thanh.man_phu, c.thanh.tu_an, c.pill.dang, c.pill.mep, c.pill.chua_cho);
        if kept(c) != kept(old)
            && let Some(hidden) = &mut self.src.hidden
        {
            let screens: Vec<Screen> = self.monitors.iter().map(|m| m.screen.clone()).collect();
            hidden.update(with_bar(&screens, c), &frames::reserved(c));
        }
        if c != old {
            self.src.widgets.config(c);
            self.src.plugins.config(c);
        }
        let quiet_changed = c.don_ram.windows_nam_im != old.don_ram.windows_nam_im;
        let t3 = c.t3code.enabled;
        if t3 != old.t3code.enabled {
            self.src.t3 = t3.then(|| T3::start(&self.worker, self.emit.clone())).flatten();
            if !t3 {
                (self.emit)(Event::Agents(None));
            }
            self.src.quotas = Quotas::start(&self.worker, t3, self.app.quotas.clone(), self.emit.clone());
            self.src.quotas.refresh(Why::CardOpened);
            self.src.tokens = TokenCount::start(&self.worker, t3, self.emit.clone());
            self.src.hooks = Hooks::start(&self.worker, !t3, self.emit.clone());
        }
        if quiet_changed {
            self.sync_quiet_windows();
        }
    }

    // ---- Màn hình ----

    fn set_screens(&mut self, screens: Vec<Screen>, effects: &mut Vec<Effect>) -> windows::core::Result<()> {
        // Rút một màn hoặc các màn đổi thứ tự: đóng thẻ và huỷ lần rê chuột đang chờ, không để chúng nhảy sang màn khác.
        let same = |(i, m): (usize, &Monitor)| screens.get(i).is_some_and(|s| s.device == m.screen.device);
        if !self.monitors.iter().enumerate().all(same) {
            effects.extend(self.app.on(now(), Msg::Do(0, Action::Dismiss)));
        }
        self.monitors.truncate(screens.len());
        for (i, screen) in screens.iter().enumerate() {
            if i == self.monitors.len() {
                let queue = self.queue.clone();
                let bar = Win::new(&self.ui, false, move |x| queue.push(item(x, Role::Pill(i), i)))?;
                let queue = self.queue.clone();
                let pill = Win::new(&self.ui, false, move |x| queue.push(item(x, Role::Pill(i), i)))?;
                if let Err(e) = pill.accept_files() {
                    self.files.log("ke-file", &e.to_string());
                }
                self.monitors.push(Monitor {
                    screen: screen.clone(),
                    bar,
                    pill,
                    clusters: Vec::new(),
                    pill_rect: RectF::default(),
                    bar_frames: Vec::new(),
                    pill_frames: Vec::new(),
                    lyric_room: LYRIC_W,
                    fs_peek: EdgePeek::default(),
                });
            }
            let m = &mut self.monitors[i];
            m.screen = screen.clone();
            let info = &screen.info;
            for win in [&m.bar, &m.pill] {
                win.origin(info.rect.x, info.rect.y, info.scale);
            }
            self.pop_anchor = None;
            // Đổi tỉ lệ thì phải dựng lại dù cây giao diện không đổi.
            m.bar_frames.clear();
            m.pill_frames.clear();
        }
        let infos = screens.iter().map(|s| s.info.clone()).collect();
        effects.extend(self.app.on(now(), Msg::Event(Event::Monitors(infos))));
        self.src.apps.screens(&screens);
        self.src.control.screens(&screens);
        self.src.walls.screens(&screens);
        let mut own: Vec<isize> = [self.pop.hwnd(), self.switch.hwnd(), self.host].map(|h| h.0 as isize).into();
        own.extend(self.monitors.iter().flat_map(|m| [m.bar.hwnd().0 as isize, m.pill.hwnd().0 as isize]));
        self.src.apps.own(&own);
        self.src.wallpaper.screens(&screens);
        self.term_config_changed();
        if let Some(hidden) = &mut self.src.hidden {
            let c = &self.app.config;
            hidden.update(with_bar(&screens, c), &frames::reserved(c));
        }
        Ok(())
    }

    /// Cập nhật tỉ lệ mới cho mọi cửa sổ và vùng làm việc khi `[giao_dien] co` đổi, không nạp lại hình nền.
    fn apply_scale(&mut self, effects: &mut Vec<Effect>) {
        let screens = scale_screens(&self.raw_screens, &self.app.config);
        for (m, screen) in self.monitors.iter_mut().zip(&screens) {
            m.screen = screen.clone();
            let info = &screen.info;
            for win in [&m.bar, &m.pill] {
                win.origin(info.rect.x, info.rect.y, info.scale);
            }
            m.bar_frames.clear();
            m.pill_frames.clear();
        }
        self.pop_anchor = None;
        self.pop_frames.clear();
        self.switch_frames.clear();
        self.settings_frames.clear();
        let infos = screens.iter().map(|s| s.info.clone()).collect();
        effects.extend(self.app.on(now(), Msg::Event(Event::Monitors(infos))));
        if let Some(hidden) = &mut self.src.hidden {
            let c = &self.app.config;
            hidden.update(with_bar(&screens, c), &frames::reserved(c));
        }
    }

    fn logical_width(&self, i: MonitorId) -> f32 {
        let info = &self.monitors[i].screen.info;
        info.rect.w as f32 / info.scale
    }

    fn bar_visible(&self, i: usize) -> bool {
        if i > 0 && !self.app.config.thanh.man_phu {
            return false;
        }
        let fs = self.app.fullscreen.get(i).copied().unwrap_or(false);
        !fs || (self.app.config.thanh.toan_man_hinh == FullscreenBar::ChamMep
            && self.monitors.get(i).is_some_and(|m| m.fs_peek.shown))
    }

    fn set_fs_edge(&mut self) {
        let cham_mep = self.app.config.thanh.toan_man_hinh == FullscreenBar::ChamMep;
        for (i, m) in self.monitors.iter_mut().enumerate() {
            let fs = self.app.fullscreen.get(i).copied().unwrap_or(false);
            if !fs || !cham_mep {
                m.fs_peek.reset();
            }
        }
        // Không hỏi vị trí chuột định kỳ khi không có app toàn màn hình.
        let want = cham_mep
            && !self.app.away
            && self
                .app
                .fullscreen
                .iter()
                .enumerate()
                .any(|(i, &f)| f && (i == 0 || self.app.config.thanh.man_phu));
        if want != self.fs_edge_on {
            self.fs_edge_on = want;
            self.timer(TIMER_FS_EDGE, want.then_some(FS_EDGE_MS));
        }
    }

    fn fs_edge_tick(&mut self) {
        if self.app.config.thanh.toan_man_hinh != FullscreenBar::ChamMep || self.app.away {
            self.set_fs_edge();
            return;
        }
        let now_ms = now();
        let edges = [self.app.config.bar_below(), self.app.config.pill_below()];
        let mut changed = false;
        for i in 0..self.monitors.len() {
            let fs = self.app.fullscreen.get(i).copied().unwrap_or(false);
            if !fs || (i > 0 && !self.app.config.thanh.man_phu) {
                self.monitors[i].fs_peek.reset();
                continue;
            }
            let info = self.monitors[i].screen.info.clone();
            let r = info.rect;
            let open_here = self.app.open.as_ref().is_some_and(|o| o.monitor == i);
            let (at_edge, in_bar) = match apps::fullscreen_cursor_pos(r) {
                Some((x, y)) if (r.x..r.x + r.w).contains(&x) && (r.y..r.y + r.h).contains(&y) => {
                    let band = (54.0 * info.scale).ceil() as i32;
                    let edge = edges.iter().any(|&below| if below { y >= r.y + r.h - 3 } else { y <= r.y + 2 });
                    let near = |&below: &bool| if below { y >= r.y + r.h - band } else { y < r.y + band };
                    let bar = open_here || edges.iter().any(near);
                    (edge, bar)
                }
                _ => (false, open_here),
            };
            if self.monitors[i].fs_peek.step(now_ms, at_edge, in_bar) {
                changed = true;
            }
        }
        if changed {
            self.render();
        }
    }

    // ---- Dựng hình ----

    fn render(&mut self) {
        self.set_fs_edge();
        for i in 0..self.monitors.len() {
            let on = self.bar_visible(i);
            if on {
                let w = self.logical_width(i);
                if matches!(self.app.pill, Pill::Media(_)) && self.app.lyric_for_width().is_some() {
                    let room = lyric_room(&self.cx(i), w);
                    let m = &mut self.monitors[i];
                    m.lyric_room = frames::steady_room(m.lyric_room, room);
                }
                let (bar, clusters) = frames::bar(&self.cx(i), w);
                let m = &mut self.monitors[i];
                m.clusters = clusters;
                if m.bar_frames != bar {
                    m.bar_frames.clone_from(&bar);
                    m.bar.set(bar);
                }
                self.render_pill(i);
            } else {
                let m = &mut self.monitors[i];
                if !m.bar_frames.is_empty() {
                    m.bar_frames.clear();
                    m.bar.set(Vec::new());
                }
                if !m.pill_frames.is_empty() {
                    m.pill_frames.clear();
                    m.pill.set(Vec::new());
                }
            }
            let m = &self.monitors[i];
            show(&m.bar, on);
            show(&m.pill, on);
        }
        self.render_pop();
        self.render_switch();
        self.render_settings();
        self.move_typing();
        self.focus_password();
        self.focus_clips();
        self.place_tray();
        self.set_wave();
    }

    fn cx(&self, monitor: MonitorId) -> Cx<'_> {
        let lyric_room = self.monitors.get(monitor).map_or(LYRIC_W, |m| m.lyric_room);
        Cx { wave: self.wave, lyric_room, ..Cx::new(&self.app, monitor, self.ui.ink()) }
    }

    fn render_pill(&mut self, i: MonitorId) {
        let pill = frames::pill(&self.cx(i), self.logical_width(i));
        let m = &mut self.monitors[i];
        m.pill_rect = pill[0].rect;
        if m.pill_frames != pill {
            m.pill_frames.clone_from(&pill);
            m.pill.set(pill);
        }
    }

    /// Nơi thẻ hoặc menu chảy ra.
    fn anchor(&self, i: MonitorId, place: &Place) -> RectF {
        let m = &self.monitors[i];
        let key = |k: Key| m.bar.rect_of(k);
        let cluster = |c: Cluster| m.clusters.iter().find(|p| p.0 == c).map(|p| p.1);
        let found = match place {
            Place::Card(Card::Tray) => key(ARROW).or_else(|| cluster(Cluster::Status)),
            Place::Card(Card::Windows(id)) if id.is_empty() => key(Key::of("app-more")),
            Place::Card(Card::Group(idx)) | Place::Menu(Menu::Group(idx)) => {
                key(Key::at("group", *idx)).or_else(|| cluster(Cluster::Apps))
            }
            Place::Card(Card::Windows(id)) | Place::Menu(Menu::App(id)) => {
                let in_pop = (self.pop_on == Some(i)).then(|| self.pop.rect_of(Key::at("group-app", id))).flatten();
                in_pop
                    .or_else(|| key(Key::at("app", id)))
                    .or_else(|| self.app.group_of(id).and_then(|idx| key(Key::at("group", idx))))
                    .or_else(|| cluster(Cluster::Apps))
            }
            Place::Card(card) => cluster(frames::home(card)),
            Place::Menu(Menu::StartApp(id)) => m.pill.rect_of(Key::at("start-app", id)),
            Place::Menu(Menu::Windows) => key(Key::of("app-start")),
            Place::Menu(Menu::Cluster(id)) => cluster(Cluster::of(id)),
            Place::Menu(Menu::Tray(id)) => {
                let in_card = (self.pop_on == Some(i)).then(|| self.pop.rect_of(tray_key(*id))).flatten();
                in_card.or_else(|| key(tray_key(*id))).or_else(|| key(ARROW)).or_else(|| cluster(Cluster::Status))
            }
            Place::Menu(Menu::Pill) | Place::Panel(_) | Place::Chat | Place::Start => None,
        };
        found.unwrap_or(m.pill_rect)
    }

    fn render_pop(&mut self) {
        let open = self.app.open.clone().and_then(|mut o| {
            match (&o.place, &self.app.start.menu) {
                (Place::Start, Some(id)) => o.place = Place::Menu(Menu::StartApp(id.clone())),
                (Place::Start | Place::Chat | Place::Panel(_), _) => return None,
                _ => {}
            }
            Some(o)
        });
        let Some(open) = open.filter(|o| o.monitor < self.monitors.len()) else {
            self.pop_anchor = None;
            if !self.pop_frames.is_empty() {
                self.pop_frames.clear();
                self.pop.set(Vec::new());
                self.timer(TIMER_POP, Some(150));
            }
            return;
        };
        let i = open.monitor;
        if self.pop_on != Some(i) {
            // Sang màn hình khác thì không trượt ngang qua hai màn: đóng hẳn rồi mở mới.
            self.pop.set(Vec::new());
            self.pop.visible(false);
            self.pop_frames.clear();
            self.pop_on = Some(i);
            self.pop_anchor = None;
        }
        let info = &self.monitors[i].screen.info;
        self.pop.origin(info.rect.x, info.rect.y, info.scale);
        let kept = self.pop_anchor.take().filter(|(p, _)| frames::same_spot(p, &open.place));
        let anchor = kept.map_or_else(|| self.anchor(i, &open.place), |(_, r)| r);
        self.pop_anchor = Some((open.place.clone(), anchor));
        let frame = frames::pop(&self.cx(i), &open.place, self.logical_width(i), anchor);
        let frames: Vec<_> = frame.into_iter().collect();
        self.timer(TIMER_POP, None);
        if self.pop_frames != frames {
            self.pop_frames.clone_from(&frames);
            self.pop.set(frames);
        }
        show(&self.pop, true);
    }

    fn render_switch(&mut self) {
        let on = self.app.switch.as_ref().map(|s| s.monitor).filter(|&i| i < self.monitors.len());
        let frames = match on {
            Some(i) => vec![frames::switch(&self.cx(i), self.logical_width(i))],
            None => vec![],
        };
        if let Some(i) = on {
            let info = &self.monitors[i].screen.info;
            self.switch.origin(info.rect.x, info.rect.y, info.scale);
        }
        if self.switch_frames != frames {
            self.switch_frames.clone_from(&frames);
            self.switch.set(frames);
        }
        // Thả Alt là app được chọn phải thấy ngay, nên đóng không có chuyển động.
        show(&self.switch, on.is_some());
    }

    fn render_settings(&mut self) {
        if self.app.settings.as_ref().is_some_and(|s| s.tab == settings::Tab::Start)
            && self.app.terminal_shells.is_none()
        {
            self.app.terminal_shells = Some(Vec::new());
            let q = self.queue.clone();
            self.worker.slow(move || {
                let list = ["git-bash", "wsl"].into_iter()
                    .filter(|name| pilune_platform::term::shell(name).is_some())
                    .map(String::from).collect();
                q.push(Item::Shells(list));
            });
        }
        let Some(s) = &self.app.settings else {
            // Đóng là bỏ hẳn cửa sổ, để trả lại bộ nhớ vẽ của nó.
            self.settings_frames.clear();
            self.settings = None;
            return;
        };
        let i = s.monitor.min(self.monitors.len().saturating_sub(1));
        let frames = vec![frames::settings(&self.cx(i), s)];
        if self.settings.is_none() {
            let queue = self.queue.clone();
            match Win::window(&self.ui, "Cài đặt Pilune", move |x| queue.push(item(x, Role::Settings, 0))) {
                Ok(win) => self.settings = Some(win),
                Err(e) => return self.files.log("cai-dat", &e.to_string()),
            }
        }
        let Some(win) = &self.settings else { return };
        let cur_mon = self.monitor_of_hwnd(win.hwnd()).unwrap_or(i);
        let info = &self.monitors[cur_mon].screen.info;
        let opening = !win.is_visible();
        if opening {
            // Giữa màn hình đang mở. Sau đó người dùng kéo đi đâu thì nằm đó.
            let open_info = &self.monitors[i].screen.info;
            let (w, h) = view::settings::window_size(&self.cx(i));
            let mid = |start: i32, room: i32, size: f32| start + (room - (size * open_info.scale) as i32) / 2;
            win.origin(mid(open_info.rect.x, open_info.rect.w, w), mid(open_info.rect.y, open_info.rect.h, h), open_info.scale);
        }
        if self.settings_frames != frames {
            self.settings_frames.clone_from(&frames);
            if opening {
                win.set(frames);
            } else {
                win.rescale(info.scale, frames);
            }
        }
        if opening {
            win.visible(true);
        }
        if std::mem::take(&mut self.app.settings_up) && !self.opt.check {
            win.bring();
        }
    }

    // ---- Lấy màu ----

    fn pick_color(&mut self) {
        let queue = self.queue.clone();
        let started = Win::new(&self.ui, false, |_| {})
            .and_then(|win| Ok((Picker::start(move |p| queue.push(Item::Pick(p)))?, win)));
        match started {
            Ok(both) => self.picking = Some(both),
            Err(e) => self.files.log("lay-mau", &e.to_string()),
        }
    }

    // ---- Chụp màn hình ----

    fn own_hwnds(&self) -> Vec<WindowId> {
        let mut out: Vec<WindowId> = vec![self.host.0 as isize, self.pop.hwnd().0 as isize, self.switch.hwnd().0 as isize];
        for m in &self.monitors {
            out.push(m.bar.hwnd().0 as isize);
            out.push(m.pill.hwnd().0 as isize);
        }
        if let Some(s) = &self.settings {
            out.push(s.hwnd().0 as isize);
        }
        if let Some(s) = &self.snapping {
            out.push(s.hwnd().0 as isize);
        }
        for p in &self.pinned_snaps {
            out.push(p.hwnd().0 as isize);
        }
        out
    }

    fn start_snap(&mut self) {
        self.snapping = None;
        // Ẩn ngay thẻ đang thu nhỏ để không lọt vào ảnh chụp.
        self.pop.visible(false);
        self.pop_frames.clear();
        self.pop_on = None;
        let screens: Vec<Screen> = self.monitors.iter().map(|m| m.screen.clone()).collect();
        let own = self.own_hwnds();
        let captured = match pilune_platform::snap::capture_all(&screens, &own) {
            Ok(c) => c,
            Err(e) => {
                self.files.log("chup", &e.to_string());
                (self.emit)(Event::Snap(core_snap::SnapEvent::Notice("Không chụp được màn hình".into())));
                return;
            }
        };
        let shots = captured.into_iter().map(|c| c.shot).collect();
        let windows = pilune_platform::snap::visible_windows(&own);
        let accent = self.app.themes.first().map_or(pilune_core::color::Color::rgb(0x8ab4ff), |t| t.accent);
        let queue = self.queue.clone();
        match SnapOverlay::start(shots, windows, self.ui.ink().clone(), accent, move |out| {
            queue.push(Item::Snap(out));
        }) {
            Ok(overlay) => self.snapping = Some(overlay),
            Err(e) => self.files.log("chup", &e.to_string()),
        }
    }

    fn on_snap_out(&mut self, out: SnapOut) {
        match out {
            SnapOut::Cancel => {}
            SnapOut::Pin { bitmap, region } => {
                let accent = self.app.themes.first().map_or(pilune_core::color::Color::rgb(0x8ab4ff), |t| t.accent);
                let queue = self.queue.clone();
                match PinnedSnap::open(bitmap, region, accent, move |ev| queue.push(Item::Pin(ev))) {
                    Ok(pin) => self.pinned_snaps.push(pin),
                    Err(e) => self.files.log("chup-ghim", &e.to_string()),
                }
            }
            SnapOut::Ocr(bmp) => {
                let queue = self.queue.clone();
                worker::aside(move || {
                    let res = pilune_platform::snap::recognize(&bmp);
                    queue.push(Item::OcrDone(res));
                });
            }
            SnapOut::Copy(bmp) => {
                match pilune_platform::snap::build_clipboard_image(&bmp) {
                    Ok(clip) => {
                        if let Err(e) = pilune_platform::snap::copy_image_to_clipboard(self.host, &clip) {
                            self.files.log("chup-clipboard", &e.to_string());
                            (self.emit)(Event::Snap(core_snap::SnapEvent::Notice(
                                "Chưa chép được ảnh vào clipboard".into(),
                            )));
                            return;
                        }
                        let hist_dir = self.files.local().join("chup");
                        let emit = self.emit.clone();
                        let log = self.files.logger();
                        let png = clip.png;
                        worker::aside(move || match pilune_platform::snap::save_history(&hist_dir, &png) {
                            Ok(path) => emit(Event::Snap(core_snap::SnapEvent::Copied(
                                path.to_string_lossy().into_owned(),
                            ))),
                            Err(e) => {
                                log("chup-lich-su", &e.to_string());
                                emit(Event::Snap(core_snap::SnapEvent::Notice("Đã chép ảnh".into())));
                            }
                        });
                    }
                    Err(e) => {
                        self.files.log("chup-png", &e.to_string());
                        (self.emit)(Event::Snap(core_snap::SnapEvent::Notice("Không xuất được ảnh".into())));
                    }
                }
            }
            SnapOut::Save(bmp) => {
                let save_dir = pilune_platform::snap::resolve_save_dir(&self.app.config.chup.thu_muc);
                let hist_dir = self.files.local().join("chup");
                let emit = self.emit.clone();
                let log = self.files.logger();
                worker::aside(move || {
                    let png = match pilune_platform::snap::encode_png(&bmp) {
                        Ok(p) => p,
                        Err(e) => {
                            log("chup-png", &e.to_string());
                            emit(Event::Snap(core_snap::SnapEvent::Notice("Không mã hoá được PNG".into())));
                            return;
                        }
                    };
                    let stamp = pilune_platform::snap::local_stamp_now();
                    match pilune_platform::snap::save_unique_png(&save_dir, &stamp, &png) {
                        Ok(saved) => {
                            let history = pilune_platform::snap::save_history(&hist_dir, &png)
                                .ok()
                                .map(|p| p.to_string_lossy().into_owned());
                            emit(Event::Snap(core_snap::SnapEvent::Saved {
                                path: saved.to_string_lossy().into_owned(),
                                history,
                            }));
                        }
                        Err(e) => {
                            log("chup-luu", &e.to_string());
                            emit(Event::Snap(core_snap::SnapEvent::Notice("Không lưu được ảnh".into())));
                        }
                    }
                });
            }
        }
    }

    fn open_snap_reopen(&mut self, bmp: pilune_core::data::Bitmap) {
        self.snapping = None;
        let mon_idx = self.under_cursor().min(self.monitors.len().saturating_sub(1));
        let Some(mon) = self.monitors.get(mon_idx) else { return };
        let accent = self
            .app
            .themes
            .get(mon_idx)
            .map_or(pilune_core::color::Color::rgb(0x8ab4ff), |t| t.accent);
        let queue = self.queue.clone();
        match SnapOverlay::reopen(bmp, mon.screen.info.clone(), self.ui.ink().clone(), accent, move |out| {
            queue.push(Item::Snap(out));
        }) {
            Ok(overlay) => self.snapping = Some(overlay),
            Err(e) => self.files.log("chup-mo-lai", &e.to_string()),
        }
    }

    /// Kính lúp nằm chếch dưới con trỏ, sát mép màn hình thì đổi sang phía còn lại.
    fn loupe(&self, x: i32, y: i32, area: &[u8]) {
        let Some((_, win)) = &self.picking else { return };
        let i = self.monitors.iter().position(|m| {
            let r = m.screen.info.rect;
            (r.x..r.x + r.w).contains(&x) && (r.y..r.y + r.h).contains(&y)
        });
        let info = &self.monitors[i.unwrap_or(0)].screen.info;
        let place = |at: i32, start: i32, room: i32, size: f32| {
            const AWAY: f32 = 22.0;
            let (size, away) = ((size * info.scale) as i32, (AWAY * info.scale) as i32);
            if at + away + size > start + room { at - away - size } else { at + away }
        };
        let node = view::picker::loupe(area, picker::middle(area));
        let size = pilune_ui::layout(self.ui.ink(), &node, 400.0, 400.0).rect;
        // Dời cả cửa sổ chứ không dời khung bên trong: khung trượt theo lò xo nên sẽ đuổi theo sau chuột.
        let (x, y) = (place(x, info.rect.x, info.rect.w, size.w), place(y, info.rect.y, info.rect.h, size.h));
        win.origin(x, y, info.scale);
        win.set(vec![frames::loupe(size, node)]);
        show(win, true);
    }

    // ---- Quyền gõ ----

    fn wants_typing(&self) -> Option<Role> {
        let open = self.app.open.as_ref()?;
        match open.place {
            Place::Panel(_) => open.held.then_some(Role::Pill(open.monitor)),
            Place::Start | Place::Chat => Some(Role::Pill(open.monitor)),
            // Hình xem trước hoặc hàng nhóm hiện ra lúc rê chuột thì không được cướp chỗ đang gõ của app khác.
            Place::Card(Card::Windows(_) | Card::Group(_)) if !open.held => None,
            _ => Some(Role::Pop(open.monitor)),
        }
    }

    /// Ô mật khẩu hoặc ô đổi tên nhóm vừa hiện trong thẻ đang mở thì gõ được ngay, khỏi bấm thêm lần nữa.
    fn focus_password(&mut self) {
        let joining = self.app.control.wifi_ui.joining.as_ref().filter(|j| j.ask);
        let now = joining
            .map(|j| j.name.clone())
            .or_else(|| self.app.group_rename.as_ref().map(|(i, _, t)| format!("group-rename:{i}:{t}")));
        if now != self.asking {
            if now.is_some() {
                self.pop.focus();
            }
            self.asking = now;
        }
    }

    /// Trang Kho tạm vừa mở (hoặc vừa đóng xem trước) thì ô tìm nhận phím ngay.
    fn focus_clips(&mut self) {
        let now = self.app.open.as_ref().and_then(|o| {
            (o.held
                && o.place == Place::Panel(pilune_core::msg::Page::Clips)
                && self.app.coding.clip_ui.preview.is_none())
            .then_some(o.monitor)
        });
        if now != self.clips_focus {
            if let Some(mon) = now
                && let Some(m) = self.monitors.get(mon)
            {
                m.pill.focus();
            }
            self.clips_focus = now;
        }
    }

    fn move_typing(&mut self) {
        if self.check.as_ref().is_some_and(|c| !c.hovering()) {
            return;
        }
        let want = self.wants_typing();
        if want == self.typing {
            return;
        }
        let had = std::mem::replace(&mut self.typing, want);
        for (i, m) in self.monitors.iter().enumerate() {
            m.pill.takes_keys(want == Some(Role::Pill(i)));
        }
        // Menu nằm đè lên Start thì không được lấy quyền gõ của ô tìm.
        self.pop.takes_keys(matches!(want, Some(Role::Pop(_))));
        // SAFETY: Chỉ đọc cửa sổ đang ở trước.
        let front = unsafe { GetForegroundWindow() };
        let ours = self.owns(front);
        match want {
            Some(role) => {
                if had.is_none() && !ours {
                    self.focus_back = front;
                }
                match role {
                    Role::Pop(_) => self.pop.focus(),
                    Role::Pill(i) => self.monitors[i].pill.focus(),
                    Role::Settings => {}
                }
            }
            // Đang ở app khác rồi thì không giành lại.
            None if ours && !self.focus_back.is_invalid() => {
                // SAFETY: Cửa sổ có thể đã đóng, khi đó Windows bỏ qua.
                unsafe {
                    let _ = SetForegroundWindow(self.focus_back);
                }
            }
            None => {}
        }
    }

    fn owns(&self, hwnd: HWND) -> bool {
        hwnd == self.pop.hwnd() || self.monitors.iter().any(|m| hwnd == m.pill.hwnd() || hwnd == m.bar.hwnd())
    }

    // ---- Khay ----

    fn to_screen(&self, i: MonitorId, r: RectF) -> Rect {
        let info = &self.monitors[i].screen.info;
        let px = |v: f32| (v * info.scale).round() as i32;
        Rect { x: info.rect.x + px(r.x), y: info.rect.y + px(r.y), w: px(r.w), h: px(r.h) }
    }

    /// Chỗ của icon trên màn hình, để app đặt menu của nó sát icon.
    fn tray_rect(&self, i: MonitorId, id: TrayId) -> Rect {
        let i = i.min(self.monitors.len().saturating_sub(1));
        let Some(m) = self.monitors.get(i) else {
            return Rect { x: 0, y: 0, w: 0, h: 0 };
        };
        let in_card = (self.pop_on == Some(i)).then(|| self.pop.rect_of(tray_key(id))).flatten();
        let rect = in_card.or_else(|| m.bar.rect_of(tray_key(id))).or_else(|| m.bar.rect_of(ARROW));
        self.to_screen(i, rect.unwrap_or(m.pill_rect))
    }

    fn tray_open(&self) -> bool {
        matches!(self.app.open, Some(Open { place: Place::Card(Card::Tray), .. }))
    }

    /// Thẻ khay vừa mất quyền gõ vì app mở menu chuột phải: giữ thẻ lại và bắt đầu theo dõi menu đó.
    fn tray_menu_opens(&mut self) -> bool {
        let Some((at, watch)) = self.tray_right.take() else { return false };
        let now = now();
        if !self.tray_open() || now.saturating_sub(at) >= TRAY_MENU_OPENS {
            return false;
        }
        self.tray_menu = Some(watch.opened(now));
        self.timer(TIMER_TRAY, Some(TRAY_MENU_MS));
        true
    }

    fn tray_menu_tick(&mut self) {
        let front = self.tray_menu.as_ref().and_then(tray::front);
        let ours = front.is_some_and(|f| self.owns(HWND(f.hwnd as _)));
        let open = self.tray_open();
        let Some(watch) = self.tray_menu.as_mut().filter(|_| open && !ours) else {
            self.tray_menu = None;
            self.timer(TIMER_TRAY, None);
            return;
        };
        match (watch.step(now(), front), front) {
            (Step::Wait, _) | (_, None) => {}
            (Step::Back, Some(front)) => {
                self.pop.focus();
                // Mục vừa chọn trong menu vẫn được mở cửa sổ của app lên trước thẻ.
                // SAFETY: Chỉ cấp quyền lên trước cho tiến trình của app khay.
                let _ = unsafe { AllowSetForegroundWindow(front.pid) };
            }
            (Step::Leave, _) => {
                self.tray_menu = None;
                self.timer(TIMER_TRAY, None);
                self.queue.push(Item::Msg(Msg::Do(0, Action::Dismiss)));
            }
        }
    }

    fn place_tray(&mut self) {
        let (Some(tray), Some(m)) = (&self.src.tray, self.monitors.first()) else {
            return;
        };
        let ids = self.app.tray_pinned.iter().map(|t| t.id);
        let mut rects: Vec<_> = ids.filter_map(|id| Some((id, self.to_screen(0, m.bar.rect_of(tray_key(id))?)))).collect();
        if let Some(r) = m.bar.rect_of(ARROW) {
            rects.push((tray::ARROW, self.to_screen(0, r)));
        }
        if rects != self.placed {
            tray.place(rects.clone());
            self.placed = rects;
        }
    }

    // ---- Sóng nhạc ----

    fn set_wave(&mut self) {
        let app = &self.app;
        let pill_seen = |i: usize| {
            self.bar_visible(i)
                && !app.pill_tucked(i)
                && !app.open.as_ref().is_some_and(|o| o.monitor == i && matches!(o.place, Place::Chat | Place::Panel(_)))
        };
        let on = matches!(&app.pill, Pill::Media(m) if m.playing)
            && !app.away
            && !app.reduced_motion
            && (0..self.monitors.len()).any(pill_seen);
        if on != self.wave_on {
            self.wave_on = on;
            self.timer(TIMER_WAVE, on.then_some(WAVE_MS));
        }
    }

    /// Bốn cột theo độ lớn của tiếng đang phát. Mỗi cột một tỉ lệ khác nhau, xoay vòng để không lên xuống đều nhau.
    fn wave_tick(&mut self) {
        const SHAPE: [f32; 7] = [0.55, 1.0, 0.7, 0.9, 0.45, 0.8, 0.6];
        let level = status::peak().clamp(0.0, 1.0).sqrt();
        self.wave_step = self.wave_step.wrapping_add(1);
        let target = std::array::from_fn(|i| {
            let k = SHAPE[(self.wave_step * 3 + i * 2) % SHAPE.len()];
            // Làm tròn theo pixel của cột cao 14 px, để lúc im tiếng thì không có gì phải vẽ lại.
            ((0.15 + 0.85 * level * k) * 14.0).round() / 14.0
        });
        if target != self.wave {
            self.wave = target;
            for i in 0..self.monitors.len() {
                if self.bar_visible(i) {
                    self.render_pill(i);
                }
            }
        }
    }

    // ---- Việc phải làm ----

    fn perform(&mut self, effect: Effect) {
        // Kiểm tra thì không được đổi gì của người dùng.
        if self.opt.check
            && matches!(
                effect,
                Effect::Clean(_)
                    | Effect::Save(_)
                    | Effect::EditConfig(_)
                    | Effect::ShelfAdd(_)
                    | Effect::ShelfRemove(_)
                    | Effect::ShelfClear
                    | Effect::FetchLyrics(_)
                    | Effect::ForceKillApp(..)
                    | Effect::PickAppIcon(_)
                    | Effect::Procs(procs::Ask::Kill { .. } | procs::Ask::Eco { .. })
            )
        {
            return;
        }
        match effect {
            Effect::Wake(at) => {
                self.timer(TIMER_WAKE, at.map(|at| at.saturating_sub(now()).clamp(10, 86_400_000) as u32));
            }
            Effect::Activate(w) => apps::activate(w),
            Effect::Minimize(w) => apps::minimize(w),
            Effect::CloseWindow(w) => {
                if let Some(pid) = apps::close(w) {
                    let admin_task = self.app.config.don_ram.khong_hoi_quyen;
                    self.worker.slow(move || {
                        let _ = clean::close_window(w, pid, admin_task);
                    });
                }
            }
            Effect::InspectAppMenu(app_id, windows) => {
                let emit = self.emit.clone();
                self.worker.run(move || {
                    let (hung, can_kill) = apps::inspect_menu(&windows);
                    emit(Event::AppMenuStatus { app_id, hung, can_kill });
                });
            }
            Effect::ForceKillApp(_, windows) => self.worker.slow(move || apps::force_kill(&windows)),
            Effect::PickAppIcon(app_id) => {
                let icon_dir = self.files.local().join("icon");
                let emit = self.emit.clone();
                let log = self.files.logger();
                worker::aside(move || {
                    let Some(path) = icons::pick_icon_file() else { return };
                    match icons::import_custom_icon(&path, &icon_dir) {
                        Ok((file, pic)) => emit(Event::AppIconPicked(app_id, file, pic)),
                        Err(e) => {
                            log("doi-icon", &e.to_string());
                            emit(Event::Say("Không đọc được icon từ file đã chọn".into()));
                        }
                    }
                });
            }
            Effect::Launch(id) => self.aside("mo-app", move || {
                if let Some(appid) = pilune_platform::steam::app_id(&id) {
                    pilune_platform::steam::launch(appid)
                } else {
                    apps::launch(&id)
                }
            }),
            Effect::OpenStart => status::open_start(),
            Effect::NextKeyboard => status::next_keyboard(),
            Effect::LoadStart => {
                self.src.repos.refresh();
                self.src.finder.recent(self.app.start.repos.clone());
            }
            Effect::LoadIcons(ids) => {
                let mut custom = Vec::new();
                let mut rest = Vec::new();
                for id in ids {
                    if let Some(pic) = self.app.custom_icons.get(&id) {
                        custom.push((id, pic.clone()));
                    } else {
                        rest.push(id);
                    }
                }
                if !custom.is_empty() {
                    (self.emit)(Event::Icons(custom));
                }
                if !rest.is_empty() {
                    let scale = self.monitors.iter().map(|m| m.screen.info.scale).fold(1.0, f32::max);
                    self.src.catalog.icons(rest, (56.0 * scale).round() as u32);
                }
            }
            Effect::FindFiles(seq, query) => self.src.finder.find(seq, query, self.app.start.repos.clone()),
            Effect::AppVerb(id, verb) => self.aside("app", move || catalog::verb(&id, verb)),
            Effect::OpenRepo(path, pilune_core::msg::RepoIn::Terminal) if self.app.config.pilune_terminal() => {
                self.term_open(path);
                self.term_refresh();
            }
            Effect::Sys(pilune_core::msg::Sys::Terminal) if self.app.config.pilune_terminal() => {
                self.term_event(term::Event::Cmd(pilune_core::term::Cmd::New));
            }
            Effect::OpenRepo(path, how) => {
                let t3 = self.app.config.t3code.enabled;
                self.aside("du-an", move || repos::open(&path, how, t3));
            }
            Effect::OpenFile(path) => self.aside("file", move || {
                desktop::open_file(path.as_ref());
                Ok::<_, std::io::Error>(())
            }),
            Effect::OpenWindowsPage(idx) => self.aside("windows", move || catalog::open_windows_page(idx)),
            Effect::OpenUrl(url) => self.aside("web", move || system::open_url(&url)),
            Effect::TreeCounts(paths) => pilune_platform::worktrees::counts(paths, self.emit.clone()),
            Effect::Trees(seq, root, job) => {
                self.src
                    .trees
                    .run(seq, root, job, self.app.config.t3code.enabled, self.emit.clone())
            }
            Effect::Look(look) => {
                self.src.repos.look(look.project, look.changes);
                self.src.github.look(look.github);
                self.src.dev.look(look.ports, look.containers);
                self.src.tokens.look(look.tokens);
                self.src.walls.look(look.walls);
            }
            Effect::KillPort(port, pid) => self.src.dev.kill(port, pid),
            Effect::ContainerRun(id, on) => self.src.dev.container(&id, on),
            Effect::ClipCopy(id) => {
                if let Some(clips) = &self.src.clips {
                    clips.copy(id);
                }
            }
            Effect::ClipPaste { id, plain } => {
                if let Some(clips) = &self.src.clips {
                    // Bảng mở bằng rê chuột không lấy tiêu điểm, khi đó cửa sổ đang ở trước mới là nơi cần dán.
                    // SAFETY: Chỉ đọc cửa sổ đang ở trước.
                    let front = unsafe { GetForegroundWindow() };
                    let back = if self.owns(front) { self.focus_back } else { front };
                    let target = (!back.is_invalid() && !self.owns(back)).then_some(back.0 as isize);
                    clips.paste(id, plain, target);
                }
            }
            Effect::ClipPin(id) => {
                if let Some(clips) = &self.src.clips {
                    clips.pin(id);
                }
            }
            Effect::ClipDrop(id) => {
                if let Some(clips) = &self.src.clips {
                    clips.drop(id);
                }
            }
            Effect::ClipUndo => {
                if let Some(clips) = &self.src.clips {
                    clips.undo();
                }
            }
            Effect::ClipCommitDrop => {
                if let Some(clips) = &self.src.clips {
                    clips.commit_drop();
                }
            }
            Effect::ClipRead(id) => {
                if let Some(clips) = &self.src.clips {
                    clips.read(id);
                }
            }
            Effect::ClipClear => {
                if let Some(clips) = &self.src.clips {
                    clips.clear();
                }
            }
            Effect::WallSet(monitor, id) => self.src.walls.set(monitor, id),
            Effect::WallRandom(monitor, tab) => self.src.walls.random(monitor, tab),
            Effect::WallUndo(monitor) => self.src.walls.undo(monitor),
            Effect::Hook(tool, on) => self.src.hooks.set(tool, on),
            Effect::GitHubLogin => self.src.github.login(),
            Effect::WatchControl(page) => self.src.control.watch(page),
            Effect::Set(set) => self.src.control.set(set),
            Effect::Widgets(on, open) => {
                self.src.widgets.want(&on, open);
                self.src.plugins.want(&on, open);
            }
            Effect::Widget(widget::Ask::PickColor) => self.pick_color(),
            Effect::Widget(what) => self.src.widgets.ask(what),
            Effect::Settings(settings::Ask::Secret(owner, entry, password)) if owner == "tro_chuyen" => {
                self.aside("khoa", move || secrets::set(&owner, &entry, &password));
            }
            Effect::Settings(settings::Ask::Secret(owner, entry, password)) if owner == settings::MAIL => {
                let queue = self.queue.clone();
                self.src.widgets.save_mail(&self.files, entry, password, move |result| {
                    queue.push(Item::MailSaved(result));
                });
            }
            Effect::Settings(settings::Ask::KeyPage) => {
                if let Some(s) = &mut self.app.settings
                    && let Some(p) = self.app.widgets.plugins.iter().find(|p| Some(p.id) == s.plugin)
                    && let Some(url) = p.key_page.clone()
                {
                    // SAFETY: Chỉ đọc số thứ tự để bỏ qua nội dung có sẵn.
                    s.key_watch = Some(unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() });
                    s.key_offer = None;
                    self.aside("web", move || system::open_url(&url));
                }
            }
            Effect::Settings(settings::Ask::UseKey) => {
                self.clipboard_key(true);
                self.render_settings();
            }
            Effect::Settings(settings::Ask::ExportConfig) => {
                let exporter = self.files.exporter();
                let queue = self.queue.clone();
                self.aside("xuat-cau-hinh", move || {
                    let Some(path) = pilune_platform::files::pick_export_file() else {
                        return Ok::<(), String>(());
                    };
                    let (text, error) = match exporter(&path) {
                        Ok(report) => (report.summary(), false),
                        Err(err) => (err, true),
                    };
                    queue.push(Item::ConfigIo { text, error });
                    Ok(())
                });
            }
            Effect::Settings(settings::Ask::ImportConfig) => {
                let importer = self.files.importer();
                let queue = self.queue.clone();
                self.aside("nhap-cau-hinh", move || {
                    let Some(path) = pilune_platform::files::pick_import_file() else {
                        return Ok::<(), String>(());
                    };
                    let (text, error) = match importer(&path) {
                        Ok(_) => (
                            "Đã nhập cấu hình và áp dụng ngay. Bản cũ được lưu ở config.truoc-khi-nhap.toml.".into(),
                            false,
                        ),
                        Err(err) => (format!("Không nhập được cấu hình: {err}"), true),
                    };
                    queue.push(Item::ConfigIo { text, error });
                    Ok(())
                });
            }
            Effect::Settings(what) => {
                if let settings::Ask::Secret(owner, key, value) = &what
                    && matches!(owner.as_str(), settings::CALENDARS | settings::MAIL)
                {
                    self.try_to("khoa", secrets::set(owner, key, value));
                    self.src.widgets.secret(owner);
                    return;
                }
                if what == settings::Ask::Minimize
                    && let Some(win) = &self.settings
                {
                    win.minimize();
                }
                self.src.plugins.ask(&what);
            }
            Effect::ShelfAdd(paths) => self.src.shelf.add(paths),
            Effect::ShelfRemove(path) => self.src.shelf.remove(path),
            Effect::ShelfClear => self.src.shelf.clear(),
            Effect::ShelfRefresh => self.src.shelf.refresh(),
            Effect::Layout(what) => {
                let (arrange, emit) = (self.arrange.clone(), self.emit.clone());
                let screens = self.app.monitors.iter().map(|m| (m.rect, m.scale)).collect();
                Arrange::enqueue(&self.worker, move || match what {
                    layout::Ask::Read(ids) => emit(Event::Spots(arrange.read(&ids, &screens))),
                    layout::Ask::Grid(grid, monitor, ids) => arrange.grid(grid, monitor, &ids, &screens),
                    layout::Ask::Put(list, fresh) => arrange.put(&list, fresh, &screens),
                    layout::Ask::Undo => arrange.undo(),
                });
            }
            Effect::Chat(req) => {
                self.chat = None;
                if self.app.config.tro_chuyen.bat
                    && let Some(req) = req
                {
                    self.chat = Some(pilune_platform::ask::start(
                        self.app.config.tro_chuyen.clone(),
                        req,
                        self.emit.clone(),
                    ));
                }
            }
            Effect::Snap(what) => match what {
                core_snap::Ask::Start => self.start_snap(),
                core_snap::Ask::Reopen(path) => {
                    let queue = self.queue.clone();
                    let emit = self.emit.clone();
                    let log = self.files.logger();
                    worker::aside(move || match pilune_platform::snap::load_png_file(std::path::Path::new(&path)) {
                        Ok(bmp) => queue.push(Item::SnapReopen(bmp)),
                        Err(e) => {
                            log("chup-mo-lai", &e.to_string());
                            emit(Event::Snap(core_snap::SnapEvent::Notice(
                                "Không mở lại được ảnh chụp".into(),
                            )));
                        }
                    });
                }
                core_snap::Ask::LoadHistory => {
                    let dir = self.files.local().join("chup");
                    let emit = self.emit.clone();
                    self.worker.run(move || {
                        let items = pilune_platform::snap::list_history(&dir, 48);
                        emit(Event::Snap(core_snap::SnapEvent::History(items)));
                    });
                }
            },
            Effect::RevealFile(path) => self.aside("ke-file", move || shelf::reveal(&path)),
            Effect::FetchLyrics(key) => self.src.lyrics.fetch(key),
            Effect::KeepAwake(on) => system::keep_awake(on),
            Effect::Sys(what) => self.aside("he-thong", move || system::run(what)),
            Effect::SetVolume(v) => status::set_volume(v),
            Effect::TrayClick(id, click, at) => {
                if let Some(tray) = &self.src.tray {
                    let at = if at.w == 0 && at.h == 0 {
                        self.tray_rect(self.pop_on.unwrap_or(0), id)
                    } else {
                        at
                    };
                    if click == TrayClick::Right {
                        let now = now();
                        self.tray_right = Some((now, MenuWatch::new(now)));
                    }
                    tray.click(id, click, at);
                }
            }
            Effect::KillTray(id) => {
                if let Some(tray) = &self.src.tray {
                    tray.kill(id);
                }
            }
            Effect::Media(key) => self.src.media.press(key),
            Effect::Seek(at) => self.src.media.seek(at),
            Effect::CopyText(text) => {
                let copied = desktop::copy_secret(self.host, &text);
                (self.emit)(Event::Copied(text, copied.is_ok()));
                if let Err(e) = copied {
                    self.files.log("clipboard", &e.to_string());
                }
            }
            Effect::WifiKey => {
                let emit = self.emit.clone();
                worker::aside(move || emit(Event::WifiKey(control::wifi::key())));
            }
            Effect::Copy(text) => self.try_to("clipboard", desktop::copy(self.host, &text)),
            Effect::OpenAgent(thread) => {
                if let Some(t3) = &self.src.t3 {
                    t3.open(&thread);
                }
            }
            Effect::OpenNotice(id) => self.src.notices.open(id),
            Effect::CloseNotice(id) => self.src.notices.close(id),
            Effect::RefreshQuota(why) => self.src.quotas.refresh(why),
            Effect::WatchDetail(tab) => self.src.machine.watch(tab),
            Effect::Procs(ask) => match ask {
                procs::Ask::Watch(on) => self.src.procs.watch(on),
                procs::Ask::Kill { pid, start } => self.src.procs.kill(pid, start),
                procs::Ask::Eco { pid, start, on } => self.src.procs.eco(pid, start, on),
                procs::Ask::FileLock { seq, path } => self.src.procs.file_lock(seq, path),
            },
            Effect::Clean(zones) => {
                let c = self.app.config.don_ram.clone();
                let emit = self.emit.clone();
                self.worker.slow(move || clean::clean(&zones, &c.loai_tru, c.khong_hoi_quyen, emit));
            }
            Effect::Chime => status::chime(),
            Effect::Save(saved) => self.files.save(&saved),
            Effect::EditConfig(edit) => {
                self.files.edit(&edit);
                self.src.apps.pinned(&self.app.config.ung_dung.meta_ids());
            }
            Effect::OpenConfig => self.perform(Effect::OpenFile(self.files.config_path().to_string_lossy().into())),
            Effect::OpenLicenses => {
                let path = self.files.local().join("giay-phep.txt");
                self.aside("giay-phep", move || {
                    std::fs::write(&path, include_str!("../../../GIAY-PHEP.md"))?;
                    desktop::open_file(&path);
                    Ok::<_, std::io::Error>(())
                });
            }
            Effect::ShowTaskbar => self.toggle_taskbar(),
            Effect::SetAutostart(on) => {
                if let Err(e) = autostart::set(on) {
                    self.files.log("tu-chay", &e.to_string());
                }
                (self.emit)(Event::Autostart(autostart::enabled()));
            }
            // SAFETY: Kết thúc vòng lặp của chính luồng này.
            Effect::Quit => if self.terminal_quit() {
                // SAFETY: Dừng vòng lặp trên luồng của shell.
                unsafe { PostQuitMessage(0) }
            },
        }
    }

    /// Việc mở app có thể đứng chờ rất lâu, ví dụ tới khi người dùng trả lời hộp thoại xin quyền, nên không làm trên
    /// luồng giao diện.
    fn aside<E: std::fmt::Display>(&self, what: &'static str, job: impl FnOnce() -> Result<(), E> + Send + 'static) {
        let log = self.files.logger();
        worker::aside(move || {
            if let Err(e) = job() {
                log(what, &e.to_string());
            }
        });
    }

    fn try_to<E: std::fmt::Display>(&self, what: &str, result: Result<(), E>) {
        if let Err(e) = result {
            self.files.log(what, &e.to_string());
        }
    }

    fn toggle_taskbar(&mut self) {
        if self.src.hidden.take().is_none() && self.opt.take_over {
            let screens: Vec<Screen> = self.monitors.iter().map(|m| m.screen.clone()).collect();
            let c = &self.app.config;
            match Hidden::start(with_bar(&screens, c), &frames::reserved(c), self.emit.clone()) {
                Ok(h) => self.src.hidden = Some(h),
                Err(reason) => (self.emit)(Event::TaskbarBusy(reason)),
            }
        }
        self.app.taskbar_shown = self.src.hidden.is_none();
        self.sync_quiet_windows();
        if self.opt.take_over {
            let hidden = self.src.hidden.is_some();
            self.src.keys = None;
            self.src.keys = hot_keys(&self.queue, &self.app.config, hidden)
                .map_err(|e| self.files.log("phim", &e.to_string()))
                .ok();
        }
    }

    fn sync_quiet_windows(&mut self) {
        let want =
            !self.opt.check && self.app.config.don_ram.windows_nam_im && self.src.hidden.is_some();
        match (want, self.src.quiet.is_some()) {
            (true, false) => {
                let path = platform_procs::quiet_state_path(self.files.local());
                self.src.quiet = Some(QuietWindows::start(path));
            }
            (false, true) => {
                self.src.quiet = None;
            }
            _ => {}
        }
    }

    fn timer(&self, id: usize, after: Option<u32>) {
        // SAFETY: Hẹn giờ thuộc cửa sổ `host` của luồng này. Đặt lại cùng số thì thay cho lần trước.
        unsafe {
            match after {
                Some(ms) => {
                    SetTimer(Some(self.host), id, ms, None);
                }
                None => {
                    let _ = KillTimer(Some(self.host), id);
                }
            }
        }
    }

    fn on_timer(&mut self, id: usize) {
        match id {
            TIMER_WAKE => {
                self.timer(TIMER_WAKE, None);
                self.queue.push(Item::Msg(Msg::Event(Event::Wake)));
            }
            TIMER_TERM => self.term_tick(),
            TIMER_WAVE => self.wave_tick(),
            // Thẻ đã thu xong thì ẩn cửa sổ, 15 giây sau mặt vẽ của nó được bỏ.
            TIMER_POP if self.pop.settled() => {
                self.timer(TIMER_POP, None);
                self.pop.visible(false);
                self.pop_on = None;
            }
            TIMER_CHECK => self.check_step(),
            TIMER_FS_EDGE => self.fs_edge_tick(),
            TIMER_TRAY => self.tray_menu_tick(),
            _ => {}
        }
    }

    fn check_step(&mut self) {
        let Some(check) = &mut self.check else { return };
        let windows: Vec<HWND> = self.monitors.iter().flat_map(|m| [m.bar.hwnd(), m.pill.hwnd()]).collect();
        let Some((action, wait)) = check.next(&self.app, &windows, self.pop_frames.len()) else {
            return self.perform(Effect::Quit);
        };
        if let Some(action) = action {
            self.queue.push(Item::Msg(Msg::Do(0, action)));
        }
        self.timer(TIMER_CHECK, Some(wait));
    }
}

/// Hiện hay ẩn. Cửa sổ vừa hiện phải tự lên trên các cửa sổ luôn-ở-trên khác.
fn show(win: &Win<Action>, on: bool) {
    let was = win.is_visible();
    win.visible(on);
    if on && !was {
        // SAFETY: Cửa sổ của chính luồng này. `HWND_TOPMOST` đặt nhóm, `HWND_TOP` đưa lên đầu nhóm.
        unsafe {
            for after in [HWND_TOPMOST, HWND_TOP] {
                let _ = SetWindowPos(win.hwnd(), Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }
}

fn host_window() -> windows::core::Result<HWND> {
    // SAFETY: Lớp cửa sổ và tên là chuỗi tĩnh, hàm xử lý sống hết tiến trình.
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(host_proc),
            hInstance: instance,
            lpszClassName: w!("PiluneShell"),
            ..Default::default()
        };
        RegisterClassExW(&class);
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("PiluneShell"),
            w!(""),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
    }
}

unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_QUEUE | WM_TIMER | WM_SETTINGCHANGE | WM_POWERBROADCAST => {
            SHELL.with(|shell| {
                // Một lời gọi Windows bên trong có thể chạy vòng tin riêng. Tin còn trong hàng đợi, lượt đang chạy lấy tiếp.
                if let Ok(mut shell) = shell.try_borrow_mut()
                    && let Some(shell) = shell.as_mut()
                {
                    if msg == WM_TIMER {
                        shell.on_timer(wp.0);
                    } else if msg == WM_SETTINGCHANGE || msg == WM_POWERBROADCAST {
                        shell.queue.push(Item::GlassCheck);
                    } else {
                        shell.pump();
                    }
                }
            });
            LRESULT(0)
        }
        // SAFETY: Tin khác giao lại cho Windows.
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

#[cfg(test)]
mod chat_tests {
    use super::keys_want;
    #[test]
    fn shortcuts() {
        let mut c = pilune_core::config::Config::default();
        assert!(keys_want(&c, false).chat.is_none());
        c.tro_chuyen.bat = true;
        assert_eq!(keys_want(&c, false).chat, pilune_core::snap::parse_shortcut("Alt+C"));
        c.tro_chuyen.phim.clear();
        assert!(keys_want(&c, false).chat.is_none());
    }
}
