//! Hỏi hạn mức AI bằng chính công cụ đã cài, hoặc qua T3 Code. Không đọc file đăng nhập nào.

use crate::worker::Worker;
use pilune_core::{
    data::{Quota, QuotaSource, QuotaState, Tool, Unix},
    msg::{Emit, Event, Why},
    quota,
};
use std::{
    env, fs,
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::Win32::{
    Foundation::HANDLE,
    System::{
        JobObjects::*,
        Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
        Threading::*,
    },
    UI::Shell::{
        QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
    },
};

const LIMIT: u64 = 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(30);

pub(crate) fn job() -> Option<OwnedHandle> {
    let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: Job vô danh, handle mới chuyển quyền sở hữu một lần, kích thước khớp cấu trúc.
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

pub(crate) fn attach(job: &OwnedHandle, child: &Child) -> Option<()> {
    // Tìm luồng chính bằng ảnh chụp mọi luồng của cả máy tốn gần 80 ms CPU mỗi lần khi máy nhiều tiến trình.
    windows::core::link!("ntdll.dll" "system" fn NtResumeProcess(process: HANDLE) -> i32);
    let process = HANDLE(child.as_raw_handle());
    // SAFETY: Tiến trình vừa tạo còn treo, handle của nó có đủ quyền và còn sống suốt hai lời gọi.
    unsafe {
        AssignProcessToJobObject(HANDLE(job.as_raw_handle()), process).ok()?;
        (NtResumeProcess(process) >= 0).then_some(())
    }
}

// app-server có thể dừng ngay khi thấy EOF, phải giữ stdin tới phản hồi thứ hai.
fn codex_rpc(mut stdin: impl Write, mut stdout: impl BufRead) -> Option<String> {
    let (init, read) = CODEX.split_once('\n')?;
    writeln!(stdin, "{init}").ok()?;
    let mut line = String::new();
    for id in [1, 2] {
        loop {
            line.clear();
            if stdout.read_line(&mut line).ok()? == 0 || !line.ends_with('\n') {
                return None;
            }
            let Ok(obj) = serde_json::from_str::<serde_json::Value>(&line) else {
                continue;
            };
            if obj["id"] == id && (obj.get("result").is_some() || obj.get("error").is_some()) {
                if id == 2 || obj.get("error").is_some() {
                    return Some(line);
                }
                stdin.write_all(read.as_bytes()).ok()?;
                break;
            }
        }
    }
    None
}

fn run(path: &Path, args: &[&str], input: &'static str, cwd: &Path) -> Option<String> {
    run_for(path, args, input, cwd, TIMEOUT, Instant::elapsed)
}

/// Đóng job thì Windows dừng cây tiến trình ngay sau đó chứ không trong lúc gọi. Tiến trình con của bài thử sống
/// ít nhất 30 giây, nên tệp nhả ra trong 2 giây nghĩa là nó đã bị dừng.
#[cfg(test)]
pub(crate) fn released(file: &Path) -> bool {
    let end = Instant::now() + Duration::from_secs(2);
    while fs::remove_file(file).is_err() {
        if Instant::now() > end {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
    true
}

// Chỉ tính hạn thử từ lúc cmd con đang giữ tệp. Thời gian Windows xếp lịch
// để chạy cha và con không thuộc thời gian chờ đầu ra cần kiểm tra.
#[cfg(test)]
pub(crate) fn child_clock<'a>(
    alive: &'a Path,
    ready: &'a mut Option<Instant>,
) -> impl FnMut(&Instant) -> Duration + 'a {
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::Foundation::ERROR_SHARING_VIOLATION;
    move |start| {
        if let Some(t) = *ready {
            return t.elapsed();
        }
        loop {
            let file = fs::OpenOptions::new().read(true).share_mode(0).open(alive);
            if file.is_err_and(|e| e.raw_os_error() == Some(ERROR_SHARING_VIOLATION.0 as i32)) {
                *ready = Some(Instant::now());
                return Duration::ZERO;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "tiến trình con phải giữ tệp alive");
            thread::sleep(Duration::from_millis(10));
        }
    }
}

fn run_for(
    path: &Path,
    args: &[&str],
    input: &'static str,
    cwd: &Path,
    timeout: Duration,
    elapsed: impl FnOnce(&Instant) -> Duration,
) -> Option<String> {
    let job = job()?;
    let mut child = Command::new(path)
        .args(args)
        .current_dir(cwd)
        .creation_flags((CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS | CREATE_SUSPENDED).0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let start = Instant::now();
    if attach(&job, &child).is_none() {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    }
    let mut stdin = child.stdin.take()?;
    let stdout = child.stdout.take()?;
    let (tx, rx) = mpsc::sync_channel(1);
    let reader = thread::Builder::new()
        .name("read-quota".into())
        .spawn(move || {
            let result = (|| {
                if input == CODEX {
                    return codex_rpc(stdin, BufReader::new(stdout.take(LIMIT)));
                }
                stdin.write_all(input.as_bytes()).ok()?;
                drop(stdin);
                let mut buf = Vec::new();
                let n = stdout.take(LIMIT + 1).read_to_end(&mut buf).ok()?;
                (n <= LIMIT as usize)
                    .then(|| String::from_utf8(buf).ok())
                    .flatten()
            })();
            let _ = tx.send(result);
        })
        .ok()?;
    let result = rx
        .recv_timeout(timeout.saturating_sub(elapsed(&start)))
        .ok()
        .flatten();
    drop(job);
    let _ = child.wait();
    let _ = reader.join();
    result
}

pub(crate) fn empty_dir() -> Option<PathBuf> {
    let path = env::temp_dir().join(format!(
        "pilune-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_nanos()
    ));
    fs::create_dir(&path).ok()?;
    Some(path)
}

pub(crate) fn find(name: &str) -> Option<PathBuf> {
    if name == "t3" {
        let path = env::home_dir()?.join(".t3/bin/t3.cmd");
        if path.is_file() {
            return Some(path);
        }
    }
    if let Some(path) = default_binary_path(name) {
        return Some(path);
    }
    for dir in env::split_paths(&env::var_os("PATH")?).filter(|d| d.is_absolute()) {
        for ext in ["exe", "cmd"] {
            let path = dir.join(format!("{name}.{ext}"));
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

fn default_binary_path(name: &str) -> Option<PathBuf> {
    let local = env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let roaming = env::var_os("APPDATA").map(PathBuf::from);
    let home = env::home_dir();
    let candidates: Vec<PathBuf> = match name {
        "agy" => [
            local.as_ref().map(|d| d.join("agy/bin/agy.exe")),
            home.as_ref().map(|d| d.join(".local/bin/agy.exe")),
        ]
        .into_iter()
        .flatten()
        .collect(),
        "claude" => [
            home.as_ref().map(|d| d.join(".local/bin/claude.exe")),
            roaming.as_ref().map(|d| d.join("npm/claude.cmd")),
        ]
        .into_iter()
        .flatten()
        .collect(),
        "codex" => [
            roaming.as_ref().map(|d| d.join("npm/codex.cmd")),
            home.as_ref().map(|d| d.join(".local/bin/codex.exe")),
        ]
        .into_iter()
        .flatten()
        .collect(),
        "opencode" => [
            home.as_ref().map(|d| d.join(".local/bin/opencode.exe")),
            roaming.as_ref().map(|d| d.join("npm/opencode.cmd")),
        ]
        .into_iter()
        .flatten()
        .collect(),
        _ => Vec::new(),
    };
    candidates.into_iter().find(|p| p.is_file())
}

fn scan_sessions(dir: &Path, latest: &mut Option<(SystemTime, PathBuf)>) {
    let Ok(files) = dir.read_dir() else { return };
    for file in files.flatten() {
        let Ok(kind) = file.file_type() else { continue };
        let path = file.path();
        if kind.is_dir()
            && file
                .file_name()
                .to_string_lossy()
                .bytes()
                .all(|b| b.is_ascii_digit())
        {
            scan_sessions(&path, latest);
        } else if kind.is_file()
            && path.extension().is_some_and(|s| s == "jsonl")
            && file.file_name().to_string_lossy().starts_with("rollout-")
            && let Ok(time) = file.metadata().and_then(|m| m.modified())
            && latest.as_ref().is_none_or(|(old, _)| time > *old)
        {
            *latest = Some((time, path));
        }
    }
}

fn session(now: Unix) -> Option<Vec<Quota>> {
    let home = env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| env::home_dir().map(|p| p.join(".codex")))?;
    let mut newest = None;
    scan_sessions(&home.join("sessions"), &mut newest);
    let (time, path) = newest?;
    if time.elapsed().ok()?.as_secs() >= 300 {
        return None;
    }
    let mut file = fs::File::open(path).ok()?;
    file.seek(SeekFrom::Start(
        file.metadata().ok()?.len().saturating_sub(LIMIT),
    ))
    .ok()?;
    let mut buf = Vec::new();
    file.take(LIMIT).read_to_end(&mut buf).ok()?;
    let rows = quota::codex_session(&String::from_utf8_lossy(&buf), now)?;
    (0..300)
        .contains(&now.saturating_sub(rows.first()?.read_at))
        .then_some(rows)
}

const CLAUDE: &str = r#"{"type":"control_request","request_id":"1","request":{"subtype":"initialize"}}
{"type":"control_request","request_id":"2","request":{"subtype":"get_usage"}}
"#;
const CODEX: &str = r#"{"id":1,"method":"initialize","params":{"clientInfo":{"name":"pilune","version":"1"}}}
{"method":"initialized","params":{}}
{"id":2,"method":"account/rateLimits/read","params":{}}
"#;

fn invoke(path: &Path, args: &[&str], input: &'static str) -> Option<String> {
    let dir = empty_dir()?;
    let result = run(path, args, input, &dir);
    let _ = fs::remove_dir(dir);
    result
}

fn native(tool: Tool, path: Option<&Path>, old: &[Quota], now: Unix) -> Vec<Quota> {
    let Some(path) = path else { return vec![] };
    let result = match tool {
        Tool::Claude => invoke(
            path,
            &[
                "-p",
                "--verbose",
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--strict-mcp-config",
                "--setting-sources",
                "",
                "--no-session-persistence",
            ],
            CLAUDE,
        )
        .map(|s| quota::claude(&s, now)),
        Tool::Codex => {
            if let Some(rows) = session(now) {
                return rows;
            }
            invoke(path, &["app-server"], CODEX).map(|s| quota::codex(&s, now))
        }
        Tool::Antigravity => {
            invoke(path, &["usage", "--json"], "").map(|s| {
                let mut res = quota::antigravity(&s, now);
                if let Ok(rows) = &mut res
                    && rows.iter().any(|q| q.account.trim().is_empty())
                    && let Some(status) = invoke(path, &["login", "--status"], "")
                    && let Some(account) = quota::extract_account_hint(&status)
                {
                    for q in rows.iter_mut() {
                        if q.account.trim().is_empty() {
                            q.account = account.clone();
                        }
                    }
                }
                res
            })
        }
        _ => return vec![],
    };
    result
        .unwrap_or(Err(QuotaState::Unreadable))
        .unwrap_or_else(|state| failed(tool, old, state, QuotaSource::Tool))
}

fn failed(tool: Tool, old: &[Quota], state: QuotaState, source: QuotaSource) -> Vec<Quota> {
    let mut rows: Vec<_> = old.iter().filter(|q| q.tool == tool).cloned().collect();
    if rows.is_empty() && state != QuotaState::Stale {
        rows.push(Quota {
            tool,
            account: String::new(),
            plan: None,
            windows: vec![],
            source,
            state,
            read_at: 0,
        });
    }
    for row in &mut rows {
        row.state = state;
    }
    rows
}

fn due(tool: Tool, why: Why, age: Unix) -> bool {
    if why == Why::Manual {
        return true;
    }
    if tool == Tool::Antigravity {
        (why == Why::CardOpened && age > 600) || (why == Why::Idle && age >= 900)
    } else {
        age >= 300
    }
}

const TOOLS: [Tool; 3] = [Tool::Claude, Tool::Codex, Tool::Antigravity];

pub struct Quotas {
    state: Arc<Mutex<State>>,
    in_flight: Arc<std::sync::atomic::AtomicBool>,
}

struct State {
    use_t3: bool,
    known: Vec<Quota>,
    active_hints: std::collections::BTreeMap<String, String>,
    emit: Emit,
    last: std::collections::HashMap<Tool, Instant>,
    t3_last: Option<Instant>,
}

impl Quotas {
    pub fn start(_worker: &Worker, use_t3: bool, known: Vec<Quota>, emit: Emit) -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                use_t3,
                known,
                active_hints: Default::default(),
                emit,
                last: Default::default(),
                t3_last: None,
            })),
            in_flight: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }

    pub fn sync(&self, known: &[Quota], active_hints: &std::collections::BTreeMap<String, String>) {
        if let Ok(mut state) = self.state.lock() {
            state.known = known.to_vec();
            state.active_hints = active_hints.clone();
        }
    }

    pub fn refresh(&self, why: Why) {
        let state = Arc::downgrade(&self.state);
        let in_flight = self.in_flight.clone();
        if in_flight
            .compare_exchange(
                false,
                true,
                std::sync::atomic::Ordering::AcqRel,
                std::sync::atomic::Ordering::Acquire,
            )
            .is_err()
        {
            return;
        }
        // Run off the shared `worker.slow` queue and NEVER hold `self.state` mutex across subprocess I/O
        // so UI calls to `Quotas::sync()` never block for 30-120s.
        crate::worker::aside(move || {
            struct Guard(Arc<std::sync::atomic::AtomicBool>);
            impl Drop for Guard {
                fn drop(&mut self) {
                    self.0.store(false, std::sync::atomic::Ordering::Release);
                }
            }
            let _guard = Guard(in_flight);
            let Some(state) = state.upgrade() else {
                return;
            };
            refresh_unlocked(&state, why);
        });
    }
}

fn now() -> Unix {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as Unix
}

fn refresh_unlocked(state_arc: &Mutex<State>, why: Why) {
    if blocked(why) {
        return;
    }

    // Snapshot T3 decision without holding the lock during CLI execution.
    let use_t3 = {
        let mut st = state_arc.lock().unwrap();
        let time = now();
        if st.use_t3 {
            let skip = st.t3_last.map_or_else(
                || {
                    st.known.iter().any(|q| {
                        q.source == QuotaSource::T3Code
                            && (0..300).contains(&time.saturating_sub(q.read_at))
                    })
                },
                |t| t.elapsed().as_secs() < 300,
            );
            if skip {
                return;
            }
            st.t3_last = Some(Instant::now());
            true
        } else {
            false
        }
    };

    if use_t3 {
        if let Some(path) = find("t3") {
            match invoke(&path, &["usage", "limits"], "") {
                Some(s) if t3_offline(&s) => (),
                Some(s) => {
                    let parsed = quota::t3(&s, now());
                    state_arc.lock().unwrap().distribute(parsed);
                    return;
                }
                None => {
                    state_arc.lock().unwrap().distribute(Err(QuotaState::Unreadable));
                    return;
                }
            }
        }
        let mut st = state_arc.lock().unwrap();
        let rows = failed(
            Tool::Antigravity,
            &st.known,
            QuotaState::Stale,
            QuotaSource::T3Code,
        );
        st.send(Tool::Antigravity, rows);
    }

    for (tool, name) in TOOLS.into_iter().zip(["claude", "codex", "agy"]) {
        if use_t3 && tool == Tool::Antigravity {
            continue;
        }
        if blocked(why) {
            return;
        }
        let time = now();
        let known_for_tool = {
            let mut st = state_arc.lock().unwrap();
            let age = st
                .last
                .get(&tool)
                .map(|i| i.elapsed().as_secs() as Unix)
                .unwrap_or_else(|| {
                    st.known
                        .iter()
                        .filter(|q| q.tool == tool && q.read_at <= time)
                        .map(|q| time.saturating_sub(q.read_at))
                        .min()
                        .unwrap_or(Unix::MAX)
                });
            if !due(tool, why, age) {
                continue;
            }
            st.last.insert(tool, Instant::now());
            st.known.clone()
        };
        let rows = native(tool, find(name).as_deref(), &known_for_tool, time);
        state_arc.lock().unwrap().send(tool, rows);
    }
}

impl State {
    fn send(&mut self, tool: Tool, rows: Vec<Quota>) {
        let hint = self.active_hints.get(tool.key()).map(String::as_str);
        let merged = quota::merge_tool_accounts(&self.known, tool, rows, hint);
        self.known.retain(|q| q.tool != tool);
        self.known.extend_from_slice(&merged);
        (self.emit)(Event::Quota(tool, merged));
    }

    fn distribute(&mut self, result: Result<Vec<Quota>, QuotaState>) {
        for tool in TOOLS {
            let rows = match &result {
                Err(state) => failed(tool, &self.known, *state, QuotaSource::T3Code),
                Ok(rows) => rows
                    .iter()
                    .filter(|q| q.tool == tool)
                    .cloned()
                    .map(|mut q| {
                        if q.state != QuotaState::Ok
                            && let Some(old) = self
                                .known
                                .iter()
                                .find(|old| old.tool == tool && old.account == q.account)
                        {
                            q = Quota {
                                state: q.state,
                                ..old.clone()
                            };
                        }
                        q
                    })
                    .collect(),
            };
            self.send(tool, rows);
        }
    }
}

fn t3_offline(output: &str) -> bool {
    let message = output.trim().to_ascii_lowercase();
    message.is_empty()
        || message.contains("econnrefused")
        || message.contains("connection refused")
        || message.contains("t3 code is not running")
}

/// Đang tiết kiệm pin, khoá máy hay xem toàn màn hình thì không tự hỏi. Người dùng tự mở thẻ hoặc bấm làm mới thì vẫn hỏi.
fn blocked(why: Why) -> bool {
    if matches!(why, Why::CardOpened | Why::Manual) {
        return false;
    }
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: Windows ghi vào cấu trúc còn sống, truy vấn Shell không nhận con trỏ.
    unsafe {
        (GetSystemPowerStatus(&mut status).is_ok() && status.SystemStatusFlag == 1)
            || matches!(
                SHQueryUserNotificationState(),
                Ok(QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_BUSY | QUNS_NOT_PRESENT)
            )
    }
}

#[cfg(test)]
#[path = "../tests/quota/check.rs"]
mod tests;
