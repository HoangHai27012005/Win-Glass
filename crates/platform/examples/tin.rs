//! Theo dõi nhạc và thông báo trong một khoảng thời gian; chỉ in số lượng, độ trễ và độ dài chữ.

use std::ptr;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use pilune_core::data::{Bitmap, Pic};
use pilune_core::msg::{Emit, Event};
use pilune_platform::media::MediaSource;
use pilune_platform::notices::Notices;
use pilune_platform::worker::Worker;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmapSource, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnLoad,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::Interface;

fn parse_seconds() -> u64 {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == "--seconds")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(20)
}

fn decode_cover(bytes: &[u8], slot: u32) -> Option<Pic> {
    if bytes.is_empty() || slot == 0 {
        return None;
    }
    // SAFETY: Luồng `MediaSource` đã `RoInitialize(RO_INIT_MULTITHREADED)`; WIC hỗ trợ MTA.
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = SHCreateMemStream(Some(bytes))?;
        let decoder = wic
            .CreateDecoderFromStream(&stream, ptr::null(), WICDecodeMetadataCacheOnLoad)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let converter = wic.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &frame,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .ok()?;
        let mut w = 0u32;
        let mut h = 0u32;
        converter.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 || w > 4096 || h > 4096 {
            return None;
        }
        let (dst_w, dst_h, source): (u32, u32, IWICBitmapSource) = if w > slot || h > slot {
            let (dw, dh) = if w >= h {
                (
                    slot,
                    ((h as f32 * slot as f32 / w as f32).round() as u32).clamp(1, slot),
                )
            } else {
                (
                    ((w as f32 * slot as f32 / h as f32).round() as u32).clamp(1, slot),
                    slot,
                )
            };
            let scaler = wic.CreateBitmapScaler().ok()?;
            scaler
                .Initialize(&converter, dw, dh, WICBitmapInterpolationModeFant)
                .ok()?;
            (dw, dh, scaler.cast().ok()?)
        } else {
            (w, h, converter.cast().ok()?)
        };
        let stride = dst_w.checked_mul(4)?;
        let len = (stride as usize).checked_mul(dst_h as usize)?;
        let mut px = vec![0u8; len];
        source.CopyPixels(ptr::null(), stride, &mut px).ok()?;
        Some(Pic(Arc::new(Bitmap {
            w: dst_w,
            h: dst_h,
            px,
        })))
    }
}

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn main() {
    let seconds = parse_seconds();
    let start = Instant::now();
    let deadline = start + Duration::from_secs(seconds);

    let (tx, rx) = mpsc::channel::<(Instant, Event)>();
    let emit: Emit = Arc::new(move |ev| {
        let _ = tx.send((Instant::now(), ev));
    });

    let worker = Worker::start();
    let media = MediaSource::start(emit.clone(), decode_cover);
    let notices = Notices::start(&worker, None, emit);

    let mut media_events = 0u32;
    let mut notices_events = 0u32;
    let mut notice_events = 0u32;

    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        match rx.recv_timeout(deadline - now) {
            Ok((at, Event::Media(None))) => {
                media_events += 1;
                println!(
                    "t={}ms media=none",
                    at.saturating_duration_since(start).as_millis()
                );
            }
            Ok((at, Event::Media(Some(m)))) => {
                media_events += 1;
                let cover = match &m.cover {
                    Some(p) => format!("{}x{}", p.0.w, p.0.h),
                    None => "none".into(),
                };
                println!(
                    "t={}ms media playing={} title_len={} artist_len={} pos={}ms len={}ms cover={} prev={} next={}",
                    at.saturating_duration_since(start).as_millis(),
                    m.playing,
                    m.title.chars().count(),
                    m.artist.chars().count(),
                    m.position,
                    m.length,
                    cover,
                    m.can_prev,
                    m.can_next,
                );
            }
            Ok((at, Event::Notices(list))) => {
                notices_events += 1;
                let icons = list.iter().filter(|n| n.icon.is_some()).count();
                let max_title = list
                    .iter()
                    .map(|n| n.title.chars().count())
                    .max()
                    .unwrap_or(0);
                let max_body = list
                    .iter()
                    .map(|n| n.body.chars().count())
                    .max()
                    .unwrap_or(0);
                println!(
                    "t={}ms notices count={} icons={} max_title_len={} max_body_len={}",
                    at.saturating_duration_since(start).as_millis(),
                    list.len(),
                    icons,
                    max_title,
                    max_body,
                );
            }
            Ok((at, Event::Notice(n))) => {
                notice_events += 1;
                let age_s = now_unix_secs().saturating_sub(n.at);
                println!(
                    "t={}ms notice id={} age={}s title_len={} body_len={} app_len={} icon={}",
                    at.saturating_duration_since(start).as_millis(),
                    n.id,
                    age_s,
                    n.title.chars().count(),
                    n.body.chars().count(),
                    n.app.chars().count(),
                    n.icon.is_some(),
                );
            }
            Ok(_) => {}
            Err(mpsc::RecvTimeoutError::Timeout) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                break;
            }
        }
    }

    drop(notices);
    drop(media);
    println!(
        "done elapsed={}ms media_events={} notices_events={} notice_events={}",
        start.elapsed().as_millis(),
        media_events,
        notices_events,
        notice_events,
    );
}
