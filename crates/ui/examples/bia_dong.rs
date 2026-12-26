//! Chương trình đo và thử phát bìa album động: so sánh `MediaPlayer + GetSurface` (GPU/DWM)
//! với tự giải mã bằng `IMFSourceReader` (CPU), đồng thời kiểm tra không xuất hiện trong SMTC.
//!
//! Cửa sổ nhỏ, tắt tiếng, không giành tiêu điểm, tự thoát sau vài giây.

use std::ffi::c_void;
use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Foundation::Numerics::{Vector2, Vector3};
use windows::Foundation::{IPropertyValue, PropertyValue, Size, TypedEventHandler, Uri};
use windows::Graphics::Effects::{
    IGraphicsEffect, IGraphicsEffect_Impl, IGraphicsEffectSource, IGraphicsEffectSource_Impl,
};
use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as SessionManager;
use windows::Media::Core::MediaSource;
use windows::Media::Playback::{MediaPlaybackState, MediaPlayer};
use windows::System::DispatcherQueueController;
use windows::UI::Color as UiColor;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionBitmapInterpolationMode, CompositionBrush, CompositionEffectSourceParameter,
    CompositionStretch, Compositor, ContainerVisual,
};
use windows::Win32::Foundation::{E_INVALIDARG, FILETIME, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_IGNORE, D2D1_BORDER_MODE_HARD, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1GaussianBlur, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED,
    D2D1_GAUSSIANBLUR_PROP_BORDER_MODE, D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION,
    D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION, D2D1CreateFactory, ID2D1Factory1,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::HBRUSH;
use windows::Win32::System::Com::{
    COINIT_MULTITHREADED, CoFreeUnusedLibrariesEx, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::LibraryLoader::{
    GetModuleHandleW, GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    GRAPHICS_EFFECT_PROPERTY_MAPPING, GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT,
    IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl,
};
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
    RO_INIT_SINGLETHREADED, RoInitialize,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, KillTimer, MSG,
    PM_REMOVE, PeekMessageW, RegisterClassExW, SW_HIDE, SW_SHOWNOACTIVATE, SetTimer, ShowWindow,
    TranslateMessage, WM_TIMER, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{
    AgileReference, GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, Interface, PCSTR, PCWSTR, h,
    implement, w,
};

const WIN_CLASS: PCWSTR = w!("PiluneBiaDongBench");
const WIN_W: i32 = 438;
const WIN_H: i32 = 104;
const TIMER_STOP: usize = 1;
const TIMER_UPLOAD: usize = 2;

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct BlurEffect {
    name: Mutex<HSTRING>,
    blur: f32,
    source: AgileReference<IGraphicsEffectSource>,
}

impl IGraphicsEffectSource_Impl for BlurEffect_Impl {}

impl IGraphicsEffect_Impl for BlurEffect_Impl {
    fn Name(&self) -> windows::core::Result<HSTRING> {
        Ok(self.name.lock().unwrap().clone())
    }
    fn SetName(&self, name: &HSTRING) -> windows::core::Result<()> {
        *self.name.lock().unwrap() = name.clone();
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for BlurEffect_Impl {
    fn GetEffectId(&self) -> windows::core::Result<GUID> {
        Ok(CLSID_D2D1GaussianBlur)
    }
    fn GetNamedPropertyMapping(
        &self,
        name: &PCWSTR,
        index: *mut u32,
        mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> windows::core::Result<()> {
        if name.is_null() || index.is_null() || mapping.is_null() {
            return Err(E_INVALIDARG.into());
        }
        // SAFETY: `name` là chuỗi UTF-16 kết thúc NUL do Composition truyền vào.
        let prop = unsafe { name.to_string() }.unwrap_or_default();
        let idx = match prop.as_str() {
            "BlurAmount" => D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
            "Optimization" => D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION.0 as u32,
            "BorderMode" => D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
            _ => return Err(E_INVALIDARG.into()),
        };
        // SAFETY: Hai con trỏ đầu ra hợp lệ theo hợp đồng COM.
        unsafe {
            *index = idx;
            *mapping = GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT;
        }
        Ok(())
    }
    fn GetPropertyCount(&self) -> windows::core::Result<u32> {
        Ok(3)
    }
    fn GetProperty(&self, index: u32) -> windows::core::Result<IPropertyValue> {
        match index {
            0 => PropertyValue::CreateSingle(self.blur)?.cast(),
            1 => PropertyValue::CreateUInt32(D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED.0 as u32)?.cast(),
            2 => PropertyValue::CreateUInt32(D2D1_BORDER_MODE_HARD.0 as u32)?.cast(),
            _ => Err(E_INVALIDARG.into()),
        }
    }
    fn GetSource(&self, index: u32) -> windows::core::Result<IGraphicsEffectSource> {
        if index == 0 {
            self.source.resolve()
        } else {
            Err(E_INVALIDARG.into())
        }
    }
    fn GetSourceCount(&self) -> windows::core::Result<u32> {
        Ok(1)
    }
}

struct MemSnap {
    private_mb: f64,
    working_mb: f64,
}

fn memory_now() -> MemSnap {
    let mut mem = PROCESS_MEMORY_COUNTERS_EX {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    // SAFETY: `GetCurrentProcess` hợp lệ; `PROCESS_MEMORY_COUNTERS_EX` tương thích đầu struct với `PROCESS_MEMORY_COUNTERS`.
    let _ = unsafe {
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&raw mut mem).cast::<PROCESS_MEMORY_COUNTERS>(),
            mem.cb,
        )
    };
    MemSnap {
        private_mb: mem.PrivateUsage as f64 / (1024.0 * 1024.0),
        working_mb: mem.WorkingSetSize as f64 / (1024.0 * 1024.0),
    }
}

fn cpu_ms() -> f64 {
    let (mut c, mut e, mut k, mut u) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: Bốn con trỏ cục bộ hợp lệ.
    let _ = unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u) };
    let to_u64 = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    (to_u64(k) + to_u64(u)) as f64 / 10_000.0
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: Chuyển tiếp thông điệp Win32 chuẩn.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

struct BenchWin {
    _dq: Option<DispatcherQueueController>,
    hwnd: HWND,
    comp: Compositor,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
}

impl BenchWin {
    fn new() -> windows::core::Result<Self> {
        // SAFETY: Bật DPI aware và khởi tạo STA WinRT trên luồng chính.
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let _ = RoInitialize(RO_INIT_SINGLETHREADED);
        }
        // SAFETY: Tham số hợp lệ cho luồng STA hiện tại; nếu `Ui::new()` đã tạo rồi thì bỏ qua.
        let dq = unsafe {
            CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_STA,
            })
            .ok()
        };
        // SAFETY: Đăng ký lớp cửa sổ tĩnh.
        let hinst: HINSTANCE = unsafe { GetModuleHandleW(None)? }.into();
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst,
            hbrBackground: HBRUSH::default(),
            lpszClassName: WIN_CLASS,
            ..Default::default()
        };
        // SAFETY: `wc` có `cbSize` đúng.
        unsafe {
            RegisterClassExW(&wc);
        }
        // SAFETY: Cửa sổ không giành tiêu điểm, không thanh tác vụ.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                WIN_CLASS,
                w!("Pilune Bia Dong"),
                WS_POPUP,
                120,
                20,
                WIN_W,
                WIN_H,
                None,
                None,
                Some(hinst),
                None,
            )?
        };
        let comp = Compositor::new()?;
        let interop: ICompositorDesktopInterop = comp.cast()?;
        // SAFETY: `hwnd` hợp lệ thuộc chính luồng hiện tại.
        let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, false)? };
        let root = comp.CreateContainerVisual()?;
        root.SetSize(Vector2 { x: WIN_W as f32, y: WIN_H as f32 })?;
        target.SetRoot(&root)?;
        // SAFETY: Hiện cửa sổ mà không giành tiêu điểm.
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        Ok(Self { _dq: dq, hwnd, comp, _target: target, root })
    }

    fn wait_idle(&self, dur: Duration) {
        let ms = dur.as_millis().max(1) as u32;
        // SAFETY: Đặt hẹn giờ kết thúc vòng `GetMessageW` để không chiếm CPU khi rảnh.
        unsafe {
            let _ = SetTimer(Some(self.hwnd), TIMER_STOP, ms, None);
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                if msg.message == WM_TIMER && msg.hwnd == self.hwnd && msg.wParam.0 == TIMER_STOP {
                    let _ = KillTimer(Some(self.hwnd), TIMER_STOP);
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    fn pump_now(&self) {
        let mut msg = MSG::default();
        // SAFETY: Bơm hết thông điệp đang chờ trên luồng hiện tại.
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

impl Drop for BenchWin {
    fn drop(&mut self) {
        // SAFETY: Ẩn và huỷ cửa sổ do chính ví dụ tạo.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// Kiểm tra xem tiến trình này có lỡ xuất hiện thành phiên nhạc trong SMTC không.
/// Không đọc hay in tên bài hay app của người dùng.
fn smtc_has_self() -> Result<bool, String> {
    let mgr = SessionManager::RequestAsync()
        .map_err(|e| format!("SMTC RequestAsync: {e}"))?
        .join()
        .map_err(|e| format!("SMTC join: {e}"))?;
    let list = mgr.GetSessions().map_err(|e| format!("SMTC GetSessions: {e}"))?;
    let n = list.Size().unwrap_or(0);
    for i in 0..n {
        if let Ok(ses) = list.GetAt(i)
            && let Ok(id) = ses.SourceAppUserModelId()
        {
            let lower = id.to_string_lossy().to_ascii_lowercase();
            if lower.contains("bia_dong") || lower.contains("pilune") {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn path_to_file_uri(path: &Path) -> String {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let s = abs.to_string_lossy();
    let clean = s.strip_prefix(r"\\?\").unwrap_or(&s).replace('\\', "/");
    let mut out = String::from("file:///");
    for b in clean.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b':' | b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn bench_mediaplayer(mp4: &Path, secs: u64, surf_px: f32, cycles: usize) -> Result<(), String> {
    let _ui = pilune_ui::Ui::new().map_err(|e| format!("Ui::new: {e}"))?;
    let win = BenchWin::new().map_err(|e| format!("BenchWin: {e}"))?;
    // Nền đen cho cửa sổ ví dụ.
    let bg = win.comp.CreateSpriteVisual().map_err(|e| format!("{e}"))?;
    bg.SetSize(Vector2 { x: WIN_W as f32, y: WIN_H as f32 }).map_err(|e| format!("{e}"))?;
    let black = win
        .comp
        .CreateColorBrushWithColor(UiColor { A: 255, R: 18, G: 18, B: 22 })
        .map_err(|e| format!("{e}"))?;
    bg.SetBrush(&black).map_err(|e| format!("{e}"))?;
    win.root.Children().map_err(|e| format!("{e}"))?.InsertAtTop(&bg).map_err(|e| format!("{e}"))?;
    win.wait_idle(Duration::from_millis(500));

    let mem_base = memory_now();
    println!("=== MediaPlayer + GetSurface (surface={surf_px:.0}px, file={}) ===", mp4.file_name().unwrap_or_default().to_string_lossy());
    println!("Nen (Ui + Win): Private={:.2} MB | WS={:.2} MB", mem_base.private_mb, mem_base.working_mb);

    for cycle in 1..=cycles {
    let mem_c0 = memory_now();
    // Tạo MediaPlayer với CommandManager và SMTC tắt hẳn.
    let player = MediaPlayer::new().map_err(|e| format!("MediaPlayer::new: {e}"))?;
    player
        .CommandManager()
        .map_err(|e| format!("CommandManager: {e}"))?
        .SetIsEnabled(false)
        .map_err(|e| format!("CommandManager.SetIsEnabled: {e}"))?;
    if let Ok(smtc) = player.SystemMediaTransportControls() {
        let _ = smtc.SetIsEnabled(false);
    }
    player.SetIsMuted(true).map_err(|e| format!("SetIsMuted: {e}"))?;
    player.SetVolume(0.0).map_err(|e| format!("SetVolume: {e}"))?;
    player.SetIsLoopingEnabled(true).map_err(|e| format!("SetIsLoopingEnabled: {e}"))?;
    player.SetAutoPlay(true).map_err(|e| format!("SetAutoPlay: {e}"))?;
    player
        .SetSurfaceSize(Size { Width: surf_px, Height: surf_px })
        .map_err(|e| format!("SetSurfaceSize: {e}"))?;

    let opened = Arc::new(AtomicBool::new(false));
    let failed = Arc::new(AtomicBool::new(false));
    let opened_cb = opened.clone();
    let _tok_open = player
        .MediaOpened(&TypedEventHandler::new(move |_, _| {
            opened_cb.store(true, Ordering::Release);
            Ok(())
        }))
        .map_err(|e| format!("MediaOpened: {e}"))?;
    let failed_cb = failed.clone();
    let _tok_fail = player
        .MediaFailed(&TypedEventHandler::new(move |_, _| {
            failed_cb.store(true, Ordering::Release);
            Ok(())
        }))
        .map_err(|e| format!("MediaFailed: {e}"))?;

    let mp_surface = player.GetSurface(&win.comp).map_err(|e| format!("GetSurface: {e}"))?;
    let comp_surface = mp_surface.CompositionSurface().map_err(|e| format!("CompositionSurface: {e}"))?;

    // 1. Nền mờ bằng GaussianBlurEffect của Composition trên chính surface video.
    let bg_surf_brush = win
        .comp
        .CreateSurfaceBrushWithSurface(&comp_surface)
        .map_err(|e| format!("bg brush: {e}"))?;
    bg_surf_brush
        .SetStretch(CompositionStretch::UniformToFill)
        .map_err(|e| format!("{e}"))?;
    bg_surf_brush
        .SetBitmapInterpolationMode(CompositionBitmapInterpolationMode::Linear)
        .map_err(|e| format!("{e}"))?;

    let src_param = CompositionEffectSourceParameter::Create(h!("source")).map_err(|e| format!("{e}"))?;
    let src_iface: IGraphicsEffectSource = src_param.cast().map_err(|e| format!("{e}"))?;
    let blur_eff: IGraphicsEffect = BlurEffect {
        name: Mutex::new(HSTRING::from("ArtBlur")),
        blur: 24.0,
        source: AgileReference::new(&src_iface).map_err(|e| format!("{e}"))?,
    }
    .into();
    let factory = win.comp.CreateEffectFactory(&blur_eff).map_err(|e| format!("CreateEffectFactory: {e}"))?;
    let blur_brush = factory.CreateBrush().map_err(|e| format!("CreateBrush: {e}"))?;
    blur_brush
        .SetSourceParameter(h!("source"), &bg_surf_brush)
        .map_err(|e| format!("SetSourceParameter: {e}"))?;
    let blur_brush_base: CompositionBrush = blur_brush.cast().map_err(|e| format!("{e}"))?;

    let backdrop_vis = win.comp.CreateSpriteVisual().map_err(|e| format!("{e}"))?;
    backdrop_vis
        .SetSize(Vector2 { x: WIN_W as f32, y: WIN_H as f32 })
        .map_err(|e| format!("{e}"))?;
    backdrop_vis.SetBrush(&blur_brush_base).map_err(|e| format!("{e}"))?;
    backdrop_vis.SetOpacity(0.55).map_err(|e| format!("{e}"))?;
    win.root.Children().map_err(|e| format!("{e}"))?.InsertAtTop(&backdrop_vis).map_err(|e| format!("{e}"))?;

    // 2. Bìa vuông 65x65 bo góc 14 px.
    let cover_brush = win
        .comp
        .CreateSurfaceBrushWithSurface(&comp_surface)
        .map_err(|e| format!("cover brush: {e}"))?;
    cover_brush
        .SetStretch(CompositionStretch::UniformToFill)
        .map_err(|e| format!("{e}"))?;
    let cover_vis = win.comp.CreateSpriteVisual().map_err(|e| format!("{e}"))?;
    cover_vis.SetSize(Vector2 { x: 65.0, y: 65.0 }).map_err(|e| format!("{e}"))?;
    cover_vis.SetOffset(Vector3 { x: 18.0, y: 19.0, z: 0.0 }).map_err(|e| format!("{e}"))?;
    let geom = win.comp.CreateRoundedRectangleGeometry().map_err(|e| format!("{e}"))?;
    geom.SetSize(Vector2 { x: 65.0, y: 65.0 }).map_err(|e| format!("{e}"))?;
    geom.SetCornerRadius(Vector2 { x: 14.0, y: 14.0 }).map_err(|e| format!("{e}"))?;
    let clip = win.comp.CreateGeometricClipWithGeometry(&geom).map_err(|e| format!("{e}"))?;
    cover_vis.SetClip(&clip).map_err(|e| format!("{e}"))?;
    cover_vis.SetBrush(&cover_brush).map_err(|e| format!("{e}"))?;
    win.root.Children().map_err(|e| format!("{e}"))?.InsertAtTop(&cover_vis).map_err(|e| format!("{e}"))?;

    let uri_str = path_to_file_uri(mp4);
    let uri = Uri::CreateUri(&HSTRING::from(uri_str)).map_err(|e| format!("CreateUri: {e}"))?;
    let source = MediaSource::CreateFromUri(&uri).map_err(|e| format!("CreateFromUri: {e}"))?;
    player.SetSource(&source).map_err(|e| format!("SetSource: {e}"))?;
    player.Play().map_err(|e| format!("Play: {e}"))?;

    let wait_start = Instant::now();
    while !opened.load(Ordering::Acquire) && !failed.load(Ordering::Acquire) && wait_start.elapsed() < Duration::from_secs(4) {
        win.pump_now();
        std::thread::sleep(Duration::from_millis(10));
    }
    if failed.load(Ordering::Acquire) {
        return Err("MediaPlayer báo MediaFailed".into());
    }
    if !opened.load(Ordering::Acquire) {
        return Err("MediaPlayer không mở được clip trong 4 giây".into());
    }

    // Chờ ổn định 0,5 giây rồi đo trong `secs` giây.
    win.wait_idle(Duration::from_millis(500));
    let session = player.PlaybackSession().map_err(|e| format!("PlaybackSession: {e}"))?;
    let state = session.PlaybackState().unwrap_or(MediaPlaybackState::None);
    let vw = session.NaturalVideoWidth().unwrap_or(0);
    let vh = session.NaturalVideoHeight().unwrap_or(0);

    let smtc_self = smtc_has_self()?;

    let cpu0 = cpu_ms();
    let t0 = Instant::now();
    win.wait_idle(Duration::from_secs(secs));
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let cpu_delta = cpu_ms() - cpu0;
    let cpu_pct = (cpu_delta / elapsed_ms) * 100.0;
    let mem_play = memory_now();

    // Đóng hẳn bộ phát để đo RAM sau khi thả.
    let _ = player.Pause();
    let _ = player.SetSource(None::<&windows::Media::Playback::IMediaPlaybackSource>);
    let _ = win.root.Children().and_then(|c| c.Remove(&cover_vis));
    let _ = win.root.Children().and_then(|c| c.Remove(&backdrop_vis));
    let _ = cover_vis.SetBrush(None::<&CompositionBrush>);
    let _ = backdrop_vis.SetBrush(None::<&CompositionBrush>);
    let _ = cover_vis.Close();
    let _ = backdrop_vis.Close();
    let _ = cover_brush.Close();
    let _ = blur_brush_base.Close();
    let _ = bg_surf_brush.Close();
    let _ = mp_surface.Close();
    let _ = source.Close();
    let _ = player.Close();
    drop(cover_vis);
    drop(backdrop_vis);
    drop(cover_brush);
    drop(blur_brush_base);
    drop(blur_brush);
    drop(bg_surf_brush);
    drop(comp_surface);
    drop(mp_surface);
    drop(source);
    drop(player);

    win.wait_idle(Duration::from_millis(2000));
    let mem_after_2s = memory_now();
    // SAFETY: Giải phóng các thư viện COM không còn đối tượng nào tham chiếu.
    unsafe { CoFreeUnusedLibrariesEx(0, Some(0)) };
    win.wait_idle(Duration::from_millis(3000));
    let mem_after = memory_now();

    println!(
        "Vong {cycle}: Video={vw}x{vh}, state={}, SMTC_self={smtc_self}",
        state.0
    );
    println!(
        "  RAM Private: truoc={:.2} MB | dang_phat={:.2} MB ({:+.2} MB so truoc, {:+.2} MB so nen) | sau_2s={:.2} MB | sau_co_free={:.2} MB ({:+.2} MB so truoc)",
        mem_c0.private_mb,
        mem_play.private_mb,
        mem_play.private_mb - mem_c0.private_mb,
        mem_play.private_mb - mem_base.private_mb,
        mem_after_2s.private_mb,
        mem_after.private_mb,
        mem_after.private_mb - mem_c0.private_mb,
    );
    println!(
        "  RAM WS:      truoc={:.2} MB | dang_phat={:.2} MB ({:+.2} MB so truoc) | sau_dong={:.2} MB",
        mem_c0.working_mb,
        mem_play.working_mb,
        mem_play.working_mb - mem_c0.working_mb,
        mem_after.working_mb,
    );
    println!(
        "  CPU ({:.2}s): {:.2} ms ({:.2}% 1 nhan)",
        elapsed_ms / 1000.0,
        cpu_delta,
        cpu_pct
    );
    if smtc_self {
        return Err("LỖI: tiến trình xuất hiện trong SMTC!".into());
    }
    }
    Ok(())
}

// ---- Phần đo đối chứng: tự giải mã bằng IMFSourceReader (Media Foundation) ----

const MF_VERSION: u32 = 131_184;
const MF_SOURCE_READER_FIRST_VIDEO_STREAM: u32 = 0xFFFF_FFFC;
const MF_SOURCE_READERF_ENDOFSTREAM: u32 = 2;
const MF_MT_MAJOR_TYPE: GUID = GUID::from_u128(0x48eba18e_f8c9_4687_bf11_0a74c9f96a8f);
const MF_MT_SUBTYPE: GUID = GUID::from_u128(0xf7e34c9a_42e8_4714_b74b_cb29d72c35e5);
const MF_MT_FRAME_SIZE: GUID = GUID::from_u128(0x1652c33d_d6b2_4012_b834_72030849a37d);
const MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING: GUID =
    GUID::from_u128(0xfb394f3d_ccf1_42ee_bbb3_f9b845d5681d);
const MF_MEDIA_TYPE_VIDEO: GUID = GUID::from_u128(0x73646976_0000_0010_8000_00aa00389b71);
const MF_VIDEO_FORMAT_RGB32: GUID = GUID::from_u128(0x00000016_0000_0010_8000_00aa00389b71);

#[repr(C)]
struct AttributesVtbl {
    base: IUnknown_Vtbl,
    get_item: usize,
    get_item_type: usize,
    compare_item: usize,
    compare: usize,
    get_uint32: unsafe extern "system" fn(*mut c_void, *const GUID, *mut u32) -> HRESULT,
    get_uint64: unsafe extern "system" fn(*mut c_void, *const GUID, *mut u64) -> HRESULT,
    get_double: usize,
    get_guid: usize,
    get_string_len: usize,
    get_string: usize,
    get_alloc_string: usize,
    get_blob_size: usize,
    get_blob: usize,
    get_alloc_blob: usize,
    get_unknown: usize,
    set_item: usize,
    delete_item: usize,
    delete_all: usize,
    set_uint32: unsafe extern "system" fn(*mut c_void, *const GUID, u32) -> HRESULT,
    set_uint64: unsafe extern "system" fn(*mut c_void, *const GUID, u64) -> HRESULT,
    set_double: usize,
    set_guid: unsafe extern "system" fn(*mut c_void, *const GUID, *const GUID) -> HRESULT,
}

#[repr(C)]
struct SourceReaderVtbl {
    base: IUnknown_Vtbl,
    get_stream_sel: usize,
    set_stream_sel: usize,
    get_native_type: unsafe extern "system" fn(*mut c_void, u32, u32, *mut *mut c_void) -> HRESULT,
    get_current_type: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> HRESULT,
    set_current_type: unsafe extern "system" fn(*mut c_void, u32, *const u32, *mut c_void) -> HRESULT,
    set_current_pos: usize,
    read_sample: unsafe extern "system" fn(
        *mut c_void,
        u32,
        u32,
        *mut u32,
        *mut u32,
        *mut i64,
        *mut *mut c_void,
    ) -> HRESULT,
}

#[repr(C)]
struct SampleVtbl {
    base: AttributesVtbl,
    _pad_attr: [usize; 8],
    get_flags: usize,
    set_flags: usize,
    get_time: usize,
    set_time: usize,
    get_dur: usize,
    set_dur: usize,
    get_buf_count: usize,
    get_buf_by_idx: usize,
    convert_contiguous: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct BufferVtbl {
    base: IUnknown_Vtbl,
    lock: unsafe extern "system" fn(*mut c_void, *mut *mut u8, *mut u32, *mut u32) -> HRESULT,
    unlock: unsafe extern "system" fn(*mut c_void) -> HRESULT,
}

unsafe fn com_release(ptr: *mut c_void) {
    if !ptr.is_null() {
        // SAFETY: `ptr` là đối tượng COM hợp lệ kế thừa `IUnknown`.
        let unk = unsafe { IUnknown::from_raw(ptr) };
        drop(unk);
    }
}

struct SharedFrame {
    w: u32,
    h: u32,
    bgra: Vec<u8>,
    seq: u64,
}

fn bench_mfreader(mp4: &Path, secs: u64) -> Result<(), String> {
    let _ui = pilune_ui::Ui::new().map_err(|e| format!("Ui::new: {e}"))?;
    let win = BenchWin::new().map_err(|e| format!("BenchWin: {e}"))?;
    let bg = win.comp.CreateSpriteVisual().map_err(|e| format!("{e}"))?;
    bg.SetSize(Vector2 { x: WIN_W as f32, y: WIN_H as f32 }).map_err(|e| format!("{e}"))?;
    let black = win
        .comp
        .CreateColorBrushWithColor(UiColor { A: 255, R: 18, G: 18, B: 22 })
        .map_err(|e| format!("{e}"))?;
    bg.SetBrush(&black).map_err(|e| format!("{e}"))?;
    win.root.Children().map_err(|e| format!("{e}"))?.InsertAtTop(&bg).map_err(|e| format!("{e}"))?;
    win.wait_idle(Duration::from_millis(500));

    let mem_base = memory_now();

    let stop = Arc::new(AtomicBool::new(false));
    let decoded_frames = Arc::new(AtomicU64::new(0));
    let latest = Arc::new(Mutex::new(SharedFrame { w: 0, h: 0, bgra: Vec::new(), seq: 0 }));

    let path_w: Vec<u16> = mp4.to_string_lossy().encode_utf16().chain([0]).collect();
    let stop_bg = stop.clone();
    let count_bg = decoded_frames.clone();
    let latest_bg = latest.clone();

    let worker = std::thread::spawn(move || -> Result<(u32, u32), String> {
        type StartupFn = unsafe extern "system" fn(u32, u32) -> HRESULT;
        type ShutdownFn = unsafe extern "system" fn() -> HRESULT;
        type CreateAttrFn = unsafe extern "system" fn(*mut *mut c_void, u32) -> HRESULT;
        type CreateTypeFn = unsafe extern "system" fn(*mut *mut c_void) -> HRESULT;
        type CreateReaderFn =
            unsafe extern "system" fn(*const u16, *mut c_void, *mut *mut c_void) -> HRESULT;

        // SAFETY: Tải các DLL hệ thống Media Foundation từ System32 và tra tên hàm chuẩn.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let plat = LoadLibraryExW(w!("mfplat.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)
                .map_err(|e| format!("mfplat: {e}"))?;
            let rw = LoadLibraryExW(w!("mfreadwrite.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)
                .map_err(|e| format!("mfreadwrite: {e}"))?;
            let startup: StartupFn = std::mem::transmute(
                GetProcAddress(plat, PCSTR(c"MFStartup".as_ptr().cast())).ok_or("MFStartup")?,
            );
            let shutdown: ShutdownFn = std::mem::transmute(
                GetProcAddress(plat, PCSTR(c"MFShutdown".as_ptr().cast())).ok_or("MFShutdown")?,
            );
            let create_attr: CreateAttrFn = std::mem::transmute(
                GetProcAddress(plat, PCSTR(c"MFCreateAttributes".as_ptr().cast()))
                    .ok_or("MFCreateAttributes")?,
            );
            let create_type: CreateTypeFn = std::mem::transmute(
                GetProcAddress(plat, PCSTR(c"MFCreateMediaType".as_ptr().cast()))
                    .ok_or("MFCreateMediaType")?,
            );
            let create_reader: CreateReaderFn = std::mem::transmute(
                GetProcAddress(rw, PCSTR(c"MFCreateSourceReaderFromURL".as_ptr().cast()))
                    .ok_or("MFCreateSourceReaderFromURL")?,
            );

            startup(MF_VERSION, 0).ok().map_err(|e| format!("MFStartup: {e}"))?;
            let mut dim = (0u32, 0u32);

            while !stop_bg.load(Ordering::Acquire) {
                let mut attrs: *mut c_void = std::ptr::null_mut();
                create_attr(&mut attrs, 1).ok().map_err(|e| format!("CreateAttr: {e}"))?;
                let avt = &*(*(attrs as *const *const AttributesVtbl));
                let _ = (avt.set_uint32)(attrs, &MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1);

                let mut reader: *mut c_void = std::ptr::null_mut();
                let hr = create_reader(path_w.as_ptr(), attrs, &mut reader);
                com_release(attrs);
                hr.ok().map_err(|e| format!("CreateReader: {e}"))?;

                let rvt = &*(*(reader as *const *const SourceReaderVtbl));
                let mut mtype: *mut c_void = std::ptr::null_mut();
                create_type(&mut mtype).ok().map_err(|e| format!("CreateType: {e}"))?;
                let mvt = &*(*(mtype as *const *const AttributesVtbl));
                let _ = (mvt.set_guid)(mtype, &MF_MT_MAJOR_TYPE, &MF_MEDIA_TYPE_VIDEO);
                let _ = (mvt.set_guid)(mtype, &MF_MT_SUBTYPE, &MF_VIDEO_FORMAT_RGB32);
                let set_hr = (rvt.set_current_type)(
                    reader,
                    MF_SOURCE_READER_FIRST_VIDEO_STREAM,
                    std::ptr::null(),
                    mtype,
                );
                com_release(mtype);
                if set_hr.is_err() {
                    com_release(reader);
                    let _ = shutdown();
                    CoUninitialize();
                    return Err(format!("SetCurrentMediaType(RGB32) lỗi: {set_hr:?}"));
                }

                let mut cur_type: *mut c_void = std::ptr::null_mut();
                if (rvt.get_current_type)(reader, MF_SOURCE_READER_FIRST_VIDEO_STREAM, &mut cur_type).is_ok()
                    && !cur_type.is_null()
                {
                    let cvt = &*(*(cur_type as *const *const AttributesVtbl));
                    let mut packed = 0u64;
                    if (cvt.get_uint64)(cur_type, &MF_MT_FRAME_SIZE, &mut packed).is_ok() {
                        dim = ((packed >> 32) as u32, (packed & 0xFFFF_FFFF) as u32);
                    }
                    com_release(cur_type);
                }

                let mut base_pts: Option<i64> = None;
                let loop_start = Instant::now();
                while !stop_bg.load(Ordering::Acquire) {
                    let mut idx = 0u32;
                    let mut flags = 0u32;
                    let mut pts = 0i64;
                    let mut sample: *mut c_void = std::ptr::null_mut();
                    let rhr = (rvt.read_sample)(
                        reader,
                        MF_SOURCE_READER_FIRST_VIDEO_STREAM,
                        0,
                        &mut idx,
                        &mut flags,
                        &mut pts,
                        &mut sample,
                    );
                    if rhr.is_err() || (flags & MF_SOURCE_READERF_ENDOFSTREAM) != 0 {
                        com_release(sample);
                        break;
                    }
                    if sample.is_null() {
                        continue;
                    }
                    let bpts = *base_pts.get_or_insert(pts);
                    let target = loop_start + Duration::from_millis(((pts - bpts).max(0) / 10_000) as u64);
                    let now = Instant::now();
                    if target > now {
                        std::thread::sleep(target - now);
                    }
                    let svt = &*(*(sample as *const *const SampleVtbl));
                    let mut buf: *mut c_void = std::ptr::null_mut();
                    if (svt.convert_contiguous)(sample, &mut buf).is_ok() && !buf.is_null() {
                        let bvt = &*(*(buf as *const *const BufferVtbl));
                        let mut data: *mut u8 = std::ptr::null_mut();
                        let mut max_len = 0u32;
                        let mut cur_len = 0u32;
                        if (bvt.lock)(buf, &mut data, &mut max_len, &mut cur_len).is_ok() && !data.is_null() {
                            let need = (dim.0 as usize) * (dim.1 as usize) * 4;
                            let take = (cur_len as usize).min(need);
                            if take > 0 {
                                let slice = std::slice::from_raw_parts(data, take);
                                let mut lock = latest_bg.lock().unwrap();
                                lock.w = dim.0;
                                lock.h = dim.1;
                                lock.bgra.resize(take, 0);
                                lock.bgra.copy_from_slice(slice);
                                lock.seq += 1;
                                count_bg.fetch_add(1, Ordering::Relaxed);
                            }
                            let _ = (bvt.unlock)(buf);
                        }
                        com_release(buf);
                    }
                    com_release(sample);
                }
                com_release(reader);
            }
            let _ = shutdown();
            CoUninitialize();
            Ok(dim)
        }
    });

    // Chờ có khung đầu tiên.
    let wait0 = Instant::now();
    while decoded_frames.load(Ordering::Relaxed) == 0 && wait0.elapsed() < Duration::from_secs(4) {
        std::thread::sleep(Duration::from_millis(10));
    }
    if decoded_frames.load(Ordering::Relaxed) == 0 {
        stop.store(true, Ordering::Release);
        let _ = worker.join();
        return Err("IMFSourceReader không giải mã được khung nào".into());
    }

    // Dựng mặt vẽ D2D/Composition để đo luôn chi phí chép khung hình lên cửa sổ (30 khung/giây).
    let (w0, h0) = {
        let g = latest.lock().unwrap();
        (g.w.max(1), g.h.max(1))
    };
    // Tạo mặt vẽ kích thước 65x65 bằng CompositionDrawingSurface thông qua chính đường dẫn vẽ Direct2D WARP của Pilune.
    // SAFETY: Tạo D2D factory đơn luồng trên luồng UI hiện tại.
    let d2d: ID2D1Factory1 = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
        .map_err(|e| format!("D2D1CreateFactory: {e}"))?;
    let painter = pilune_ui::painter::WarpPainter::new(&win.comp, &d2d)
        .map_err(|e| format!("WarpPainter: {e}"))?;
    let (surface, sw, sh) = painter
        .paint_surface(65.0, 65.0, 0, 1.0, &|_| {})
        .map_err(|e| format!("paint_surface: {e}"))?;
    let brush = win.comp.CreateSurfaceBrushWithSurface(&surface).map_err(|e| format!("{e}"))?;
    let vis = win.comp.CreateSpriteVisual().map_err(|e| format!("{e}"))?;
    vis.SetSize(Vector2 { x: sw as f32, y: sh as f32 }).map_err(|e| format!("{e}"))?;
    vis.SetOffset(Vector3 { x: 18.0, y: 19.0, z: 0.0 }).map_err(|e| format!("{e}"))?;
    vis.SetBrush(&brush).map_err(|e| format!("{e}"))?;
    win.root.Children().map_err(|e| format!("{e}"))?.InsertAtTop(&vis).map_err(|e| format!("{e}"))?;

    // Đo trong `secs` giây, đẩy khung mới mỗi 33 ms như cách CPU-upload thật.
    let mut last_seq = 0u64;
    let mut uploads = 0u64;
    let cpu0 = cpu_ms();
    let t0 = Instant::now();
    // SAFETY: Đặt hai timer trên cửa sổ của chính ví dụ.
    unsafe {
        let _ = SetTimer(Some(win.hwnd), TIMER_UPLOAD, 33, None);
        let _ = SetTimer(Some(win.hwnd), TIMER_STOP, (secs * 1000) as u32, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_TIMER && msg.hwnd == win.hwnd {
                if msg.wParam.0 == TIMER_STOP {
                    let _ = KillTimer(Some(win.hwnd), TIMER_STOP);
                    let _ = KillTimer(Some(win.hwnd), TIMER_UPLOAD);
                    break;
                }
                if msg.wParam.0 == TIMER_UPLOAD {
                    let snap = {
                        let g = latest.lock().unwrap();
                        if g.seq != last_seq && !g.bgra.is_empty() {
                            last_seq = g.seq;
                            Some((g.w, g.h, g.bgra.clone()))
                        } else {
                            None
                        }
                    };
                    if let Some((fw, fh, bgra)) = snap {
                        let _ = painter.repaint_surface(&surface, 0, 1.0, &|rt| {
                            let props = D2D1_BITMAP_PROPERTIES {
                                pixelFormat: D2D1_PIXEL_FORMAT {
                                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                                },
                                dpiX: 96.0,
                                dpiY: 96.0,
                            };
                            // SAFETY: `bgra` dài đúng `fw * fh * 4` byte trong suốt lời gọi CreateBitmap và DrawBitmap.
                            if let Ok(bmp) = rt.CreateBitmap(
                                D2D_SIZE_U { width: fw, height: fh },
                                Some(bgra.as_ptr().cast()),
                                fw * 4,
                                &props,
                            ) {
                                let dst = D2D_RECT_F { left: 0.0, top: 0.0, right: 65.0, bottom: 65.0 };
                                rt.DrawBitmap(
                                    &bmp,
                                    Some(&dst),
                                    1.0,
                                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                                    None,
                                );
                            }
                        });
                        uploads += 1;
                    }
                }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let cpu_delta = cpu_ms() - cpu0;
    let cpu_pct = (cpu_delta / elapsed_ms) * 100.0;
    let mem_play = memory_now();

    stop.store(true, Ordering::Release);
    let _ = worker.join();
    let _ = win.root.Children().and_then(|c| c.Remove(&vis));
    let _ = vis.Close();
    let _ = brush.Close();
    let _ = surface.Close();
    latest.lock().unwrap().bgra.clear();
    latest.lock().unwrap().bgra.shrink_to_fit();

    win.wait_idle(Duration::from_millis(1500));
    let mem_after = memory_now();

    println!("=== IMFSourceReader (CPU decode + D2D upload) ===");
    println!("Video: {w0}x{h0}, frames_decoded={}, frames_uploaded={uploads}", decoded_frames.load(Ordering::Relaxed));
    println!(
        "RAM (Private): nen={:.2} MB | dang_phat={:.2} MB ({:+.2} MB) | sau_dong={:.2} MB ({:+.2} MB)",
        mem_base.private_mb,
        mem_play.private_mb,
        mem_play.private_mb - mem_base.private_mb,
        mem_after.private_mb,
        mem_after.private_mb - mem_base.private_mb
    );
    println!(
        "RAM (WorkingSet): nen={:.2} MB | dang_phat={:.2} MB ({:+.2} MB) | sau_dong={:.2} MB ({:+.2} MB)",
        mem_base.working_mb,
        mem_play.working_mb,
        mem_play.working_mb - mem_base.working_mb,
        mem_after.working_mb,
        mem_after.working_mb - mem_base.working_mb
    );
    println!(
        "CPU ({:.2}s): {:.2} ms ({:.2}% 1 nhan)",
        elapsed_ms / 1000.0,
        cpu_delta,
        cpu_pct
    );
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let mut mode = "mediaplayer".to_string();
    let mut secs = 5u64;
    let mut surf_px = 130.0f32;
    let mut cycles = 1usize;
    let mut file: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--mode" if i + 1 < args.len() => {
                mode = args[i + 1].clone();
                i += 2;
            }
            "--secs" if i + 1 < args.len() => {
                secs = args[i + 1].parse().unwrap_or(5);
                i += 2;
            }
            "--surf" if i + 1 < args.len() => {
                surf_px = args[i + 1].parse().unwrap_or(130.0);
                i += 2;
            }
            "--cycles" if i + 1 < args.len() => {
                cycles = args[i + 1].parse().unwrap_or(1);
                i += 2;
            }
            other => {
                file = Some(PathBuf::from(other));
                i += 1;
            }
        }
    }
    let Some(mp4) = file else {
        eprintln!("Cách dùng: bia_dong [--mode mediaplayer|mfreader] [--secs 5] [--surf 130] [--cycles 1] <file.mp4>");
        return ExitCode::FAILURE;
    };
    let res = match mode.as_str() {
        "mediaplayer" => bench_mediaplayer(&mp4, secs, surf_px, cycles),
        "mfreader" => bench_mfreader(&mp4, secs),
        other => Err(format!("Chế độ không hợp lệ: {other}")),
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("LỖI ({mode}): {e}");
            ExitCode::FAILURE
        }
    }
}
