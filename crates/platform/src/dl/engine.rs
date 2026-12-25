//! Động cơ tải file nhiều kết nối: tự tăng kết nối 4..=16, chia việc lại, ghi thẳng vào `.pilune-tai`,
//! lưu trạng thái mỗi 2 giây và tải lại từ đầu khi file trên máy chủ thay đổi.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::name::{self, choose, rename_unique, safe_child_path, write_motw};
use super::net::{self, Probe};
use super::state::{
    self, PART_EXT, STATE_VERSION, SavedState, Segment, ensure_disk_space, initial_segments,
    part_path_from_state, save_atomic, state_path_for, steal_from,
};

const MAX_RETRIES: usize = 6;
const MAX_RESTARTS: usize = 3;
const READ_BUF_LEN: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Starting,
    Running,
    Paused,
    Done(PathBuf),
    Failed(String),
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub url: String,
    pub name: String,
    pub phase: Phase,
    pub done: u64,
    pub total: Option<u64>,
    pub speed: u64,
    pub connections: u8,
    pub resumable: bool,
    pub part_path: Option<PathBuf>,
    pub state_path: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct EngineConfig {
    pub initial_conns: usize,
    pub max_conns: usize,
    pub min_chunk: u64,
    pub save_interval: Duration,
    pub scale_interval: Duration,
    pub free_space_override: Option<u64>,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            initial_conns: 4,
            max_conns: 16,
            min_chunk: 64 * 1024,
            save_interval: Duration::from_secs(2),
            scale_interval: Duration::from_millis(600),
            free_space_override: None,
        }
    }
}

struct Shared {
    url: String,
    dir: PathBuf,
    cfg: EngineConfig,
    pause_req: AtomicBool,
    cancel_req: AtomicBool,
    abort_workers: AtomicBool,
    done_bytes: AtomicU64,
    active_conns: AtomicU8,
    peak_conns: AtomicU8,
    state: Mutex<Inner>,
    on_update: Arc<dyn Fn(Snapshot) + Send + Sync>,
}

struct Inner {
    final_url: String,
    name: String,
    phase: Phase,
    total: Option<u64>,
    speed: u64,
    resumable: bool,
    etag: Option<String>,
    last_modified: Option<String>,
    part_path: Option<PathBuf>,
    state_path: Option<PathBuf>,
    segments: Vec<Segment>,
    assigned: Vec<bool>,
    restart_requested: bool,
    worker_error: Option<String>,
}

impl Shared {
    fn snapshot(&self) -> Snapshot {
        let g = self.state.lock().unwrap();
        Snapshot {
            url: self.url.clone(),
            name: g.name.clone(),
            phase: g.phase.clone(),
            done: self.done_bytes.load(Ordering::Relaxed),
            total: g.total,
            speed: g.speed,
            connections: self.active_conns.load(Ordering::Relaxed),
            resumable: g.resumable,
            part_path: g.part_path.clone(),
            state_path: g.state_path.clone(),
        }
    }

    fn emit(&self) {
        (self.on_update)(self.snapshot());
    }

    fn build_saved(&self) -> Option<(PathBuf, SavedState)> {
        let g = self.state.lock().unwrap();
        let st_path = g.state_path.clone()?;
        Some((
            st_path,
            SavedState {
                version: STATE_VERSION,
                url: self.url.clone(),
                final_url: g.final_url.clone(),
                file_name: g.name.clone(),
                total: g.total,
                etag: g.etag.clone(),
                last_modified: g.last_modified.clone(),
                resumable: g.resumable,
                segments: g.segments.clone(),
            },
        ))
    }

    fn save_state_now(&self) {
        if let Some((path, saved)) = self.build_saved() {
            let _ = save_atomic(&path, &saved);
        }
    }

    fn check_space(&self, needed: u64) -> io::Result<()> {
        if let Some(fake_free) = self.cfg.free_space_override {
            if fake_free < needed {
                return Err(io::Error::new(
                    io::ErrorKind::StorageFull,
                    "Không đủ dung lượng trống trên ổ đĩa",
                ));
            }
            return Ok(());
        }
        ensure_disk_space(&self.dir, needed)
    }

    fn stopped(&self) -> bool {
        self.pause_req.load(Ordering::Acquire) || self.cancel_req.load(Ordering::Acquire)
    }
}

pub struct Job {
    shared: Arc<Shared>,
    handle: Option<JoinHandle<()>>,
}

impl Job {
    pub fn start(
        url: String,
        dir: PathBuf,
        cfg: EngineConfig,
        on_update: Arc<dyn Fn(Snapshot) + Send + Sync>,
    ) -> Self {
        let initial_name = choose(None, &url);
        let shared = Arc::new(Shared {
            url: url.clone(),
            dir,
            cfg,
            pause_req: AtomicBool::new(false),
            cancel_req: AtomicBool::new(false),
            abort_workers: AtomicBool::new(false),
            done_bytes: AtomicU64::new(0),
            active_conns: AtomicU8::new(0),
            peak_conns: AtomicU8::new(0),
            state: Mutex::new(Inner {
                final_url: url,
                name: initial_name,
                phase: Phase::Starting,
                total: None,
                speed: 0,
                resumable: false,
                etag: None,
                last_modified: None,
                part_path: None,
                state_path: None,
                segments: Vec::new(),
                assigned: Vec::new(),
                restart_requested: false,
                worker_error: None,
            }),
            on_update,
        });
        let bg = shared.clone();
        let handle = thread::Builder::new()
            .name("pilune-tai".into())
            .spawn(move || run_job(&bg, None))
            .ok();
        Self { shared, handle }
    }

    pub fn resume(
        state_path: PathBuf,
        cfg: EngineConfig,
        on_update: Arc<dyn Fn(Snapshot) + Send + Sync>,
    ) -> io::Result<Self> {
        let saved = state::load(&state_path)?;
        let part_path = part_path_from_state(&state_path)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "đường dẫn trạng thái sai"))?;
        let dir = state_path
            .parent()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "thiếu thư mục đích"))?
            .to_path_buf();
        let done = saved.done_bytes();
        let seg_count = saved.segments.len();
        let shared = Arc::new(Shared {
            url: saved.url.clone(),
            dir,
            cfg,
            pause_req: AtomicBool::new(false),
            cancel_req: AtomicBool::new(false),
            abort_workers: AtomicBool::new(false),
            done_bytes: AtomicU64::new(done),
            active_conns: AtomicU8::new(0),
            peak_conns: AtomicU8::new(0),
            state: Mutex::new(Inner {
                final_url: saved.final_url.clone(),
                name: saved.file_name.clone(),
                phase: Phase::Starting,
                total: saved.total,
                speed: 0,
                resumable: saved.resumable,
                etag: saved.etag.clone(),
                last_modified: saved.last_modified.clone(),
                part_path: Some(part_path),
                state_path: Some(state_path),
                segments: saved.segments.clone(),
                assigned: vec![false; seg_count],
                restart_requested: false,
                worker_error: None,
            }),
            on_update,
        });
        let bg = shared.clone();
        let handle = thread::Builder::new()
            .name("pilune-tai".into())
            .spawn(move || run_job(&bg, Some(saved)))
            .ok();
        Ok(Self { shared, handle })
    }

    pub fn snapshot(&self) -> Snapshot {
        self.shared.snapshot()
    }

    pub fn pause(&self) {
        self.shared.pause_req.store(true, Ordering::Release);
        self.shared.abort_workers.store(true, Ordering::Release);
    }

    pub fn cancel(&self) {
        self.shared.cancel_req.store(true, Ordering::Release);
        self.shared.abort_workers.store(true, Ordering::Release);
    }

    pub fn wait(mut self) -> Snapshot {
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        self.shared.snapshot()
    }

    pub fn peak_connections(&self) -> u8 {
        self.shared.peak_conns.load(Ordering::Relaxed)
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.shared.pause_req.store(true, Ordering::Release);
        self.shared.abort_workers.store(true, Ordering::Release);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn allocate_part_path(dir: &Path, safe_name: &str) -> io::Result<(PathBuf, PathBuf)> {
    let base = safe_child_path(dir, safe_name)?;
    let (stem, ext) = name::split_ext(base.file_name().and_then(|s| s.to_str()).unwrap_or("tai-xuong"));
    for n in 0..10_000u32 {
        let part_name = if n == 0 {
            format!("{stem}{ext}{PART_EXT}")
        } else {
            format!("{stem} ({n}){ext}{PART_EXT}")
        };
        let part = safe_child_path(dir, &part_name)?;
        let st = state_path_for(&part);
        if !part.exists() && !st.exists() {
            return Ok((part, st));
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "không tạo được file tạm"))
}

fn validator_changed(
    old_etag: Option<&str>,
    old_lm: Option<&str>,
    old_total: Option<u64>,
    new_etag: Option<&str>,
    new_lm: Option<&str>,
    new_total: Option<u64>,
) -> bool {
    if let (Some(a), Some(b)) = (old_etag, new_etag)
        && a != b
    {
        return true;
    }
    if let (Some(a), Some(b)) = (old_lm, new_lm)
        && a != b
    {
        return true;
    }
    if let (Some(a), Some(b)) = (old_total, new_total)
        && a != b
    {
        return true;
    }
    false
}

fn run_job(shared: &Arc<Shared>, mut resumed: Option<SavedState>) {
    if let Err(e) = fs::create_dir_all(&shared.dir) {
        fail(shared, &e.to_string());
        return;
    }
    shared.emit();

    let mut restarts = 0usize;
    loop {
        if shared.cancel_req.load(Ordering::Acquire) {
            finish_cancel(shared);
            return;
        }
        if shared.pause_req.load(Ordering::Acquire) {
            finish_pause(shared);
            return;
        }

        let (probe, open_200) = match net::probe_stream(&shared.url, &shared.abort_workers) {
            Ok(p) => p,
            Err(_) if shared.cancel_req.load(Ordering::Acquire) => {
                finish_cancel(shared);
                return;
            }
            Err(_) if shared.pause_req.load(Ordering::Acquire) => {
                finish_pause(shared);
                return;
            }
            Err(e) => {
                fail(shared, &e.to_string());
                return;
            }
        };

        let can_continue = resumed.take().filter(|prev| {
            let part_ok = shared
                .state
                .lock()
                .unwrap()
                .part_path
                .as_ref()
                .is_some_and(|p| p.exists());
            part_ok
                && prev.resumable
                && probe.resumable
                && !prev.segments.is_empty()
                && !validator_changed(
                    prev.etag.as_deref(),
                    prev.last_modified.as_deref(),
                    prev.total,
                    probe.etag.as_deref(),
                    probe.last_modified.as_deref(),
                    probe.total,
                )
        });

        let fresh_setup = can_continue.is_none();
        if fresh_setup
            && let Some(total) = probe.total
            && let Err(e) = shared.check_space(total)
        {
            fail(shared, &e.to_string());
            return;
        }

        let (part_path, _state_path) = match prepare_state(shared, &probe, can_continue) {
            Ok(paths) => paths,
            Err(e) => {
                fail(shared, &e.to_string());
                return;
            }
        };

        // File 0 byte: hoàn tất ngay.
        if probe.total == Some(0) {
            finalize_done(shared, &part_path);
            return;
        }

        shared.abort_workers.store(false, Ordering::Release);
        {
            let mut g = shared.state.lock().unwrap();
            g.phase = Phase::Running;
            g.restart_requested = false;
            g.worker_error = None;
        }
        shared.save_state_now();
        shared.emit();

        let outcome = if probe.resumable && probe.total.is_some() {
            drop(open_200);
            run_ranged(shared, &part_path)
        } else {
            run_single(shared, &part_path, open_200)
        };

        match outcome {
            RunOutcome::Done => {
                finalize_done(shared, &part_path);
                return;
            }
            RunOutcome::Paused => {
                finish_pause(shared);
                return;
            }
            RunOutcome::Cancelled => {
                finish_cancel(shared);
                return;
            }
            RunOutcome::Restart => {
                restarts += 1;
                if restarts > MAX_RESTARTS {
                    fail(shared, "File trên máy chủ thay đổi liên tục");
                    return;
                }
                shared.abort_workers.store(false, Ordering::Release);
                continue;
            }
            RunOutcome::Failed(msg) => {
                fail(shared, &msg);
                return;
            }
        }
    }
}

fn prepare_state(
    shared: &Shared,
    probe: &Probe,
    resumed: Option<SavedState>,
) -> io::Result<(PathBuf, PathBuf)> {
    let mut g = shared.state.lock().unwrap();
    let (part_path, state_path) = match (&g.part_path, &g.state_path) {
        (Some(p), Some(s)) => (p.clone(), s.clone()),
        _ => {
            let safe_name = choose(probe.content_disposition.as_deref(), &probe.final_url);
            g.name = safe_name.clone();
            let (p, s) = allocate_part_path(&shared.dir, &safe_name)?;
            g.part_path = Some(p.clone());
            g.state_path = Some(s.clone());
            (p, s)
        }
    };

    g.final_url = probe.final_url.clone();
    g.etag = probe.etag.clone();
    g.last_modified = probe.last_modified.clone();
    g.total = probe.total;
    g.resumable = probe.resumable;

    if let Some(prev) = resumed {
        let done = prev.done_bytes();
        g.segments = prev.segments;
        g.assigned = vec![false; g.segments.len()];
        shared.done_bytes.store(done, Ordering::Release);
    } else {
        // Bắt đầu mới (hoặc tải lại từ đầu khi file máy chủ đổi): cắt sạch file tạm.
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&part_path)?;
        if let Some(total) = probe.total
            && probe.resumable
            && total > 0
        {
            file.set_len(total)?;
        }
        drop(file);

        g.segments = match (probe.resumable, probe.total) {
            (true, Some(total)) if total > 0 => {
                initial_segments(total, shared.cfg.initial_conns, shared.cfg.min_chunk)
            }
            _ => Vec::new(),
        };
        g.assigned = vec![false; g.segments.len()];
        shared.done_bytes.store(0, Ordering::Release);
    }
    Ok((part_path, state_path))
}

enum RunOutcome {
    Done,
    Paused,
    Cancelled,
    Restart,
    Failed(String),
}

fn run_ranged(shared: &Arc<Shared>, part_path: &Path) -> RunOutcome {
    let initial = {
        let g = shared.state.lock().unwrap();
        let open_segs = g.segments.iter().filter(|s| s.remaining() > 0).count();
        open_segs.clamp(1, shared.cfg.initial_conns.max(1)).min(shared.cfg.max_conns.max(1))
    };

    let mut workers: Vec<JoinHandle<()>> = Vec::new();
    for _ in 0..initial {
        workers.push(spawn_worker(shared, part_path));
    }

    let mut last_save = Instant::now();
    let mut last_scale = Instant::now();
    let mut prev_speed_bytes = shared.done_bytes.load(Ordering::Relaxed);
    let mut prev_speed_at = Instant::now();
    let mut baseline_speed: Option<u64> = None;
    let mut scaling_active = shared.cfg.max_conns > initial;
    let mut last_emitted_done = u64::MAX;

    loop {
        thread::sleep(Duration::from_millis(120));

        let now = Instant::now();
        let cur_done = shared.done_bytes.load(Ordering::Relaxed);
        let dt = now.saturating_duration_since(prev_speed_at);
        let speed = if dt.as_millis() >= 200 {
            let delta = cur_done.saturating_sub(prev_speed_bytes);
            let s = (u128::from(delta) * 1_000 / dt.as_millis()) as u64;
            prev_speed_bytes = cur_done;
            prev_speed_at = now;
            s
        } else {
            shared.state.lock().unwrap().speed
        };

        let (all_done, restart, err) = {
            let mut g = shared.state.lock().unwrap();
            g.speed = speed;
            let done_ok = !g.segments.is_empty() && g.segments.iter().all(|s| s.remaining() == 0);
            (done_ok, g.restart_requested, g.worker_error.clone())
        };

        if cur_done != last_emitted_done {
            last_emitted_done = cur_done;
            shared.emit();
        }

        if shared.cancel_req.load(Ordering::Acquire) {
            shared.abort_workers.store(true, Ordering::Release);
            break;
        }
        if shared.pause_req.load(Ordering::Acquire) {
            shared.abort_workers.store(true, Ordering::Release);
            break;
        }
        if restart || err.is_some() || all_done {
            break;
        }

        if last_save.elapsed() >= shared.cfg.save_interval {
            shared.save_state_now();
            last_save = now;
        }

        // Thêm từng kết nối khi tổng tốc độ còn tăng, tối đa `max_conns` (16).
        let active = shared.active_conns.load(Ordering::Relaxed) as usize;
        if scaling_active
            && active < shared.cfg.max_conns
            && last_scale.elapsed() >= shared.cfg.scale_interval
            && speed > 0
        {
            let should_add = match baseline_speed {
                None => true,
                Some(prev) => speed > prev.saturating_add(prev / 20),
            };
            if should_add {
                let has_work = {
                    let g = shared.state.lock().unwrap();
                    g.segments
                        .iter()
                        .any(|s| s.remaining() >= shared.cfg.min_chunk.saturating_mul(2))
                };
                if has_work {
                    baseline_speed = Some(speed);
                    workers.push(spawn_worker(shared, part_path));
                    last_scale = now;
                } else {
                    scaling_active = false;
                }
            } else {
                scaling_active = false;
            }
        }

        if workers.iter().all(JoinHandle::is_finished) {
            break;
        }
    }

    for h in workers {
        let _ = h.join();
    }

    if shared.cancel_req.load(Ordering::Acquire) {
        return RunOutcome::Cancelled;
    }
    if shared.pause_req.load(Ordering::Acquire) {
        return RunOutcome::Paused;
    }
    let g = shared.state.lock().unwrap();
    if g.restart_requested {
        return RunOutcome::Restart;
    }
    if let Some(err) = &g.worker_error {
        return RunOutcome::Failed(err.clone());
    }
    let total = g.total.unwrap_or(0);
    let done = shared.done_bytes.load(Ordering::Relaxed);
    if g.segments.iter().all(|s| s.remaining() == 0) && done == total {
        RunOutcome::Done
    } else {
        RunOutcome::Failed("Chưa tải đủ dữ liệu".into())
    }
}

fn spawn_worker(shared: &Arc<Shared>, part_path: &Path) -> JoinHandle<()> {
    let s = shared.clone();
    let p = part_path.to_path_buf();
    let now_active = s.active_conns.fetch_add(1, Ordering::AcqRel) + 1;
    s.peak_conns.fetch_max(now_active, Ordering::Relaxed);
    thread::Builder::new()
        .name("pilune-tai-luong".into())
        .spawn(move || {
            worker_loop(&s, &p);
            s.active_conns.fetch_sub(1, Ordering::AcqRel);
        })
        .expect("không tạo được luồng tải")
}

fn claim_segment(shared: &Shared) -> Option<usize> {
    let mut g = shared.state.lock().unwrap();
    // Ưu tiên phần chưa ai giữ còn dữ liệu.
    if let Some((idx, _)) = g
        .segments
        .iter()
        .enumerate()
        .find(|(i, s)| !g.assigned[*i] && s.remaining() > 0)
    {
        g.assigned[idx] = true;
        return Some(idx);
    }
    // Hết phần rời thì chia đôi phần còn nhiều nhất đang chạy để làm giúp.
    let new_idx = steal_from(&mut g.segments, shared.cfg.min_chunk)?;
    g.assigned.push(true);
    Some(new_idx)
}

fn release_segment(shared: &Shared, idx: usize) {
    let mut g = shared.state.lock().unwrap();
    if let Some(slot) = g.assigned.get_mut(idx) {
        *slot = false;
    }
}

fn worker_loop(shared: &Shared, part_path: &Path) {
    let Ok(file) = OpenOptions::new().write(true).open(part_path) else {
        set_worker_error(shared, "Không mở được file tạm để ghi");
        return;
    };
    let mut buf = vec![0u8; READ_BUF_LEN];

    while !shared.abort_workers.load(Ordering::Acquire) {
        let Some(seg_idx) = claim_segment(shared) else {
            return;
        };
        let mut retries = 0usize;
        loop {
            if shared.abort_workers.load(Ordering::Acquire) {
                release_segment(shared, seg_idx);
                return;
            }
            let (url, cursor, end, old_etag, old_lm, old_total) = {
                let g = shared.state.lock().unwrap();
                let seg = &g.segments[seg_idx];
                (
                    g.final_url.clone(),
                    seg.cursor,
                    seg.end,
                    g.etag.clone(),
                    g.last_modified.clone(),
                    g.total,
                )
            };
            if cursor >= end {
                break;
            }

            let resp = match net::open_stream(&url, Some((cursor, end - 1)), &shared.abort_workers) {
                Ok(r) => r,
                Err(_) if shared.abort_workers.load(Ordering::Acquire) => {
                    release_segment(shared, seg_idx);
                    return;
                }
                Err(e) => {
                    retries += 1;
                    if retries > MAX_RETRIES {
                        release_segment(shared, seg_idx);
                        set_worker_error(shared, &e.to_string());
                        return;
                    }
                    thread::sleep(Duration::from_millis(80 * retries as u64));
                    continue;
                }
            };

            // Máy chủ đổi file giữa chừng (ETag, Last-Modified, tổng dung lượng, hoặc không còn trả 206).
            let cr_total = resp.content_range.and_then(|r| r.total);
            if resp.status != 206
                || validator_changed(
                    old_etag.as_deref(),
                    old_lm.as_deref(),
                    old_total,
                    resp.etag.as_deref(),
                    resp.last_modified.as_deref(),
                    cr_total,
                )
            {
                release_segment(shared, seg_idx);
                let mut g = shared.state.lock().unwrap();
                g.restart_requested = true;
                shared.abort_workers.store(true, Ordering::Release);
                return;
            }

            let Some(cr) = resp.content_range else {
                release_segment(shared, seg_idx);
                set_worker_error(shared, "Phản hồi 206 thiếu Content-Range");
                return;
            };
            if cr.start != cursor {
                release_segment(shared, seg_idx);
                set_worker_error(shared, "Content-Range trả về lệch vị trí");
                return;
            }

            let expected_resp_len = cr.end - cr.start + 1;
            if let Some(cl) = resp.content_length
                && cl != expected_resp_len
            {
                release_segment(shared, seg_idx);
                set_worker_error(shared, "Content-Length không khớp Content-Range");
                return;
            }

            let mut resp = resp;
            let mut progressed = false;
            let mut stream_err = false;
            loop {
                let (cur_pos, cur_end) = {
                    let g = shared.state.lock().unwrap();
                    let seg = &g.segments[seg_idx];
                    (seg.cursor, seg.end)
                };
                if cur_pos >= cur_end {
                    break;
                }
                let want = (cur_end - cur_pos).min(buf.len() as u64) as usize;
                match resp.read_chunk(&mut buf[..want], &shared.abort_workers) {
                    Ok(0) => break,
                    Ok(n) => {
                        // Kiểm tra lại biên `end` phòng trường hợp luồng khác vừa chia giúp nửa sau.
                        let write_len = {
                            let g = shared.state.lock().unwrap();
                            let rem = g.segments[seg_idx].end.saturating_sub(cur_pos);
                            (n as u64).min(rem) as usize
                        };
                        if write_len == 0 {
                            break;
                        }
                        if let Err(e) = write_all_at(&file, &buf[..write_len], cur_pos) {
                            release_segment(shared, seg_idx);
                            set_worker_error(shared, &e.to_string());
                            return;
                        }
                        {
                            let mut g = shared.state.lock().unwrap();
                            g.segments[seg_idx].cursor = cur_pos + write_len as u64;
                        }
                        shared.done_bytes.fetch_add(write_len as u64, Ordering::Relaxed);
                        progressed = true;
                    }
                    Err(_) if shared.abort_workers.load(Ordering::Acquire) => {
                        release_segment(shared, seg_idx);
                        return;
                    }
                    Err(_) => {
                        stream_err = true;
                        break;
                    }
                }
            }

            let remaining = shared.state.lock().unwrap().segments[seg_idx].remaining();
            if remaining == 0 {
                break;
            }
            if shared.abort_workers.load(Ordering::Acquire) {
                release_segment(shared, seg_idx);
                return;
            }
            if progressed && !stream_err {
                retries = 1;
            } else {
                retries += 1;
            }
            if retries > MAX_RETRIES {
                release_segment(shared, seg_idx);
                set_worker_error(shared, "Kết nối bị ngắt giữa chừng nhiều lần");
                return;
            }
            thread::sleep(Duration::from_millis(80 * retries as u64));
        }
        release_segment(shared, seg_idx);
    }
}

fn write_all_at(file: &File, mut data: &[u8], mut offset: u64) -> io::Result<()> {
    while !data.is_empty() {
        let written = file.seek_write(data, offset)?;
        if written == 0 {
            return Err(io::Error::new(io::ErrorKind::WriteZero, "không ghi được ra ổ đĩa"));
        }
        data = &data[written..];
        offset += written as u64;
    }
    Ok(())
}

fn run_single(shared: &Arc<Shared>, part_path: &Path, existing: Option<net::StreamResp>) -> RunOutcome {
    shared.active_conns.store(1, Ordering::Release);
    shared.peak_conns.fetch_max(1, Ordering::Relaxed);
    let result = run_single_inner(shared, part_path, existing);
    shared.active_conns.store(0, Ordering::Release);
    result
}

fn run_single_inner(shared: &Arc<Shared>, part_path: &Path, existing: Option<net::StreamResp>) -> RunOutcome {
    let url = shared.state.lock().unwrap().final_url.clone();
    let mut resp = match existing {
        Some(r) => r,
        None => match net::open_stream(&url, None, &shared.abort_workers) {
            Ok(r) => r,
            Err(_) if shared.cancel_req.load(Ordering::Acquire) => return RunOutcome::Cancelled,
            Err(_) if shared.pause_req.load(Ordering::Acquire) => return RunOutcome::Paused,
            Err(e) => return RunOutcome::Failed(e.to_string()),
        },
    };
    if resp.status != 200 {
        return RunOutcome::Failed(format!("máy chủ trả mã HTTP {}", resp.status));
    }
    let expected = resp.content_length;
    if let Some(total) = expected {
        if let Err(e) = shared.check_space(total) {
            return RunOutcome::Failed(e.to_string());
        }
        shared.state.lock().unwrap().total = Some(total);
    }

    let file = match OpenOptions::new().create(true).write(true).truncate(true).open(part_path) {
        Ok(f) => f,
        Err(e) => return RunOutcome::Failed(e.to_string()),
    };

    let mut buf = vec![0u8; READ_BUF_LEN];
    let mut offset = 0u64;
    let mut last_at = Instant::now();
    let mut last_bytes = 0u64;
    let mut last_save = Instant::now();

    loop {
        match resp.read_chunk(&mut buf, &shared.abort_workers) {
            Ok(0) => break,
            Ok(n) => {
                if let Some(exp) = expected
                    && offset.saturating_add(n as u64) > exp
                {
                    return RunOutcome::Failed("Máy chủ gửi thừa dữ liệu so với Content-Length".into());
                }
                if let Err(e) = write_all_at(&file, &buf[..n], offset) {
                    return RunOutcome::Failed(e.to_string());
                }
                offset += n as u64;
                shared.done_bytes.store(offset, Ordering::Relaxed);
                let dt = last_at.elapsed();
                if dt.as_millis() >= 200 {
                    let delta = offset.saturating_sub(last_bytes);
                    let speed = (u128::from(delta) * 1_000 / dt.as_millis()) as u64;
                    shared.state.lock().unwrap().speed = speed;
                    last_bytes = offset;
                    last_at = Instant::now();
                    shared.emit();
                }
                if last_save.elapsed() >= shared.cfg.save_interval {
                    shared.save_state_now();
                    last_save = Instant::now();
                }
            }
            Err(_) if shared.cancel_req.load(Ordering::Acquire) => return RunOutcome::Cancelled,
            Err(_) if shared.pause_req.load(Ordering::Acquire) => return RunOutcome::Paused,
            Err(e) => return RunOutcome::Failed(e.to_string()),
        }
    }
    drop(file);

    if let Some(exp) = expected
        && offset != exp
    {
        return RunOutcome::Failed(format!("Thiếu dữ liệu so với Content-Length ({offset}/{exp})"));
    }
    if expected.is_none() {
        shared.state.lock().unwrap().total = Some(offset);
    }
    RunOutcome::Done
}

fn set_worker_error(shared: &Shared, msg: &str) {
    let mut g = shared.state.lock().unwrap();
    if g.worker_error.is_none() {
        g.worker_error = Some(msg.to_string());
    }
    shared.abort_workers.store(true, Ordering::Release);
}

fn finalize_done(shared: &Shared, part_path: &Path) {
    let (file_name, final_url, state_path) = {
        let g = shared.state.lock().unwrap();
        (g.name.clone(), g.final_url.clone(), g.state_path.clone())
    };
    match rename_unique(part_path, &shared.dir, &file_name) {
        Ok(dest) => {
            if let Some(st) = state_path {
                let _ = fs::remove_file(st);
            }
            // FAT32/exFAT không có ADS: bỏ qua lỗi gắn Zone.Identifier để không hỏng lượt tải.
            let _ = write_motw(&dest, &final_url);
            let final_name = dest
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or(file_name);
            let mut g = shared.state.lock().unwrap();
            g.name = final_name;
            g.speed = 0;
            g.part_path = None;
            g.state_path = None;
            g.phase = Phase::Done(dest);
            drop(g);
            shared.emit();
        }
        Err(e) => fail(shared, &e.to_string()),
    }
}

fn finish_pause(shared: &Shared) {
    {
        let mut g = shared.state.lock().unwrap();
        g.speed = 0;
        g.phase = Phase::Paused;
    }
    shared.save_state_now();
    shared.emit();
}

fn finish_cancel(shared: &Shared) {
    let (part, st) = {
        let mut g = shared.state.lock().unwrap();
        g.speed = 0;
        g.phase = Phase::Cancelled;
        (g.part_path.take(), g.state_path.take())
    };
    if let Some(p) = part {
        let _ = fs::remove_file(p);
    }
    if let Some(s) = st {
        let _ = fs::remove_file(s);
    }
    shared.emit();
}

fn fail(shared: &Shared, msg: &str) {
    {
        let mut g = shared.state.lock().unwrap();
        g.speed = 0;
        g.phase = Phase::Failed(msg.to_string());
    }
    if !shared.stopped() {
        shared.save_state_now();
    }
    shared.emit();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File};
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::path::Path;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
    use std::thread;
    use std::time::Instant;

    use windows::Win32::Security::Cryptography::{
        BCRYPT_ALG_HANDLE, BCRYPT_HASH_HANDLE, BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS,
        BCRYPT_SHA256_ALGORITHM, BCryptCloseAlgorithmProvider, BCryptCreateHash,
        BCryptDestroyHash, BCryptFinishHash, BCryptHashData, BCryptOpenAlgorithmProvider,
    };
    use windows::core::PCWSTR;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            static ID: AtomicUsize = AtomicUsize::new(0);
            let p = std::env::temp_dir().join(format!(
                "pilune-dl-eng-{}-{}",
                std::process::id(),
                ID.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// SHA-256 phần cứng qua BCrypt để kiểm chứng file 64 MB nhanh ngay cả ở bản debug.
    fn sha256_reader(mut r: impl Read) -> [u8; 32] {
        let mut alg = BCRYPT_ALG_HANDLE::default();
        let mut hash = BCRYPT_HASH_HANDLE::default();
        let mut out = [0u8; 32];
        // SAFETY: Khởi tạo và giải phóng handle BCrypt cục bộ theo cặp khớp nhau.
        unsafe {
            assert!(
                BCryptOpenAlgorithmProvider(
                    &mut alg,
                    BCRYPT_SHA256_ALGORITHM,
                    PCWSTR::null(),
                    BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0),
                )
                .is_ok()
            );
            assert!(BCryptCreateHash(alg, &mut hash, None, None, 0).is_ok());
            let mut buf = vec![0u8; 256 * 1024];
            loop {
                let n = r.read(&mut buf).unwrap();
                if n == 0 {
                    break;
                }
                assert!(BCryptHashData(hash, &buf[..n], 0).is_ok());
            }
            assert!(BCryptFinishHash(hash, &mut out, 0).is_ok());
            let _ = BCryptDestroyHash(hash);
            let _ = BCryptCloseAlgorithmProvider(alg, 0);
        }
        out
    }

    fn sha256_file(path: &Path) -> [u8; 32] {
        sha256_reader(File::open(path).unwrap())
    }

    /// Sinh dữ liệu giả định tính theo vị trí byte để kiểm tra file 64 MB mà không tốn RAM lớn cho nguồn.
    fn fill_pattern(seed: u64, offset: u64, out: &mut [u8]) {
        for (i, b) in out.iter_mut().enumerate() {
            let pos = offset + i as u64;
            let mixed = pos.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            *b = (mixed ^ (mixed >> 29) ^ (mixed >> 53)) as u8;
        }
    }

    fn sha256_pattern(seed: u64, total: u64) -> [u8; 32] {
        struct PatternReader {
            seed: u64,
            pos: u64,
            total: u64,
        }
        impl Read for PatternReader {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                let left = self.total.saturating_sub(self.pos);
                if left == 0 {
                    return Ok(0);
                }
                let n = (buf.len() as u64).min(left) as usize;
                fill_pattern(self.seed, self.pos, &mut buf[..n]);
                self.pos += n as u64;
                Ok(n)
            }
        }
        sha256_reader(PatternReader { seed, pos: 0, total })
    }

    #[derive(Clone)]
    struct MockCfg {
        total: u64,
        seed: Arc<AtomicU64>,
        etag: Arc<Mutex<String>>,
        last_modified: Arc<Mutex<String>>,
        disposition: Option<String>,
        support_range: bool,
        /// Giới hạn tốc độ mỗi kết nối (byte/giây), 0 là không giới hạn.
        rate_per_conn: u64,
        /// Số lần ngắt kết nối sớm giữa chừng ở các lượt đọc thật (sau lượt hỏi `0-0`).
        drop_after_bytes: Arc<Mutex<Option<(usize, u64)>>>,
        /// Đổi `seed` và `etag` sau `N` yêu cầu Range thật.
        mutate_after_reqs: Arc<Mutex<Option<(usize, u64, String)>>>,
        /// Trả `Content-Length` sai lệch (+delta byte lớn hơn dữ liệu gửi thật).
        bogus_cl_extra: u64,
        /// Số bước chuyển hướng trước khi tới `/file`.
        redirects: usize,
        range_reqs: Arc<AtomicUsize>,
        total_bytes_served: Arc<AtomicU64>,
    }

    impl MockCfg {
        fn new(total: u64) -> Self {
            Self {
                total,
                seed: Arc::new(AtomicU64::new(1)),
                etag: Arc::new(Mutex::new("\"v1\"".into())),
                last_modified: Arc::new(Mutex::new("Fri, 25 Dec 2026 00:00:00 GMT".into())),
                disposition: None,
                support_range: true,
                rate_per_conn: 0,
                drop_after_bytes: Arc::new(Mutex::new(None)),
                mutate_after_reqs: Arc::new(Mutex::new(None)),
                bogus_cl_extra: 0,
                redirects: 0,
                range_reqs: Arc::new(AtomicUsize::new(0)),
                total_bytes_served: Arc::new(AtomicU64::new(0)),
            }
        }
    }

    struct MockServer {
        port: u16,
        stop: Arc<AtomicBool>,
        handle: Option<thread::JoinHandle<()>>,
    }

    impl MockServer {
        fn start(cfg: MockCfg) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            listener.set_nonblocking(true).unwrap();
            let stop = Arc::new(AtomicBool::new(false));
            let stop_bg = stop.clone();
            let handle = thread::spawn(move || {
                while !stop_bg.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let cfg = cfg.clone();
                            let stop_conn = stop_bg.clone();
                            thread::spawn(move || handle_conn(stream, cfg, stop_conn));
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => break,
                    }
                }
            });
            Self { port, stop, handle: Some(handle) }
        }

        fn url(&self, path: &str) -> String {
            format!("http://127.0.0.1:{}{path}", self.port)
        }
    }

    impl Drop for MockServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(h) = self.handle.take() {
                let _ = h.join();
            }
        }
    }

    fn handle_conn(mut stream: TcpStream, cfg: MockCfg, stop: Arc<AtomicBool>) {
        // Socket chấp nhận từ listener non-blocking trên Windows kế thừa non-blocking -> đặt lại blocking.
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut req_line = String::new();
        if reader.read_line(&mut req_line).unwrap_or(0) == 0 {
            return;
        }
        let path = req_line.split_whitespace().nth(1).unwrap_or("/").to_string();
        let mut range_hdr = None;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" || line == "\n" {
                break;
            }
            if let Some((k, v)) = line.split_once(':')
                && k.trim().eq_ignore_ascii_case("range")
            {
                range_hdr = Some(v.trim().to_string());
            }
        }

        if let Some(rest) = path.strip_prefix("/hop/")
            && let Ok(n) = rest.parse::<usize>()
        {
            let next = if n + 1 < cfg.redirects { format!("/hop/{}", n + 1) } else { "/file.bin".into() };
            let resp = format!("HTTP/1.1 302 Found\r\nLocation: {next}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            let _ = stream.write_all(resp.as_bytes());
            return;
        }

        let is_probe = range_hdr.as_deref() == Some("bytes=0-0");
        if !is_probe && range_hdr.is_some() {
            let count = cfg.range_reqs.fetch_add(1, Ordering::SeqCst) + 1;
            let mut mut_guard = cfg.mutate_after_reqs.lock().unwrap();
            if let Some((at, new_seed, new_etag)) = mut_guard.as_ref()
                && count >= *at
            {
                cfg.seed.store(*new_seed, Ordering::SeqCst);
                *cfg.etag.lock().unwrap() = new_etag.clone();
                *mut_guard = None;
            }
        }

        let seed = cfg.seed.load(Ordering::SeqCst);
        let etag = cfg.etag.lock().unwrap().clone();
        let lm = cfg.last_modified.lock().unwrap().clone();
        let disp = cfg
            .disposition
            .as_ref()
            .map(|d| format!("Content-Disposition: {d}\r\n"))
            .unwrap_or_default();

        let (start, end_incl, status_line, range_line) = if cfg.support_range
            && let Some(r) = range_hdr.as_deref().and_then(|s| s.strip_prefix("bytes="))
            && let Some((a, b)) = r.split_once('-')
            && let Ok(s) = a.parse::<u64>()
        {
            let e = b.parse::<u64>().unwrap_or(cfg.total - 1).min(cfg.total - 1);
            (
                s,
                e,
                "HTTP/1.1 206 Partial Content",
                format!("Content-Range: bytes {s}-{e}/{}\r\nAccept-Ranges: bytes\r\n", cfg.total),
            )
        } else {
            (0, cfg.total.saturating_sub(1), "HTTP/1.1 200 OK", String::new())
        };

        let real_len = if cfg.total == 0 { 0 } else { end_incl - start + 1 };
        let declared_len = if is_probe && cfg.support_range {
            real_len
        } else {
            real_len + cfg.bogus_cl_extra
        };
        let head = format!(
            "{status_line}\r\n{range_line}Content-Length: {declared_len}\r\nETag: {etag}\r\nLast-Modified: {lm}\r\n{disp}Connection: close\r\n\r\n"
        );
        if stream.write_all(head.as_bytes()).is_err() {
            return;
        }

        let drop_limit = if !is_probe {
            let mut g = cfg.drop_after_bytes.lock().unwrap();
            if let Some((left, limit)) = *g {
                if left > 1 {
                    *g = Some((left - 1, limit));
                } else {
                    *g = None;
                }
                Some(limit)
            } else {
                None
            }
        } else {
            None
        };

        let mut sent = 0u64;
        let mut buf = vec![0u8; 32 * 1024];
        let started = Instant::now();
        while sent < real_len && !stop.load(Ordering::Relaxed) {
            if let Some(lim) = drop_limit
                && sent >= lim
            {
                break;
            }
            let mut take = (real_len - sent).min(buf.len() as u64);
            if let Some(lim) = drop_limit {
                take = take.min(lim.saturating_sub(sent));
            }
            let take = take as usize;
            if take == 0 {
                break;
            }
            fill_pattern(seed, start + sent, &mut buf[..take]);
            if stream.write_all(&buf[..take]).is_err() {
                break;
            }
            sent += take as u64;
            cfg.total_bytes_served.fetch_add(take as u64, Ordering::Relaxed);
            if cfg.rate_per_conn > 0 {
                let want = Duration::from_secs_f64(sent as f64 / cfg.rate_per_conn as f64);
                let elapsed = started.elapsed();
                if want > elapsed {
                    thread::sleep(want - elapsed);
                }
            }
        }
    }

    fn noop() -> Arc<dyn Fn(Snapshot) + Send + Sync> {
        Arc::new(|_| {})
    }

    #[test]
    fn downloads_64mb_with_range_and_matches_sha256_and_motw() {
        let dir = TempDir::new();
        let total = 64 * 1024 * 1024;
        let cfg = MockCfg::new(total);
        let srv = MockServer::start(cfg);
        let job = Job::start(srv.url("/big.bin"), dir.0.clone(), EngineConfig::default(), noop());
        let snap = job.wait();
        let Phase::Done(path) = snap.phase else { panic!("phải xong: {snap:?}") };
        assert_eq!(fs::metadata(&path).unwrap().len(), total);
        assert_eq!(sha256_file(&path), sha256_pattern(1, total));
        assert!(!dir.0.join("big.bin.pilune-tai").exists());
        assert!(!dir.0.join("big.bin.pilune-tai.json").exists());
        let zone = fs::read_to_string(format!("{}:Zone.Identifier", path.display())).unwrap();
        assert!(zone.contains("ZoneId=3"));
    }

    #[test]
    fn falls_back_to_single_connection_without_range() {
        let dir = TempDir::new();
        let total = 2 * 1024 * 1024;
        let mut cfg = MockCfg::new(total);
        cfg.support_range = false;
        let srv = MockServer::start(cfg);
        let job = Job::start(srv.url("/single.bin"), dir.0.clone(), EngineConfig::default(), noop());
        let snap = job.wait();
        let Phase::Done(path) = snap.phase else { panic!("phải xong: {snap:?}") };
        assert!(!snap.resumable);
        assert_eq!(sha256_file(&path), sha256_pattern(1, total));
    }

    #[test]
    fn recovers_from_mid_transfer_disconnect() {
        let dir = TempDir::new();
        let total = 2 * 1024 * 1024;
        let mut cfg = MockCfg::new(total);
        cfg.drop_after_bytes = Arc::new(Mutex::new(Some((2, 128 * 1024))));
        let srv = MockServer::start(cfg);
        let job = Job::start(srv.url("/flaky.bin"), dir.0.clone(), EngineConfig::default(), noop());
        let snap = job.wait();
        let Phase::Done(path) = snap.phase else { panic!("phải tự nối lại sau khi đứt: {snap:?}") };
        assert_eq!(sha256_file(&path), sha256_pattern(1, total));
    }

    #[test]
    fn restarts_cleanly_when_server_file_changes_mid_download() {
        let dir = TempDir::new();
        let total = 2 * 1024 * 1024;
        let mut cfg = MockCfg::new(total);
        cfg.mutate_after_reqs = Arc::new(Mutex::new(Some((2, 2, "\"v2\"".into()))));
        let srv = MockServer::start(cfg);
        let job = Job::start(srv.url("/mutating.bin"), dir.0.clone(), EngineConfig::default(), noop());
        let snap = job.wait();
        let Phase::Done(path) = snap.phase else { panic!("phải tải lại bản mới: {snap:?}") };
        assert_eq!(sha256_file(&path), sha256_pattern(2, total), "không được trộn bản cũ và bản mới");
    }

    #[test]
    fn fails_on_wrong_content_length() {
        let dir = TempDir::new();
        let total = 512 * 1024;
        let mut cfg = MockCfg::new(total);
        cfg.support_range = false;
        cfg.bogus_cl_extra = 4096;
        let srv = MockServer::start(cfg);
        let job = Job::start(srv.url("/bad-cl.bin"), dir.0.clone(), EngineConfig::default(), noop());
        let snap = job.wait();
        assert!(matches!(snap.phase, Phase::Failed(_)), "Content-Length sai phải báo lỗi: {snap:?}");
        assert!(!dir.0.join("bad-cl.bin").exists());
    }

    #[test]
    fn follows_up_to_ten_redirects_and_rejects_eleven() {
        let dir = TempDir::new();
        let mut cfg_ok = MockCfg::new(256 * 1024);
        cfg_ok.redirects = 10;
        let srv_ok = MockServer::start(cfg_ok);
        let snap = Job::start(srv_ok.url("/hop/0"), dir.0.clone(), EngineConfig::default(), noop()).wait();
        let Phase::Done(path) = snap.phase else { panic!("10 chuyển hướng phải đạt: {snap:?}") };
        assert_eq!(sha256_file(&path), sha256_pattern(1, 256 * 1024));

        let mut cfg_too_many = MockCfg::new(256 * 1024);
        cfg_too_many.redirects = 11;
        let srv_bad = MockServer::start(cfg_too_many);
        let snap_bad = Job::start(srv_bad.url("/hop/0"), dir.0.clone(), EngineConfig::default(), noop()).wait();
        assert!(matches!(snap_bad.phase, Phase::Failed(_)), "11 chuyển hướng phải lỗi: {snap_bad:?}");
    }

    #[test]
    fn multiple_connections_beat_single_connection_on_throttled_server() {
        let dir = TempDir::new();
        let total = 1_536 * 1024;
        let mut cfg = MockCfg::new(total);
        cfg.rate_per_conn = 512 * 1024;
        let srv = MockServer::start(cfg);

        let t1 = Instant::now();
        let one_cfg = EngineConfig { initial_conns: 1, max_conns: 1, ..EngineConfig::default() };
        let snap1 = Job::start(srv.url("/one.bin"), dir.0.clone(), one_cfg, noop()).wait();
        let d1 = t1.elapsed();
        assert!(matches!(snap1.phase, Phase::Done(_)));

        let t4 = Instant::now();
        let multi_cfg = EngineConfig {
            initial_conns: 4,
            max_conns: 16,
            scale_interval: Duration::from_millis(250),
            ..EngineConfig::default()
        };
        let job_multi = Job::start(srv.url("/multi.bin"), dir.0.clone(), multi_cfg, noop());
        let snap4 = job_multi.wait();
        let d4 = t4.elapsed();
        let Phase::Done(path) = snap4.phase else { panic!("{snap4:?}") };
        assert_eq!(sha256_file(&path), sha256_pattern(1, total));
        assert!(d4 * 2 < d1, "nhiều kết nối ({d4:?}) phải nhanh hơn rõ rệt so với 1 kết nối ({d1:?})");
    }

    #[test]
    fn pauses_saves_state_and_resumes_after_restart() {
        let dir = TempDir::new();
        let total = 2 * 1024 * 1024;
        let cfg = MockCfg { rate_per_conn: 300 * 1024, ..MockCfg::new(total) };
        let served = cfg.total_bytes_served.clone();
        let srv = MockServer::start(cfg);

        let eng_cfg = EngineConfig { save_interval: Duration::from_millis(150), ..EngineConfig::default() };
        let job = Job::start(srv.url("/resume.bin"), dir.0.clone(), eng_cfg.clone(), noop());
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if job.snapshot().done >= 256 * 1024 {
                break;
            }
            thread::sleep(Duration::from_millis(40));
        }
        job.pause();
        let paused = job.wait();
        assert_eq!(paused.phase, Phase::Paused);
        assert!(paused.done > 0 && paused.done < total, "done={}", paused.done);
        let state_path = paused.state_path.clone().expect("phải có file trạng thái");
        assert!(state_path.exists());
        assert!(paused.part_path.as_ref().unwrap().exists());

        let before_resume = served.load(Ordering::Relaxed);
        let resumed = Job::resume(state_path, eng_cfg, noop()).unwrap().wait();
        let Phase::Done(path) = resumed.phase else { panic!("phải tải tiếp xong: {resumed:?}") };
        assert_eq!(sha256_file(&path), sha256_pattern(1, total));
        let after_resume = served.load(Ordering::Relaxed) - before_resume;
        assert!(
            after_resume < total,
            "tải tiếp không được tải lại từ đầu toàn bộ: served_after={after_resume}, total={total}"
        );
    }

    #[test]
    fn rejects_download_before_starting_when_disk_space_is_insufficient() {
        let dir = TempDir::new();
        let total = 256 * 1024;
        let srv = MockServer::start(MockCfg::new(total));
        let eng_cfg = EngineConfig { free_space_override: Some(1024), ..EngineConfig::default() };
        let snap = Job::start(srv.url("/no-space.bin"), dir.0.clone(), eng_cfg, noop()).wait();
        assert!(matches!(snap.phase, Phase::Failed(_)), "hết ổ đĩa phải báo trước: {snap:?}");
        assert!(!dir.0.join("no-space.bin.pilune-tai").exists());
    }

    #[test]
    fn resume_restarts_from_scratch_when_last_modified_changed_while_paused() {
        let dir = TempDir::new();
        let total = 1024 * 1024;
        let cfg = MockCfg { rate_per_conn: 256 * 1024, ..MockCfg::new(total) };
        let seed_ref = cfg.seed.clone();
        let lm_ref = cfg.last_modified.clone();
        let srv = MockServer::start(cfg);

        let eng_cfg = EngineConfig { save_interval: Duration::from_millis(100), ..EngineConfig::default() };
        let job = Job::start(srv.url("/lm.bin"), dir.0.clone(), eng_cfg.clone(), noop());
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if job.snapshot().done >= 128 * 1024 {
                break;
            }
            thread::sleep(Duration::from_millis(30));
        }
        job.pause();
        let paused = job.wait();
        let state_path = paused.state_path.expect("phải có file trạng thái");

        // Đổi Last-Modified và nội dung trên máy chủ trong lúc đang tạm dừng (giữ nguyên ETag).
        seed_ref.store(9, Ordering::SeqCst);
        *lm_ref.lock().unwrap() = "Sat, 26 Dec 2026 00:00:00 GMT".into();

        let resumed = Job::resume(state_path, eng_cfg, noop()).unwrap().wait();
        let Phase::Done(path) = resumed.phase else { panic!("phải tải lại bản mới: {resumed:?}") };
        assert_eq!(sha256_file(&path), sha256_pattern(9, total));
    }

    #[test]
    fn cancel_removes_temp_and_state_files() {
        let dir = TempDir::new();
        let total = 2 * 1024 * 1024;
        let cfg = MockCfg { rate_per_conn: 200 * 1024, ..MockCfg::new(total) };
        let srv = MockServer::start(cfg);

        let job = Job::start(srv.url("/cancel.bin"), dir.0.clone(), EngineConfig::default(), noop());
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if job.snapshot().done > 0 {
                break;
            }
            thread::sleep(Duration::from_millis(30));
        }
        job.cancel();
        let cancelled = job.wait();
        assert_eq!(cancelled.phase, Phase::Cancelled);
        assert!(!dir.0.join("cancel.bin.pilune-tai").exists());
        assert!(!dir.0.join("cancel.bin.pilune-tai.json").exists());
        assert!(!dir.0.join("cancel.bin").exists());
    }
}
