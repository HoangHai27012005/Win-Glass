//! Kho tạm: 30 mục vừa chép, chỉ giữ trong RAM.

use std::{
    cell::RefCell,
    collections::VecDeque,
    mem::size_of,
    path::Path,
    sync::{Arc, Once, mpsc},
    thread::{self, JoinHandle},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use pilune_core::{color::Color, data::{Bitmap, Clip, ClipKind, Pic, Unix}, msg::{Emit, Event}};
use windows::{
    Win32::{
        Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, POINT, WPARAM},
        Graphics::{Gdi::{BI_BITFIELDS, BITMAPFILEHEADER}, Imaging::*},
        System::{Com::{CLSCTX_INPROC_SERVER, CoCreateInstance}, DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*, Ole::{CF_DIB, CF_DIBV5, CF_HDROP, CF_UNICODETEXT}},
        UI::{Shell::{DROPFILES, DragQueryFileW, HDROP, SHCreateMemStream}, WindowsAndMessaging::*},
    },
    core::{BOOL, PCWSTR, w},
};

use crate::icons::ComGuard;

const MAX_ITEMS: usize = 30;
const MAX_ITEM_BYTES: usize = 8 * 1024 * 1024;
const MAX_TOTAL_BYTES: usize = 20 * 1024 * 1024;
const MAX_LINE_CHARS: usize = 200;
const THUMB_SIDE: u32 = 64;
const WM_CMD: u32 = WM_APP + 1;
const CLASS_NAME: PCWSTR = w!("Pilune.ClipsHost");
const COMMANDS: &[&str] = &[
    "npm", "pnpm", "yarn", "bun", "cargo", "git", "docker", "python", "pip", "uv", "node", "npx",
    "gh", "cd", "curl", "winget", "dotnet", "go",
];
static REGISTER_CLASS: Once = Once::new();

enum Cmd { Copy(u32), Drop(u32), Clear, Quit }

pub struct Clips { tx: mpsc::Sender<Cmd>, hwnd: isize, thread: Option<JoinHandle<()>> }

impl Clips {
    pub fn start(emit: Emit) -> Self {
        let ((tx, rx), (ready_tx, ready_rx)) = (mpsc::channel(), mpsc::sync_channel(1));
        let thread = thread::Builder::new().name("kho-tam".into()).spawn(move || run_thread(rx, emit, ready_tx)).ok();
        Self { tx, hwnd: ready_rx.recv().unwrap_or(0), thread }
    }

    fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
        if self.hwnd != 0 {
            // SAFETY: Đánh thức vòng lặp tin của cửa sổ kho tạm trên luồng riêng.
            unsafe { let _ = PostMessageW(Some(HWND(self.hwnd as _)), WM_CMD, WPARAM(0), LPARAM(0)); }
        }
    }

    /// Đưa mục này trở lại clipboard và lên đầu danh sách.
    pub fn copy(&self, id: u32) { self.send(Cmd::Copy(id)); }
    pub fn drop(&self, id: u32) { self.send(Cmd::Drop(id)); }
    pub fn clear(&self) { self.send(Cmd::Clear); }
}

impl Drop for Clips {
    fn drop(&mut self) {
        self.send(Cmd::Quit);
        if let Some(t) = self.thread.take() { let _ = t.join(); }
    }
}

// ---- Kho lưu trữ thuần trong RAM (tách khỏi clipboard thật) ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ImageFmt { Png, DibV5, Dib }

#[derive(Clone, Debug, PartialEq, Eq)]
enum Payload {
    Text(String),
    Image { fmt: ImageFmt, w: u32, h: u32, raw: Vec<u8> },
    Files(Vec<String>),
}

impl Payload {
    fn byte_len(&self) -> usize {
        match self {
            Self::Text(s) => s.len(),
            Self::Image { raw, .. } => raw.len(),
            Self::Files(paths) => paths.iter().map(String::len).sum(),
        }
    }
}

struct Entry { clip: Clip, payload: Payload, bytes: usize }

#[derive(Default)]
struct Store { next_id: u32, total_bytes: usize, items: VecDeque<Entry> }

impl Store {
    fn push(&mut self, payload: Payload, thumb: Option<Pic>, at: Unix) -> bool {
        let bytes = payload.byte_len().saturating_add(thumb.as_ref().map_or(0, |p| p.0.px.len()));
        if bytes == 0 || payload.byte_len() > MAX_ITEM_BYTES || bytes > MAX_TOTAL_BYTES { return false; }
        if let Some(pos) = self.items.iter().position(|e| e.payload == payload) {
            if pos == 0 && self.items[0].clip.at == at { return false; }
            if let Some(mut e) = self.items.remove(pos) { e.clip.at = at; self.items.push_front(e); return true; }
        }
        let Some((kind, line)) = describe(&payload) else { return false };
        while self.items.len() >= MAX_ITEMS || self.total_bytes + bytes > MAX_TOTAL_BYTES {
            let Some(old) = self.items.pop_back() else { break };
            self.total_bytes = self.total_bytes.saturating_sub(old.bytes);
        }
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.total_bytes += bytes;
        self.items.push_front(Entry { clip: Clip { id: self.next_id, kind, line, thumb, at }, payload, bytes });
        true
    }

    fn payload(&self, id: u32) -> Option<Payload> { self.items.iter().find(|e| e.clip.id == id).map(|e| e.payload.clone()) }

    fn promote(&mut self, id: u32, at: Unix) -> bool {
        let Some(pos) = self.items.iter().position(|e| e.clip.id == id) else { return false };
        let Some(mut e) = self.items.remove(pos) else { return false };
        e.clip.at = at;
        self.items.push_front(e);
        true
    }

    fn remove(&mut self, id: u32) -> bool {
        let Some(pos) = self.items.iter().position(|e| e.clip.id == id) else { return false };
        let Some(old) = self.items.remove(pos) else { return false };
        self.total_bytes = self.total_bytes.saturating_sub(old.bytes);
        true
    }

    fn clear(&mut self) -> bool {
        if self.items.is_empty() { return false; }
        self.items.clear();
        self.total_bytes = 0;
        true
    }

    fn clips(&self) -> Vec<Clip> { self.items.iter().map(|e| e.clip.clone()).collect() }
}

fn describe(payload: &Payload) -> Option<(ClipKind, String)> {
    match payload {
        Payload::Text(s) => { let (k, l) = classify_text(s); (!l.is_empty()).then_some((k, l)) }
        Payload::Image { w, h, .. } => Some((ClipKind::Image(*w, *h), format!("Ảnh {w} × {h}"))),
        Payload::Files(paths) => {
            let first = paths.first()?;
            let name = Path::new(first).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| first.clone());
            let raw = if paths.len() == 1 { name } else { format!("{name} và {} file khác", paths.len() - 1) };
            Some((ClipKind::Files(paths.len() as u32), collapse_and_truncate(&raw, MAX_LINE_CHARS)))
        }
    }
}

fn is_private_clip(exclude_monitor: bool, viewer_ignore: bool, can_history: Option<u32>) -> bool {
    exclude_monitor || viewer_ignore || can_history == Some(0)
}

fn classify_text(text: &str) -> (ClipKind, String) {
    let t = text.trim();
    if let Some(d) = parse_link(t) { return (ClipKind::Link, collapse_and_truncate(d, MAX_LINE_CHARS)); }
    if let Some(c) = parse_color(t) { return (ClipKind::Color(c), collapse_and_truncate(t, MAX_LINE_CHARS)); }
    if !t.is_empty() && !t.contains(['\n', '\r']) && t.split_whitespace().next().is_some_and(|w| COMMANDS.contains(&w)) {
        return (ClipKind::Command, collapse_and_truncate(t, MAX_LINE_CHARS));
    }
    (ClipKind::Text, collapse_and_truncate(t, MAX_LINE_CHARS))
}

/// Phần sau `prefix`, không phân biệt hoa thường. `get` vì chữ có dấu có thể nằm vắt qua chỗ cắt.
fn after<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    s.get(..prefix.len()).filter(|p| p.eq_ignore_ascii_case(prefix)).map(|_| &s[prefix.len()..])
}

fn parse_link(s: &str) -> Option<&str> {
    if s.chars().any(char::is_whitespace) { return None; }
    let (rest, display) = if let Some(rest) = after(s, "https://") { (rest, rest) } else { (after(s, "http://")?, s) };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    (!host.is_empty() && (host.contains('.') || host.eq_ignore_ascii_case("localhost") || host.starts_with("localhost:") || host.starts_with('['))).then_some(display)
}

fn parse_color(s: &str) -> Option<Color> {
    if let Some(hex) = s.strip_prefix('#') {
        let b = hex.as_bytes();
        return match b.len() {
            3 if b.iter().all(u8::is_ascii_hexdigit) => {
                let d = |i| u8::from_str_radix(&hex[i..i + 1], 16).ok().map(|v| v * 17);
                Some(Color { r: d(0)?, g: d(1)?, b: d(2)?, a: 1.0 })
            }
            6 if b.iter().all(u8::is_ascii_hexdigit) => Some(Color::rgb(u32::from_str_radix(hex, 16).ok()?)),
            _ => None,
        };
    }
    let p: Vec<_> = after(s, "rgb(")?.strip_suffix(')')?.split(',').map(str::trim).collect();
    let [r, g, b] = p[..] else { return None };
    Some(Color { r: r.parse().ok()?, g: g.parse().ok()?, b: b.parse().ok()?, a: 1.0 })
}

fn collapse_and_truncate(text: &str, max_chars: usize) -> String {
    // Chỉ gom phần đầu dư 64 ký tự để không quét hết chuỗi nhiều MB.
    let (mut flat, mut space) = (Vec::with_capacity(max_chars.min(text.len()) + 64), false);
    for ch in text.chars() {
        if ch.is_whitespace() { space = !flat.is_empty(); continue; }
        if std::mem::take(&mut space) { flat.push(' '); }
        flat.push(ch);
        if flat.len() >= max_chars + 64 { break; }
    }
    let extend = |c: char| matches!(
        c as u32,
        0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF
            | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F | 0xE0100..=0xE01EF
    );
    let regional = |c: char| (0x1F1E6..=0x1F1FF).contains(&(c as u32));
    let (mut out, mut i, mut count) = (String::new(), 0, 0);
    while i < flat.len() {
        let start = i;
        i += 1;
        if regional(flat[start]) && i < flat.len() && regional(flat[i]) { i += 1; }
        while i < flat.len() {
            if extend(flat[i]) { i += 1; } else if flat[i] == '\u{200D}' && i + 1 < flat.len() { i += 2; } else { break; }
        }
        if count + (i - start) > max_chars { break; }
        out.extend(&flat[start..i]);
        count += i - start;
    }
    out
}

// ---- Luồng cửa sổ ẩn và đọc/ghi clipboard Windows ----

struct Formats { png: u32, exclude: u32, ignore: u32, history: u32 }
struct Runner { rx: mpsc::Receiver<Cmd>, emit: Emit, store: Store, last_seq: Option<u32>, fmts: Formats }

thread_local! { static RUNNER: RefCell<Option<Runner>> = const { RefCell::new(None) }; }

fn run_thread(rx: mpsc::Receiver<Cmd>, emit: Emit, ready: mpsc::SyncSender<isize>) {
    let _com = ComGuard::init();
    let Some(hwnd) = create_clip_window() else { let _ = ready.send(0); return; };
    // SAFETY: Đăng ký 4 tên định dạng clipboard tĩnh chuẩn Windows.
    let fmts = unsafe {
        Formats {
            png: RegisterClipboardFormatW(w!("PNG")),
            exclude: RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")),
            ignore: RegisterClipboardFormatW(w!("Clipboard Viewer Ignore")),
            history: RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory")),
        }
    };
    // SAFETY: Gắn nghe sự kiện clipboard cho cửa sổ ẩn của luồng này; gỡ trong `WM_DESTROY`.
    if unsafe { AddClipboardFormatListener(hwnd) }.is_err() {
        // SAFETY: Huỷ cửa sổ vừa tạo nếu không gắn nghe được.
        unsafe { let _ = DestroyWindow(hwnd); }
        let _ = ready.send(0);
        return;
    }
    RUNNER.set(Some(Runner { rx, emit, store: Store::default(), last_seq: None, fmts }));
    let _ = ready.send(hwnd.0 as isize);
    let mut msg = MSG::default();
    // SAFETY: Vòng lặp tin chuẩn của luồng cửa sổ ẩn.
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
        // SAFETY: Xử lý tin vừa nhận cho cửa sổ của luồng này.
        unsafe { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); }
    }
    RUNNER.set(None);
}

fn create_clip_window() -> Option<HWND> {
    // SAFETY: Lấy handle module và đăng ký lớp cửa sổ tĩnh một lần.
    let hinst = unsafe { GetModuleHandleW(None).ok()?.into() };
    REGISTER_CLASS.call_once(|| {
        let wc = WNDCLASSW { lpfnWndProc: Some(clip_wnd_proc), hInstance: hinst, lpszClassName: CLASS_NAME, ..Default::default() };
        // SAFETY: `CLASS_NAME` và `clip_wnd_proc` sống hết tiến trình.
        unsafe { let _ = RegisterClassW(&wc); }
    });
    // SAFETY: Tạo cửa sổ `HWND_MESSAGE` chỉ nhận tin, không hiện trên màn hình.
    unsafe { CreateWindowExW(Default::default(), CLASS_NAME, None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hinst), None).ok() }
}

unsafe extern "system" fn clip_wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CLIPBOARDUPDATE => {
            let send = RUNNER.with_borrow_mut(|slot| {
                let r = slot.as_mut()?;
                // SAFETY: Chỉ đọc số thứ tự clipboard hiện tại.
                if r.last_seq == Some(unsafe { GetClipboardSequenceNumber() }) { return None; }
                let (payload, thumb) = read_clipboard(hwnd, &r.fmts)?;
                r.store.push(payload, thumb, now_unix()).then(|| (r.emit.clone(), r.store.clips()))
            });
            if let Some((emit, clips)) = send { emit(Event::Clips(clips)); }
            LRESULT(0)
        }
        WM_CMD => {
            let (mut quit, mut send) = (false, None);
            RUNNER.with_borrow_mut(|slot| {
                let Some(r) = slot.as_mut() else { return };
                while let Ok(cmd) = r.rx.try_recv() {
                    match cmd {
                        Cmd::Copy(id) => if let Some(p) = r.store.payload(id) && write_clipboard(hwnd, &r.fmts, &p) {
                            // SAFETY: Đọc số thứ tự ngay sau `CloseClipboard` trên cùng luồng để bỏ tin dội lại.
                            r.last_seq = Some(unsafe { GetClipboardSequenceNumber() });
                            if r.store.promote(id, now_unix()) { send = Some((r.emit.clone(), r.store.clips())); }
                        },
                        Cmd::Drop(id) => if r.store.remove(id) { send = Some((r.emit.clone(), r.store.clips())); },
                        Cmd::Clear => if r.store.clear() { send = Some((r.emit.clone(), r.store.clips())); },
                        Cmd::Quit => quit = true,
                    }
                }
            });
            if let Some((emit, clips)) = send { emit(Event::Clips(clips)); }
            if quit {
                // SAFETY: Huỷ cửa sổ do chính luồng này tạo.
                unsafe { let _ = DestroyWindow(hwnd); }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: Gỡ bộ nghe clipboard và dừng vòng lặp tin của luồng này.
            unsafe { let _ = RemoveClipboardFormatListener(hwnd); PostQuitMessage(0); }
            LRESULT(0)
        }
        // SAFETY: Giao các tin khác cho Windows xử lý mặc định.
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

struct ClipGuard;
impl Drop for ClipGuard {
    fn drop(&mut self) {
        // SAFETY: Khớp 1-1 với `OpenClipboard` thành công trên cùng luồng.
        unsafe { let _ = CloseClipboard(); }
    }
}

fn open_clipboard(hwnd: HWND) -> Option<ClipGuard> {
    for i in 0..5 {
        // SAFETY: Mở clipboard gắn với cửa sổ ẩn của luồng này.
        if unsafe { OpenClipboard(Some(hwnd)) }.is_ok() { return Some(ClipGuard); }
        if i < 4 { thread::sleep(Duration::from_millis(30)); }
    }
    None
}

fn read_global(fmt: u32, max: usize) -> Option<Vec<u8>> {
    // SAFETY: Clipboard đang mở; kiểm tra `GlobalSize` trước khi khoá để không chép khối quá lớn.
    unsafe {
        let g = HGLOBAL(GetClipboardData(fmt).ok()?.0);
        let size = GlobalSize(g);
        if size == 0 || size > max { return None; }
        let ptr = GlobalLock(g).cast::<u8>();
        if ptr.is_null() { return None; }
        let out = std::slice::from_raw_parts(ptr, size).to_vec();
        let _ = GlobalUnlock(g);
        Some(out)
    }
}

fn read_clipboard(hwnd: HWND, fmts: &Formats) -> Option<(Payload, Option<Pic>)> {
    let guard = open_clipboard(hwnd)?;
    // SAFETY: Clipboard đang mở trên luồng này; kiểm tra định dạng riêng tư trước khi đọc nội dung.
    let (ex, ig, hist) = unsafe {
        let ex = fmts.exclude != 0 && IsClipboardFormatAvailable(fmts.exclude).is_ok();
        let ig = fmts.ignore != 0 && IsClipboardFormatAvailable(fmts.ignore).is_ok();
        let hist = (fmts.history != 0 && IsClipboardFormatAvailable(fmts.history).is_ok())
            .then(|| read_global(fmts.history, 16)).flatten()
            .and_then(|b| (b.len() >= 4).then(|| u32::from_le_bytes([b[0], b[1], b[2], b[3]])));
        (ex, ig, hist)
    };
    if is_private_clip(ex, ig, hist) { return None; }
    // SAFETY: Clipboard đang mở trên luồng này.
    if unsafe { IsClipboardFormatAvailable(u32::from(CF_HDROP.0)) }.is_ok() {
        return read_hdrop().map(|paths| (Payload::Files(paths), None));
    }
    // Chữ trước ảnh: Excel, Word chép ô hay đoạn văn kèm cả một bức ảnh chụp chính chữ đó.
    // SAFETY: Clipboard đang mở trên luồng này.
    if unsafe { IsClipboardFormatAvailable(u32::from(CF_UNICODETEXT.0)) }.is_ok()
        && let Some(bytes) = read_global(u32::from(CF_UNICODETEXT.0), MAX_ITEM_BYTES * 2 + 2)
    {
        let u16s: Vec<_> = bytes.as_chunks::<2>().0.iter().map(|&c| u16::from_le_bytes(c)).take_while(|&c| c != 0).collect();
        let text = String::from_utf16_lossy(&u16s);
        if text.len() <= MAX_ITEM_BYTES && !text.trim().is_empty() { return Some((Payload::Text(text), None)); }
    }
    for (id, kind) in [(fmts.png, ImageFmt::Png), (u32::from(CF_DIBV5.0), ImageFmt::DibV5), (u32::from(CF_DIB.0), ImageFmt::Dib)] {
        // SAFETY: Clipboard đang mở trên luồng này.
        if id != 0 && unsafe { IsClipboardFormatAvailable(id) }.is_ok() && let Some(raw) = read_global(id, MAX_ITEM_BYTES) {
            // Trả clipboard trước khi giải mã, ảnh lớn mất cả trăm mili giây.
            drop(guard);
            let (w, h, thumb) = decode_image(kind, &raw)?;
            return Some((Payload::Image { fmt: kind, w, h, raw }, Some(thumb)));
        }
    }
    None
}

fn read_hdrop() -> Option<Vec<String>> {
    // SAFETY: Clipboard đang mở; chỉ đọc handle `CF_HDROP` không giải phóng và đếm số file.
    let (hdrop, count) = unsafe { let h = HDROP(GetClipboardData(u32::from(CF_HDROP.0)).ok()?.0); (h, DragQueryFileW(h, u32::MAX, None)) };
    if count == 0 { return None; }
    let (mut paths, mut buf, mut total) = (Vec::with_capacity(count.min(256) as usize), Vec::new(), 0usize);
    for i in 0..count {
        // SAFETY: Đọc độ dài đường dẫn file thứ `i` rồi chép vào `buf` đủ chỗ kể cả NUL.
        let got = unsafe {
            let len = DragQueryFileW(hdrop, i, None) as usize;
            if len == 0 { continue; }
            buf.resize(len + 1, 0);
            DragQueryFileW(hdrop, i, Some(&mut buf)) as usize
        };
        let path = String::from_utf16_lossy(&buf[..got]);
        total = total.saturating_add(path.len());
        if total > MAX_ITEM_BYTES { return None; }
        paths.push(path);
    }
    (!paths.is_empty()).then_some(paths)
}

/// Cỡ thật của ảnh và hình nhỏ. WIC thu nhỏ ngay lúc giải mã, vì ảnh PNG vài trăm KB có thể bung ra cả GB.
fn decode_image(fmt: ImageFmt, raw: &[u8]) -> Option<(u32, u32, Pic)> {
    image_at(fmt, raw, THUMB_SIDE)
}

fn image_at(fmt: ImageFmt, raw: &[u8], side: u32) -> Option<(u32, u32, Pic)> {
    let owned_bmp;
    let data = match fmt {
        ImageFmt::Png => raw,
        ImageFmt::DibV5 | ImageFmt::Dib => { owned_bmp = dib_to_bmp(raw)?; &owned_bmp }
    };
    // SAFETY: COM đã khởi tạo qua `ComGuard`; WIC giải mã ảnh trong bộ nhớ sang 32bppPBGRA.
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = SHCreateMemStream(Some(data))?;
        let frame = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad).ok()?.GetFrame(0).ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        frame.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 { return None; }
        let long = w.max(h).max(side);
        let fit = |v: u32| ((u64::from(v) * u64::from(side) / u64::from(long)) as u32).max(1);
        let (tw, th) = (fit(w), fit(h));
        let scaler = factory.CreateBitmapScaler().ok()?;
        scaler.Initialize(&frame, tw, th, WICBitmapInterpolationModeFant).ok()?;
        let conv = factory.CreateFormatConverter().ok()?;
        conv.Initialize(&scaler, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let mut px = vec![0u8; (tw * th * 4) as usize];
        conv.CopyPixels(std::ptr::null(), tw * 4, &mut px).ok()?;
        Some((w, h, Pic(Arc::new(Bitmap { w: tw, h: th, px }))))
    }
}

fn dib_to_bmp(dib: &[u8]) -> Option<Vec<u8>> {
    if dib.len() < 40 { return None; }
    let bi_size = u32::from_le_bytes([dib[0], dib[1], dib[2], dib[3]]);
    if bi_size < 40 || bi_size as usize > dib.len() { return None; }
    let (bpp, comp, clr) = (u16::from_le_bytes([dib[14], dib[15]]), u32::from_le_bytes([dib[16], dib[17], dib[18], dib[19]]), u32::from_le_bytes([dib[32], dib[33], dib[34], dib[35]]));
    let pal = if clr > 0 { clr.checked_mul(4)? } else if bpp <= 8 { (1u32 << bpp).checked_mul(4)? } else { 0 };
    let hdr = size_of::<BITMAPFILEHEADER>() as u32;
    let off = hdr.checked_add(bi_size)?.checked_add(pal)?.checked_add(if bi_size == 40 && comp == BI_BITFIELDS.0 { 12 } else { 0 })?;
    let total = hdr.checked_add(u32::try_from(dib.len()).ok()?)?;
    let mut bmp = Vec::with_capacity(total as usize);
    for part in [&0x4D42_u16.to_le_bytes()[..], &total.to_le_bytes(), &0u32.to_le_bytes(), &off.to_le_bytes(), dib] { bmp.extend_from_slice(part); }
    Some(bmp)
}

fn terminal_formats() -> Formats {
    // SAFETY: Tên tĩnh kết thúc NUL. Người dùng chủ động dán, không ghi lịch sử.
    Formats { png: unsafe { RegisterClipboardFormatW(w!("PNG")) }, exclude: 0, ignore: 0, history: 0 }
}

pub fn terminal_copy(hwnd: HWND, text: String) -> bool {
    write_clipboard(hwnd, &terminal_formats(), &Payload::Text(text))
}

pub fn terminal_paste(hwnd: HWND) -> Option<String> {
    match read_clipboard(hwnd, &terminal_formats())?.0 {
        Payload::Text(s) => Some(s),
        Payload::Files(paths) => Some(paths.join(" ")),
        Payload::Image { fmt, w, h, raw } => {
            if w.checked_mul(h)? > 32_000_000 { return None; }
            let (_, _, pic) = image_at(fmt, &raw, w.max(h))?;
            let data = crate::icons::encode_png_wic(&pic.0).ok()?;
            let dir = std::env::temp_dir().join("Pilune");
            std::fs::create_dir_all(&dir).ok()?;
            let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
            let path = dir.join(format!("paste-{stamp}.png"));
            let mut file = std::fs::File::create_new(&path).ok()?;
            std::io::Write::write_all(&mut file, &data).ok()?;
            Some(path.to_string_lossy().into_owned())
        }
    }
}

fn write_clipboard(hwnd: HWND, fmts: &Formats, payload: &Payload) -> bool {
    let Some(_guard) = open_clipboard(hwnd) else { return false };
    // SAFETY: Clipboard đang mở trên luồng này.
    if unsafe { EmptyClipboard() }.is_err() { return false; }
    match payload {
        Payload::Text(s) => put_global(u32::from(CF_UNICODETEXT.0), &s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>()),
        Payload::Image { fmt, raw, .. } => {
            let id = match fmt { ImageFmt::Png => fmts.png, ImageFmt::DibV5 => u32::from(CF_DIBV5.0), ImageFmt::Dib => u32::from(CF_DIB.0) };
            id != 0 && put_global(id, raw)
        }
        Payload::Files(paths) => {
            let hdr = DROPFILES { pFiles: size_of::<DROPFILES>() as u32, pt: POINT::default(), fNC: BOOL(0), fWide: BOOL(1) };
            let mut bytes = Vec::with_capacity(size_of::<DROPFILES>() + paths.len() * 64);
            // SAFETY: `DROPFILES` là struct POD đóng gói 1 byte không chứa padding chưa khởi tạo.
            bytes.extend_from_slice(unsafe { std::slice::from_raw_parts((&raw const hdr).cast::<u8>(), size_of::<DROPFILES>()) });
            for p in paths { bytes.extend(p.encode_utf16().chain([0]).flat_map(u16::to_le_bytes)); }
            bytes.extend_from_slice(&0u16.to_le_bytes());
            put_global(u32::from(CF_HDROP.0), &bytes)
        }
    }
}

fn put_global(format: u32, bytes: &[u8]) -> bool {
    // SAFETY: Cấp khối `GMEM_MOVEABLE` đủ `bytes.len()`, chuyển quyền sở hữu cho Windows khi `SetClipboardData` đạt.
    unsafe {
        let Ok(block) = GlobalAlloc(GMEM_MOVEABLE, bytes.len()) else { return false };
        let dst = GlobalLock(block).cast::<u8>();
        if dst.is_null() { let _ = GlobalFree(Some(block)); return false; }
        dst.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
        let _ = GlobalUnlock(block);
        if SetClipboardData(format, Some(HANDLE(block.0))).is_err() { let _ = GlobalFree(Some(block)); return false; }
        true
    }
}

fn now_unix() -> Unix { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as Unix }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_twelve_clipboard_samples() {
        let cases: &[(&str, ClipKind, &str)] = &[
            ("https://github.com/tokio-rs/tokio/pull/7012", ClipKind::Link, "github.com/tokio-rs/tokio/pull/7012"),
            ("http://localhost:5173/login", ClipKind::Link, "http://localhost:5173/login"),
            ("#f0a", ClipKind::Color(Color::rgb(0xff00aa)), "#f0a"),
            ("#dd9f7e", ClipKind::Color(Color::rgb(0xdd9f7e)), "#dd9f7e"),
            ("rgb(221, 159, 126)", ClipKind::Color(Color::rgb(0xdd9f7e)), "rgb(221, 159, 126)"),
            ("npm run dev", ClipKind::Command, "npm run dev"),
            ("cargo test -p pilune-platform", ClipKind::Command, "cargo test -p pilune-platform"),
            ("git status", ClipKind::Command, "git status"),
            ("docker ps -a", ClipKind::Command, "docker ps -a"),
            ("go test ./...", ClipKind::Command, "go test ./..."),
            ("git status\ngit diff", ClipKind::Text, "git status git diff"),
            ("  Go to  the\nstore  ", ClipKind::Text, "Go to the store"),
            ("rgb(300, 0, 0)", ClipKind::Text, "rgb(300, 0, 0)"),
            ("Xem https://example.com nhé", ClipKind::Text, "Xem https://example.com nhé"),
            // Dấu tiếng Việt nằm vắt qua đúng chỗ so với "rgb(", "http://" và "https://".
            ("Tiếng Việt có dấu", ClipKind::Text, "Tiếng Việt có dấu"),
            ("abcdefếgh", ClipKind::Text, "abcdefếgh"),
            ("abcdefgếh", ClipKind::Text, "abcdefgếh"),
        ];
        for (input, want_kind, want_line) in cases {
            let (kind, line) = classify_text(input);
            assert_eq!((&kind, line.as_str()), (want_kind, *want_line), "input={input:?}");
        }
    }

    #[test]
    fn truncates_line_at_200_without_splitting_graphemes() {
        assert_eq!(classify_text(&format!("{}a\u{0301}bc", "x".repeat(199))).1, "x".repeat(199));
        assert_eq!(classify_text(&format!("{}👨‍👩‍👧‍👦z", "x".repeat(198))).1, "x".repeat(198));
        assert_eq!(classify_text(&format!("{}🇻🇳z", "x".repeat(199))).1, "x".repeat(199));
    }

    #[test]
    fn enforces_30_item_and_20mb_and_8mb_limits_and_dedup() {
        let mut store = Store::default();
        for i in 1..=35_u32 { assert!(store.push(Payload::Text(format!("mục {i}")), None, i64::from(i))); }
        let list = store.clips();
        assert_eq!((list.len(), list[0].line.as_str(), list[29].line.as_str()), (30, "mục 35", "mục 6"));
        let old_id = list[5].id;
        assert!(store.push(Payload::Text("mục 30".into()), None, 100));
        let list2 = store.clips();
        assert_eq!((list2.len(), list2[0].id, list2[0].line.as_str()), (30, old_id, "mục 30"));
        assert!(store.remove(old_id) && store.clips().len() == 29 && store.clear() && store.clips().is_empty());

        let mut big = Store::default();
        assert!(!big.push(Payload::Text("a".repeat(MAX_ITEM_BYTES + 1)), None, 1) && big.clips().is_empty());
        let chunk = 7 * 1024 * 1024;
        for (k, c) in [(1, 'a'), (2, 'b'), (3, 'c')] {
            assert!(big.push(Payload::Text(format!("{k}{}", c.to_string().repeat(chunk - 1))), None, k));
        }
        assert!(big.clips().len() == 2 && big.total_bytes <= MAX_TOTAL_BYTES);
    }

    #[test]
    fn formats_image_and_files_and_skips_private_markers() {
        let mut store = Store::default();
        assert!(store.push(Payload::Image { fmt: ImageFmt::Png, w: 1920, h: 1080, raw: vec![1, 2, 3] }, None, 10));
        assert!(store.push(Payload::Files(vec![r"D:\code\login.tsx".into(), r"D:\code\a.ts".into(), r"D:\code\b.ts".into()]), None, 11));
        assert!(store.push(Payload::Files(vec![r"D:\code\only.rs".into()]), None, 12));
        let list = store.clips();
        assert_eq!((&list[0].kind, list[0].line.as_str()), (&ClipKind::Files(1), "only.rs"));
        assert_eq!((&list[1].kind, list[1].line.as_str()), (&ClipKind::Files(3), "login.tsx và 2 file khác"));
        assert_eq!((&list[2].kind, list[2].line.as_str()), (&ClipKind::Image(1920, 1080), "Ảnh 1920 × 1080"));
        assert!(is_private_clip(true, false, None) && is_private_clip(false, true, None) && is_private_clip(false, false, Some(0)));
        assert!(!is_private_clip(false, false, Some(1)) && !is_private_clip(false, false, None));
    }

    #[test]
    fn decodes_dib_to_thumbnail_without_touching_clipboard() {
        let _com = ComGuard::init();
        let (w, h) = (128u32, 64u32);
        let mut dib = vec![0u8; 40 + (w * h * 4) as usize];
        dib[0..4].copy_from_slice(&40u32.to_le_bytes());
        dib[4..8].copy_from_slice(&(w as i32).to_le_bytes());
        dib[8..12].copy_from_slice(&(h as i32).to_le_bytes());
        dib[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib[14..16].copy_from_slice(&32u16.to_le_bytes());
        for p in dib[40..].as_chunks_mut::<4>().0 { p.copy_from_slice(&[20, 40, 200, 255]); }
        let (iw, ih, thumb) = decode_image(ImageFmt::Dib, &dib).expect("giải mã DIB qua WIC phải đạt");
        assert_eq!((iw, ih, thumb.0.w, thumb.0.h), (128, 64, 64, 32));
        assert_eq!(thumb.0.px[..4], [20, 40, 200, 255]);
    }
}
