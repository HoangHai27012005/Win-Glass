//! Bộ phát bìa album động tách sang tiến trình phụ (`pilune.exe --bia-dong`).
//!
//! Tiến trình phụ nạp `mfplat.dll` theo yêu cầu, giải mã bằng `IMFMediaEngineEx` ở chế độ
//! windowless swap chain trên GPU rồi gửi handle swap chain qua `stdout`. Tiến trình chính
//! dùng `DuplicateHandle` + `ICompositorInterop::CreateCompositionSurfaceForHandle` tạo
//! `CompositionSurfaceBrush`, không nạp bất kỳ DLL Media Foundation nào vào tiến trình chính.

use std::ffi::c_void;
use std::io::{self, BufRead, BufReader, Write};
use std::mem::size_of;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitCode, Stdio};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use windows::UI::Composition::{
    CompositionBitmapInterpolationMode, CompositionStretch, CompositionSurfaceBrush, Compositor,
    ICompositionSurface,
};
use windows::Win32::Foundation::{
    CloseHandle, DUPLICATE_SAME_ACCESS, DuplicateHandle, E_NOINTERFACE, FILETIME, FreeLibrary,
    HANDLE, HMODULE, RECT, S_OK,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN, D3D_DRIVER_TYPE_WARP,
    D3D_FEATURE_LEVEL_10_0, D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_FLAG, D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
    D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device, ID3D11Multithread,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_GPU_PREFERENCE_MINIMUM_POWER, IDXGIAdapter, IDXGIFactory6,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::Win32::System::WinRT::Composition::ICompositorInterop;
use windows::core::{BOOL, BSTR, GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, s, w};

use crate::artwork::path_to_file_uri;

/// Đối số để `pilune.exe` chạy làm tiến trình phụ giải mã bìa động.
pub const WORKER_ARG: &str = "--bia-dong";

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const GUARD_PID_ENV: &str = "PILUNE_GUARD_PID";

/// Số liệu RAM và CPU của tiến trình phụ (dùng cho ví dụ đo hiệu năng).
#[derive(Clone, Copy, Debug, Default)]
pub struct WorkerStats {
    pub pid: u32,
    pub private_bytes: usize,
    pub working_set_bytes: usize,
    pub cpu_ms: f64,
}

/// Bộ phát bìa động chạy ngoài tiến trình chính qua `pilune.exe --bia-dong`.
pub struct ArtPlayer {
    child: Child,
    _job: Option<OwnedHandle>,
    stdin: Option<ChildStdin>,
    path: PathBuf,
    side: i32,
    playing: bool,
    seq: u64,
    pending: Arc<Mutex<Option<(u64, OwnedHandle, bool)>>>,
    portrait: bool,
    failed: Arc<AtomicBool>,
    last_error: Arc<Mutex<Option<String>>>,
    last_stat: Arc<Mutex<Option<String>>>,
    surface: Option<ICompositionSurface>,
    brush: Option<CompositionSurfaceBrush>,
}

impl ArtPlayer {
    /// Khởi chạy tiến trình phụ và yêu cầu mở `path`. Khi có khung đầu tiên (hoặc lỗi),
    /// gọi `on_state` để luồng giao diện gọi [`Self::poll_ready`].
    pub fn open(
        path: &Path,
        surface_px: f32,
        playing: bool,
        on_state: impl Fn() + Send + Sync + 'static,
    ) -> windows::core::Result<Self> {
        Self::spawn(Some(path), surface_px, playing, on_state)
    }

    /// Khởi tạo D3D và Media Foundation trong lúc chờ tải MP4. Chưa mở nguồn nào.
    pub fn prepare(on_state: impl Fn() + Send + Sync + 'static) -> windows::core::Result<Self> {
        Self::spawn(None, 130.0, false, on_state)
    }

    fn spawn(
        path: Option<&Path>,
        surface_px: f32,
        playing: bool,
        on_state: impl Fn() + Send + Sync + 'static,
    ) -> windows::core::Result<Self> {
        let exe = std::env::current_exe().map_err(|e| {
            windows::core::Error::new(HRESULT(0x8000_4005u32 as i32), format!("current_exe: {e}"))
        })?;
        let side = clamp_side(surface_px);
        let trace = std::env::var_os("PILUNE_ART_TRACE").is_some();
        let mut cmd = Command::new(exe);
        #[cfg(test)]
        if path.is_none() {
            cmd.args(["--ignored", "--nocapture", "artwork::tests::decoder_probe_child"])
                .env("PILUNE_TEST_ART_CHILD", "1");
        } else {
            cmd.arg(WORKER_ARG);
        }
        #[cfg(not(test))]
        cmd.arg(WORKER_ARG);
        if let Some(path) = path {
            cmd.arg(side.to_string()).arg(u8::from(playing).to_string()).arg(path);
        }
        let mut child = cmd
            .env_remove(GUARD_PID_ENV)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(if trace { Stdio::inherit() } else { Stdio::null() })
            .spawn()
            .map_err(|e| {
                windows::core::Error::new(
                    HRESULT(0x8000_4005u32 as i32),
                    format!("spawn --bia-dong: {e}"),
                )
            })?;

        let job = attach_kill_on_close_job(&child);
        let Some(stdin) = child.stdin.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(windows::core::Error::new(HRESULT(0x8000_4005u32 as i32), "thiếu stdin"));
        };
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(windows::core::Error::new(HRESULT(0x8000_4005u32 as i32), "thiếu stdout"));
        };

        // Nhân bản handle tiến trình con để luồng đọc stdout có thể `DuplicateHandle` an toàn.
        let child_proc_dup = dup_current_handle(HANDLE(child.as_raw_handle()))?;

        let pending = Arc::new(Mutex::new(None));
        let failed = Arc::new(AtomicBool::new(false));
        let last_error = Arc::new(Mutex::new(None));
        let last_stat = Arc::new(Mutex::new(None));

        let pending_t = pending.clone();
        let failed_t = failed.clone();
        let err_t = last_error.clone();
        let stat_t = last_stat.clone();
        let cb = Arc::new(on_state);
        thread::Builder::new()
            .name("pilune-art-ipc".into())
            .spawn(move || {
                let proc_guard = child_proc_dup;
                let reader = BufReader::new(stdout);
                for line in reader.lines() {
                    let Ok(line) = line else {
                        break;
                    };
                    let trimmed = line.trim();
                    if let Some((seq, raw_handle, portrait)) = parse_ready_line(trimmed) {
                        let mut local = HANDLE::default();
                        // SAFETY: `proc_guard` là handle tiến trình con còn sống; `raw_handle` là
                        // handle DirectComposition swap chain do tiến trình con vừa cấp.
                        let dup = unsafe {
                            DuplicateHandle(
                                HANDLE(proc_guard.as_raw_handle()),
                                HANDLE(raw_handle as *mut c_void),
                                GetCurrentProcess(),
                                &mut local,
                                0,
                                false,
                                DUPLICATE_SAME_ACCESS,
                            )
                        };
                        match dup {
                            Ok(()) if !local.is_invalid() && !local.0.is_null() => {
                                // SAFETY: DuplicateHandle vừa tạo bản sao thuộc tiến trình này.
                                // Tự đóng cả khi luồng đọc nhận khung muộn sau khi bảng đã bỏ bộ phát.
                                let owned = unsafe { OwnedHandle::from_raw_handle(local.0) };
                                *pending_t.lock().unwrap_or_else(|e| e.into_inner()) = Some((seq, owned, portrait));
                                cb();
                            }
                            Ok(()) => {
                                set_err(&failed_t, &err_t, "DuplicateHandle trả về handle rỗng");
                                cb();
                            }
                            Err(e) => {
                                set_err(&failed_t, &err_t, &format!("DuplicateHandle: {e}"));
                                cb();
                            }
                        }
                    } else if let Some(msg) = trimmed.strip_prefix("err ") {
                        set_err(&failed_t, &err_t, msg);
                        cb();
                    } else if let Some(stat) = trimmed.strip_prefix("stat ")
                        && let Ok(mut g) = stat_t.lock()
                    {
                        *g = Some(stat.to_string());
                    }
                }
                // Ống stdout đóng: nếu chưa báo lỗi thì đánh dấu tiến trình phụ đã thoát.
                failed_t.store(true, Ordering::Release);
                cb();
            })
            .map_err(|e| {
                windows::core::Error::new(
                    HRESULT(0x8000_4005u32 as i32),
                    format!("spawn ipc thread: {e}"),
                )
            })?;

        Ok(Self {
            child,
            _job: job,
            stdin: Some(stdin),
            path: path.map(Path::to_path_buf).unwrap_or_default(),
            side,
            playing,
            seq: u64::from(path.is_some()),
            pending,
            portrait: false,
            failed,
            last_error,
            last_stat,
            surface: None,
            brush: None,
        })
    }

    pub fn same_size(&self, surface_px: f32) -> bool {
        self.side == clamp_side(surface_px)
    }

    /// Chuyển sang file khác trên cùng tiến trình phụ đang chạy (tránh mở tiến trình mới).
    pub fn switch(&mut self, path: &Path, surface_px: f32, playing: bool) -> bool {
        if self.failed() {
            return false;
        }
        self.seq = self.seq.saturating_add(1);
        self.path = path.to_path_buf();
        self.side = clamp_side(surface_px);
        self.playing = playing;
        self.close_surface();
        let cmd = format_open_cmd(self.seq, self.side, playing, path);
        self.send_line(&cmd)
    }

    /// Gọi trên luồng giao diện: nếu tiến trình phụ đã gửi handle swap chain mới, tạo
    /// `ICompositionSurface` và `CompositionSurfaceBrush` rồi trả về `true`.
    pub fn poll_ready(&mut self, comp: &Compositor) -> bool {
        let taken = self.pending.lock().ok().and_then(|mut g| g.take());
        let Some((seq, raw_h, portrait)) = taken else {
            return false;
        };
        if seq != self.seq {
            return false;
        }
        let local_h = HANDLE(raw_h.as_raw_handle());
        let created = (|| -> windows::core::Result<(ICompositionSurface, CompositionSurfaceBrush)> {
            let interop: ICompositorInterop = comp.cast()?;
            // SAFETY: `local_h` là handle DirectComposition hợp lệ đã nhân bản sang tiến trình hiện tại.
            let surface = unsafe { interop.CreateCompositionSurfaceForHandle(local_h)? };
            let brush = comp.CreateSurfaceBrushWithSurface(&surface)?;
            brush.SetStretch(CompositionStretch::UniformToFill)?;
            brush.SetBitmapInterpolationMode(CompositionBitmapInterpolationMode::Linear)?;
            Ok((surface, brush))
        })();
        match created {
            Ok((surface, brush)) => {
                self.close_surface();
                self.surface = Some(surface);
                self.brush = Some(brush);
                self.portrait = portrait;
                true
            }
            Err(e) => {
                set_err(
                    &self.failed,
                    &self.last_error,
                    &format!("CreateCompositionSurfaceForHandle: {e}"),
                );
                false
            }
        }
    }

    pub fn portrait(&self) -> bool {
        self.portrait
    }

    pub fn brush(&self) -> Option<&CompositionSurfaceBrush> {
        if self.failed() {
            return None;
        }
        self.brush.as_ref()
    }

    pub fn ready(&self) -> bool {
        self.brush.is_some() && !self.failed()
    }

    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }

    pub fn last_error(&self) -> Option<String> {
        self.last_error.lock().ok().and_then(|g| g.clone())
    }

    pub fn set_playing(&mut self, playing: bool) {
        if self.playing == playing || self.failed() {
            return;
        }
        self.playing = playing;
        let _ = self.send_line(if playing { "play\n" } else { "pause\n" });
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Hỏi tiến trình phụ báo thời điểm phát hiện tại (dùng trong ví dụ kiểm tra).
    pub fn request_stat(&mut self) {
        let _ = self.send_line("stat\n");
    }

    pub fn last_stat(&self) -> Option<String> {
        self.last_stat.lock().ok().and_then(|g| g.clone())
    }

    /// Đọc RAM và thời gian CPU hiện tại của tiến trình phụ (dùng cho ví dụ đo).
    pub fn worker_stats(&self) -> Option<WorkerStats> {
        let h = HANDLE(self.child.as_raw_handle());
        let mut pmc = PROCESS_MEMORY_COUNTERS_EX {
            cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            ..Default::default()
        };
        // SAFETY: `h` là handle tiến trình con do chính tiến trình này tạo, `pmc` đúng cỡ struct.
        let mem_ok = unsafe {
            GetProcessMemoryInfo(
                h,
                &mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX as *mut _,
                pmc.cb,
            )
            .is_ok()
        };
        if !mem_ok {
            return None;
        }
        let (mut c, mut e, mut k, mut u) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        // SAFETY: `h` là handle tiến trình con hợp lệ.
        let _ = unsafe { GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u) };
        let to_u64 = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
        let cpu_ms = (to_u64(k) + to_u64(u)) as f64 / 10_000.0;
        Some(WorkerStats {
            pid: self.child.id(),
            private_bytes: pmc.PrivateUsage,
            working_set_bytes: pmc.WorkingSetSize,
            cpu_ms,
        })
    }

    fn send_line(&mut self, line: &str) -> bool {
        let Some(stdin) = self.stdin.as_mut() else {
            return false;
        };
        if stdin.write_all(line.as_bytes()).is_err() || stdin.flush().is_err() {
            self.failed.store(true, Ordering::Release);
            return false;
        }
        true
    }

    fn close_surface(&mut self) {
        if let Some(brush) = self.brush.take() {
            let _ = brush.Close();
        }
        self.surface = None;
    }
}

impl Drop for ArtPlayer {
    fn drop(&mut self) {
        if let Some(mut stdin) = self.stdin.take() {
            let _ = stdin.write_all(b"quit\n");
            let _ = stdin.flush();
        }
        self.close_surface();
        let deadline = Instant::now() + Duration::from_millis(200);
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(5)),
                _ => {
                    let _ = self.child.kill();
                    let _ = self.child.wait();
                    break;
                }
            }
        }
    }
}

fn set_err(failed: &AtomicBool, slot: &Mutex<Option<String>>, msg: &str) {
    if let Ok(mut g) = slot.lock()
        && g.is_none()
    {
        *g = Some(msg.to_string());
    }
    failed.store(true, Ordering::Release);
}

fn clamp_side(surface_px: f32) -> i32 {
    let px = (surface_px.clamp(64.0, 512.0).ceil() as i32 + 1) & !1;
    px.max(64)
}

fn format_open_cmd(seq: u64, side: i32, playing: bool, path: &Path) -> String {
    let play_flag = u8::from(playing);
    let clean = path.to_string_lossy().replace(['\r', '\n'], "");
    format!("open {seq} {side} {play_flag} {clean}\n")
}

fn parse_ready_line(line: &str) -> Option<(u64, usize, bool)> {
    let rest = line.strip_prefix("ready ")?;
    let mut parts = rest.split_whitespace();
    let seq: u64 = parts.next()?.parse().ok()?;
    let handle: usize = parts.next()?.parse().ok()?;
    Some((seq, handle, parts.next() == Some("portrait")))
}

fn attach_kill_on_close_job(child: &Child) -> Option<OwnedHandle> {
    let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: tạo Job Object vô danh và đặt cờ tắt tiến trình con khi handle job đóng.
    let job = unsafe {
        let h = CreateJobObjectW(None, None).ok()?;
        let owned = OwnedHandle::from_raw_handle(h.0);
        SetInformationJobObject(
            h,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const c_void,
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
        .ok()?;
        AssignProcessToJobObject(h, HANDLE(child.as_raw_handle())).ok()?;
        owned
    };
    Some(job)
}

fn dup_current_handle(src: HANDLE) -> windows::core::Result<OwnedHandle> {
    let mut out = HANDLE::default();
    // SAFETY: nhân bản handle tiến trình con trong chính tiến trình hiện tại để chia sẻ sang luồng IPC.
    unsafe {
        let me = GetCurrentProcess();
        DuplicateHandle(me, src, me, &mut out, 0, false, DUPLICATE_SAME_ACCESS)?;
        Ok(OwnedHandle::from_raw_handle(out.0))
    }
}

// ============================================================================
// Tiến trình phụ `--bia-dong`: `IMFMediaEngineEx` windowless swap chain (GPU)
// ============================================================================

const MF_VERSION: u32 = 0x0002_0070; // 131184
const MFSTARTUP_LITE: u32 = 1;
const MF_MEDIA_ENGINE_FORCEMUTE: u32 = 4;
const MF_MEDIA_ENGINE_REAL_TIME_MODE: u32 = 8;
const MF_MEDIA_ENGINE_DISABLE_LOCAL_PLUGINS: u32 = 16;

const MF_EVENT_ERROR: u32 = 5;
const MF_EVENT_LOADEDMETADATA: u32 = 10;
const MF_EVENT_LOADEDDATA: u32 = 11;
const MF_EVENT_PLAYING: u32 = 13;
const MF_EVENT_CANPLAY: u32 = 14;
const MF_EVENT_FORMATCHANGE: u32 = 1000;
const MF_EVENT_FIRSTFRAMEREADY: u32 = 1009;

const CLSID_MF_MEDIA_ENGINE_CLASS_FACTORY: GUID =
    GUID::from_u128(0xb44392da_499b_446b_a4cb_005fead0e6d5);
const IID_IUNKNOWN: GUID = GUID::from_u128(0x00000000_0000_0000_c000_000000000046);
const IID_IMF_MEDIA_ENGINE_CLASS_FACTORY: GUID =
    GUID::from_u128(0x4d645ace_26aa_4688_9be1_df3516990b93);
const IID_IMF_MEDIA_ENGINE_EX: GUID = GUID::from_u128(0x83015ead_b1e6_40d0_a98a_37145ffe1ad1);
const IID_IMF_MEDIA_ENGINE_NOTIFY: GUID = GUID::from_u128(0xfee7c112_e776_42b5_9bbf_0048524e2bd5);

const MF_MEDIA_ENGINE_CALLBACK: GUID = GUID::from_u128(0xc60381b8_83a4_41f8_a3d0_de05076849a9);
const MF_MEDIA_ENGINE_DXGI_MANAGER: GUID = GUID::from_u128(0x065702da_1094_486d_8617_ee7cc4ee4648);
const MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT: GUID =
    GUID::from_u128(0x5066893c_8cf9_42bc_8b8a_472212e52726);

#[repr(C)]
struct MfVideoNormalizedRect {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

#[repr(C)]
struct MfArgb {
    b: u8,
    g: u8,
    r: u8,
    a: u8,
}

// Bố cục vtable lấy nguyên từ `windows-0.101.0/.../MediaFoundation/mod.rs`.
#[repr(C)]
struct AttributesVtbl {
    base: IUnknown_Vtbl,
    _get_item: usize,
    _get_item_type: usize,
    _compare_item: usize,
    _compare: usize,
    _get_uint32: usize,
    _get_uint64: usize,
    _get_double: usize,
    _get_guid: usize,
    _get_string_length: usize,
    _get_string: usize,
    _get_allocated_string: usize,
    _get_blob_size: usize,
    _get_blob: usize,
    _get_allocated_blob: usize,
    _get_unknown: usize,
    _set_item: usize,
    _delete_item: usize,
    _delete_all_items: usize,
    set_uint32: unsafe extern "system" fn(*mut c_void, *const GUID, u32) -> HRESULT,
    _set_uint64: usize,
    _set_double: usize,
    _set_guid: usize,
    _set_string: usize,
    _set_blob: usize,
    set_unknown: unsafe extern "system" fn(*mut c_void, *const GUID, *mut c_void) -> HRESULT,
}

#[repr(C)]
struct DxgiManagerVtbl {
    base: IUnknown_Vtbl,
    _close_device_handle: usize,
    _get_video_service: usize,
    _lock_device: usize,
    _open_device_handle: usize,
    reset_device: unsafe extern "system" fn(*mut c_void, *mut c_void, u32) -> HRESULT,
}

#[repr(C)]
struct FactoryVtbl {
    base: IUnknown_Vtbl,
    create_instance:
        unsafe extern "system" fn(*mut c_void, u32, *mut c_void, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct MediaEngineVtbl {
    base: IUnknown_Vtbl,
    _get_error: usize,
    _set_error_code: usize,
    _set_source_elements: usize,
    set_source: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
    _get_current_source: usize,
    _get_network_state: usize,
    _get_preload: usize,
    _set_preload: usize,
    _get_buffered: usize,
    load: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    _can_play_type: usize,
    get_ready_state: unsafe extern "system" fn(*mut c_void) -> u16,
    _is_seeking: usize,
    get_current_time: unsafe extern "system" fn(*mut c_void) -> f64,
    _set_current_time: usize,
    _get_start_time: usize,
    _get_duration: usize,
    is_paused: unsafe extern "system" fn(*mut c_void) -> BOOL,
    _get_default_playback_rate: usize,
    _set_default_playback_rate: usize,
    _get_playback_rate: usize,
    _set_playback_rate: usize,
    _get_played: usize,
    _get_seekable: usize,
    _is_ended: usize,
    _get_auto_play: usize,
    set_auto_play: unsafe extern "system" fn(*mut c_void, BOOL) -> HRESULT,
    _get_loop: usize,
    set_loop: unsafe extern "system" fn(*mut c_void, BOOL) -> HRESULT,
    play: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    pause: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    _get_muted: usize,
    set_muted: unsafe extern "system" fn(*mut c_void, BOOL) -> HRESULT,
    _get_volume: usize,
    set_volume: unsafe extern "system" fn(*mut c_void, f64) -> HRESULT,
    _has_video: usize,
    _has_audio: usize,
    get_native_video_size: unsafe extern "system" fn(*mut c_void, *mut u32, *mut u32) -> HRESULT,
    _get_video_aspect_ratio: usize,
    shutdown: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    _transfer_video_frame: usize,
    _on_video_stream_tick: usize,
}

#[repr(C)]
struct MediaEngineExVtbl {
    base: MediaEngineVtbl,
    _set_source_from_byte_stream: usize,
    _get_statistics: usize,
    update_video_stream: unsafe extern "system" fn(
        *mut c_void,
        *const MfVideoNormalizedRect,
        *const RECT,
        *const MfArgb,
    ) -> HRESULT,
    _get_balance: usize,
    _set_balance: usize,
    _is_playback_rate_supported: usize,
    _frame_step: usize,
    _get_resource_characteristics: usize,
    _get_presentation_attribute: usize,
    _get_number_of_streams: usize,
    _get_stream_attribute: usize,
    _get_stream_selection: usize,
    _set_stream_selection: usize,
    _apply_stream_selections: usize,
    _is_protected: usize,
    _insert_video_effect: usize,
    _insert_audio_effect: usize,
    _remove_all_effects: usize,
    _set_timeline_marker_timer: usize,
    _get_timeline_marker_timer: usize,
    _cancel_timeline_marker_timer: usize,
    _is_stereo_3d: usize,
    _get_stereo_3d_frame_packing_mode: usize,
    _set_stereo_3d_frame_packing_mode: usize,
    _get_stereo_3d_render_mode: usize,
    _set_stereo_3d_render_mode: usize,
    enable_windowless_swapchain_mode: unsafe extern "system" fn(*mut c_void, BOOL) -> HRESULT,
    get_video_swapchain_handle: unsafe extern "system" fn(*mut c_void, *mut HANDLE) -> HRESULT,
    _enable_horizontal_mirror_mode: usize,
    _get_audio_stream_category: usize,
    _set_audio_stream_category: usize,
    _get_audio_endpoint_role: usize,
    _set_audio_endpoint_role: usize,
    _get_real_time_mode: usize,
    _set_real_time_mode: usize,
    _set_current_time_ex: usize,
    enable_time_update_timer: unsafe extern "system" fn(*mut c_void, BOOL) -> HRESULT,
}

#[repr(C)]
struct NotifyVtbl {
    base: IUnknown_Vtbl,
    event_notify: unsafe extern "system" fn(*mut c_void, u32, usize, u32) -> HRESULT,
}

#[repr(C)]
struct NotifyObj {
    vtbl: *const NotifyVtbl,
    refs: AtomicU32,
    tx: mpsc::Sender<WorkerMsg>,
}

static NOTIFY_VTBL: NotifyVtbl = NotifyVtbl {
    base: IUnknown_Vtbl {
        QueryInterface: notify_qi,
        AddRef: notify_add_ref,
        Release: notify_release,
    },
    event_notify: notify_event,
};

unsafe extern "system" fn notify_qi(
    this: *mut c_void,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() {
        return HRESULT(0x8000_4003u32 as i32);
    }
    // SAFETY: `riid` và `ppv` do COM truyền vào trong lời gọi `QueryInterface`.
    unsafe {
        if !riid.is_null() && (*riid == IID_IUNKNOWN || *riid == IID_IMF_MEDIA_ENGINE_NOTIFY) {
            *ppv = this;
            notify_add_ref(this);
            S_OK
        } else {
            *ppv = ptr::null_mut();
            E_NOINTERFACE
        }
    }
}

unsafe extern "system" fn notify_add_ref(this: *mut c_void) -> u32 {
    // SAFETY: `this` trỏ tới `NotifyObj` cấp phát bằng `Box::into_raw`.
    let obj = unsafe { &*(this as *const NotifyObj) };
    obj.refs.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn notify_release(this: *mut c_void) -> u32 {
    // SAFETY: `this` trỏ tới `NotifyObj` cấp phát bằng `Box::into_raw`; giải phóng đúng khi đếm về 0.
    let prev = unsafe { &*(this as *const NotifyObj) }.refs.fetch_sub(1, Ordering::Release);
    if prev == 1 {
        std::sync::atomic::fence(Ordering::Acquire);
        // SAFETY: tham chiếu cuối cùng vừa thả, độc quyền giải phóng `Box<NotifyObj>`.
        unsafe {
            drop(Box::from_raw(this as *mut NotifyObj));
        }
    }
    prev.saturating_sub(1)
}

unsafe extern "system" fn notify_event(
    this: *mut c_void,
    event: u32,
    param1: usize,
    param2: u32,
) -> HRESULT {
    // SAFETY: `this` là `NotifyObj` còn sống suốt vòng đời callback của Media Engine.
    let obj = unsafe { &*(this as *const NotifyObj) };
    let _ = obj.tx.send(WorkerMsg::MfEvent(event, param1, param2));
    S_OK
}

enum WorkerCmd {
    Open { seq: u64, side: i32, play: bool, path: String },
    Play,
    Pause,
    Stat,
    Quit,
}

enum WorkerMsg {
    Cmd(WorkerCmd),
    MfEvent(u32, usize, u32),
}

fn parse_worker_cmd(line: &str) -> Option<WorkerCmd> {
    let trimmed = line.trim();
    if trimmed == "play" {
        return Some(WorkerCmd::Play);
    }
    if trimmed == "pause" {
        return Some(WorkerCmd::Pause);
    }
    if trimmed == "stat" {
        return Some(WorkerCmd::Stat);
    }
    if trimmed == "quit" {
        return Some(WorkerCmd::Quit);
    }
    let rest = trimmed.strip_prefix("open ")?;
    let (seq_s, rest) = rest.split_once(' ')?;
    let (side_s, rest) = rest.split_once(' ')?;
    let (play_s, path_s) = rest.split_once(' ')?;
    let seq: u64 = seq_s.parse().ok()?;
    let side: i32 = side_s.parse().ok()?;
    let play = play_s != "0";
    if path_s.is_empty() {
        return None;
    }
    Some(WorkerCmd::Open { seq, side: side.clamp(64, 512), play, path: path_s.to_string() })
}

struct MfPlat {
    dll: HMODULE,
    shutdown: unsafe extern "system" fn() -> HRESULT,
    create_attributes: unsafe extern "system" fn(*mut *mut c_void, u32) -> HRESULT,
    create_dxgi_manager: unsafe extern "system" fn(*mut u32, *mut *mut c_void) -> HRESULT,
}

impl MfPlat {
    fn load() -> Result<Self, String> {
        type StartupFn = unsafe extern "system" fn(u32, u32) -> HRESULT;
        type ShutdownFn = unsafe extern "system" fn() -> HRESULT;
        type CreateAttrFn = unsafe extern "system" fn(*mut *mut c_void, u32) -> HRESULT;
        type CreateDxgiFn = unsafe extern "system" fn(*mut u32, *mut *mut c_void) -> HRESULT;
        // SAFETY: nạp `mfplat.dll` của hệ thống và tra cứu các hàm C ABI chuẩn của Media Foundation.
        unsafe {
            let dll = LoadLibraryW(w!("mfplat.dll")).map_err(|e| format!("LoadLibrary mfplat: {e}"))?;
            let get = |name| -> Result<*const c_void, String> {
                GetProcAddress(dll, name)
                    .map(|f| f as *const c_void)
                    .ok_or_else(|| "thiếu hàm trong mfplat.dll".to_string())
            };
            let startup: StartupFn = std::mem::transmute(get(s!("MFStartup"))?);
            let shutdown: ShutdownFn = std::mem::transmute(get(s!("MFShutdown"))?);
            let create_attributes: CreateAttrFn = std::mem::transmute(get(s!("MFCreateAttributes"))?);
            let create_dxgi_manager: CreateDxgiFn =
                std::mem::transmute(get(s!("MFCreateDXGIDeviceManager"))?);
            let hr = startup(MF_VERSION, MFSTARTUP_LITE);
            if hr.is_err() {
                let _ = FreeLibrary(dll);
                return Err(format!("MFStartup: 0x{:08X}", hr.0 as u32));
            }
            Ok(Self { dll, shutdown, create_attributes, create_dxgi_manager })
        }
    }
}

impl Drop for MfPlat {
    fn drop(&mut self) {
        // SAFETY: `MFStartup` đã thành công trên cùng thư viện `self.dll`.
        unsafe {
            let _ = (self.shutdown)();
            let _ = FreeLibrary(self.dll);
        }
    }
}

struct ComPtr(*mut c_void);

impl Drop for ComPtr {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` là con trỏ COM đang giữ 1 tham chiếu.
            unsafe {
                let _ = IUnknown::from_raw(self.0);
            }
            self.0 = ptr::null_mut();
        }
    }
}

fn create_d3d11_device(trace: bool) -> Result<ID3D11Device, String> {
    let levels = [
        D3D_FEATURE_LEVEL_11_1,
        D3D_FEATURE_LEVEL_11_0,
        D3D_FEATURE_LEVEL_10_1,
        D3D_FEATURE_LEVEL_10_0,
    ];
    let try_create = |adapter: Option<&IDXGIAdapter>,
                      driver: D3D_DRIVER_TYPE,
                      flags: D3D11_CREATE_DEVICE_FLAG|
     -> windows::core::Result<ID3D11Device> {
        let mut dev: Option<ID3D11Device> = None;
        // SAFETY: gọi `D3D11CreateDevice` với tham số hợp lệ, không giữ con trỏ ngoài vòng gọi.
        unsafe {
            D3D11CreateDevice(
                adapter,
                driver,
                HMODULE::default(),
                flags,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut dev),
                None,
                None,
            )?;
        }
        let device = dev.ok_or_else(|| windows::core::Error::from(HRESULT(0x8000_4005u32 as i32)))?;
        if let Ok(mt) = device.cast::<ID3D11Multithread>() {
            // SAFETY: bật bảo vệ đa luồng cho thiết bị D3D11 dùng chung với `IMFDXGIDeviceManager`.
            unsafe {
                let _ = mt.SetMultithreadProtected(true);
            }
        }
        Ok(device)
    };

    // Ưu tiên GPU tiết kiệm điện (iGPU đang vẽ màn hình) để tránh đánh thức dGPU (tốn ~600 ms và ~50 MB RAM driver).
    // SAFETY: gọi `CreateDXGIFactory1` và `EnumAdapterByGpuPreference` theo chuẩn DXGI 1.6.
    let low_power: Option<IDXGIAdapter> = unsafe {
        CreateDXGIFactory1::<IDXGIFactory6>()
            .ok()
            .and_then(|f| f.EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_MINIMUM_POWER).ok())
    };
    if let Some(ref adapter) = low_power {
        for (name, flags) in [
            ("igpu+video", D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT),
            ("igpu", D3D11_CREATE_DEVICE_BGRA_SUPPORT),
        ] {
            if let Ok(device) = try_create(Some(adapter), D3D_DRIVER_TYPE_UNKNOWN, flags) {
                if trace {
                    eprintln!("[worker] d3d11={name}");
                }
                return Ok(device);
            }
        }
    }

    let attempts: [(&str, D3D_DRIVER_TYPE, D3D11_CREATE_DEVICE_FLAG); 3] = [
        ("hw+video", D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT),
        ("hw", D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_BGRA_SUPPORT),
        ("warp", D3D_DRIVER_TYPE_WARP, D3D11_CREATE_DEVICE_BGRA_SUPPORT),
    ];
    let mut last_err = String::new();
    for (name, driver, flags) in attempts {
        match try_create(None, driver, flags) {
            Ok(device) => {
                if trace {
                    eprintln!("[worker] d3d11={name}");
                }
                return Ok(device);
            }
            Err(e) => last_err = format!("{e}"),
        }
    }
    Err(format!("D3D11CreateDevice: {last_err}"))
}

struct MediaEngineSession {
    _d3d: ID3D11Device,
    _dxgi_mgr: ComPtr,
    engine_ex: ComPtr,
    swapchain_handle: Option<HANDLE>,
}

impl MediaEngineSession {
    fn new(mf: &MfPlat, tx: mpsc::Sender<WorkerMsg>, trace: bool) -> Result<Self, String> {
        let t0 = Instant::now();
        let d3d = create_d3d11_device(trace)?;
        if trace {
            eprintln!("[worker] +d3d11={:.1}ms", t0.elapsed().as_secs_f64() * 1000.0);
        }
        let mut reset_token = 0u32;
        let mut mgr_raw = ptr::null_mut();
        // SAFETY: gọi `MFCreateDXGIDeviceManager` lấy `IMFDXGIDeviceManager` mới.
        let hr = unsafe { (mf.create_dxgi_manager)(&mut reset_token, &mut mgr_raw) };
        if hr.is_err() || mgr_raw.is_null() {
            return Err(format!("MFCreateDXGIDeviceManager: 0x{:08X}", hr.0 as u32));
        }
        let dxgi_mgr = ComPtr(mgr_raw);
        // SAFETY: `dxgi_mgr` là `IMFDXGIDeviceManager`, `d3d` là thiết bị D3D11 hợp lệ.
        let hr = unsafe {
            let vtbl = &*(*(dxgi_mgr.0 as *const *const DxgiManagerVtbl));
            (vtbl.reset_device)(dxgi_mgr.0, d3d.as_raw(), reset_token)
        };
        if hr.is_err() {
            return Err(format!("ResetDevice: 0x{:08X}", hr.0 as u32));
        }

        let mut attr_raw = ptr::null_mut();
        // SAFETY: tạo `IMFAttributes` với sức chứa ban đầu 4 phần tử.
        let hr = unsafe { (mf.create_attributes)(&mut attr_raw, 4) };
        if hr.is_err() || attr_raw.is_null() {
            return Err(format!("MFCreateAttributes: 0x{:08X}", hr.0 as u32));
        }
        let attrs = ComPtr(attr_raw);

        let notify_raw = Box::into_raw(Box::new(NotifyObj {
            vtbl: &NOTIFY_VTBL,
            refs: AtomicU32::new(1),
            tx,
        })) as *mut c_void;
        let notify = ComPtr(notify_raw);

        // SAFETY: `attrs` là `IMFAttributes`; `notify` và `dxgi_mgr` là đối tượng COM hợp lệ.
        unsafe {
            let vtbl = &*(*(attrs.0 as *const *const AttributesVtbl));
            let hr = (vtbl.set_unknown)(attrs.0, &MF_MEDIA_ENGINE_CALLBACK, notify.0);
            if hr.is_err() {
                return Err(format!("SetUnknown(CALLBACK): 0x{:08X}", hr.0 as u32));
            }
            let hr = (vtbl.set_unknown)(attrs.0, &MF_MEDIA_ENGINE_DXGI_MANAGER, dxgi_mgr.0);
            if hr.is_err() {
                return Err(format!("SetUnknown(DXGI_MANAGER): 0x{:08X}", hr.0 as u32));
            }
            let hr = (vtbl.set_uint32)(
                attrs.0,
                &MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
                DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32,
            );
            if hr.is_err() {
                return Err(format!("SetUINT32(OUTPUT_FORMAT): 0x{:08X}", hr.0 as u32));
            }
        }

        // SAFETY: khởi tạo `CLSID_MFMediaEngineClassFactory` trên COM MTA đã gọi `CoInitializeEx`.
        let factory_unk: IUnknown = unsafe {
            CoCreateInstance(&CLSID_MF_MEDIA_ENGINE_CLASS_FACTORY, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("CoCreateInstance(MediaEngineFactory): {e}"))?
        };
        let mut factory_raw = ptr::null_mut();
        // SAFETY: hỏi giao diện `IMFMediaEngineClassFactory` từ `factory_unk`.
        let hr = unsafe {
            factory_unk.query(&IID_IMF_MEDIA_ENGINE_CLASS_FACTORY, &mut factory_raw)
        };
        if hr.is_err() || factory_raw.is_null() {
            return Err(format!("QI(IMFMediaEngineClassFactory): 0x{:08X}", hr.0 as u32));
        }
        let factory = ComPtr(factory_raw);

        let mut engine_raw = ptr::null_mut();
        // SAFETY: `factory` là `IMFMediaEngineClassFactory`, `attrs` là `IMFAttributes`.
        let hr = unsafe {
            let vtbl = &*(*(factory.0 as *const *const FactoryVtbl));
            let flags = MF_MEDIA_ENGINE_FORCEMUTE
                | MF_MEDIA_ENGINE_REAL_TIME_MODE
                | MF_MEDIA_ENGINE_DISABLE_LOCAL_PLUGINS;
            (vtbl.create_instance)(factory.0, flags, attrs.0, &mut engine_raw)
        };
        if hr.is_err() || engine_raw.is_null() {
            return Err(format!("CreateInstance(MediaEngine): 0x{:08X}", hr.0 as u32));
        }
        let engine = ComPtr(engine_raw);

        let mut ex_raw = ptr::null_mut();
        // SAFETY: hỏi giao diện `IMFMediaEngineEx` từ `engine`.
        let hr = unsafe {
            let vtbl = &*(*(engine.0 as *const *const MediaEngineVtbl));
            (vtbl.base.QueryInterface)(engine.0, &IID_IMF_MEDIA_ENGINE_EX, &mut ex_raw)
        };
        if hr.is_err() || ex_raw.is_null() {
            return Err(format!("QI(IMFMediaEngineEx): 0x{:08X}", hr.0 as u32));
        }
        let engine_ex = ComPtr(ex_raw);

        // SAFETY: `engine_ex` là `IMFMediaEngineEx` hợp lệ; bật chế độ windowless swap chain, tắt tiếng, lặp.
        unsafe {
            let vtbl = &*(*(engine_ex.0 as *const *const MediaEngineExVtbl));
            let hr = (vtbl.enable_windowless_swapchain_mode)(engine_ex.0, BOOL(1));
            if hr.is_err() {
                return Err(format!("EnableWindowlessSwapchainMode: 0x{:08X}", hr.0 as u32));
            }
            let _ = (vtbl.base.set_muted)(engine_ex.0, BOOL(1));
            let _ = (vtbl.base.set_volume)(engine_ex.0, 0.0);
            let _ = (vtbl.base.set_loop)(engine_ex.0, BOOL(1));
            let _ = (vtbl.base.set_auto_play)(engine_ex.0, BOOL(0));
            let _ = (vtbl.enable_time_update_timer)(engine_ex.0, BOOL(0));
        }

        Ok(Self { _d3d: d3d, _dxgi_mgr: dxgi_mgr, engine_ex, swapchain_handle: None })
    }

    fn vtbl(&self) -> &MediaEngineExVtbl {
        // SAFETY: `self.engine_ex.0` luôn là con trỏ `IMFMediaEngineEx` hợp lệ suốt vòng đời session.
        unsafe { &*(*(self.engine_ex.0 as *const *const MediaEngineExVtbl)) }
    }

    fn set_source(&mut self, uri: &str, auto_play: bool) -> Result<(), String> {
        self.close_swapchain_handle();
        let bstr = BSTR::from(uri);
        // SAFETY: `bstr` là chuỗi BSTR hợp lệ còn sống suốt lời gọi `SetSource` (`SetSource` tự kích hoạt nạp).
        unsafe {
            let vtbl = self.vtbl();
            let _ = (vtbl.base.set_auto_play)(self.engine_ex.0, BOOL::from(auto_play));
            let hr = (vtbl.base.set_source)(self.engine_ex.0, bstr.as_ptr() as *mut c_void);
            if hr.is_err() {
                return Err(format!("SetSource: 0x{:08X}", hr.0 as u32));
            }
        }
        Ok(())
    }

    fn update_video_stream(&self, side: i32) -> Result<bool, String> {
        let (mut w, mut h) = (0, 0);
        // SAFETY: Máy phát còn sống và hai đầu ra u32 hợp lệ trong lời gọi.
        let hr = unsafe { (self.vtbl().base.get_native_video_size)(self.engine_ex.0, &mut w, &mut h) };
        let height = if hr.is_ok() && w > 0 && h > w {
            ((side as f64 * h as f64 / w as f64).min(768.0).round() as i32 + 1) & !1
        } else {
            side
        };
        let dst = RECT { left: 0, top: 0, right: side, bottom: height };
        // SAFETY: `dst` hợp lệ trong suốt lời gọi `UpdateVideoStream`; nguồn và viền dùng mặc định (null).
        let hr = unsafe {
            (self.vtbl().update_video_stream)(self.engine_ex.0, ptr::null(), &dst, ptr::null())
        };
        if hr.is_err() {
            return Err(format!("UpdateVideoStream: 0x{:08X}", hr.0 as u32));
        }
        Ok(height > side)
    }

    fn acquire_swapchain_handle(&mut self) -> Result<HANDLE, String> {
        let mut h = HANDLE::default();
        // SAFETY: gọi `GetVideoSwapchainHandle` sau khi đã bật windowless swap chain và `UpdateVideoStream`.
        let hr = unsafe { (self.vtbl().get_video_swapchain_handle)(self.engine_ex.0, &mut h) };
        if hr.is_err() || h.is_invalid() || h.0.is_null() {
            return Err(format!("GetVideoSwapchainHandle: 0x{:08X}", hr.0 as u32));
        }
        self.close_swapchain_handle();
        self.swapchain_handle = Some(h);
        Ok(h)
    }

    fn play(&self) {
        // SAFETY: `self.engine_ex` là `IMFMediaEngineEx` hợp lệ.
        unsafe {
            let _ = (self.vtbl().base.play)(self.engine_ex.0);
        }
    }

    fn pause(&self) {
        // SAFETY: `self.engine_ex` là `IMFMediaEngineEx` hợp lệ.
        unsafe {
            let _ = (self.vtbl().base.pause)(self.engine_ex.0);
        }
    }

    fn stat_line(&self) -> String {
        // SAFETY: `self.engine_ex` là `IMFMediaEngineEx` hợp lệ.
        unsafe {
            let vtbl = self.vtbl();
            let t = (vtbl.base.get_current_time)(self.engine_ex.0);
            let rs = (vtbl.base.get_ready_state)(self.engine_ex.0);
            let paused = (vtbl.base.is_paused)(self.engine_ex.0).as_bool();
            format!("stat {t:.3} {rs} {}\n", u8::from(paused))
        }
    }

    fn close_swapchain_handle(&mut self) {
        if let Some(h) = self.swapchain_handle.take() {
            // SAFETY: đóng handle do `GetVideoSwapchainHandle` cấp cho tiến trình phụ này.
            unsafe {
                let _ = CloseHandle(h);
            }
        }
    }
}

impl Drop for MediaEngineSession {
    fn drop(&mut self) {
        self.close_swapchain_handle();
        // SAFETY: gọi `Shutdown` trước khi thả `IMFMediaEngineEx` để dừng luồng giải mã sạch sẽ.
        unsafe {
            let _ = (self.vtbl().base.shutdown)(self.engine_ex.0);
        }
    }
}

/// Điểm vào của tiến trình phụ `pilune.exe --bia-dong`.
pub fn run_worker() -> ExitCode {
    let t_start = Instant::now();
    let trace = std::env::var_os("PILUNE_ART_TRACE").is_some();
    let mut out = io::stdout().lock();
    let emit = |out: &mut io::StdoutLock<'_>, line: &str| {
        let _ = out.write_all(line.as_bytes());
        let _ = out.flush();
    };

    // SAFETY: khởi tạo COM MTA cho tiến trình phụ giải mã Media Foundation.
    let com_ok = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };
    let mf = match MfPlat::load() {
        Ok(m) => m,
        Err(e) => {
            emit(&mut out, &format!("err 0 {e}\n"));
            if com_ok {
                // SAFETY: khớp với `CoInitializeEx` vừa thành công trên cùng luồng.
                unsafe { CoUninitialize() };
            }
            return ExitCode::FAILURE;
        }
    };
    if trace {
        eprintln!("[worker] +mf={:.1}ms", t_start.elapsed().as_secs_f64() * 1000.0);
    }

    let (tx, rx) = mpsc::channel::<WorkerMsg>();
    let mut session = match MediaEngineSession::new(&mf, tx.clone(), trace) {
        Ok(s) => s,
        Err(e) => {
            emit(&mut out, &format!("err 0 {e}\n"));
            drop(mf);
            if com_ok {
                // SAFETY: khớp với `CoInitializeEx` vừa thành công trên cùng luồng.
                unsafe { CoUninitialize() };
            }
            return ExitCode::FAILURE;
        }
    };
    if trace {
        eprintln!("[worker] +session={:.1}ms", t_start.elapsed().as_secs_f64() * 1000.0);
    }

    let mut cur_seq = 0u64;
    let mut cur_side = 130i32;
    let mut want_play = false;
    let mut portrait = None;
    let mut sent_ready = false;

    // Mở ngay file truyền qua dòng lệnh trước khi dựng luồng đọc stdin để rút ngắn độ trễ khung đầu.
    let cli_args: Vec<String> = std::env::args().collect();
    if let Some(pos) = cli_args.iter().position(|a| a == WORKER_ARG)
        && let (Some(side_s), Some(play_s), Some(path_s)) =
            (cli_args.get(pos + 1), cli_args.get(pos + 2), cli_args.get(pos + 3))
        && let Ok(side) = side_s.parse::<i32>()
    {
        cur_seq = 1;
        cur_side = side.clamp(64, 512);
        want_play = play_s != "0";
        let uri = path_to_file_uri(Path::new(path_s));
        if let Err(e) = session.set_source(&uri, want_play) {
            emit(&mut out, &format!("err {cur_seq} {e}\n"));
        }
    }

    // Luồng đọc lệnh từ stdin của tiến trình cha; ống đóng (cha chết) thì gửi `Quit`.
    let tx_in = tx;
    let _ = thread::Builder::new().name("bia-dong-stdin".into()).spawn(move || {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            let Ok(line) = line else {
                break;
            };
            if let Some(cmd) = parse_worker_cmd(&line) {
                let quit = matches!(cmd, WorkerCmd::Quit);
                let _ = tx_in.send(WorkerMsg::Cmd(cmd));
                if quit {
                    return;
                }
            }
        }
        let _ = tx_in.send(WorkerMsg::Cmd(WorkerCmd::Quit));
    });

    while let Ok(msg) = rx.recv() {
        match msg {
            WorkerMsg::Cmd(WorkerCmd::Quit) => break,
            WorkerMsg::Cmd(WorkerCmd::Play) => {
                want_play = true;
                session.play();
            }
            WorkerMsg::Cmd(WorkerCmd::Pause) => {
                want_play = false;
                session.pause();
            }
            WorkerMsg::Cmd(WorkerCmd::Stat) => {
                emit(&mut out, &session.stat_line());
            }
            WorkerMsg::Cmd(WorkerCmd::Open { seq, side, play, path }) => {
                cur_seq = seq;
                cur_side = side;
                want_play = play;
                portrait = None;
                sent_ready = false;
                let uri = path_to_file_uri(Path::new(&path));
                if let Err(e) = session.set_source(&uri, play) {
                    emit(&mut out, &format!("err {cur_seq} {e}\n"));
                }
            }
            WorkerMsg::MfEvent(ev, p1, p2) => {
                if trace {
                    eprintln!(
                        "[worker] t={:.1}ms ev={ev} p1={p1} p2={p2}",
                        t_start.elapsed().as_secs_f64() * 1000.0
                    );
                }
                match ev {
                MF_EVENT_ERROR => {
                    emit(&mut out, &format!("err {cur_seq} mf_error_{p1}_{p2}\n"));
                }
                MF_EVENT_LOADEDMETADATA | MF_EVENT_FORMATCHANGE => {
                    if cur_seq == 0 {
                        continue;
                    }
                    match session.update_video_stream(cur_side) {
                        Ok(value) => portrait = Some(value),
                        Err(e) => {
                            emit(&mut out, &format!("err {cur_seq} {e}\n"));
                            continue;
                        }
                    }
                    if want_play {
                        session.play();
                    }
                }
                MF_EVENT_FIRSTFRAMEREADY | MF_EVENT_LOADEDDATA | MF_EVENT_CANPLAY | MF_EVENT_PLAYING => {
                    if cur_seq == 0 {
                        continue;
                    }
                    if portrait.is_none() {
                        match session.update_video_stream(cur_side) {
                            Ok(value) => portrait = Some(value),
                            Err(e) => {
                                emit(&mut out, &format!("err {cur_seq} {e}\n"));
                                continue;
                            }
                        }
                    }
                    if want_play && matches!(ev, MF_EVENT_LOADEDDATA | MF_EVENT_CANPLAY) {
                        session.play();
                    }
                    // Chỉ gửi `ready` khi có khung hình đầu (`FIRSTFRAMEREADY`, hoặc `LOADEDDATA` nếu đang tạm dừng)
                    // để bảo đảm không nháy khung đen trước khi fade-in 300 ms.
                    let ready_now =
                        ev == MF_EVENT_FIRSTFRAMEREADY || (!want_play && ev == MF_EVENT_LOADEDDATA);
                    if ready_now && !sent_ready {
                        match session.acquire_swapchain_handle() {
                            Ok(h) => {
                                sent_ready = true;
                                let shape = if portrait == Some(true) {
                                    "portrait"
                                } else {
                                    "square"
                                };
                                emit(&mut out, &format!("ready {cur_seq} {} {shape}\n", h.0 as usize));
                            }
                            Err(e) => {
                                emit(&mut out, &format!("err {cur_seq} {e}\n"));
                            }
                        }
                    }
                }
                _ => {}
            }
            },
        }
    }

    drop(session);
    drop(mf);
    if com_ok {
        // SAFETY: khớp với `CoInitializeEx` ở đầu `run_worker`.
        unsafe { CoUninitialize() };
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ipc_protocol_lines_including_unicode_paths() {
        let p = Path::new(r"C:\Nhạc Việt\Đừng Làm Trái Tim Anh Đau (486).mp4");
        let line = format_open_cmd(7, 130, true, p);
        match parse_worker_cmd(&line) {
            Some(WorkerCmd::Open { seq, side, play, path }) => {
                assert_eq!(seq, 7);
                assert_eq!(side, 130);
                assert!(play);
                assert_eq!(path, r"C:\Nhạc Việt\Đừng Làm Trái Tim Anh Đau (486).mp4");
            }
            _ => panic!("phải phân tích được lệnh open"),
        }
        assert!(matches!(parse_worker_cmd("play\n"), Some(WorkerCmd::Play)));
        assert!(matches!(parse_worker_cmd("pause"), Some(WorkerCmd::Pause)));
        assert!(matches!(parse_worker_cmd("quit"), Some(WorkerCmd::Quit)));
        assert_eq!(parse_ready_line("ready 3 4096 square"), Some((3, 4096, false)));
        assert_eq!(parse_ready_line("ready 3 4096 portrait"), Some((3, 4096, true)));
        assert_eq!(parse_ready_line("err 3 bad"), None);
    }

    #[test]
    #[ignore = "khởi tạo Media Foundation thật, không mở file hoặc cửa sổ"]
    fn prepared_worker_exits_when_released() {
        use windows::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
        use windows::Win32::System::Threading::WaitForSingleObject;
        let mut player = ArtPlayer::prepare(|| {}).unwrap();
        let process = dup_current_handle(HANDLE(player.child.as_raw_handle())).unwrap();
        player.request_stat();
        let deadline = Instant::now() + Duration::from_secs(8);
        while player.last_stat().is_none() && Instant::now() < deadline && !player.failed() {
            thread::sleep(Duration::from_millis(10));
        }
        assert!(player.last_stat().is_some());
        // SAFETY: Bản sao handle tiến trình thuộc bài thử, còn sống sau khi bỏ bộ phát.
        let state = || unsafe { WaitForSingleObject(HANDLE(process.as_raw_handle()), 0) };
        assert_eq!(state(), WAIT_TIMEOUT);
        let start = Instant::now();
        drop(player);
        assert_eq!(state(), WAIT_OBJECT_0);
        eprintln!("Trả bộ giải mã mất {} ms", start.elapsed().as_millis());
    }

    #[test]
    fn clamps_surface_side_to_even_range() {
        assert_eq!(clamp_side(20.0), 64);
        assert_eq!(clamp_side(130.0), 130);
        assert_eq!(clamp_side(131.0), 132);
        assert_eq!(clamp_side(900.0), 512);
    }
}
