//! Chương trình kiểm tra nguồn trạng thái máy (`Status`) và hình nền (`Wallpaper`).
//!
//! Chạy: `cargo run -p pilune-platform --example tinh -- --seconds 10`
//! Không in tên app, tên mạng hay đường dẫn người dùng; không thay đổi cài đặt thật của máy.

use std::collections::BTreeMap;
use std::env;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pilune_core::data::{Bitmap, Pic};
use pilune_core::msg::Event;
use pilune_platform::screens;
use pilune_platform::status::Status;
use pilune_platform::wallpaper::Wallpaper;
use pilune_platform::worker::Worker;
use windows::Win32::Foundation::{FILETIME, GENERIC_READ};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmapSource, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnLoad,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, KillTimer, MSG, PostQuitMessage, SetTimer,
};
use windows::core::{HSTRING, Interface};

fn parse_seconds() -> u64 {
    let args: Vec<String> = env::args().collect();
    args.iter()
        .position(|a| a == "--seconds")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(10)
        .max(2)
}

fn process_cpu_100ns() -> u64 {
    let (mut created, mut exited, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: Đọc thời gian CPU kernel+user của chính tiến trình thử này.
    if unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        )
    }
    .is_err()
    {
        return 0;
    }
    let to_u64 = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    to_u64(kernel).saturating_add(to_u64(user))
}

fn decode_wic(path: &Path, max: (u32, u32)) -> Option<Pic> {
    // SAFETY: Đảm bảo COM STA cho WIC trên luồng worker; khớp CoUninitialize khi xong.
    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let need_uninit = hr.is_ok();
    let res = (|| -> windows::core::Result<Pic> {
        // SAFETY: Tạo WIC factory và giải mã khung đầu thu nhỏ về cỡ `max` dạng 32bppPBGRA.
        unsafe {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let wide = HSTRING::from(path);
            let decoder = factory.CreateDecoderFromFilename(
                &wide,
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnLoad,
            )?;
            let frame = decoder.GetFrame(0)?;
            let (mut ow, mut oh) = (0u32, 0u32);
            frame.GetSize(&mut ow, &mut oh)?;
            let mw = if max.0 == 0 { u32::MAX } else { max.0 };
            let mh = if max.1 == 0 { u32::MAX } else { max.1 };
            let (dw, dh) = if ow > mw || oh > mh {
                let s = (f64::from(mw) / f64::from(ow)).min(f64::from(mh) / f64::from(oh));
                (((f64::from(ow) * s).round() as u32).max(1), ((f64::from(oh) * s).round() as u32).max(1))
            } else {
                (ow.max(1), oh.max(1))
            };
            let src: IWICBitmapSource = if (dw, dh) != (ow, oh) {
                let scaler = factory.CreateBitmapScaler()?;
                scaler.Initialize(&frame, dw, dh, WICBitmapInterpolationModeFant)?;
                scaler.cast()?
            } else {
                frame.cast()?
            };
            let conv = factory.CreateFormatConverter()?;
            conv.Initialize(
                &src,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            let stride = dw * 4;
            let mut px = vec![0u8; (stride * dh) as usize];
            conv.CopyPixels(std::ptr::null(), stride, &mut px)?;
            Ok(Pic(Arc::new(Bitmap { w: dw, h: dh, px })))
        }
    })()
    .ok();
    if need_uninit {
        // SAFETY: Khớp CoInitializeEx thành công ở trên.
        unsafe { CoUninitialize() };
    }
    res
}

fn simple_blur(src: &Pic) -> Pic {
    // Ảnh nền mờ tối giản cho chương trình thử (bản chính truyền `pilune_ui::paint::backdrop`).
    let w = src.0.w.clamp(1, 64);
    let h = src.0.h.clamp(1, 64);
    let mut px = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let sy = ((u64::from(y) * u64::from(src.0.h)) / u64::from(h)).min(u64::from(src.0.h - 1)) as u32;
        for x in 0..w {
            let sx = ((u64::from(x) * u64::from(src.0.w)) / u64::from(w)).min(u64::from(src.0.w - 1)) as u32;
            let si = ((sy * src.0.w + sx) * 4) as usize;
            let di = ((y * w + x) * 4) as usize;
            px[di..di + 4].copy_from_slice(&src.0.px[si..si + 4]);
        }
    }
    Pic(Arc::new(Bitmap { w, h, px }))
}

fn main() {
    let secs = parse_seconds();
    let worker = Worker::start();
    let screen_list = screens::screens().unwrap_or_default();
    println!("Màn hình: {}", screen_list.len());

    let counts = Arc::new(Mutex::new(BTreeMap::<&'static str, usize>::new()));
    let c_emit = counts.clone();
    let t_start = Instant::now();
    let emit = Arc::new(move |ev: Event| {
        let (kind, detail) = match &ev {
            Event::Clock(c) => (
                "Clock",
                format!(
                    "{:04}-{:02}-{:02} {:02}:{:02} wd={}",
                    c.year, c.month, c.day, c.hour, c.minute, c.weekday
                ),
            ),
            Event::Net(n) => ("Net", format!("{n:?}")),
            Event::Volume(v) => ("Volume", format!("{}% muted={}", v.level, v.muted)),
            Event::Battery(b) => ("Battery", format!("{b:?}")),
            // Không in tên app để giữ riêng tư.
            Event::Privacy(p) => (
                "Privacy",
                format!("mic={} camera={}", p.mic.len(), p.camera.len()),
            ),
            Event::Keyboard(k) => ("Keyboard", format!("{k:?}")),
            Event::Away(a) => ("Away", format!("{a}")),
            Event::ReducedMotion(r) => ("ReducedMotion", format!("{r}")),
            // Không in đường dẫn file hình nền.
            Event::Theme(mon, t) => (
                "Theme",
                format!(
                    "mon={mon} accent=#{:02x}{:02x}{:02x} backdrop={:?}",
                    t.accent.r,
                    t.accent.g,
                    t.accent.b,
                    t.backdrop.as_ref().map(|p| (p.0.w, p.0.h))
                ),
            ),
            _ => ("Other", String::new()),
        };
        *c_emit.lock().unwrap().entry(kind).or_insert(0) += 1;
        println!("[+{:>4}ms {kind}] {detail}", t_start.elapsed().as_millis());
    });

    let _status = Status::start(&worker, emit.clone());
    let _wallpaper = Wallpaper::start(&worker, &screen_list, decode_wic, simple_blur, emit);

    // Giai đoạn khởi động 1 giây để nhận đủ sự kiện đầu rồi mới đo CPU lúc rảnh.
    let warmup_ms = 1_000u32;
    let total_ms = (secs.saturating_mul(1_000)).min(u64::from(u32::MAX)) as u32;
    let idle_ms = total_ms.saturating_sub(warmup_ms).max(1_000);

    // SAFETY: Tạo bộ hẹn luồng để chuyển từ khởi động sang đo CPU rảnh, không cần tạo thêm cửa sổ.
    let t_warm = unsafe { SetTimer(None, 0, warmup_ms, None) };
    let mut t_end = 0usize;
    let mut cpu_idle_start: Option<u64> = None;
    let mut idle_started_at: Option<Instant> = None;

    let mut msg = MSG::default();
    // SAFETY: Vòng lặp tin Win32 chuẩn cho cửa sổ ẩn của Status và Wallpaper trên luồng chính.
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if msg.hwnd.0.is_null() && msg.message == windows::Win32::UI::WindowsAndMessaging::WM_TIMER {
                if msg.wParam.0 == t_warm {
                    let _ = KillTimer(None, t_warm);
                    cpu_idle_start = Some(process_cpu_100ns());
                    idle_started_at = Some(Instant::now());
                    t_end = SetTimer(None, 0, idle_ms, None);
                    continue;
                }
                if msg.wParam.0 == t_end {
                    let _ = KillTimer(None, t_end);
                    PostQuitMessage(0);
                    continue;
                }
            }
            DispatchMessageW(&msg);
        }
    }

    let cpu_idle_end = process_cpu_100ns();
    let idle_cpu_100ns = cpu_idle_start.map_or(0, |s| cpu_idle_end.saturating_sub(s));
    let idle_cpu_ms = idle_cpu_100ns / 10_000;
    let idle_elapsed = idle_started_at.map_or(Duration::ZERO, |t| t.elapsed());

    println!("--- Tổng kết ---");
    for (k, v) in counts.lock().unwrap().iter() {
        println!("{k}: {v}");
    }
    println!(
        "CPU lúc rảnh ({:.1}s): {} ms ({} us)",
        idle_elapsed.as_secs_f32(),
        idle_cpu_ms,
        idle_cpu_100ns / 10
    );
}
