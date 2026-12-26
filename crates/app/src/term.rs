use pilune_core::t;
use super::{Item, Queue, Shell, now};
use pilune_core::term::{Cmd, State, Tabs, shortcut};
use pilune_platform::{
    clips, system,
    term::{
        Session, Size,
        vt::{
            grid::{Dimensions, Scroll},
            index::{Column, Line, Point, Side},
            selection::{Selection, SelectionType},
            term::TermMode as Mode,
        },
    },
};
use pilune_ui::{
    Input, RectF, Win,
    grid::{Row, width},
};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use windows::{
    Win32::{
        Foundation::{HWND, POINT},
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::HSTRING,
};
use crate::shell::TIMER_TERM as TIMER;
pub(super) enum Event {
    Cmd(Cmd),
    Blur,
    Raw(u32, usize, isize, u8, i32, i32),
    Ready(u64, Option<Session>),
    Dirty(u64),
    Paste(u64, String),
    Tick,
}
#[derive(Default)]
pub(super) struct Terminal {
    tabs: Tabs,
    win: Option<Win<Cmd>>,
    sessions: HashMap<u64, (Option<Session>, Arc<AtomicBool>)>,
    rows: Vec<Row>,
    monitor: usize,
    force: bool,
    scheduled: bool,
    esc: Option<u64>,
    high: Option<u16>,
    pending: Option<u16>,
    selecting: bool,
}
fn ask(hwnd: HWND, s: &str) -> bool {
    // SAFETY: Hộp thoại cùng luồng UI, chuỗi sống qua lời gọi.
    unsafe {
        MessageBoxW(
            Some(hwnd),
            &HSTRING::from(s),
            &HSTRING::from(t!("Terminal của Pilune", "Pilune terminal")),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        ) == IDYES
    }
}
fn key(vk: u16, mods: u8, mode: Mode) -> String {
    let m = 1 + mods;
    if mode.intersects(Mode::KITTY_KEYBOARD_PROTOCOL)
        && (mods & 6 != 0 || (mods != 0 && vk <= 27) || mode.contains(Mode::REPORT_ALL_KEYS_AS_ESC))
        && matches!(vk,8|9|13|27|32|48..=57|65..=90)
    {
        let code = match vk {
            8 => 127,
            65..=90 => vk + 32,
            _ => vk,
        };
        return format!("\x1b[{code};{m}u");
    }
    let end = match vk {
        37 => "D",
        38 => "A",
        39 => "C",
        40 => "B",
        36 => "H",
        35 => "F",
        112 => "P",
        113 => "Q",
        114 => "R",
        115 => "S",
        8 => return "\x7f".into(),
        9 => return if mods == 1 { "\x1b[Z" } else { "\t" }.into(),
        13 => return "\r".into(),
        27 => return "\x1b".into(),
        33 | 34 | 45 | 46 | 116..=123 => {
            let n = match vk {
                33 => 5,
                34 => 6,
                45 => 2,
                46 => 3,
                _ => [15, 17, 18, 19, 20, 21, 23, 24][(vk - 116) as usize],
            };
            return if mods == 0 {
                format!("\x1b[{n}~")
            } else {
                format!("\x1b[{n};{m}~")
            };
        }
        _ => return String::new(),
    };
    if mods != 0 {
        format!("\x1b[1;{m}{end}")
    } else if mode.contains(Mode::APP_CURSOR) || vk >= 112 {
        format!("\x1bO{end}")
    } else {
        format!("\x1b[{end}")
    }
}
fn paste(s: &str, bracket: bool) -> String {
    let s = s.replace(['\x1b', '\0', '\u{9b}'], "");
    if bracket {
        format!("\x1b[200~{s}\x1b[201~")
    } else {
        s.replace("\r\n", "\r").replace('\n', "\r")
    }
}
fn url(s: &str, col: usize) -> Option<&str> {
    let at = s.char_indices().nth(col)?.0;
    let start = s[..at]
        .rfind(char::is_whitespace)
        .map_or(0, |i| i + s[i..].chars().next().unwrap().len_utf8());
    let link = s[start..]
        .split_whitespace()
        .next()?
        .trim_matches(['(', ')', '<', '>', '"']);
    (link.starts_with("https://") || link.starts_with("http://")).then_some(link)
}
fn input(q: &Queue, msg: u32, w: usize, l: isize) -> bool {
    if !matches!(
        msg,
        WM_KEYDOWN
            | WM_KEYUP
            | WM_SYSKEYDOWN
            | WM_SYSKEYUP
            | WM_CHAR
            | WM_SYSCHAR
            | WM_MOUSEWHEEL
            | WM_LBUTTONDOWN
            | WM_LBUTTONUP
            | WM_MOUSEMOVE
    ) {
        return false;
    }
    if msg == WM_MOUSEMOVE && w & 1 == 0 {
        return false;
    }
    let mut p = POINT::default();
    // SAFETY: Chỉ đọc vị trí và trạng thái phím của luồng UI.
    let mods = unsafe {
        let _ = GetCursorPos(&mut p);
        let down = |k: VIRTUAL_KEY| u8::from(GetKeyState(i32::from(k.0)) < 0);
        down(VK_SHIFT) | down(VK_MENU) << 1 | down(VK_CONTROL) << 2
    };
    q.push(Item::Term(Event::Raw(msg, w, l, mods, p.x, p.y)));
    !matches!(msg, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP)
}
impl Shell {
    pub(super) fn term_config_changed(&mut self) {
        self.term.force = true;
        if !self.app.config.terminal.bat {
            self.term.tabs.visible = false;
        }
        self.term_refresh();
    }
    pub(super) fn term_agents(&mut self, a: &[pilune_core::data::Agent]) {
        if !self.term.tabs.list.is_empty() {
            self.term.tabs.agents(a, now());
            self.term_refresh();
        }
    }
    pub(super) fn terminal_quit(&self) -> bool {
        !self.term.tabs.busy()
            || ask(
                self.host,
                t!("Vẫn còn lệnh đang chạy. Thoát Pilune và dừng lệnh?", "A command is running. Exit Pilune and stop it?"),
            )
    }
    pub(super) fn term_tick(&mut self) {
        self.timer(TIMER, None);
        self.term.scheduled = false;
        self.queue.push(Item::Term(Event::Tick));
    }
    pub(super) fn term_open(&mut self, dir: String) {
        let shell = self.app.config.terminal.vo.clone();
        let id = self.term.tabs.add(dir.clone());
        self.term.tabs.get(id).unwrap().title = match shell.as_str() {
            "cmd" => "cmd",
            "git-bash" => "Git Bash",
            "wsl" => "WSL",
            _ => "PowerShell",
        }
        .into();
        let q = self.queue.clone();
        let flag = Arc::new(AtomicBool::new(false));
        self.term.sessions.insert(id, (None, flag.clone()));
        self.worker.slow(move || {
            let wake = q.clone();
            let command =
                pilune_platform::term::shell(&shell).or_else(|| pilune_platform::term::shell(""));
            let p = command.and_then(|cmd| {
                Session::open(&cmd, &dir, Size(100, 30), move || {
                    if !flag.swap(true, Ordering::AcqRel) {
                        wake.push(Item::Term(Event::Dirty(id)))
                    }
                })
                .ok()
            });
            q.push(Item::Term(Event::Ready(id, p)));
        });
        self.term.monitor = self.cursor_monitor();
        self.term.force = true;
    }
    fn term_close(&mut self, id: u64) {
        if let Some((Some(p), _)) = self.term.sessions.remove(&id) {
            self.worker.slow(move || drop(p));
        }
        self.term.tabs.close(id, now());
        self.term.force = true;
    }
    pub(super) fn term_event(&mut self, e: Event) {
        let id = self.term.tabs.active;
        if matches!(e, Event::Cmd(_)) && !self.app.config.terminal.bat {
            return;
        }
        match e {
            Event::Cmd(Cmd::Toggle) if self.term.tabs.visible => self.term.tabs.visible = false,
            Event::Cmd(Cmd::Toggle) if id == 0 => return self.term_event(Event::Cmd(Cmd::New)),
            Event::Cmd(Cmd::New) => {
                let dir = self
                    .app
                    .coding
                    .project
                    .as_ref()
                    .map(|p| p.repo.path.clone())
                    .unwrap_or_default();
                self.term_open(dir);
            }
            Event::Cmd(Cmd::Select(_) | Cmd::Toggle) => {
                let id = if let Event::Cmd(Cmd::Select(i)) = e {
                    i
                } else {
                    id
                };
                self.term.tabs.show(id, now());
                self.term.monitor = self.cursor_monitor();
                self.term.force = true;
                if let Some(win) = &self.term.win {
                    win.focus()
                }
            }
            Event::Cmd(Cmd::Hide) => self.term.tabs.visible = false,
            Event::Blur => {
                // SAFETY: Hộp xác nhận đã đóng có thể trả tiêu điểm về terminal trước khi xử lý tin.
                let active = unsafe { GetForegroundWindow() };
                if !self.term.tabs.pinned
                    && !self.term.win.as_ref().is_some_and(|w| w.hwnd() == active)
                {
                    self.term.tabs.visible = false
                }
            }
            Event::Cmd(Cmd::Close) => {
                if !self
                    .term
                    .tabs
                    .get(id)
                    .is_some_and(|t| matches!(t.state, Some(State::Busy | State::Wait)))
                    || ask(self.host, t!("Dừng lệnh đang chạy và đóng tab?", "Stop command and close tab?"))
                {
                    self.term_close(id)
                }
            }
            Event::Cmd(Cmd::Next) => {
                self.term.tabs.next(now());
                self.term.force = true
            }
            Event::Cmd(Cmd::Sort(i, s)) => self.term.tabs.sort(i, s),
            Event::Cmd(Cmd::Pin) => self.term.tabs.pinned ^= true,
            Event::Cmd(Cmd::Copy) => {
                if let Some((Some(p), _)) = self.term.sessions.get(&id) {
                    let text = p.screen.lock().unwrap().term.selection_to_string();
                    if let Some(s) = text {
                        clips::terminal_copy(self.host, s);
                    }
                }
            }
            Event::Cmd(Cmd::Paste) => {
                let q = self.queue.clone();
                let host = self.host.0 as isize;
                self.worker.slow(move || {
                    if let Some(s) = clips::terminal_paste(HWND(host as _)) {
                        q.push(Item::Term(Event::Paste(id, s)))
                    }
                });
            }
            Event::Paste(i, s) if i == id && self.term.tabs.visible => {
                if let Some((Some(p), _)) = self.term.sessions.get(&id) {
                    let bracket = p
                        .screen
                        .lock()
                        .unwrap()
                        .term
                        .mode()
                        .contains(Mode::BRACKETED_PASTE);
                    if bracket
                        || !s.contains(['\r', '\n'])
                        || ask(self.host, t!("Dán nhiều dòng có thể chạy lệnh ngay. Tiếp tục?", "Pasting lines may run commands. Continue?"))
                    {
                        p.write(paste(&s, bracket))
                    }
                }
            }
            Event::Paste(..) => {}
            Event::Ready(i, p) => {
                if p.is_none() {
                    self.term_close(i);
                    self.files.log("terminal", "Không mở được phiên");
                } else if let Some(slot) = self.term.sessions.get_mut(&i) {
                    slot.0 = p;
                    self.term.force = true;
                    self.term_event(Event::Dirty(i));
                }
            }
            Event::Dirty(i) => {
                if let Some((Some(p), flag)) = self.term.sessions.get(&i) {
                    flag.store(false, Ordering::Release);
                    let mut s = p.screen.lock().unwrap();
                    if s.closed {
                        drop(s);
                        self.term_close(i);
                        self.term_refresh();
                        return;
                    }
                    if let Some(t) = self.term.tabs.get(i) {
                        if !s.title.is_empty() {
                            t.title.clone_from(&s.title);
                        }
                        if t.state == Some(State::Busy) && s.state.is_none() {
                            let line = s.line(s.term.grid().cursor.point.line.0);
                            let prompt = line.trim_end();
                            if (prompt.ends_with('>')
                                && (prompt.starts_with("PS ")
                                    || prompt.as_bytes().get(1) == Some(&b':')))
                                || prompt.ends_with(" $")
                                || prompt.ends_with(" #")
                                || prompt == "$"
                            {
                                s.state = Some(State::Done);
                            }
                        }
                    }
                    if let Some(state) = s.state.take() {
                        self.term.tabs.signal(i, state, now())
                    }
                    let clip = s.clipboard.take();
                    drop(s);
                    if let Some(text) = clip {
                        clips::terminal_copy(self.host, text);
                    }
                }
            }
            Event::Tick => {
                self.term_draw();
                return;
            }
            Event::Raw(msg, w, l, mods, x, y) => self.term_input(msg, w, l, mods, (x, y)),
        }
        self.term_refresh();
    }
    pub(super) fn term_refresh(&mut self) {
        self.app.terminal_alert = self
            .term
            .tabs
            .alert()
            .filter(|_| self.app.config.terminal.bat);
        if !self.term.tabs.visible {
            self.term.esc = None;
            self.term.high = None;
            self.term.pending = None;
            self.term.selecting = false;
            self.term.win = None;
            self.term.rows.clear();
            return;
        }
        if !self.term.scheduled {
            self.timer(TIMER, Some(16));
            self.term.scheduled = true;
        }
    }
    fn term_rect(&self) -> (RectF, Size, f32, f32) {
        let m = &self.monitors[self.term.monitor].screen.info;
        let size = self.app.config.terminal.co_chu as f32;
        let h = (size * 1.45).ceil();
        let w = (m.rect.w as f32 / m.scale * 0.8).floor();
        let height = (m.rect.h as f32 / m.scale * self.app.config.terminal.cao).floor();
        let cols = ((w - 24.) / width(&self.app.config.terminal.chu, size)).max(2.) as usize;
        let lines = ((height - 56.) / h).max(1.) as usize;
        let bar = crate::frames::bar_strip(&self.app.config);
        let height = lines as f32 * h + 56.;
        let r = RectF {
            x: ((m.rect.w as f32 / m.scale - w) * 0.5).floor(),
            y: if bar < 0. {
                m.rect.h as f32 / m.scale + bar - height
            } else {
                bar
            },
            w,
            h: height,
        };
        (r, Size(cols, lines), h, size)
    }
    fn term_draw(&mut self) {
        if !self.term.tabs.visible || self.monitors.is_empty() {
            return;
        }
        if self.term.monitor >= self.monitors.len() {
            self.term.monitor = 0;
        }
        let (r, dims, h, size) = self.term_rect();
        let idx = self.term.monitor;
        let info = &self.monitors[idx].screen.info;
        let fresh = self.term.win.is_none();
        if fresh {
            let q = self.queue.clone();
            let Ok(win) = Win::new(&self.ui, true, move |input| {
                let e = match input {
                    Input::Do(c) => Event::Cmd(c),
                    Input::FocusLost => Event::Blur,
                    Input::Close => Event::Cmd(Cmd::Hide),
                    _ => return,
                };
                q.push(Item::Term(e));
            }) else {
                return;
            };
            let q = self.queue.clone();
            win.raw_input(move |m, w, l| input(&q, m, w, l));
            self.term.win = Some(win);
        }
        let id = self.term.tabs.active;
        if let Some((Some(p), _)) = self.term.sessions.get(&id) {
            let resize = {
                let s = p.screen.lock().unwrap();
                s.term.columns() != dims.0 || s.term.screen_lines() != dims.1
            };
            if resize {
                let _ = p.resize(dims);
            }
            let mut s = p.screen.lock().unwrap();
            crate::view::term::update(
                &mut self.term.rows,
                &mut s,
                &self.app.config.terminal.chu,
                size,
                self.term.force || resize,
            );
            self.term.force = false;
        } else {
            self.term.rows.clear();
        }
        let t = now();
        let mut frame = crate::view::term::frame(
            &self.term.tabs,
            &self.term.rows,
            self.cx(idx).theme(),
            r,
            h,
            t,
        );
        if self.cx(idx).below() {
            let from = RectF {
                y: r.y + r.h + 32.,
                h: 1.,
                ..r
            };
            frame.from = Some(from);
            frame.into = Some(from);
        }
        let win = self.term.win.as_ref().unwrap();
        win.origin(info.rect.x, info.rect.y, info.scale);
        win.set(vec![frame]);
        if fresh {
            win.visible(true);
            win.focus();
        }
        if self.term.tabs.list.iter().any(|tab| {
            tab.state == Some(State::Busy)
                || tab.state == Some(State::Done)
                    && tab.seen.is_some_and(|at| t.saturating_sub(at) < 1300)
        }) {
            self.timer(TIMER, Some(140));
        }
    }
    fn term_input(&mut self, msg: u32, w: usize, l: isize, mods: u8, pos: (i32, i32)) {
        if !self.term.tabs.visible || self.term.monitor >= self.monitors.len() {
            return;
        }
        let id = self.term.tabs.active;
        let Some((Some(p), _)) = self.term.sessions.get(&id) else {
            return;
        };
        let vk = w as u16;
        let ctrl = mods & 4 != 0;
        let shift = mods & 1 != 0;
        let alt = mods & 2 != 0;
        let mut s = p.screen.lock().unwrap();
        let mode = *s.term.mode();
        if matches!(
            msg,
            WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE | WM_MOUSEWHEEL
        ) {
            let (r, dims, h, size) = self.term_rect();
            let info = &self.monitors[self.term.monitor].screen.info;
            let x = (pos.0 - info.rect.x) as f32 / info.scale - r.x - 12.;
            let y = (pos.1 - info.rect.y) as f32 / info.scale - r.y - 48.;
            if y < 0. || x < 0. || x >= r.w - 24. || y >= r.h - 56. {
                return;
            }
            let col = ((x / width(&self.app.config.terminal.chu, size)) as usize).min(dims.0 - 1);
            let row = ((y / h) as usize).min(dims.1 - 1);
            let point = Point::new(
                Line(row as i32 - s.term.grid().display_offset() as i32),
                Column(col),
            );
            let delta = (w >> 16) as i16;
            if ctrl && msg == WM_LBUTTONDOWN {
                let text = s.line(point.line.0);
                if let Some(link) = url(&text, col) {
                    let link = link.to_owned();
                    self.worker.slow(move || {
                        let _ = system::open_url(&link);
                    });
                }
            } else if mode.intersects(Mode::MOUSE_MODE) && !shift {
                let button = match msg {
                    WM_MOUSEWHEEL if delta > 0 => 64,
                    WM_MOUSEWHEEL => 65,
                    WM_MOUSEMOVE if mode.intersects(Mode::MOUSE_DRAG | Mode::MOUSE_MOTION) => 32,
                    WM_MOUSEMOVE => return,
                    _ => 0,
                };
                let up = msg == WM_LBUTTONUP;
                if mode.contains(Mode::SGR_MOUSE) {
                    p.write(format!(
                        "\x1b[<{button};{};{}{}",
                        col + 1,
                        row + 1,
                        if up { 'm' } else { 'M' }
                    ))
                } else if col < 223 && row < 223 {
                    p.write(format!(
                        "\x1b[M{}{}{}",
                        (32 + if up { 3 } else { button }) as u8 as char,
                        (33 + col) as u8 as char,
                        (33 + row) as u8 as char
                    ))
                }
            } else if msg == WM_MOUSEWHEEL {
                s.term
                    .scroll_display(Scroll::Delta(if delta > 0 { 3 } else { -3 }));
            } else if msg == WM_LBUTTONDOWN {
                self.term.selecting = true;
                s.term.selection = Some(Selection::new(SelectionType::Simple, point, Side::Left));
            } else if self.term.selecting {
                if let Some(sel) = s.term.selection.as_mut() {
                    sel.update(point, Side::Right)
                }
                if msg == WM_LBUTTONUP {
                    self.term.selecting = false
                }
            }
            self.term.force = true;
            return;
        }
        let down = matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN);
        let character = matches!(msg, WM_CHAR | WM_SYSCHAR);
        // Bộ gõ gửi chữ có dấu bằng phím giả `VK_PACKET`, chữ thật tới ngay sau đó trong `WM_CHAR`.
        if !character && vk == 231 {
            return;
        }
        if !character && let Some(c) = shortcut(vk, ctrl, shift, alt) {
            drop(s);
            if down {
                self.term_event(Event::Cmd(c))
            }
            return;
        }
        if down {
            let last = self.term.esc.take();
            if vk == 27 {
                if last.is_some_and(|t| now().saturating_sub(t) < 500) {
                    self.term.tabs.visible = false;
                    return;
                }
                self.term.esc = Some(now());
            }
            if vk == 13 && !shift {
                self.term.tabs.signal(id, State::Busy, now())
            }
        }
        let scan = (l >> 16) & 255;
        let state = (if shift { 16 } else { 0 })
            | (if ctrl { 8 } else { 0 })
            | (if alt { 2 } else { 0 })
            | if l & (1 << 24) != 0 { 256 } else { 0 };
        let text = if character {
            if matches!(vk, 3 | 20 | 22 | 23)
                && ctrl
                && shortcut(vk + 64, ctrl, shift, alt).is_some()
                || matches!(vk, 8 | 9 | 13 | 27)
            {
                return;
            }
            if s.win32 {
                let code = self.term.pending.take().unwrap_or_default();
                format!("\x1b[{code};{scan};{vk};1;{state};1_")
            } else {
                if mode.intersects(Mode::KITTY_KEYBOARD_PROTOCOL)
                    && (ctrl || alt || mode.contains(Mode::REPORT_ALL_KEYS_AS_ESC))
                    && vk <= 127
                {
                    return;
                }
                if (0xd800..=0xdbff).contains(&vk) {
                    self.term.high = Some(vk);
                    return;
                }
                let mut text = String::from_utf16_lossy(
                    &self
                        .term
                        .high
                        .take()
                        .into_iter()
                        .chain([vk])
                        .collect::<Vec<_>>(),
                );
                if alt && !ctrl {
                    text.insert(0, '\x1b')
                }
                text
            }
        } else if s.win32 {
            let ch = if matches!(vk, 8 | 9 | 13 | 27) { vk } else { 0 };
            if down && matches!(vk,32|48..=90|96..=111|186..=226) {
                self.term.pending = Some(vk);
                return;
            }
            format!(
                "\x1b[{vk};{scan};{ch};{};{state};{}_",
                down as u8,
                l & 65535
            )
        } else if down {
            key(vk, mods, mode)
        } else {
            return;
        };
        if !text.is_empty() {
            s.term.scroll_display(Scroll::Bottom);
            s.term.selection = None;
            p.write(text);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn input_modes() {
        assert_eq!(key(13, 1, Mode::DISAMBIGUATE_ESC_CODES), "\x1b[13;2u");
        assert_eq!(key(38, 0, Mode::APP_CURSOR), "\x1bOA");
        assert_eq!(paste("a\x1b[201~b", true), "\x1b[200~a[201~b\x1b[201~");
        assert_eq!(
            url("x https://example.com/a y", 6),
            Some("https://example.com/a")
        );
        assert_eq!(url("file:///x", 1), None);
    }
}
