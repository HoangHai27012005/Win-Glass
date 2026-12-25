//! Nguồn thùng rác: hỏi 30 giây một lần bằng `SHQueryRecycleBinW`, mở và dọn theo yêu cầu.

use pilune_core::msg::{Emit, Event};
use pilune_core::widget::Data as WidgetData;
use pilune_core::widget::machine::{BinInfo, Data};
use windows::Win32::UI::Shell::{
    SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHEmptyRecycleBinW, SHQUERYRBINFO, SHQueryRecycleBinW,
    ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

use super::{Ctx, Source};
use crate::worker::{self, PollHandle, Worker};

/// 15 nhịp × 2 giây = 30 giây.
const EVERY_TICKS: u32 = 15;

struct BinSource {
    _poll: PollHandle,
}

impl Source for BinSource {}

pub(super) fn start(ctx: &Ctx) -> Box<dyn Source> {
    let emit = ctx.emit.clone();
    let mut last: Option<BinInfo> = None;
    let poll = ctx.worker.every(EVERY_TICKS, move || {
        if let Some(info) = read_bin()
            && last != Some(info)
        {
            last = Some(info);
            emit(Event::Widget(WidgetData::Machine(Data::Bin(info))));
        }
    });
    Box::new(BinSource { _poll: poll })
}

pub(super) fn open() {
    worker::aside(|| {
        // SAFETY: Chuỗi tĩnh UTF-16 kết thúc NUL hợp lệ suốt lời gọi mở thư mục Thùng rác.
        unsafe {
            ShellExecuteW(None, w!("open"), w!("shell:RecycleBinFolder"), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
        }
    });
}

pub(super) fn empty(worker: &Worker, emit: Emit) {
    worker.slow(move || {
        clear();
        if let Some(info) = read_bin() {
            emit(Event::Widget(WidgetData::Machine(Data::Bin(info))));
        }
    });
}

pub(crate) fn clear() {
    let _com = crate::icons::ComGuard::init();
    // SAFETY: Người dùng đã bấm xác nhận hai lần trong 3 giây; `PCWSTR::null()` dọn thùng rác của mọi ổ.
    unsafe {
        let _ = SHEmptyRecycleBinW(None, PCWSTR::null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND);
    }
}

pub(crate) fn read_bin() -> Option<BinInfo> {
    let mut info = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    // SAFETY: `cbSize` khớp cấu trúc `SHQUERYRBINFO`; `PCWSTR::null()` hỏi tổng mọi ổ.
    unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info) }.ok()?;
    Some(BinInfo { items: info.i64NumItems.max(0) as u64, bytes: info.i64Size.max(0) as u64 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_recycle_bin_without_mutating() {
        assert!(read_bin().is_some(), "SHQueryRecycleBinW phải đọc được");
    }
}
