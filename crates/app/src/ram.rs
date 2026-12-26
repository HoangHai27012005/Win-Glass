//! Bộ đếm theo byte, không thu nội dung hay tên đối tượng.
use pilune_core::{
    app::App,
    data::{ClipBody, Pic},
};
use windows::Win32::System::{
    Memory::{GetProcessHeap, HEAP_SUMMARY, HeapSummary},
    Threading::*,
};

/// Heap mặc định của tiến trình. Ba số 0 nếu hệ thống không trả được số liệu.
pub fn heap() -> [usize; 3] {
    let mut s = HEAP_SUMMARY {
        cb: size_of::<HEAP_SUMMARY>() as u32,
        ..Default::default()
    };
    // SAFETY: Heap mặc định tồn tại suốt tiến trình, s có đủ kích thước và chỉ ghi trong lời gọi.
    unsafe {
        if let Ok(h) = GetProcessHeap()
            && HeapSummary(h, 0, &mut s).as_bool()
        {
            return [s.cbAllocated, s.cbCommitted, s.cbReserved];
        }
    }
    [0; 3]
}

pub(crate) fn due(now: u64, next: &mut u64) -> bool {
    if now < *next {
        return false;
    }
    *next = now + 30 * 60_000;
    true
}

pub(crate) fn images(app: &App) -> [usize; 7] {
    let mut seen = std::collections::HashSet::new();
    let mut bytes = |p: &Pic| {
        if seen.insert(std::sync::Arc::as_ptr(&p.0)) {
            p.0.px.capacity()
        } else {
            0
        }
    };
    let c = &app.coding;
    [
        app.apps
            .iter()
            .filter_map(|a| a.icon.as_ref())
            .chain(app.custom_icons.values())
            .map(&mut bytes)
            .sum(),
        app.start.icons.values().map(&mut bytes).sum(),
        app.media
            .as_ref()
            .and_then(|m| m.cover.as_ref())
            .map_or(0, &mut bytes),
        c.walls
            .iter()
            .flat_map(|w| &w.list)
            .filter_map(|w| w.thumb.as_ref())
            .chain(app.themes.iter().flat_map(|t| {
                t.backdrop
                    .iter()
                    .chain(&t.thumb)
                    .chain(t.strip.iter().flatten())
            }))
            .map(&mut bytes)
            .sum(),
        c.clips
            .iter()
            .filter_map(|clip| clip.thumb.as_ref())
            .map(&mut bytes)
            .sum(),
        app.notices
            .iter()
            .filter_map(|n| n.icon.as_ref())
            .map(&mut bytes)
            .sum(),
        app.snap_history
            .iter()
            .filter_map(|h| h.thumb.as_ref())
            .map(&mut bytes)
            .sum::<usize>()
            + match c.clip_ui.preview.as_ref().and_then(|p| p.body.as_ref()) {
                Some(ClipBody::Image(pic)) => bytes(pic),
                _ => 0,
            },
    ]
}

pub(crate) fn line(
    [icons, start, cover, walls, thumbs, notices, preview]: [usize; 7],
    raw: usize,
    layers: usize,
    text: usize,
) -> String {
    let private = pilune_platform::snap::process_memory_bytes().0;
    let [used, committed, reserved] = heap();
    let mut handles = 0;
    // SAFETY: Handle giả của tiến trình hiện tại và con trỏ đầu ra hợp lệ.
    let (gdi, user) = unsafe {
        let h = GetCurrentProcess();
        let _ = GetProcessHandleCount(h, &mut handles);
        (
            GetGuiResources(h, GR_GDIOBJECTS),
            GetGuiResources(h, GR_USEROBJECTS),
        )
    };
    format!(
        "{private} {used} {committed} {reserved} {handles} {gdi} {user} {icons} {start} {cover} {walls} {thumbs} {raw} {notices} {preview} {layers} {text}"
    )
}

#[test]
fn ram_summary_and_deadline() {
    let [used, committed, reserved] = heap();
    assert!(used > 0 && used <= committed && committed <= reserved);
    let mut next = 60_000;
    assert!(!due(59_999, &mut next));
    assert!(due(60_000, &mut next));
    assert!(!due(1_859_999, &mut next));
    assert!(due(1_860_000, &mut next));
}
