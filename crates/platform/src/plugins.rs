//! Plugin: đọc thư mục `%APPDATA%\Pilune\plugin` và các plugin kèm sẵn, chạy những cái đang nằm trên thanh.

use std::collections::{BTreeMap, HashMap};
use std::fs::{self, OpenOptions};
use std::io::{self, Read};
use std::os::windows::{
    fs::OpenOptionsExt,
    io::{AsRawHandle, FromRawHandle, OwnedHandle},
    process::CommandExt,
};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use pilune_core::config::Config;
use pilune_core::data::{Bitmap, Pic, Unix};
use pilune_core::msg::{Emit, Event};
use pilune_core::plugin::{self, IconRef, MAX_PAGES, Now, PreparedRequest, Spec};
use pilune_core::settings::Ask;
use pilune_core::widget::{self, Face, Glyph, Plugin, PluginState, WidgetId, intern, time};
use serde_json::{Map, Value};
use windows::Win32::Foundation::{HANDLE, SYSTEMTIME, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnLoad,
};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY,
    FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE,
    FILE_NOTIFY_CHANGE_SIZE, ReadDirectoryChangesW,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::Threading::{
    BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW, CREATE_SUSPENDED, CreateEventW, INFINITE,
    OpenThread, ResumeThread, SetEvent, THREAD_SUSPEND_RESUME, WaitForMultipleObjects,
};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows::Win32::UI::Shell::SHCreateMemStream;

use crate::http::{self, Redirects};
use crate::icons::ComGuard;
use crate::worker::Worker;
use crate::{desktop, secrets};

/// Ghi một dòng vào nhật ký của Pilune: tên nguồn, rồi tới lý do ngắn không có khoá hay địa chỉ đầy đủ.
pub type Log = Box<dyn Fn(&str, &str) + Send>;

macro_rules! bundled {
    ($($id:literal),* $(,)?) => { &[$(($id, include_str!(concat!("../plugin/", $id, "/plugin.toml")))),*] };
}

/// Plugin kèm sẵn. Phần lớn cần khoá của người dùng, chưa điền thì không gửi gì ra mạng.
pub const BUNDLED: &[(&str, &str)] = bundled![
    "co-phieu",
    "coin",
    "crates-io",
    "datafast",
    "deepseek",
    "dodo",
    "dub",
    "gumroad",
    "leetcode",
    "lemon-squeezy",
    "linear",
    "npm",
    "openrouter",
    "paddle",
    "plausible",
    "polar",
    "pypi",
    "resend",
    "sentry",
    "shopify",
    "stripe",
    "supabase",
    "trang-thai",
    "vercel",
    "youtube",
];

const HTTP_LIMIT: usize = 4 * 1024 * 1024;
const HTTP_TIMEOUT: Duration = Duration::from_secs(15);
const CMD_LIMIT: u64 = 1024 * 1024;
const CMD_TIMEOUT: Duration = Duration::from_secs(20);
const ICON_LIMIT: usize = 1024 * 1024;
const ICON_SIDE: u32 = 64;
const OPEN_STALE: Duration = Duration::from_secs(30);

const SAMPLE_PLUGIN: &str = "\
# Plugin mẫu của Pilune. Sửa file này hoặc tạo thư mục mới cạnh thư mục `vi-du`.
# Để hiện lên thanh, thêm tên thư mục (vd \"vi-du\") vào [thanh] trai hoặc phai trong config.toml,
# hoặc bật trong cửa sổ Cài đặt -> Plugin.

ten = \"Ví dụ\"
mo_ta = \"Plugin mẫu đọc lượt tải gói npm\"
nhom = \"Viết code\"
icon = \"k-puzzle-piece\"   # Tên icon có sẵn hoặc file .png trong cùng thư mục
nhip = 3600               # Giây giữa hai lần đọc, tối thiểu 30

[[o]]
khoa = \"goi\"
ten = \"Tên gói\"
goi_y = \"typescript\"
mac_dinh = \"typescript\"
# bi_mat = true           # Cất trong Credential Manager, chỉ dùng trong dau, than và url
# la_ten_mien = true      # Cho phép đưa ô này vào phần tên miền của url

[[hoi]]
ten = \"tuan\"
url = \"https://api.npmjs.org/downloads/range/last-week/{o.goi}\"
# cach = \"POST\"
# dau = { Authorization = \"Bearer {o.key}\" }
# than = '{\"query\":\"...\"}'

# Hoặc thay [[hoi]] bằng lệnh chạy trong thư mục plugin (in JSON ra stdout, tối đa 20 giây và 1 MB):
# lenh = [\"python\", \"main.py\"]

[thanh]
manh = [
  { so = \"{tuan.downloads.downloads|cong|gon}\" },
  { mo = \"{o.goi}\" },
]

[[the]]
loai = \"so_lon\"
gia_tri = \"{tuan.downloads.downloads|cong|gon}\"
don_vi = \"lượt/tuần\"
ghi_chu = \"Gói {o.goi}\"

[[the]]
loai = \"nut\"
muc = [
  { ten = \"Mở trên npm\", url = \"https://www.npmjs.com/package/{o.goi}\", chinh = true },
  { ten = \"Chép lệnh cài\", chep = \"npm i {o.goi}\" },
]
";

type SecretReader = fn(&str, &str) -> Option<String>;

struct Entry {
    id: WidgetId,
    spec: Spec,
    dir: Option<PathBuf>,
    bundled: bool,
    icon: Option<Glyph>,
    face: Face,
    state: PluginState,
    last_ok: Option<(Instant, Unix)>,
    last_attempt: Option<Instant>,
    next_run: Option<Instant>,
    errors: u32,
    input_sig: u64,
}

struct Shared {
    folder: PathBuf,
    config: Config,
    on: Vec<WidgetId>,
    open: Option<WidgetId>,
    reload: bool,
    config_dirty: bool,
    secret_owner: Option<String>,
    stopped: bool,
}

struct DirWatcher {
    stop: Arc<OwnedHandle>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for DirWatcher {
    fn drop(&mut self) {
        // SAFETY: Tín hiệu còn sống tới khi luồng theo dõi thư mục kết thúc.
        unsafe {
            let _ = SetEvent(HANDLE(self.stop.as_raw_handle()));
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

pub struct Plugins {
    shared: Arc<(Mutex<Shared>, Condvar)>,
    watcher: Option<DirWatcher>,
    thread: Option<JoinHandle<()>>,
}

impl Plugins {
    /// `folder` là nơi người dùng đặt plugin của mình, chưa có thì chưa cần tạo.
    pub fn start(_worker: &Worker, folder: PathBuf, config: &Config, emit: Emit, log: Log) -> Self {
        Self::start_with(folder, config, emit, log, secrets::get, true)
    }

    fn start_with(
        folder: PathBuf,
        config: &Config,
        emit: Emit,
        log: Log,
        read_secret: SecretReader,
        include_bundled: bool,
    ) -> Self {
        let shared = Arc::new((
            Mutex::new(Shared {
                folder: folder.clone(),
                config: config.clone(),
                on: Vec::new(),
                open: None,
                reload: false,
                config_dirty: false,
                secret_owner: None,
                stopped: false,
            }),
            Condvar::new(),
        ));
        let watcher = if folder.is_dir() { start_watcher(&folder, shared.clone()) } else { None };
        let s = shared.clone();
        let thread = thread::Builder::new()
            .name("plugin".into())
            .spawn(move || run_loop(s, emit, log, read_secret, include_bundled))
            .expect("không tạo được luồng plugin");
        Self { shared, watcher, thread: Some(thread) }
    }

    pub fn want(&mut self, on: &[WidgetId], open: Option<WidgetId>) {
        let mut st = self.shared.0.lock().unwrap();
        if st.on.as_slice() != on || st.open != open {
            st.on = on.to_vec();
            st.open = open;
            self.shared.1.notify_one();
        }
    }

    pub fn config(&mut self, config: &Config) {
        let mut st = self.shared.0.lock().unwrap();
        if st.config.plugin != config.plugin {
            st.config = config.clone();
            st.config_dirty = true;
            self.shared.1.notify_one();
        } else {
            st.config = config.clone();
        }
    }

    pub fn ask(&mut self, what: &Ask) {
        match what {
            Ask::Reload => {
                let folder = {
                    let mut st = self.shared.0.lock().unwrap();
                    st.reload = true;
                    self.shared.1.notify_one();
                    st.folder.clone()
                };
                if self.watcher.is_none() && folder.is_dir() {
                    self.watcher = start_watcher(&folder, self.shared.clone());
                }
            }
            Ask::Folder => {
                let folder = self.shared.0.lock().unwrap().folder.clone();
                let _ = prepare_folder(&folder);
                if self.watcher.is_none() && folder.is_dir() {
                    self.watcher = start_watcher(&folder, self.shared.clone());
                }
                {
                    let mut st = self.shared.0.lock().unwrap();
                    st.reload = true;
                    self.shared.1.notify_one();
                }
                desktop::open_file(&folder);
            }
            Ask::Secret(owner, _key, _value) => {
                let mut st = self.shared.0.lock().unwrap();
                st.secret_owner = Some(owner.clone());
                self.shared.1.notify_one();
            }
            Ask::Minimize => {}
        }
    }
}

impl Drop for Plugins {
    fn drop(&mut self) {
        self.watcher.take();
        {
            let mut st = self.shared.0.lock().unwrap();
            st.stopped = true;
            self.shared.1.notify_all();
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Tạo thư mục plugin nếu chưa có, kèm một plugin mẫu có ghi chú tiếng Việt.
fn prepare_folder(folder: &Path) -> io::Result<()> {
    let existed = folder.exists();
    fs::create_dir_all(folder)?;
    let empty = !existed || fs::read_dir(folder).map(|mut d| d.next().is_none()).unwrap_or(false);
    if empty {
        let sample_dir = folder.join("vi-du");
        fs::create_dir_all(&sample_dir)?;
        let sample_file = sample_dir.join("plugin.toml");
        if !sample_file.exists() {
            fs::write(sample_file, SAMPLE_PLUGIN)?;
        }
    }
    Ok(())
}

// ---- Vòng chạy nền duy nhất cho mọi plugin ----

fn run_loop(
    shared: Arc<(Mutex<Shared>, Condvar)>,
    emit: Emit,
    log: Log,
    read_secret: SecretReader,
    include_bundled: bool,
) {
    let mut entries = {
        let st = shared.0.lock().unwrap();
        let entries = load_all(&st.folder, &st.config, read_secret, include_bundled, Vec::new(), &*log);
        emit_all(&emit, &entries, &st.config, read_secret);
        entries
    };

    loop {
        let job = {
            let mut st = shared.0.lock().unwrap();
            loop {
                if st.stopped {
                    return;
                }
                let mut changed = false;

                if st.reload {
                    st.reload = false;
                    let old = std::mem::take(&mut entries);
                    entries = load_all(&st.folder, &st.config, read_secret, include_bundled, old, &*log);
                    changed = true;
                }
                if st.config_dirty {
                    st.config_dirty = false;
                    if refresh_inputs(&mut entries, &st.config, read_secret, None) {
                        changed = true;
                    }
                }
                if let Some(owner) = st.secret_owner.take()
                    && refresh_inputs(&mut entries, &st.config, read_secret, Some(owner.as_str()))
                {
                    changed = true;
                }

                let now = Instant::now();
                let mut pick: Option<usize> = None;
                let mut earliest: Option<Instant> = None;

                for (idx, e) in entries.iter_mut().enumerate() {
                    let is_open = st.open == Some(e.id);
                    let wanted = is_open || st.on.contains(&e.id);
                    if !wanted {
                        if e.state != PluginState::Off {
                            e.state = PluginState::Off;
                            changed = true;
                        }
                        continue;
                    }
                    let cfg = cfg_for(&st.config, e.id);
                    let secs = secrets_for(&e.spec, read_secret);
                    let (_, needs_setup) = e.spec.effective_fields(cfg, &secs);
                    if needs_setup {
                        if e.state != PluginState::NeedsSetup {
                            e.state = PluginState::NeedsSetup;
                            changed = true;
                        }
                        continue;
                    }

                    // Mở lại plugin sau khi từng bị tắt (hoặc mới mở khoá máy): giữ trạng thái Ok nếu số còn tươi.
                    if e.state == PluginState::Off
                        && let Some((_, ts)) = e.last_ok
                    {
                        e.state = PluginState::Ok(ts);
                        changed = true;
                    }

                    let due_open = is_open
                        && e.last_ok.is_none_or(|(at, _)| now.saturating_duration_since(at) >= OPEN_STALE)
                        && e.last_attempt.is_none_or(|at| now.saturating_duration_since(at) >= OPEN_STALE);
                    let due_sched = e.next_run.is_none_or(|t| now >= t);

                    if due_open || due_sched {
                        if pick.is_none() {
                            pick = Some(idx);
                        }
                    } else if let Some(t) = e.next_run {
                        earliest = Some(earliest.map_or(t, |cur| cur.min(t)));
                    }
                }

                if let Some(idx) = pick {
                    if matches!(entries[idx].state, PluginState::Off | PluginState::NeedsSetup) {
                        entries[idx].state = PluginState::Loading;
                        changed = true;
                    }
                    if changed {
                        emit_all(&emit, &entries, &st.config, read_secret);
                    }
                    let e = &entries[idx];
                    let id = e.id;
                    let spec = e.spec.clone();
                    let dir = e.dir.clone();
                    let cfg = cfg_for(&st.config, id).clone();
                    let secs = secrets_for(&spec, read_secret);
                    break Some((id, spec, dir, cfg, secs));
                }

                if changed {
                    emit_all(&emit, &entries, &st.config, read_secret);
                }

                st = match earliest {
                    Some(until) => {
                        let wait = until.saturating_duration_since(Instant::now());
                        if wait.is_zero() {
                            st
                        } else {
                            shared.1.wait_timeout(st, wait).unwrap().0
                        }
                    }
                    None => shared.1.wait(st).unwrap(),
                };
            }
        };

        let Some((id, spec, dir, cfg, secs)) = job else { continue };
        let result = execute_plugin(&spec, dir.as_deref(), &cfg, &secs);
        let finished = Instant::now();
        let finished_unix = unix_now();

        let st = shared.0.lock().unwrap();
        if st.stopped {
            return;
        }
        if let Some(e) = entries.iter_mut().find(|e| e.id == id) {
            let wanted = st.open == Some(id) || st.on.contains(&id);
            e.last_attempt = Some(finished);
            match result {
                Ok(face) => {
                    e.face = face;
                    e.last_ok = Some((finished, finished_unix));
                    e.errors = 0;
                    e.next_run = Some(finished + Duration::from_secs(e.spec.interval));
                    e.state = if wanted { PluginState::Ok(finished_unix) } else { PluginState::Off };
                }
                Err(raw_reason) => {
                    let secret_refs: Vec<&str> = secs.values().map(String::as_str).collect();
                    let short = plugin::sanitize_error(&raw_reason, &secret_refs);
                    let short = if short.is_empty() { "không đọc được dữ liệu".into() } else { short };
                    e.errors = e.errors.saturating_add(1);
                    let wait = plugin::next_delay(e.spec.interval, e.errors);
                    e.next_run = Some(finished + Duration::from_secs(wait));
                    // Giữ mặt cũ khi lỗi để thanh và thẻ không bị trắng.
                    e.state = if wanted { PluginState::Failed(short.clone()) } else { PluginState::Off };
                    log("plugin", &format!("{id}: {short}"));
                }
            }
            emit_all(&emit, &entries, &st.config, read_secret);
        }
    }
}

fn cfg_for<'a>(config: &'a Config, id: &str) -> &'a BTreeMap<String, String> {
    static EMPTY: BTreeMap<String, String> = BTreeMap::new();
    config.plugin.get(id).unwrap_or(&EMPTY)
}

fn secrets_for(spec: &Spec, read_secret: SecretReader) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for f in &spec.fields {
        if f.secret
            && let Some(v) = read_secret(&spec.id, &f.key)
            && !v.is_empty()
        {
            out.insert(f.key.clone(), v);
        }
    }
    out
}

fn input_signature(spec: &Spec, cfg: &BTreeMap<String, String>, secs: &BTreeMap<String, String>) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |bytes: &[u8]| {
        for &b in bytes {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
        h = (h ^ 0xff).wrapping_mul(0x0100_0000_01b3);
    };
    for f in &spec.fields {
        mix(f.key.as_bytes());
        let val = if f.secret {
            secs.get(&f.key).map(String::as_str).unwrap_or("")
        } else {
            cfg.get(&f.key).map(String::as_str).unwrap_or(f.default.as_str())
        };
        mix(val.as_bytes());
    }
    h
}

fn refresh_inputs(
    entries: &mut [Entry],
    config: &Config,
    read_secret: SecretReader,
    only: Option<&str>,
) -> bool {
    let mut changed = false;
    for e in entries {
        if only.is_some_and(|o| o != e.id) {
            continue;
        }
        let cfg = cfg_for(config, e.id);
        let secs = secrets_for(&e.spec, read_secret);
        let sig = input_signature(&e.spec, cfg, &secs);
        if sig != e.input_sig {
            e.input_sig = sig;
            e.errors = 0;
            e.next_run = None;
            e.last_attempt = None;
            changed = true;
        }
    }
    changed
}

fn emit_all(emit: &Emit, entries: &[Entry], config: &Config, read_secret: SecretReader) {
    let list: Vec<Plugin> = entries
        .iter()
        .map(|e| {
            let cfg = cfg_for(config, e.id);
            let secs = secrets_for(&e.spec, read_secret);
            let (fields, _) = e.spec.effective_fields(cfg, &secs);
            Plugin {
                id: e.id,
                name: e.spec.name.clone(),
                about: e.spec.about.clone(),
                group: e.spec.group.clone(),
                icon: e.icon.clone(),
                bundled: e.bundled,
                hosts: e.spec.hosts(cfg),
                command: e.spec.command_display(),
                fields,
                help: e.spec.help.clone(),
                state: e.state.clone(),
                face: e.face.clone(),
            }
        })
        .collect();
    emit(Event::Plugins(list));
}

fn load_all(
    folder: &Path,
    config: &Config,
    read_secret: SecretReader,
    include_bundled: bool,
    old: Vec<Entry>,
    log: &(dyn Fn(&str, &str) + Send),
) -> Vec<Entry> {
    let mut old_map: HashMap<WidgetId, Entry> = old.into_iter().map(|e| (e.id, e)).collect();
    let mut out: Vec<Entry> = Vec::new();

    if include_bundled {
        for &(name, src) in BUNDLED {
            if widget::find(name).is_some() {
                log("plugin", &format!("{name}: trùng tên tiện ích có sẵn"));
                continue;
            }
            match Spec::parse(name, src) {
                Ok(spec) => {
                    let id = intern(name);
                    let icon = resolve_icon(&spec, None);
                    out.push(merge_entry(id, spec, None, true, icon, config, read_secret, old_map.remove(id)));
                }
                Err(why) => log("plugin", &format!("{name}: {}", plugin::sanitize_error(&why, &[]))),
            }
        }
    }

    if let Ok(rd) = fs::read_dir(folder) {
        let mut dirs: Vec<(String, PathBuf)> = rd
            .flatten()
            .filter_map(|e| {
                let path = e.path();
                if !path.is_dir() {
                    return None;
                }
                let name = e.file_name().to_str()?.trim().to_string();
                (!name.is_empty() && path.join("plugin.toml").is_file()).then_some((name, path))
            })
            .collect();
        dirs.sort_by(|a, b| a.0.cmp(&b.0));

        for (name, dir) in dirs {
            if widget::find(&name).is_some() {
                log("plugin", &format!("{name}: trùng tên tiện ích có sẵn"));
                continue;
            }
            let toml_path = dir.join("plugin.toml");
            let src = match fs::read_to_string(&toml_path) {
                Ok(s) => s,
                Err(_) => {
                    log("plugin", &format!("{name}: không đọc được plugin.toml"));
                    continue;
                }
            };
            match Spec::parse(&name, &src) {
                Ok(spec) => {
                    let id = intern(&name);
                    let icon = resolve_icon(&spec, Some(&dir));
                    let prev = old_map.remove(id);
                    let entry = merge_entry(id, spec, Some(dir), false, icon, config, read_secret, prev);
                    // Nếu trùng mã với plugin kèm sẵn thì bản của người dùng thay thế bản kèm sẵn.
                    if let Some(slot) = out.iter_mut().find(|e| e.id == id) {
                        *slot = entry;
                    } else {
                        out.push(entry);
                    }
                }
                Err(why) => log("plugin", &format!("{name}: {}", plugin::sanitize_error(&why, &[]))),
            }
        }
    }

    out
}

#[allow(clippy::too_many_arguments)]
fn merge_entry(
    id: WidgetId,
    spec: Spec,
    dir: Option<PathBuf>,
    bundled: bool,
    icon: Option<Glyph>,
    config: &Config,
    read_secret: SecretReader,
    prev: Option<Entry>,
) -> Entry {
    let cfg = cfg_for(config, id);
    let secs = secrets_for(&spec, read_secret);
    let sig = input_signature(&spec, cfg, &secs);
    if let Some(old) = prev
        && old.spec == spec
        && old.dir == dir
        && old.input_sig == sig
    {
        return Entry { icon, bundled, ..old };
    }
    Entry {
        id,
        spec,
        dir,
        bundled,
        icon,
        face: Face::default(),
        state: PluginState::Off,
        last_ok: None,
        last_attempt: None,
        next_run: None,
        errors: 0,
        input_sig: sig,
    }
}

fn resolve_icon(spec: &Spec, dir: Option<&Path>) -> Option<Glyph> {
    match spec.icon_ref() {
        IconRef::None => None,
        IconRef::Builtin(name) => Some(Glyph::Icon(intern(name))),
        IconRef::File(rel) => {
            let dir = dir?;
            if !plugin::is_safe_icon_path(rel) {
                return None;
            }
            let path = dir.join(rel);
            let meta = fs::metadata(&path).ok()?;
            if meta.len() == 0 || meta.len() > ICON_LIMIT as u64 {
                return None;
            }
            let bytes = fs::read(&path).ok()?;
            decode_png(&bytes).map(Glyph::Pic)
        }
    }
}

fn decode_png(bytes: &[u8]) -> Option<Pic> {
    if bytes.is_empty() {
        return None;
    }
    let _com = ComGuard::init();
    // SAFETY: COM đã khởi tạo qua `ComGuard`; WIC giải mã PNG trong bộ nhớ sang 32bppPBGRA.
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = SHCreateMemStream(Some(bytes))?;
        let decoder = factory
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let conv = factory.CreateFormatConverter().ok()?;
        conv.Initialize(
            &frame,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )
        .ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        conv.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 || w > 1024 || h > 1024 {
            return None;
        }
        let stride = w * 4;
        let mut px = vec![0u8; (stride * h) as usize];
        conv.CopyPixels(std::ptr::null(), stride, &mut px).ok()?;
        Some(Bitmap { w, h, px }.shrunk(ICON_SIDE))
    }
}

// ---- Thực thi plugin: HTTP hoặc lệnh ngoài ----

fn fetch_json(req: &PreparedRequest) -> Result<Value, String> {
    let hdrs: Vec<(&str, &str)> = req.headers.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let redirects = if req.uses_secret { Redirects::SameHost } else { Redirects::Follow };
    let reply = http::send(
        &req.method,
        &req.url,
        &hdrs,
        req.body.as_deref().map(str::as_bytes),
        HTTP_LIMIT,
        HTTP_TIMEOUT,
        redirects,
    )
    .map_err(|e| match e.kind() {
        io::ErrorKind::TimedOut => "hết thời gian chờ".to_string(),
        io::ErrorKind::PermissionDenied => "chuyển hướng sang tên miền khác".to_string(),
        io::ErrorKind::InvalidData => "phản hồi vượt quá 4 MB".to_string(),
        _ => "không kết nối được".to_string(),
    })?;
    if !(200..300).contains(&reply.status) {
        return Err(match reply.status {
            401 | 403 => "khoá không hợp lệ hoặc bị từ chối".into(),
            400 | 422 => format!("thông tin đã điền không đúng (HTTP {})", reply.status),
            404 => "không tìm thấy, xem lại tên đã điền (HTTP 404)".into(),
            429 => "vượt giới hạn gọi API (HTTP 429)".into(),
            code => format!("máy chủ trả lỗi HTTP {code}"),
        });
    }
    serde_json::from_slice::<Value>(&reply.body).map_err(|_| "phản hồi không phải JSON".to_string())
}

fn execute_plugin(
    spec: &Spec,
    dir: Option<&Path>,
    cfg: &BTreeMap<String, String>,
    secrets: &BTreeMap<String, String>,
) -> Result<Face, String> {
    let now = local_now();
    if !spec.command.is_empty() {
        let cwd = dir.ok_or_else(|| "plugin lệnh phải nằm trong thư mục riêng".to_string())?;
        let env = spec.env_vars(cfg, secrets);
        let value = run_command_with_timeout(cwd, &spec.command, &env, CMD_TIMEOUT)?;
        let mut data = Map::new();
        data.insert("lenh".into(), value);
        return Ok(spec.render(&data, cfg, local_now()));
    }

    let mut data = Map::new();
    for i in 0..spec.requests.len() {
        let allow_error = spec.requests[i].allow_error;
        let req = match spec.prepare_request(i, &data, cfg, secrets, now) {
            Ok(Some(req)) => req,
            Ok(None) => continue,
            Err(_) if allow_error => continue,
            Err(e) => return Err(e),
        };
        let name = req.name.clone();
        let mut merged = match fetch_json(&req) {
            Ok(v) => v,
            Err(_) if allow_error => continue,
            Err(e) => return Err(e),
        };
        if let Some(array_path) = spec.page_array(i) {
            let mut cur_page = merged.clone();
            for page_num in 2..=MAX_PAGES {
                let next_req = match spec.next_page_request(i, page_num, &cur_page, &data, cfg, secrets, now) {
                    Ok(Some(r)) => r,
                    Ok(None) => break,
                    Err(_) if allow_error => break,
                    Err(e) => return Err(e),
                };
                let next_page = match fetch_json(&next_req) {
                    Ok(v) => v,
                    Err(_) if allow_error => break,
                    Err(e) => return Err(e),
                };
                let added = plugin::merge_page(&mut merged, &next_page, array_path);
                if added == 0 {
                    break;
                }
                cur_page = next_page;
            }
        }
        data.insert(name, merged);
    }
    Ok(spec.render(&data, cfg, local_now()))
}

fn create_kill_job() -> Option<OwnedHandle> {
    let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: Tạo Job Object vô danh và gắn cờ dừng toàn bộ cây tiến trình khi đóng handle.
    unsafe {
        let handle = CreateJobObjectW(None, None).ok()?;
        let owned = OwnedHandle::from_raw_handle(handle.0);
        SetInformationJobObject(
            handle,
            JobObjectExtendedLimitInformation,
            (&raw const info).cast(),
            size_of_val(&info) as u32,
        )
        .ok()?;
        Some(owned)
    }
}

fn attach_and_resume(job: &OwnedHandle, child: &Child) -> Option<()> {
    // SAFETY: Tiến trình vừa tạo ở trạng thái treo (`CREATE_SUSPENDED`), chỉ có luồng chính; mọi handle còn sống qua `ResumeThread`.
    unsafe {
        AssignProcessToJobObject(HANDLE(job.as_raw_handle()), HANDLE(child.as_raw_handle())).ok()?;
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0).ok()?;
        let _snap = OwnedHandle::from_raw_handle(snap.0);
        let mut entry = THREADENTRY32 {
            dwSize: size_of::<THREADENTRY32>() as u32,
            ..Default::default()
        };
        Thread32First(snap, &mut entry).ok()?;
        while entry.th32OwnerProcessID != child.id() {
            Thread32Next(snap, &mut entry).ok()?;
        }
        let main = OpenThread(THREAD_SUSPEND_RESUME, false, entry.th32ThreadID).ok()?;
        let _main = OwnedHandle::from_raw_handle(main.0);
        (ResumeThread(main) == 1).then_some(())
    }
}

fn resolve_program(dir: &Path, program: &str) -> PathBuf {
    if !program.contains(['\\', '/', ':']) {
        let local = dir.join(program);
        if local.is_file() {
            return local;
        }
    }
    PathBuf::from(program)
}

fn run_command_with_timeout(
    dir: &Path,
    cmd: &[String],
    env: &[(String, String)],
    timeout: Duration,
) -> Result<Value, String> {
    let (program, args) = cmd.split_first().ok_or_else(|| "lệnh trống".to_string())?;
    let job = create_kill_job().ok_or_else(|| "không tạo được nhóm tiến trình".to_string())?;
    let mut command = Command::new(resolve_program(dir, program));
    command
        .args(args)
        .current_dir(dir)
        .creation_flags((CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS | CREATE_SUSPENDED).0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for (k, v) in env {
        command.env(k, v);
    }
    let mut child = command.spawn().map_err(|_| "không chạy được lệnh".to_string())?;
    let start = Instant::now();
    if attach_and_resume(&job, &child).is_none() {
        let _ = child.kill();
        let _ = child.wait();
        return Err("không gắn được giới hạn cho lệnh".into());
    }
    let stdout = child.stdout.take().ok_or_else(|| "không đọc được đầu ra lệnh".to_string())?;
    let (tx, rx) = mpsc::sync_channel(1);
    let reader = thread::spawn(move || {
        let mut buf = Vec::new();
        let res = stdout.take(CMD_LIMIT + 1).read_to_end(&mut buf).map(|_| buf);
        let _ = tx.send(res);
    });

    let read_res = rx.recv_timeout(timeout.saturating_sub(start.elapsed()));
    let bytes = match read_res {
        Ok(Ok(buf)) if buf.len() as u64 <= CMD_LIMIT => buf,
        Ok(Ok(_)) => {
            drop(job);
            let _ = child.wait();
            let _ = reader.join();
            return Err("kết quả lệnh vượt quá 1 MB".into());
        }
        Ok(Err(_)) => {
            drop(job);
            let _ = child.wait();
            let _ = reader.join();
            return Err("không đọc được đầu ra lệnh".into());
        }
        Err(_) => {
            drop(job);
            let _ = child.wait();
            let _ = reader.join();
            return Err("lệnh chạy quá giờ".into());
        }
    };

    // Đợi tiến trình chính thoát trong phần thời gian còn lại.
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if start.elapsed() < timeout => thread::sleep(Duration::from_millis(15)),
            _ => break None,
        }
    };
    drop(job);
    let _ = child.wait();
    let _ = reader.join();
    let Some(status) = status else {
        return Err("lệnh chạy quá giờ".into());
    };
    if !status.success() {
        return Err("lệnh trả mã lỗi".into());
    }
    serde_json::from_slice::<Value>(&bytes).map_err(|_| "kết quả lệnh không phải JSON".to_string())
}

// ---- Theo dõi thư mục plugin đổi ----

fn signal() -> io::Result<OwnedHandle> {
    // SAFETY: Sự kiện không tên, chuyển quyền đóng duy nhất cho OwnedHandle.
    unsafe { Ok(OwnedHandle::from_raw_handle(CreateEventW(None, true, false, None)?.0)) }
}

fn start_watcher(folder: &Path, shared: Arc<(Mutex<Shared>, Condvar)>) -> Option<DirWatcher> {
    let stop = Arc::new(signal().ok()?);
    let dir = folder.to_path_buf();
    let end = stop.clone();
    let thread = thread::Builder::new()
        .name("plugin-dir".into())
        .spawn(move || {
            let _ = watch_dir(&dir, &end, &shared);
        })
        .ok()?;
    Some(DirWatcher { stop, thread: Some(thread) })
}

fn watch_dir(dir: &Path, stop: &OwnedHandle, shared: &Arc<(Mutex<Shared>, Condvar)>) -> io::Result<()> {
    let file = OpenOptions::new()
        .access_mode(FILE_LIST_DIRECTORY.0)
        .custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED).0)
        .open(dir)?;
    let handle = HANDLE(file.as_raw_handle());
    let ready = signal()?;
    let events = [HANDLE(stop.as_raw_handle()), HANDLE(ready.as_raw_handle())];
    let mut buf = [0u32; 1024];
    let mut timeout = INFINITE;
    loop {
        let mut op = OVERLAPPED { hEvent: events[1], ..Default::default() };
        // SAFETY: Bộ đệm căn DWORD và `op` sống tới khi nhận xong kết quả I/O (kể cả lúc huỷ).
        unsafe {
            ReadDirectoryChangesW(
                handle,
                buf.as_mut_ptr().cast(),
                size_of_val(&buf) as u32,
                true,
                FILE_NOTIFY_CHANGE_FILE_NAME
                    | FILE_NOTIFY_CHANGE_DIR_NAME
                    | FILE_NOTIFY_CHANGE_LAST_WRITE
                    | FILE_NOTIFY_CHANGE_SIZE,
                None,
                Some(&mut op),
                None,
            )?;
        }
        let mut count = 0u32;
        // SAFETY: Các handle còn mở; luôn đợi GetOverlappedResult hoàn tất trước khi dùng lại bộ đệm.
        let r = unsafe {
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
                    return Ok(());
                }
            }
            r
        };
        if r == WAIT_TIMEOUT && count == 0 {
            let mut st = shared.0.lock().unwrap();
            st.reload = true;
            shared.1.notify_one();
            timeout = INFINITE;
        } else {
            timeout = 300;
        }
    }
}

fn unix_now() -> Unix {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as Unix
}

fn system_time_secs(st: &SYSTEMTIME) -> i64 {
    time::day_number(i32::from(st.wYear), st.wMonth as u8, st.wDay as u8) * 86_400
        + i64::from(st.wHour) * 3_600
        + i64::from(st.wMinute) * 60
        + i64::from(st.wSecond)
}

fn local_now() -> Now {
    let unix = unix_now();
    // SAFETY: Đọc giờ hệ thống UTC và đổi sang giờ địa phương vào hai struct cục bộ.
    let tz = unsafe {
        let ft = GetSystemTimeAsFileTime();
        let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        if FileTimeToSystemTime(&ft, &mut utc).is_ok()
            && SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).is_ok()
        {
            system_time_secs(&local) - system_time_secs(&utc)
        } else {
            0
        }
    };
    Now { unix, tz }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pilune_core::widget::{Bit, Block};
    use std::io::Write;
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            static SEQ: AtomicUsize = AtomicUsize::new(0);
            let dir = std::env::temp_dir().join(format!(
                "pilune-plug-{}-{}-{}",
                std::process::id(),
                SEQ.fetch_add(1, Ordering::Relaxed),
                SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
            ));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn no_secrets(_owner: &str, _key: &str) -> Option<String> {
        None
    }

    #[test]
    fn bundled_plugins_parse_cleanly() {
        assert!(BUNDLED.len() >= 3);
        for required in ["npm", "crates-io", "coin"] {
            assert!(BUNDLED.iter().any(|(id, _)| *id == required), "thiếu plugin mẫu {required}");
        }
        for &(id, src) in BUNDLED {
            assert!(widget::find(id).is_none(), "plugin kèm sẵn không được trùng tiện ích: {id}");
            let spec = Spec::parse(id, src).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert!(!spec.name.is_empty());
            assert!(!spec.hosts(&BTreeMap::new()).is_empty());
            assert!(matches!(spec.icon_ref(), IconRef::Builtin(_)));
        }
    }

    #[test]
    fn real_command_runs_with_env_and_kills_process_tree_on_timeout() {
        let dir = Temp::new();
        // Lệnh thật đọc biến môi trường PILUNE_GOI và in JSON.
        let script = dir.0.join("emit.cmd");
        fs::write(&script, "@echo {\"goi\":\"%PILUNE_GOI%\",\"so\":7}\r\n").unwrap();
        let ok_cmd = vec!["emit.cmd".to_string()];
        let val = run_command_with_timeout(
            &dir.0,
            &ok_cmd,
            &[("PILUNE_GOI".into(), "pilune".into())],
            Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(val["goi"], "pilune");
        assert_eq!(val["so"], 7);

        // Quá giờ: cả tiến trình cha (`cmd.exe`) lẫn tiến trình con (`ping.exe` giữ file `alive`) đều bị dừng.
        let hang_script = dir.0.join("hang.cmd");
        fs::write(&hang_script, "@ping -n 30 127.0.0.1 > alive\r\n").unwrap();
        let hang_cmd = vec!["hang.cmd".to_string()];
        let start = Instant::now();
        let err = run_command_with_timeout(&dir.0, &hang_cmd, &[], Duration::from_millis(800))
            .expect_err("lệnh treo phải bị dừng quá giờ");
        assert_eq!(err, "lệnh chạy quá giờ");
        assert!(start.elapsed() < Duration::from_secs(4));
        assert!(dir.0.join("alive").exists(), "tiến trình con phải đã mở file alive");
        thread::sleep(Duration::from_millis(200));
        // Nếu tiến trình con vẫn sống, Windows sẽ chặn xoá file `alive`.
        fs::remove_file(dir.0.join("alive")).expect("tiến trình con phải đã bị dừng");

        // Quá 1 MB stdout bị chặn.
        let fake = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake.cmd");
        let flood_cmd = vec![fake.to_string_lossy().into_owned(), "flood".into()];
        let err = run_command_with_timeout(&dir.0, &flood_cmd, &[], Duration::from_secs(10))
            .expect_err("đầu ra quá 1 MB phải bị chặn");
        assert_eq!(err, "kết quả lệnh vượt quá 1 MB");
    }

    #[test]
    fn folder_collision_skipped_and_logged_and_prepare_folder_creates_sample() {
        let dir = Temp::new();
        let target = dir.0.join("plugin");
        prepare_folder(&target).unwrap();
        assert!(target.join("vi-du/plugin.toml").is_file());
        let sample_src = fs::read_to_string(target.join("vi-du/plugin.toml")).unwrap();
        assert!(Spec::parse("vi-du", &sample_src).is_ok());

        // Thư mục trùng tên tiện ích có sẵn `mang` phải bị bỏ qua và ghi log.
        fs::create_dir_all(target.join("mang")).unwrap();
        fs::write(
            target.join("mang/plugin.toml"),
            "ten = \"Trùng\"\n[[hoi]]\nten = \"a\"\nurl = \"https://example.com\"\n",
        )
        .unwrap();

        let logs = Arc::new(Mutex::new(Vec::<String>::new()));
        let logs_c = logs.clone();
        let entries = load_all(
            &target,
            &Config::default(),
            no_secrets,
            false,
            vec![],
            &move |src, msg| logs_c.lock().unwrap().push(format!("{src}: {msg}")),
        );
        assert!(entries.iter().any(|e| e.id == "vi-du"));
        assert!(!entries.iter().any(|e| e.id == "mang"));
        assert!(logs.lock().unwrap().iter().any(|l| l.contains("mang") && l.contains("trùng")));
    }

    #[test]
    fn runs_only_when_wanted_keeps_old_face_on_error_and_decodes_png_icon() {
        let dir = Temp::new();
        let plug_dir = dir.0.join("local-demo");
        fs::create_dir_all(&plug_dir).unwrap();

        // PNG 1x1 đỏ hợp lệ.
        const PNG_1X1: &[u8] = &[
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0, 0x1F, 0x00, 0x05, 0x00, 0x01, 0xFF, 0x89, 0x99,
            0x3D, 0x1D, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ];
        fs::write(plug_dir.join("icon.png"), PNG_1X1).unwrap();

        let listener = TcpListener::bind("localhost:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_c = hits.clone();
        thread::spawn(move || {
            for i in 0..2 {
                let Ok((mut s, _)) = listener.accept() else { break };
                let mut buf = [0u8; 1024];
                let _ = s.read(&mut buf);
                hits_c.fetch_add(1, Ordering::SeqCst);
                if i == 0 {
                    let body = r#"{"n":1234}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = s.write_all(resp.as_bytes());
                } else {
                    let _ = s.write_all(b"HTTP/1.1 500 Err\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                }
            }
        });

        fs::write(
            plug_dir.join("plugin.toml"),
            format!(
                r#"
ten = "Local Demo"
icon = "icon.png"
nhip = 3600

[[o]]
khoa = "v"
ten = "Bản"
mac_dinh = "1"

[[hoi]]
ten = "d"
url = "http://localhost:{port}/data?v={{o.v}}"

[thanh]
manh = [{{ so = "{{d.n|so}}" }}]

[[the]]
loai = "so_lon"
gia_tri = "{{d.n|so}}"
"#
            ),
        )
        .unwrap();

        let (tx, rx) = mpsc::channel();
        let emit: Emit = Arc::new(move |ev| {
            if let Event::Plugins(list) = ev {
                let _ = tx.send(list);
            }
        });
        let logs = Arc::new(Mutex::new(Vec::<String>::new()));
        let logs_c = logs.clone();
        let mut plugins = Plugins::start_with(
            dir.0.clone(),
            &Config::default(),
            emit,
            Box::new(move |s, m| logs_c.lock().unwrap().push(format!("{s}: {m}"))),
            no_secrets,
            false,
        );

        // Chưa nằm trong want -> trạng thái Off và không gọi mạng.
        let initial = rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(initial.len(), 1);
        assert_eq!(initial[0].state, PluginState::Off);
        assert!(matches!(initial[0].icon, Some(Glyph::Pic(_))));
        thread::sleep(Duration::from_millis(150));
        assert_eq!(hits.load(Ordering::SeqCst), 0);

        // Đưa vào want -> chạy ngay và trả về mặt có dữ liệu.
        let id = intern("local-demo");
        plugins.want(&[id], None);
        let ok_plug = loop {
            let list = rx.recv_timeout(Duration::from_secs(10)).unwrap();
            if matches!(list[0].state, PluginState::Ok(_)) {
                break list.into_iter().next().unwrap();
            }
        };
        assert_eq!(ok_plug.face.chip, vec![Bit::Number("1.234".into())]);
        assert!(matches!(ok_plug.face.card.first(), Some(Block::Hero(h)) if h.value == "1.234"));

        // Đổi cấu hình để gọi lại lần 2 (nhận HTTP 500) -> giữ mặt cũ, báo lỗi ngắn, không lộ URL.
        let mut cfg2 = Config::default();
        cfg2.plugin.insert("local-demo".into(), BTreeMap::from([("v".into(), "2".into())]));
        plugins.config(&cfg2);
        let failed_plug = loop {
            let list = rx.recv_timeout(Duration::from_secs(10)).unwrap();
            if matches!(list[0].state, PluginState::Failed(_)) {
                break list.into_iter().next().unwrap();
            }
        };
        assert_eq!(failed_plug.face.chip, vec![Bit::Number("1.234".into())], "lỗi phải giữ mặt cũ");
        let PluginState::Failed(why) = &failed_plug.state else { unreachable!() };
        assert!(why.contains("500") && !why.contains("http://"), "lỗi không gọn: {why}");
        assert!(logs.lock().unwrap().iter().any(|l| l.contains("local-demo") && l.contains("500") && !l.contains("http://")));

        // Gỡ khỏi want -> dừng và về trạng thái Off.
        plugins.want(&[], None);
        let off = loop {
            let list = rx.recv_timeout(Duration::from_secs(3)).unwrap();
            if list[0].state == PluginState::Off {
                break list.into_iter().next().unwrap();
            }
        };
        assert_eq!(off.state, PluginState::Off);
    }

    #[test]
    fn http_pagination_fetches_multiple_pages_and_merges() {
        let listener = TcpListener::bind("localhost:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            for i in 0..3 {
                let Ok((mut s, _)) = listener.accept() else { break };
                let mut buf = [0u8; 2048];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let body = match i {
                    0 => r#"{"has_more":true,"data":[{"id":"a","v":10},{"id":"b","v":20}]}"#,
                    1 => {
                        assert!(req.contains("starting_after=b&page=2"), "{req}");
                        r#"{"has_more":true,"data":[{"id":"c","v":30}]}"#
                    }
                    _ => {
                        assert!(req.contains("starting_after=c&page=3"), "{req}");
                        r#"{"has_more":false,"data":[{"id":"d","v":40}]}"#
                    }
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = s.write_all(resp.as_bytes());
            }
        });

        let toml = format!(
            r#"
ten = "Trang"
[[hoi]]
ten = "list"
url = "http://localhost:{port}/items?limit=2"
mang = "data"
con = "{{trang.has_more}}"
them = "&starting_after={{trang.data[-1].id}}&page={{trang_so}}"
[thanh]
manh = [{{ so = "{{list.data.v|cong}}" }}, {{ mo = "{{list.data|dem}}" }}]
"#
        );
        let spec = Spec::parse("trang", &toml).unwrap();
        let face = execute_plugin(&spec, None, &BTreeMap::new(), &BTreeMap::new()).unwrap();
        assert_eq!(face.chip, vec![Bit::Number("100".into()), Bit::Text("4".into(), pilune_core::widget::Tone::Muted)]);
    }

    #[test]
    fn request_neu_skips_and_cho_loi_continues() {
        let listener = TcpListener::bind("localhost:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            for i in 0..2 {
                let Ok((mut s, _)) = listener.accept() else { break };
                let mut buf = [0u8; 1024];
                let _ = s.read(&mut buf);
                if i == 0 {
                    let _ = s.write_all(b"HTTP/1.1 503 Err\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                } else {
                    let body = r#"{"ok":"sống"}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = s.write_all(resp.as_bytes());
                }
            }
        });
        let toml = format!(
            r#"
ten = "Chịu lỗi"
[[o]]
khoa = "phu"
ten = "Phụ"
khong_bat_buoc = true
[[hoi]]
ten = "bo_qua"
url = "http://localhost:{port}/skip"
neu = "{{o.phu}}"
[[hoi]]
ten = "hong"
url = "http://localhost:{port}/fail"
cho_loi = true
[[hoi]]
ten = "chinh"
url = "http://localhost:{port}/ok"
[thanh]
manh = [{{ chu = "{{chinh.ok}}" }}]
"#
        );
        let spec = Spec::parse("chiu-loi", &toml).unwrap();
        let face = execute_plugin(&spec, None, &BTreeMap::new(), &BTreeMap::new()).unwrap();
        assert_eq!(face.chip, vec![Bit::Text("sống".into(), pilune_core::widget::Tone::Plain)]);
    }

    /// Hỏi các dịch vụ thật không cần khoá. Chạy bằng tay: `cargo test -p pilune-platform live_plugins -- --ignored --nocapture`.
    #[test]
    #[ignore = "gọi ra mạng"]
    fn live_plugins_without_keys_answer() {
        for (id, field) in [("npm", None), ("crates-io", None), ("coin", None), ("pypi", None), ("trang-thai", None), ("leetcode", Some(("ten", "lee215")))] {
            let spec = Spec::parse(id, BUNDLED.iter().find(|b| b.0 == id).unwrap().1).unwrap();
            let cfg: BTreeMap<String, String> = field.map(|(k, v): (&str, &str)| (k.into(), v.into())).into_iter().collect();
            let face = execute_plugin(&spec, None, &cfg, &BTreeMap::new()).unwrap_or_else(|e| panic!("{id}: {e}"));
            println!("{id}: {:?}\n    {:?}", face.chip, face.card.first());
            assert!(face.chip.len() > 1 && face.card.len() > 1, "{id}: {face:?}");
        }
    }

    /// Khoá giả phải bị từ chối vì là khoá sai: địa chỉ, cách gọi và tiêu đề xác thực đều đúng thì mới tới được bước đó.
    #[test]
    #[ignore = "gọi ra mạng"]
    fn live_plugins_reach_the_key_check() {
        let extra = [("cua_hang", "pilune-khong-co-that.myshopify.com"), ("du_an", "abcdefghijklmnopqrst"), ("to_chuc", "pilune"), ("trang", "example.com"), ("kenh", "@youtube")];
        let cfg: BTreeMap<String, String> = extra.iter().map(|&(k, v)| (k.into(), v.into())).collect();
        let secrets = BTreeMap::from([("khoa".to_string(), "pilune_test_000000000000000000000000".to_string())]);
        for (id, src) in BUNDLED {
            let spec = Spec::parse(id, src).unwrap();
            if spec.fields.iter().any(|f| f.secret) {
                println!("{id}: {:?}", execute_plugin(&spec, None, &cfg, &secrets).map(|f| f.chip));
            }
        }
    }
}
