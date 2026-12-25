//! Dọn phần thuộc người dùng trước khi xin quyền cho các vùng hệ thống.
use pilune_core::{
    data::{Cleaned, Zone},
    msg::{Emit, Event},
};
use std::{
    collections::HashSet,
    io,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        Media::Audio::*,
        Security::{Authorization::*, *},
        Storage::FileSystem::*,
        System::{
            Com::*, Diagnostics::ToolHelp::*, ProcessStatus::EmptyWorkingSet, TaskScheduler::*,
            Threading::*, Variant::VARIANT,
        },
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{BOOL, BSTR, Error, Interface, PCWSTR, PWSTR, Result, w},
};

pub(crate) fn processes() -> Result<Vec<(u32, String)>> {
    // SAFETY: Snapshot chỉ đọc, dwSize khớp cấu trúc và handle được đóng cả khi lỗi.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?;
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut list = vec![];
        let mut result = Process32FirstW(snapshot, &mut entry);
        while result.is_ok() {
            let name = entry
                .szExeFile
                .split(|x| *x == 0)
                .next()
                .unwrap_or_default();
            list.push((entry.th32ProcessID, String::from_utf16_lossy(name)));
            result = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot)?;
        if let Err(e) = result
            && e.code() != ERROR_NO_MORE_FILES.to_hresult()
        {
            return Err(e);
        }
        Ok(list)
    }
}
fn allow_auto<'a>(names: impl IntoIterator<Item = &'a str>) -> bool {
    !names
        .into_iter()
        .any(|name| name.eq_ignore_ascii_case("memreduct.exe"))
}
/// Phần nối gọi trước khi chuyển Sample vượt ngưỡng vào core; không chặn nút dọn tay.
pub fn auto_clean_allowed() -> bool {
    processes().is_ok_and(|p| allow_auto(p.iter().map(|(_, s)| s.as_str())))
}
fn skip_process(pid: u32, name: &str, protected: &HashSet<u32>, skip: &[String]) -> bool {
    protected.contains(&pid)
        || pid == std::process::id()
        || name.eq_ignore_ascii_case("pilune.exe")
        || name.eq_ignore_ascii_case("pilune-clean.exe")
        || skip.iter().any(|s| s.to_lowercase() == name.to_lowercase())
}
fn com<T>(f: impl FnOnce() -> Result<T>) -> Result<T> {
    // SAFETY: Cân bằng số lần khởi tạo thành công trên cùng luồng; không giải phóng COM của bên gọi.
    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        if hr != RPC_E_CHANGED_MODE {
            hr.ok()?
        }
        let result = f();
        if hr.is_ok() {
            CoUninitialize()
        }
        result
    }
}
fn playing() -> Result<HashSet<u32>> {
    // SAFETY: Các interface chỉ sống trong apartment này; chỉ số lấy theo Count.
    unsafe {
        let devices: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?;
        let endpoints = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut active = HashSet::new();
        for i in 0..endpoints.GetCount()? {
            let manager: IAudioSessionManager2 = endpoints.Item(i)?.Activate(CLSCTX_ALL, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            for j in 0..sessions.GetCount()? {
                let session = sessions.GetSession(j)?;
                if session.GetState()? == AudioSessionStateActive {
                    active.insert(session.cast::<IAudioSessionControl2>()?.GetProcessId()?);
                }
            }
        }
        Ok(active)
    }
}
fn window_pid(window: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: HWND có thể đã đóng, khi đó giữ PID 0.
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut pid));
    }
    pid
}
unsafe extern "system" fn fullscreen(hwnd: HWND, param: LPARAM) -> BOOL {
    // SAFETY: EnumWindows chạy đồng bộ và param trỏ đến tập PID độc quyền của trim.
    unsafe {
        let mut rect = RECT::default();
        let mut m = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if IsWindowVisible(hwnd).as_bool()
            && !IsIconic(hwnd).as_bool()
            && GetWindowRect(hwnd, &mut rect).is_ok()
            && GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL), &mut m).as_bool()
            && rect.left <= m.rcMonitor.left
            && rect.top <= m.rcMonitor.top
            && rect.right >= m.rcMonitor.right
            && rect.bottom >= m.rcMonitor.bottom
        {
            (*(param.0 as *mut HashSet<u32>)).insert(window_pid(hwnd));
        }
        BOOL(1)
    }
}
fn owner(process: HANDLE) -> Result<Vec<usize>> {
    // SAFETY: Vùng nhớ căn hàng con trỏ chứa TOKEN_USER cùng SID; giữ nguyên địa chỉ khi trả Vec.
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(process, TOKEN_QUERY, &mut token)?;
        let mut bytes = 0;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut bytes);
        let mut buf = vec![0usize; (bytes as usize).div_ceil(size_of::<usize>())];
        let result = GetTokenInformation(
            token,
            TokenUser,
            Some(buf.as_mut_ptr().cast()),
            bytes,
            &mut bytes,
        );
        CloseHandle(token)?;
        result?;
        if (bytes as usize) < size_of::<TOKEN_USER>() {
            return Err(E_FAIL.into());
        }
        Ok(buf)
    }
}

#[derive(Default)]
struct Outcome {
    done: bool,
    failed: bool,
}

impl Outcome {
    fn record(&mut self, ok: bool) {
        self.done |= ok;
        self.failed |= !ok;
    }
}

/// Trả về `true` khi có ít nhất một app nhả bộ nhớ. App nào không cho thì bỏ qua, lần dọn nào cũng có vài app như thế.
fn trim(skip: &[String]) -> Result<bool> {
    let mut any = false;
    let mut protected = playing()?;
    let list = processes()?;
    // SAFETY: Các SID nằm trong bộ đệm token còn sống; xác định lại tên trên cùng handle trước khi dọn.
    unsafe {
        let me = owner(GetCurrentProcess())?;
        EnumWindows(Some(fullscreen), LPARAM((&raw mut protected) as isize))?;
        protected.insert(window_pid(GetForegroundWindow()));
        let mut excluded = skip.to_vec();
        excluded.extend(
            list.iter()
                .filter(|(pid, _)| protected.contains(pid))
                .map(|(_, name)| name.clone()),
        );
        let mut path = vec![0; 32768];
        for (pid, name) in list {
            if skip_process(pid, &name, &protected, &excluded) {
                continue;
            }
            let Ok(p) = OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA,
                false,
                pid,
            ) else {
                continue;
            };
            let mut size = path.len() as u32;
            if let Ok(user) = owner(p)
                && EqualSid(
                    (*(me.as_ptr().cast::<TOKEN_USER>())).User.Sid,
                    (*(user.as_ptr().cast::<TOKEN_USER>())).User.Sid,
                )
                .is_ok()
                && QueryFullProcessImageNameW(
                    p,
                    PROCESS_NAME_WIN32,
                    PWSTR(path.as_mut_ptr()),
                    &mut size,
                )
                .is_ok()
                && String::from_utf16_lossy(&path[..size as usize])
                    .rsplit('\\')
                    .next()
                    == Some(&name)
                && window_pid(GetForegroundWindow()) != pid
            {
                any |= EmptyWorkingSet(p).is_ok();
            }
            CloseHandle(p)?;
        }
        Ok(any)
    }
}

pub(crate) fn helper() -> io::Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name("pilune-clean.exe"))
}
fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}
pub(crate) fn launch(path: &Path, args: &str) -> Result<HANDLE> {
    let exe = wide(path);
    let params = wide(Path::new(args));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(exe.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: Chuỗi tồn tại suốt ShellExecuteExW; chỉ chờ tiến trình vừa tạo.
    unsafe {
        ShellExecuteExW(&mut info)?;
        Ok(info.hProcess)
    }
}
fn elevate(path: &Path, args: &str) -> Result<()> {
    let process = launch(path, args)?;
    // SAFETY: Tiến trình vừa tạo, đóng handle sau khi chờ.
    unsafe {
        let mut code = 1;
        let wait = WaitForSingleObject(process, INFINITE);
        let result = GetExitCodeProcess(process, &mut code);
        CloseHandle(process)?;
        result?;
        if wait != WAIT_OBJECT_0 || code != 0 {
            return Err(E_FAIL.into());
        }
        Ok(())
    }
}

const TASK: &str = "Pilune Clean";
fn scheduler() -> Result<(ITaskService, ITaskFolder)> {
    // SAFETY: COM đã khởi tạo; các VARIANT rỗng chọn máy và tài khoản hiện tại.
    unsafe {
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let v = VARIANT::default();
        service.Connect(&v, &v, &v, &v)?;
        let folder = service.GetFolder(&BSTR::from("\\"))?;
        Ok((service, folder))
    }
}
fn scheduled(args: &str) -> Result<()> {
    // SAFETY: Task chỉ nhận danh sách số do clean tạo; tất cả interface cùng apartment.
    unsafe {
        let (_, folder) = scheduler()?;
        let task = folder.GetTask(&BSTR::from(TASK))?;
        let running = task.Run(&VARIANT::from(args))?;
        static CLOCK: std::sync::OnceLock<crate::worker::Worker> = std::sync::OnceLock::new();
        let worker = CLOCK.get_or_init(crate::worker::Worker::start);
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let _poll = worker.every(1, move || {
            let _ = tx.try_send(());
        });
        while rx.recv().is_ok() {
            if running.Refresh().is_err()
                || !matches!(running.State()?, TASK_STATE_RUNNING | TASK_STATE_QUEUED)
            {
                break;
            }
        }
        if task.LastTaskResult()? != 0 {
            return Err(E_FAIL.into());
        }
        Ok(())
    }
}

fn run_helper(args: &str, admin_task: bool) -> Result<()> {
    if admin_task {
        com(|| scheduled(args))
    } else {
        let path = helper().map_err(|_| Error::from(E_FAIL))?;
        com(|| elevate(&path, args))
    }
}

/// Nhờ `pilune-clean` gửi `WM_CLOSE` tới cửa sổ chạy bằng quyền quản trị.
pub fn close_window(hwnd: isize, pid: u32, admin_task: bool) -> Result<()> {
    if hwnd == 0 || pid <= 4 || pid == std::process::id() {
        return Err(E_INVALIDARG.into());
    }
    let args = format!("--dong {} {}", hwnd as usize, pid);
    run_helper(&args, admin_task)
}

/// Nhờ `pilune-clean` buộc tắt tiến trình chạy bằng quyền quản trị sau khi khớp PID và giờ khởi động. Luôn hỏi quyền.
pub fn force_kill(pid: u32, start: u64) -> Result<()> {
    if pid <= 4 || pid == std::process::id() || start == 0 {
        return Err(E_INVALIDARG.into());
    }
    run_helper(&format!("--tat {pid} {start}"), false)
}

pub fn clean(zones: &[Zone], skip: &[String], admin_task: bool, emit: Emit) {
    static GENERATION: AtomicU64 = AtomicU64::new(0);
    let id = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let used = || crate::machine::ram().map(|r| r.used as i64);
    let before = used();
    let mut outcome = Outcome::default();
    if zones.contains(&Zone::AppMemory) {
        outcome.record(com(|| trim(skip)).unwrap_or(false));
    }
    let args = Zone::ALL
        .into_iter()
        .filter(|z| z.needs_admin() && zones.contains(z))
        .map(|z| (z as u8).to_string())
        .collect::<Vec<_>>()
        .join(",");
    if !args.is_empty() {
        outcome.record(run_helper(&args, admin_task).is_ok());
    }
    if !outcome.done {
        emit(Event::CleanFailed);
        return;
    }
    let delta = move || before.zip(used()).map(|(a, b)| a - b).unwrap_or_default();
    let mut report = Cleaned {
        at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64,
        freed: delta(),
        freed_after: None,
    };
    emit(if outcome.failed { Event::CleanPartial(report) } else { Event::Cleaned(report) });
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(60));
        if GENERATION.load(Ordering::SeqCst) == id {
            report.freed_after = Some(delta());
            emit(Event::Cleaned(report));
        }
    });
}

fn trusted(sid: PSID) -> Result<bool> {
    if sid.0.is_null() {
        return Ok(false);
    }
    // SAFETY: SID do Windows trả về trong security descriptor còn sống.
    unsafe {
        if IsWellKnownSid(sid, WinBuiltinAdministratorsSid).as_bool()
            || IsWellKnownSid(sid, WinLocalSystemSid).as_bool()
        {
            return Ok(true);
        }
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(sid, &mut text)?;
        let result = text.to_string();
        let _ = LocalFree(Some(HLOCAL(text.0.cast())));
        // SID dịch vụ Windows Modules Installer (TrustedInstaller).
        Ok(result? == "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464")
    }
}

fn protected_path(path: &Path) -> Result<()> {
    let name = wide(path);
    let mut owner = PSID::default();
    let mut acl = std::ptr::null_mut();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: Owner và DACL nằm trong descriptor, chỉ giải phóng sau khi duyệt xong.
    unsafe {
        GetNamedSecurityInfoW(
            PCWSTR(name.as_ptr()),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            Some(&mut owner),
            None,
            Some(&mut acl),
            None,
            &mut descriptor,
        )
        .ok()?;
        let result = (|| {
            if acl.is_null() || !trusted(owner)? {
                return Err(E_ACCESSDENIED.into());
            }
            let writes = FILE_WRITE_DATA.0
                | FILE_APPEND_DATA.0
                | FILE_WRITE_EA.0
                | FILE_WRITE_ATTRIBUTES.0
                | FILE_DELETE_CHILD.0
                | DELETE.0
                | WRITE_DAC.0
                | WRITE_OWNER.0
                | GENERIC_ALL.0
                | GENERIC_WRITE.0;
            for index in 0..(*acl).AceCount {
                let mut ptr = std::ptr::null_mut();
                GetAce(acl, u32::from(index), &mut ptr)?;
                let header = &*ptr.cast::<ACE_HEADER>();
                if header.AceFlags & INHERIT_ONLY_ACE.0 as u8 != 0 || header.AceType == 1 {
                    continue;
                }
                // Chỉ chấp nhận ACE cho phép thông thường; loại khác chưa chứng minh được an toàn.
                if header.AceType != 0
                    || usize::from(header.AceSize) < size_of::<ACCESS_ALLOWED_ACE>()
                {
                    return Err(E_ACCESSDENIED.into());
                }
                let ace = ptr.cast::<ACCESS_ALLOWED_ACE>();
                if (*ace).Mask & writes != 0 && !trusted(PSID((&raw mut (*ace).SidStart).cast()))? {
                    return Err(E_ACCESSDENIED.into());
                }
            }
            Ok(())
        })();
        let _ = LocalFree(Some(HLOCAL(descriptor.0)));
        result
    }
}

fn checked_helper() -> io::Result<PathBuf> {
    use std::os::windows::fs::MetadataExt;
    let exe = helper()?;
    // SAFETY: Lấy thư mục hệ thống của Windows, không tin biến môi trường của bên gọi.
    let root = unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_ProgramFiles, KF_FLAG_DEFAULT, None)?;
        let value = path.to_string();
        CoTaskMemFree(Some(path.0.cast()));
        PathBuf::from(value.map_err(io::Error::other)?)
    };
    let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
    if !exe.starts_with(&root)
        || !exe.is_file()
        || exe.to_str().is_none_or(|s| s.contains(['%', '$']))
    {
        return Err(denied());
    }
    let mut current = root.clone();
    protected_path(&current)?;
    for part in exe.strip_prefix(&root).map_err(|_| denied())?.components() {
        if !matches!(part, std::path::Component::Normal(_)) {
            return Err(denied());
        }
        current.push(part);
        if std::fs::symlink_metadata(&current)?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0
            != 0
        {
            return Err(denied());
        }
        protected_path(&current)?;
    }
    if !exe.canonicalize()?.starts_with(root.canonicalize()?) {
        return Err(denied());
    }
    Ok(exe)
}

pub fn enable_admin_task() -> io::Result<()> {
    let exe = checked_helper()?;
    com(|| {
        // SAFETY: Chỉ đăng ký tác vụ mới cho người đăng nhập hiện tại, không trigger, không chạy thử.
        unsafe {
            let (service, folder) = scheduler()?;
            let task = service.NewTask(0)?;
            let principal = task.Principal()?;
            principal.SetRunLevel(TASK_RUNLEVEL_HIGHEST)?;
            principal.SetLogonType(TASK_LOGON_INTERACTIVE_TOKEN)?;
            let settings = task.Settings()?;
            settings.SetDisallowStartIfOnBatteries(VARIANT_FALSE)?;
            settings.SetStopIfGoingOnBatteries(VARIANT_FALSE)?;
            let action: IExecAction = task.Actions()?.Create(TASK_ACTION_EXEC)?.cast()?;
            action.SetPath(&BSTR::from(exe.to_str().ok_or(E_INVALIDARG)?))?;
            // `--tac-vu` để pilune-clean từ chối buộc tắt: tác vụ này không hỏi quyền, chương trình nào cũng gọi được.
            action.SetArguments(&BSTR::from("--tac-vu $(Arg0)"))?;
            let v = VARIANT::default();
            folder.RegisterTaskDefinition(
                &BSTR::from(TASK),
                &task,
                TASK_CREATE.0,
                &v,
                &v,
                TASK_LOGON_INTERACTIVE_TOKEN,
                &v,
            )?;
            Ok(())
        }
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exclusions() {
        let protected = HashSet::from([1, 2, 3]);
        for pid in 1..=3 {
            assert!(skip_process(pid, "app.exe", &protected, &[]));
        }
        assert!(skip_process(4, "PILUNE.exe", &protected, &[]));
        assert!(skip_process(4, "A.exe", &protected, &["a.EXE".into()]));
        assert!(!skip_process(4, "b.exe", &protected, &[]));
        assert!(!allow_auto(["MemReduct.exe"]));
        assert!(allow_auto(["other.exe"]));
        assert!(close_window(0, 100, false).is_err());
        assert!(close_window(10, 4, false).is_err());
        assert!(close_window(10, std::process::id(), false).is_err());
        assert!(force_kill(4, 100).is_err());
        assert!(force_kill(std::process::id(), 100).is_err());
        assert!(force_kill(100, 0).is_err());
    }
}

#[cfg(test)]
mod regression {
    use super::*;
    #[test]
    fn clean_outcomes() {
        let mut outcome = Outcome::default();
        outcome.record(false);
        assert!(!outcome.done);
        outcome.record(true);
        assert!(outcome.done && outcome.failed);
        let mut ok = Outcome::default();
        ok.record(true);
        assert!(ok.done && !ok.failed);
    }
}
