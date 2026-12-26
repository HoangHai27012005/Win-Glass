#![windows_subsystem = "windows"]

//! Bộ cài Pilune một file (`Pilune-Setup.exe`).

mod view;

use pilune_core::t;
use std::cell::RefCell;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use pilune_core::data::Pic;
use pilune_platform::install::{self, Autostart, Binaries, InstallOptions, Target};
use pilune_platform::{autostart, screens};
use pilune_ui::{Input, Ui, Win};
use view::{Action, Model, Phase};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, KillTimer, PostMessageW, PostQuitMessage, RegisterClassExW,
    SetTimer, WM_APP, WM_TIMER, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::w;

#[cfg(pilune_bundle)]
const PILUNE_EXE: &[u8] = include_bytes!(env!("PILUNE_EXE"));
#[cfg(not(pilune_bundle))]
const PILUNE_EXE: &[u8] = &[];

#[cfg(pilune_bundle)]
const PILUNE_CLEAN_EXE: &[u8] = include_bytes!(env!("PILUNE_CLEAN_EXE"));
#[cfg(not(pilune_bundle))]
const PILUNE_CLEAN_EXE: &[u8] = &[];

const WM_QUEUE: u32 = WM_APP + 1;
const TIMER_CLOSE: usize = 1;
const CLOSE_DELAY_MS: u32 = 1200;

enum Msg {
    Ui(Input<Action>),
    Finished(Result<Vec<String>, String>),
}

#[derive(Default)]
struct Queue {
    items: Mutex<Vec<Msg>>,
    posted: AtomicBool,
    host: AtomicIsize,
}

impl Queue {
    fn push(&self, msg: Msg) {
        self.items.lock().unwrap().push(msg);
        self.post();
    }
    fn post(&self) {
        let host = self.host.load(Ordering::Acquire);
        if host != 0 && !self.posted.swap(true, Ordering::AcqRel) {
            // SAFETY: Chỉ gửi mã tin về cửa sổ ẩn trên luồng giao diện.
            if unsafe { PostMessageW(Some(HWND(host as _)), WM_QUEUE, WPARAM(0), LPARAM(0)) }.is_err() {
                self.posted.store(false, Ordering::Release);
            }
        }
    }
    fn take(&self) -> Vec<Msg> {
        self.posted.store(false, Ordering::Release);
        std::mem::take(&mut self.items.lock().unwrap())
    }
}

struct AppState {
    target: Target,
    model: Model,
    autostart_touched: bool,
    logo: Pic,
    win: Win<Action>,
    host: HWND,
    queue: Arc<Queue>,
}

thread_local! {
    static STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

fn embedded() -> Binaries<'static> {
    Binaries { pilune: PILUNE_EXE, clean: PILUNE_CLEAN_EXE }
}

fn main() -> ExitCode {
    let silent = std::env::args().skip(1).any(|a| a == "--im-lang");
    if silent {
        return run_silent();
    }
    match run_gui() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Không mở được bộ cài Pilune: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run_silent() -> ExitCode {
    let Ok(target) = Target::real() else {
        return ExitCode::FAILURE;
    };
    target.apply_language();
    match install::install(&target, embedded(), InstallOptions::default()) {
        Ok(warnings) => {
            if !warnings.is_empty() {
                eprintln!("{}", install::hook_warning(&warnings));
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn run_gui() -> Result<(), String> {
    let target = Target::real()?;
    target.apply_language();
    let updating = install::is_installed(&target);
    let autostart = if updating { autostart::enabled() } else { true };
    let model = Model {
        phase: Phase::Ready,
        updating,
        autostart,
        install_dir: target.install_dir.display().to_string(),
        version: env!("CARGO_PKG_VERSION").into(),
    };

    let ui = Ui::new().map_err(|e| format!("Ui::new: {e}"))?;
    let host = host_window().map_err(|e| format!("host_window: {e}"))?;
    let queue = Arc::new(Queue::default());
    let win = {
        let q = queue.clone();
        Win::window(&ui, t!("Cài đặt Pilune", "Pilune setup"), move |input| q.push(Msg::Ui(input)))
            .map_err(|e| format!("Win::window: {e}"))?
    };

    let logo = view::logo();
    let screens = screens::screens().map_err(|e| format!("screens: {e}"))?;
    if let Some(first) = screens.first() {
        let info = &first.info;
        let (w, h) = view::SIZE;
        let x = info.rect.x + (info.rect.w - (w * info.scale) as i32) / 2;
        let y = info.rect.y + (info.rect.h - (h * info.scale) as i32) / 2;
        win.origin(x, y, info.scale);
    }
    win.set(vec![view::frame(&model, &logo)]);
    win.visible(true);
    win.bring();

    STATE.set(Some(AppState {
        target,
        model,
        autostart_touched: false,
        logo,
        win,
        host,
        queue: queue.clone(),
    }));
    queue.host.store(host.0 as isize, Ordering::Release);
    queue.post();

    let result = pilune_ui::run(|| {});
    STATE.set(None);
    result.map_err(|e| format!("run: {e}"))
}

impl AppState {
    fn render(&self) {
        self.win.set(vec![view::frame(&self.model, &self.logo)]);
    }

    fn pump(&mut self) {
        let items = self.queue.take();
        for item in items {
            match item {
                Msg::Ui(Input::Do(Action::ToggleAutostart)) => {
                    if matches!(self.model.phase, Phase::Ready) {
                        self.model.autostart = !self.model.autostart;
                        self.autostart_touched = true;
                        self.render();
                    }
                }
                Msg::Ui(Input::Do(Action::Start)) => {
                    if matches!(self.model.phase, Phase::Ready | Phase::Error(_)) {
                        self.begin_install();
                    }
                }
                Msg::Ui(Input::Do(Action::Close) | Input::Close | Input::Escape) => {
                    if !matches!(self.model.phase, Phase::Installing) {
                        // SAFETY: Kết thúc vòng tin nhắn của chính luồng giao diện này.
                        unsafe { PostQuitMessage(0) };
                    }
                }
                Msg::Ui(_) => {}
                Msg::Finished(Ok(warnings)) if !warnings.is_empty() => {
                    self.model.phase = Phase::Done;
                    self.render();
                    let message = windows::core::HSTRING::from(install::hook_warning(&warnings));
                    // SAFETY: Chuỗi sống suốt lời gọi, cửa sổ thuộc luồng giao diện này.
                    unsafe {
                        use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_OK, MB_TOPMOST, MB_SETFOREGROUND};
                        let _ = MessageBoxW(Some(self.host), &message, t!(w!("Đã cài Pilune"), w!("Pilune installed")), MB_OK | MB_TOPMOST | MB_SETFOREGROUND);
                    }
                }
                Msg::Finished(Ok(_)) => {
                    self.model.phase = Phase::Done;
                    self.render();
                    // SAFETY: Hẹn đóng cửa sổ sau khi Pilune đã được mở.
                    unsafe {
                        SetTimer(Some(self.host), TIMER_CLOSE, CLOSE_DELAY_MS, None);
                    }
                }
                Msg::Finished(Err(err)) => {
                    self.model.phase = Phase::Error(err);
                    self.render();
                }
            }
        }
    }

    fn begin_install(&mut self) {
        self.model.phase = Phase::Installing;
        self.render();
        let target = self.target.clone();
        let queue = self.queue.clone();
        let autostart = if self.autostart_touched {
            Autostart::Set(self.model.autostart)
        } else {
            Autostart::KeepOnUpdate(self.model.autostart)
        };
        let opts = InstallOptions { autostart, ..Default::default() };
        thread::spawn(move || {
            let res = install::install(&target, embedded(), opts);
            queue.push(Msg::Finished(res));
        });
    }

    fn on_timer(&self, id: usize) {
        if id == TIMER_CLOSE {
            // SAFETY: Huỷ bộ hẹn và thoát bộ cài sau khi hoàn tất.
            unsafe {
                let _ = KillTimer(Some(self.host), TIMER_CLOSE);
                PostQuitMessage(0);
            }
        }
    }
}

fn host_window() -> windows::core::Result<HWND> {
    // SAFETY: Lớp cửa sổ ẩn và hàm xử lý tĩnh sống trọn vòng đời tiến trình.
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(host_proc),
            hInstance: instance,
            lpszClassName: w!("PiluneSetupHost"),
            ..Default::default()
        };
        RegisterClassExW(&class);
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("PiluneSetupHost"),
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
        WM_QUEUE | WM_TIMER => {
            STATE.with(|cell| {
                if let Ok(mut state) = cell.try_borrow_mut()
                    && let Some(state) = state.as_mut()
                {
                    if msg == WM_TIMER {
                        state.on_timer(wp.0);
                    } else {
                        state.pump();
                    }
                }
            });
            LRESULT(0)
        }
        // SAFETY: Chuyển tiếp tin khác cho Windows.
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hook_warning_follows_language() {
        let tools = ["codex".to_owned()];
        let vi = install::hook_warning(&tools);
        pilune_core::lang::set_english(true);
        let en = install::hook_warning(&tools);
        pilune_core::lang::set_english(false);
        assert!(en.starts_with("Could not update hooks for Codex"));
        assert_eq!(install::hook_warning(&tools), vi);
    }

    #[test]
    fn frame_matches_window_size_and_logo_is_drawn() {
        let logo = view::logo();
        assert_eq!((logo.0.w, logo.0.h), (144, 144));
        assert!(logo.0.px.iter().any(|&b| b != 0));
        let model = Model {
            phase: Phase::Ready,
            updating: false,
            autostart: true,
            install_dir: r"C:\Users\ban\AppData\Local\Programs\Pilune".into(),
            version: env!("CARGO_PKG_VERSION").into(),
        };
        let frame = view::frame(&model, &logo);
        assert_eq!((frame.rect.w, frame.rect.h), view::SIZE);
    }
}
