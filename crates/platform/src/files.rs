//! Cấu hình chuyển vùng, trạng thái và nhật ký riêng từng máy.
use pilune_core::{
    config::{self, Config, Edit},
    data::Saved,
    msg::{Emit, Event},
};
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::{
    ffi::OsStringExt,
    fs::OpenOptionsExt,
    io::{AsRawHandle, FromRawHandle, OwnedHandle},
};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows::{
    Win32::{
        Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
        Storage::FileSystem::*,
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
            IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED},
            Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects},
        },
        UI::Shell::{
            Common::COMDLG_FILTERSPEC,
            FOLDERID_LocalAppData, FOLDERID_RoamingAppData, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
            FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST, FileOpenDialog, FileSaveDialog, IFileOpenDialog,
            IFileSaveDialog, KF_FLAG_DEFAULT, SHGetKnownFolderPath, SIGDN_FILESYSPATH,
        },
    },
    core::{GUID, w},
};

fn folder(id: &GUID) -> PathBuf {
    // SAFETY: Shell cấp chuỗi kết thúc NUL, sao chép trước khi giải phóng.
    unsafe {
        let ptr = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)
            .expect("Không tìm thấy thư mục dữ liệu");
        let path = OsString::from_wide(ptr.as_wide());
        CoTaskMemFree(Some(ptr.0.cast()));
        PathBuf::from(path).join("Pilune")
    }
}

/// Thư mục riêng của từng người dùng. Thư mục con đứng trước thư mục cha.
const USER_FOLDERS: [&str; 3] = ["LOCALAPPDATA", "APPDATA", "USERPROFILE"];

/// Mã của app không có AppUserModelID là đường dẫn exe viết thường. Trong file, phần đầu được thay bằng tên biến
/// để không ghi tên người dùng và chép sang máy khác vẫn chạy.
fn portable(id: &str) -> String {
    USER_FOLDERS
        .iter()
        .find_map(|name| {
            let folder = std::env::var(name).ok()?.to_lowercase();
            let rest = id.strip_prefix(&folder)?;
            rest.starts_with('\\').then(|| format!("%{name}%{rest}"))
        })
        .unwrap_or_else(|| id.into())
}

fn local(id: &str) -> String {
    USER_FOLDERS
        .iter()
        .find_map(|name| {
            let rest = id.strip_prefix(&format!("%{name}%"))?;
            Some(std::env::var(name).ok()?.to_lowercase() + rest)
        })
        .unwrap_or_else(|| id.into())
}

fn parse(text: &str) -> Result<Config, String> {
    let mut config = config::parse(text)?;
    for id in config
        .ung_dung
        .ghim
        .iter_mut()
        .chain(&mut config.start.ghim)
        .flatten()
        .chain(&mut config.ung_dung.thu_tu)
        .chain(&mut config.ung_dung.an)
    {
        *id = local(id);
    }
    for id in &mut config.start.an {
        *id = local(id);
    }
    if !config.ung_dung.icon.is_empty() {
        config.ung_dung.icon = config
            .ung_dung
            .icon
            .into_iter()
            .map(|(k, v)| (local(&k), v))
            .collect();
    }
    Ok(config)
}

struct Shared {
    path: PathBuf,
    local: PathBuf,
    current: Mutex<Config>,
    log_lock: Mutex<()>,
    emit: Emit,
}

pub struct Files {
    data: Arc<Shared>,
    config_created: bool,
    stop: Arc<OwnedHandle>,
    watcher: Option<JoinHandle<()>>,
    writer: Option<JoinHandle<()>>,
    tx: Option<mpsc::Sender<Saved>>,
}

impl Files {
    pub fn open(emit: Emit) -> (Self, Config, Saved) {
        Self::open_in(
            emit,
            folder(&FOLDERID_RoamingAppData),
            folder(&FOLDERID_LocalAppData),
        )
    }

    fn open_in(emit: Emit, roaming: PathBuf, local: PathBuf) -> (Self, Config, Saved) {
        let _ = fs::create_dir_all(&local);
        let path = roaming.join("config.toml");
        let _ = fs::create_dir_all(&roaming);
        let config_created = if let Ok(mut file) = File::create_new(&path) {
            let _ = file.write_all(config::DEFAULT.as_bytes());
            true
        } else {
            false
        };
        let data = Arc::new(Shared {
            path,
            local,
            current: Mutex::default(),
            log_lock: Mutex::new(()),
            emit,
        });
        let state = data.local.join("state.json");
        let mut saved: Saved = match fs::read(&state) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|_| {
                if let Err(e) = fs::rename(&state, state.with_extension("hong.json")) {
                    data.log("state", &e.to_string());
                }
                Saved::default()
            }),
            Err(e) => {
                if e.kind() != io::ErrorKind::NotFound {
                    data.log("state", &e.to_string());
                }
                Saved::default()
            }
        };
        // Bản thử đầu tiên từng ghi đường dẫn thay cho mã băm.
        saved.uses.retain(|u| u.id.len() == 16 && u.id.bytes().all(|b| b.is_ascii_hexdigit()));
        let (tx, rx) = mpsc::channel();
        let out = data.clone();
        let initial = saved.clone();
        let writer = thread::spawn(move || write_state(out, state, initial, rx));
        let stop = Arc::new(signal().expect("Không tạo được tín hiệu dừng"));
        let end = stop.clone();
        let input = data.clone();
        let (started, ready) = mpsc::channel();
        let watcher = thread::spawn(move || {
            if let Err(e) = watch(&input, &roaming, &end, started) {
                input.log("config", &e.to_string());
            }
        });
        // Đọc lần đầu sau khi Windows đã bắt đầu theo dõi, kể cả khi vừa mở đã lưu.
        let _ = ready.recv();
        data.reload(false);
        let config = data.current.lock().unwrap().clone();
        (
            Self {
                data,
                config_created,
                stop,
                watcher: Some(watcher),
                writer: Some(writer),
                tx: Some(tx),
            },
            config,
            saved,
        )
    }

    /// `true` khi lần mở này vừa tạo mới file `config.toml` (lần chạy đầu).
    pub fn config_created(&self) -> bool {
        self.config_created
    }

    pub fn config_path(&self) -> &Path {
        &self.data.path
    }
    /// `%LOCALAPPDATA%\Pilune`.
    pub fn local(&self) -> &Path {
        &self.data.local
    }
    pub fn save(&self, s: &Saved) {
        let _ = self.tx.as_ref().unwrap().send(s.clone());
    }
    pub fn log(&self, source: &str, error: &str) {
        self.data.log(source, error);
    }

    /// Như [`Self::log`], dùng được từ luồng khác.
    pub fn logger(&self) -> impl Fn(&str, &str) + Send + 'static {
        let data = self.data.clone();
        move |source, error| data.log(source, error)
    }

    pub fn edit(&self, e: &Edit) {
        self.data.edit(|_| e.clone());
    }

    pub(crate) fn editor(&self) -> impl FnOnce(&dyn Fn(&Config) -> Edit) -> bool + Send + 'static {
        let data = self.data.clone();
        move |make_edit| data.edit(make_edit)
    }

    /// Xuất cấu hình hiện tại ra file `.pilune` tại `dest`, bỏ thông tin riêng của máy.
    pub fn export_to(&self, dest: &Path) -> Result<config::ExportReport, String> {
        self.data.export_to(dest)
    }

    /// Nhập cấu hình từ file `.pilune` tại `src`: kiểm tra, sao lưu bản cũ và áp dụng ngay.
    pub fn import_from(&self, src: &Path) -> Result<Config, String> {
        self.data.import_from(src)
    }

    /// Trả bộ thực thi xuất cấu hình dùng được trên luồng nền (không khoá giao diện).
    pub fn exporter(&self) -> impl FnOnce(&Path) -> Result<config::ExportReport, String> + Send + 'static {
        let data = self.data.clone();
        move |dest| data.export_to(dest)
    }

    /// Trả bộ thực thi nhập cấu hình dùng được trên luồng nền (không khoá giao diện).
    pub fn importer(&self) -> impl FnOnce(&Path) -> Result<Config, String> + Send + 'static {
        let data = self.data.clone();
        move |src| data.import_from(src)
    }
}

/// Mở hộp thoại lưu file `.pilune` của Windows. Chạy ngoài luồng giao diện.
pub fn pick_export_file() -> Option<PathBuf> {
    let _com = crate::icons::ComGuard::init();
    // SAFETY: COM STA đã khởi tạo; chuỗi bộ lọc sống suốt lời gọi SetFileTypes và Show; PWSTR giải phóng bằng CoTaskMemFree.
    unsafe {
        let dialog: IFileSaveDialog =
            CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let _ = dialog.SetTitle(w!("Xuất cấu hình Pilune"));
        if let Ok(opts) = dialog.GetOptions() {
            let _ = dialog.SetOptions(opts | FOS_OVERWRITEPROMPT | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST);
        }
        let specs = [COMDLG_FILTERSPEC {
            pszName: w!("Cấu hình Pilune (*.pilune)"),
            pszSpec: w!("*.pilune"),
        }];
        let _ = dialog.SetFileTypes(&specs);
        let _ = dialog.SetDefaultExtension(w!("pilune"));
        let _ = dialog.SetFileName(w!("pilune.pilune"));
        dialog.Show(None).ok()?;
        let item = dialog.GetResult().ok()?;
        let raw = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = raw.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(raw.0.cast()));
        path
    }
}

/// Mở hộp thoại chọn file `.pilune` để nhập cấu hình. Chạy ngoài luồng giao diện.
pub fn pick_import_file() -> Option<PathBuf> {
    let _com = crate::icons::ComGuard::init();
    // SAFETY: COM STA đã khởi tạo; chuỗi bộ lọc sống suốt lời gọi SetFileTypes và Show; PWSTR giải phóng bằng CoTaskMemFree.
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let _ = dialog.SetTitle(w!("Nhập cấu hình Pilune"));
        if let Ok(opts) = dialog.GetOptions() {
            let _ = dialog.SetOptions(opts | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM);
        }
        let specs = [COMDLG_FILTERSPEC {
            pszName: w!("Cấu hình Pilune (*.pilune)"),
            pszSpec: w!("*.pilune"),
        }];
        let _ = dialog.SetFileTypes(&specs);
        dialog.Show(None).ok()?;
        let item = dialog.GetResult().ok()?;
        let raw = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = raw.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(raw.0.cast()));
        path
    }
}

impl Shared {
    fn edit(&self, make_edit: impl FnOnce(&Config) -> Edit) -> bool {
        let mut current = self.current.lock().unwrap();
        let path = &self.path;
        let Ok(src) = fs::read_to_string(path) else {
            return false;
        };
        // edit giữ cả khoá lạ, nên phải kiểm tra ngữ nghĩa trước khi ghi.
        if src.trim().is_empty() {
            return false;
        }
        let Ok(old) = parse(&src) else { return false };
        let edit = make_edit(&old);
        let e = &edit;
        let pins = match e {
            Edit::PinnedApps(ids) => Some(Edit::PinnedApps(ids.iter().map(|id| portable(id)).collect())),
            Edit::AppOrder(ids) => Some(Edit::AppOrder(ids.iter().map(|id| portable(id)).collect())),
            Edit::HiddenApps(ids) => Some(Edit::HiddenApps(ids.iter().map(|id| portable(id)).collect())),
            Edit::AppIcon(id, file) => Some(Edit::AppIcon(portable(id), file.clone())),
            Edit::StartPins(ids) => Some(Edit::StartPins(ids.iter().map(|id| portable(id)).collect())),
            Edit::StartHidden(ids) => Some(Edit::StartHidden(ids.iter().map(|id| portable(id)).collect())),
            _ => None,
        };
        let text = match config::edit(&src, pins.as_ref().unwrap_or(e)) {
            Ok(text) => text,
            Err(why) => {
                self.log("config", &why);
                return false;
            }
        };
        let Ok(new) = parse(&text) else {
            return false;
        };
        if text != src
            && let Err(err) = replace(path, text.as_bytes(), Some(&src))
        {
            self.log("config", &err.to_string());
            return false;
        }
        // Nếu người dùng vừa sửa mục khác, để luồng theo dõi gửi cả bản mới.
        if old == *current {
            let changed = matches!(e, Edit::Put(..) | Edit::Sites(_)) && new != *current;
            *current = new.clone();
            drop(current);
            // Các sửa đổi khác thì `App` đã tự áp dụng trước khi ghi, còn cửa sổ Cài đặt chờ bản mới quay lại.
            if changed {
                (self.emit)(Event::Config(Box::new(new)));
            }
        }
        true
    }

    fn export_to(&self, dest: &Path) -> Result<config::ExportReport, String> {
        let _guard = self.current.lock().unwrap();
        let src = fs::read_to_string(&self.path).map_err(|e| format!("Không đọc được file cấu hình: {e}"))?;
        let report = config::export_portable(&src)?;
        fs::write(dest, report.toml.as_bytes()).map_err(|e| format!("Không ghi được file xuất: {e}"))?;
        Ok(report)
    }

    fn import_from(&self, src: &Path) -> Result<Config, String> {
        let text = fs::read_to_string(src).map_err(|e| format!("Không đọc được file nhập: {e}"))?;
        if text.trim().is_empty() {
            return Err("File cấu hình trống.".into());
        }
        let cfg = parse(&text)?;
        let mut current = self.current.lock().unwrap();
        let backup = self.path.with_file_name("config.truoc-khi-nhap.toml");
        if self.path.exists() {
            fs::copy(&self.path, &backup)
                .map_err(|e| format!("Không sao lưu được bản cũ thành config.truoc-khi-nhap.toml: {e}"))?;
        }
        replace(&self.path, text.as_bytes(), None)
            .map_err(|e| format!("Không ghi được file cấu hình mới: {e}"))?;
        *current = cfg.clone();
        drop(current);
        (self.emit)(Event::Config(Box::new(cfg.clone())));
        Ok(cfg)
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        drop(self.tx.take());
        // SAFETY: tín hiệu còn sống đến khi luồng theo dõi kết thúc.
        unsafe {
            let _ = SetEvent(HANDLE(self.stop.as_raw_handle()));
        }
        for handle in [self.watcher.take(), self.writer.take()]
            .into_iter()
            .flatten()
        {
            let _ = handle.join();
        }
    }
}

impl Shared {
    fn reload(&self, notify: bool) {
        let mut current = self.current.lock().unwrap();
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(e) => {
                if e.kind() != io::ErrorKind::NotFound {
                    self.log("config", &e.to_string());
                }
                return;
            }
        };
        // Trình soạn thảo có thể vừa cắt file về 0 byte và chưa ghi nội dung mới.
        if text.trim().is_empty() {
            return;
        }
        let event = match parse(&text) {
            Ok(cfg) if cfg != *current => {
                *current = cfg.clone();
                notify.then(|| Event::Config(Box::new(cfg)))
            }
            Ok(_) => None,
            Err(err) => {
                self.log("config", &err);
                Some(Event::ConfigError(err))
            }
        };
        drop(current);
        if let Some(e) = event {
            (self.emit)(e);
        }
    }

    fn log(&self, source: &str, error: &str) {
        let _guard = self.log_lock.lock().unwrap();
        let path = self.local.join("pilune.log");
        let line = format!("[{source}] {error}\n");
        if fs::metadata(&path).is_ok_and(|m| m.len() + line.len() as u64 > 1024 * 1024) {
            let _ = fs::rename(&path, self.local.join("pilune.log.1"));
        }
        if let Ok(mut f) = OpenOptions::new().append(true).create(true).open(path) {
            let _ = f.write_all(line.as_bytes());
        }
    }
}

fn replace(path: &Path, bytes: &[u8], expected: Option<&str>) -> io::Result<()> {
    let tmp = path.with_added_extension(format!("{}.tmp", std::process::id()));
    let mut file = File::create_new(&tmp)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        if let Some(src) = expected
            && fs::read_to_string(path)? != src
        {
            return Err(io::Error::other("Cấu hình vừa thay đổi"));
        }
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

fn write_state(data: Arc<Shared>, path: PathBuf, mut last: Saved, rx: mpsc::Receiver<Saved>) {
    while let Ok(mut pending) = rx.recv() {
        let end = Instant::now() + Duration::from_millis(250);
        while let Some(left) = end.checked_duration_since(Instant::now())
            && let Ok(s) = rx.recv_timeout(left)
        {
            pending = s;
        }
        if pending == last {
            continue;
        }
        match serde_json::to_vec(&pending)
            .map_err(io::Error::other)
            .and_then(|bytes| replace(&path, &bytes, None))
        {
            Ok(()) => last = pending,
            Err(e) => data.log("state", &e.to_string()),
        }
    }
}

fn signal() -> io::Result<OwnedHandle> {
    // SAFETY: sự kiện không tên, chuyển quyền đóng handle duy nhất cho OwnedHandle.
    unsafe {
        Ok(OwnedHandle::from_raw_handle(
            CreateEventW(None, true, false, None)?.0,
        ))
    }
}

fn config_changed(mut words: &[u32]) -> bool {
    // FILE_NOTIFY_INFORMATION có ba DWORD rồi tới tên UTF-16 không có NUL.
    while let [next, _, len, tail @ ..] = words {
        const NAME: &str = "config.toml";
        if *len as usize == NAME.len() * 2 && size_of_val(tail) >= *len as usize {
            // SAFETY: DWORD căn đủ cho u16, mọi mẫu bit hợp lệ, chiều dài đã kiểm tra.
            let name =
                unsafe { std::slice::from_raw_parts(tail.as_ptr().cast::<u16>(), NAME.len()) };
            if String::from_utf16_lossy(name).eq_ignore_ascii_case(NAME) {
                return true;
            }
        }
        if *next == 0 {
            return false;
        }
        if *next < 12 || *next as usize > size_of_val(words) {
            return true;
        }
        words = &words[*next as usize / 4..];
    }
    // Windows trả 0 byte nếu bộ đệm tràn.
    true
}

fn watch(
    data: &Shared,
    dir: &Path,
    stop: &OwnedHandle,
    started: mpsc::Sender<()>,
) -> io::Result<()> {
    let file = OpenOptions::new()
        .access_mode(FILE_LIST_DIRECTORY.0)
        .custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED).0)
        .open(dir)?;
    let handle = HANDLE(file.as_raw_handle());
    let ready = signal()?;
    let events = [HANDLE(stop.as_raw_handle()), HANDLE(ready.as_raw_handle())];
    let mut buf = [0u32; 1024];
    let mut timeout = INFINITE;
    let mut started = Some(started);
    loop {
        let mut op = OVERLAPPED {
            hEvent: events[1],
            ..Default::default()
        };
        // SAFETY: bộ đệm căn theo DWORD và op còn sống tới khi nhận kết quả, kể cả lúc hủy.
        unsafe {
            ReadDirectoryChangesW(
                handle,
                buf.as_mut_ptr().cast(),
                size_of_val(&buf) as u32,
                false,
                FILE_NOTIFY_CHANGE_FILE_NAME
                    | FILE_NOTIFY_CHANGE_LAST_WRITE
                    | FILE_NOTIFY_CHANGE_SIZE,
                None,
                Some(&mut op),
                None,
            )?;
        }
        if let Some(tx) = started.take() {
            let _ = tx.send(());
        }
        let mut count = 0;
        // SAFETY: các handle còn mở, luôn chờ I/O hoàn tất trước khi dùng lại bộ đệm.
        let result = unsafe {
            let r = WaitForMultipleObjects(&events, false, timeout);
            if r.0 != WAIT_OBJECT_0.0 + 1 {
                let _ = CancelIoEx(handle, Some(&op));
            }
            let done = GetOverlappedResult(handle, &op, &mut count, true);
            if r == WAIT_OBJECT_0 {
                return Ok(());
            }
            if r != WAIT_TIMEOUT {
                done?;
                if r.0 != WAIT_OBJECT_0.0 + 1 {
                    return Err(io::Error::other("Không chờ được thay đổi cấu hình"));
                }
            }
            r
        };
        if result == WAIT_TIMEOUT && count == 0 {
            data.reload(true);
            timeout = INFINITE;
        } else if config_changed(&buf[..(count as usize).div_ceil(4)]) {
            timeout = 200;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pilune_core::data::Todo;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            static ID: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "pilune-{}-{}-{:?}",
                std::process::id(),
                ID.fetch_add(1, Ordering::Relaxed),
                std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn open(&self) -> (Files, Config, Saved, mpsc::Receiver<Event>) {
            let (tx, rx) = mpsc::channel();
            let (f, c, s) = Files::open_in(
                Arc::new(move |e| {
                    let _ = tx.send(e);
                }),
                self.0.join("roam"),
                self.0.clone(),
            );
            (f, c, s, rx)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    fn next(rx: &mpsc::Receiver<Event>) -> Event {
        rx.recv_timeout(Duration::from_secs(4)).unwrap()
    }
    fn quiet(rx: &mpsc::Receiver<Event>) {
        assert!(matches!(
            rx.recv_timeout(Duration::from_millis(450)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
    }

    #[test]
    fn create_burst_replace_and_edit() {
        let dir = Temp::new();
        let (f, c, _, rx) = dir.open();
        let p = f.config_path();
        assert_eq!(fs::read_to_string(p).unwrap(), config::DEFAULT);
        assert_eq!(c, Config::default());
        fs::write(p, "[").unwrap();
        thread::sleep(Duration::from_millis(60));
        fs::write(p, "[t3code]\nenabled=true").unwrap();
        assert!(matches!(next(&rx),Event::Config(c) if c.t3code.enabled));
        quiet(&rx);
        let tmp = p.with_extension("new");
        fs::write(&tmp, "# giữ\n[pill]\ndang='notch'").unwrap();
        fs::rename(tmp, p).unwrap();
        assert!(matches!(next(&rx),Event::Config(c) if c.pill.dang==config::Shape::Notch));
        f.edit(&Edit::AutoClean(true));
        let text = fs::read_to_string(p).unwrap();
        assert!(text.contains("# giữ") && config::parse(&text).unwrap().don_ram.tu_don);
        quiet(&rx);
    }
    #[test]
    fn pinned_paths_in_the_file_do_not_name_the_user() {
        let dir = Temp::new();
        let (f, _, _, rx) = dir.open();
        let home = std::env::var("LOCALAPPDATA").unwrap().to_lowercase();
        let ids = vec![format!("{home}\\programs\\a\\a.exe"), "c:\\tools\\b.exe".into(), "Some.App_id!App".into()];
        f.edit(&Edit::PinnedApps(ids.clone()));
        let text = fs::read_to_string(f.config_path()).unwrap();
        assert!(!text.to_lowercase().contains(&home) && text.contains("%LOCALAPPDATA%"), "{text}");
        assert_eq!(parse(&text).unwrap().ung_dung.ghim, Some(ids.clone()));
        f.edit(&Edit::AppOrder(ids.clone()));
        f.edit(&Edit::HiddenApps(vec![ids[0].clone()]));
        f.edit(&Edit::AppIcon(ids[0].clone(), Some("abc.png".into())));
        let text = fs::read_to_string(f.config_path()).unwrap();
        assert!(!text.to_lowercase().contains(&home), "{text}");
        let cfg = parse(&text).unwrap();
        assert_eq!(cfg.ung_dung.thu_tu, ids);
        assert_eq!(cfg.ung_dung.an, vec![ids[0].clone()]);
        assert_eq!(cfg.ung_dung.icon.get(&ids[0]).map(String::as_str), Some("abc.png"));
        // Bản đang giữ trùng với file, nên không báo như người dùng vừa sửa.
        quiet(&rx);
    }
    #[test]
    fn bad_or_missing_keeps_last_good() {
        let dir = Temp::new();
        let (f, _, _, rx) = dir.open();
        let p = f.config_path();
        let good = "[t3code]\nenabled=true";
        fs::write(p, good).unwrap();
        assert!(matches!(next(&rx), Event::Config(_)));
        let bad = "[t3code]\nenabled=7";
        fs::write(p, bad).unwrap();
        let error = config::parse(bad).unwrap_err();
        assert!(matches!(next(&rx),Event::ConfigError(e) if e==error));
        assert!(
            fs::read_to_string(dir.0.join("pilune.log"))
                .unwrap()
                .contains(&error)
        );
        f.edit(&Edit::AutoClean(true));
        assert_eq!(fs::read_to_string(p).unwrap(), bad);
        fs::remove_file(p).unwrap();
        f.edit(&Edit::AutoClean(true));
        quiet(&rx);
        assert!(!p.exists());
        fs::write(p, good).unwrap();
        quiet(&rx);
    }
    #[test]
    fn save_batches_skips_and_flushes() {
        let dir = Temp::new();
        let p = dir.0.join("state.json");
        fs::write(&p, "{").unwrap();
        let (f, _, mut s, _) = dir.open();
        assert_eq!(s, Saved::default());
        assert_eq!(fs::read(dir.0.join("state.hong.json")).unwrap(), b"{");
        s.todos.push(Todo {
            id: 1,
            text: String::new(),
            done: false,
        });
        f.save(&s);
        s.todos[0].done = true;
        f.save(&s);
        assert!(!p.exists());
        thread::sleep(Duration::from_millis(600));
        assert_eq!(
            serde_json::from_slice::<Saved>(&fs::read(&p).unwrap()).unwrap(),
            s
        );
        let before = fs::metadata(&p).unwrap().modified().unwrap();
        f.save(&s);
        drop(f);
        assert_eq!(before, fs::metadata(&p).unwrap().modified().unwrap());
        let (f, _, loaded, _) = dir.open();
        assert_eq!(loaded, s);
        f.save(&Saved::default());
        drop(f);
        assert_eq!(dir.open().2, Saved::default());
    }
    #[test]
    fn edit_during_external_change_keeps_external_settings() {
        let dir = Temp::new();
        let (f, _, _, rx) = dir.open();
        fs::write(f.config_path(), "[t3code]\nenabled=true").unwrap();
        f.edit(&Edit::AutoClean(true));
        assert!(matches!(next(&rx),Event::Config(c) if c.t3code.enabled && c.don_ram.tu_don));
        quiet(&rx);
    }
    #[test]
    fn incomplete_write_is_not_replaced() {
        let dir = Temp::new();
        let (f, _, _, rx) = dir.open();
        let path = f.config_path();
        fs::write(path, "[t3code]\nenabled=true").unwrap();
        assert!(matches!(next(&rx), Event::Config(_)));
        fs::write(path, "").unwrap();
        f.edit(&Edit::AutoClean(true));
        assert_eq!(fs::metadata(path).unwrap().len(), 0);
        quiet(&rx);
    }
    #[test]
    fn invalid_at_open_and_unrelated_write() {
        let dir = Temp::new();
        let roam = dir.0.join("roam");
        fs::create_dir(&roam).unwrap();
        fs::write(roam.join("config.toml"), "[").unwrap();
        let (_f, c, _, rx) = dir.open();
        assert_eq!(c, Config::default());
        assert!(matches!(next(&rx), Event::ConfigError(_)));
        fs::write(roam.join("other"), "abc").unwrap();
        quiet(&rx);
    }
    #[test]
    fn rotates_log() {
        let dir = Temp::new();
        let (f, _, _, _) = dir.open();
        let log = dir.0.join("pilune.log");
        fs::write(&log, vec![0; 1024 * 1024]).unwrap();
        f.log("test", "ok");
        assert!(fs::read_to_string(log).unwrap().trim().ends_with("ok"));
        assert_eq!(
            fs::metadata(dir.0.join("pilune.log.1")).unwrap().len(),
            1024 * 1024
        );
    }

    #[test]
    fn reports_whether_config_was_just_created() {
        let dir = Temp::new();
        let (first, _, _, _) = dir.open();
        assert!(first.config_created(), "lần mở đầu vừa tạo config.toml");
        drop(first);
        let (second, _, _, _) = dir.open();
        assert!(!second.config_created(), "lần mở sau không còn là lần đầu");
    }

    #[test]
    fn export_and_import_backup_old_config_and_reject_invalid_file() {
        let dir = Temp::new();
        let (f, _, _, rx) = dir.open();
        let original = "\
[giao_dien]
co = \"lon\"

[thu]
hop = [\"an@gmail.com\"]

[hinh_nen]
thu_muc = \"D:\\\\Anh\\\\Nen\"
";
        fs::write(f.config_path(), original).unwrap();
        assert!(matches!(next(&rx), Event::Config(c) if c.giao_dien.co == config::UiSize::Lon));

        // 1. Xuất ra file `.pilune`: bỏ email và đường dẫn riêng, giữ cài đặt chung.
        let exported_path = dir.0.join("may-moi.pilune");
        let report = f.export_to(&exported_path).expect("xuất phải thành công");
        let exported_text = fs::read_to_string(&exported_path).unwrap();
        assert!(!exported_text.contains("gmail.com"));
        assert!(!exported_text.contains("D:\\Anh\\Nen"));
        assert_eq!(config::parse(&exported_text).unwrap().giao_dien.co, config::UiSize::Lon);
        assert!(report.stripped.len() >= 2, "{:?}", report.stripped);

        // 2. File nhập lỗi -> từ chối, không sửa config.toml và không tạo bản sao lưu.
        let bad_path = dir.0.join("hong.pilune");
        fs::write(&bad_path, "[giao_dien]\nco = \"sai_co\"\n").unwrap();
        let err = f.import_from(&bad_path).unwrap_err();
        assert!(err.contains("dòng"), "{err}");
        let backup_path = f.config_path().with_file_name("config.truoc-khi-nhap.toml");
        assert!(!backup_path.exists(), "file lỗi không được ghi đè hay sao lưu");
        assert_eq!(fs::read_to_string(f.config_path()).unwrap(), original);

        // 3. File nhập hợp lệ -> giữ bản cũ thành config.truoc-khi-nhap.toml và áp dụng ngay.
        let good_path = dir.0.join("nhap.pilune");
        let incoming = "[giao_dien]\nco = \"rat_lon\"\nkinh = true\n";
        fs::write(&good_path, incoming).unwrap();
        let cfg = f.import_from(&good_path).expect("nhập hợp lệ phải thành công");
        assert_eq!(cfg.giao_dien.co, config::UiSize::RatLon);
        assert!(cfg.giao_dien.kinh);
        assert_eq!(fs::read_to_string(&backup_path).unwrap(), original, "phải giữ đúng bản cũ");
        assert_eq!(fs::read_to_string(f.config_path()).unwrap(), incoming);
        assert!(matches!(next(&rx), Event::Config(c) if c.giao_dien.co == config::UiSize::RatLon && c.giao_dien.kinh));
    }
}
