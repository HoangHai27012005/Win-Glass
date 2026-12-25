//! Đổi `HICON` / `HBITMAP` sang `Pic` (BGRA nhân sẵn alpha) và lấy icon thật của ứng dụng.

use std::cell::Cell;
use std::ffi::c_void;
use std::mem::size_of;
use std::path::Path;
use std::sync::{Arc, Mutex};

use pilune_core::data::{Bitmap, Pic};
use windows::Win32::Foundation::{HWND, LPARAM, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDIBits, GetObjectW, HBITMAP, HDC, HGDIOBJ,
};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    ExtractIconExW, IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY,
    SIIGBF_RESIZETOFIT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, GCLP_HICON, GCLP_HICONSM, GetClassLongPtrW, GetIconInfo, HICON, ICON_BIG,
    ICON_SMALL, ICON_SMALL2, ICONINFO, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_GETICON,
};
use windows::core::PCWSTR;

const MAX_ICON_SIDE: u32 = 4096;

/// Khởi tạo COM STA trong phạm vi gọi hiện tại và dọn sạch khi thoát nếu chính nó vừa khởi tạo.
pub(crate) struct ComGuard {
    uninit: bool,
}

impl ComGuard {
    pub(crate) fn init() -> Self {
        // SAFETY: Khởi tạo COM STA trên luồng hiện tại; nếu luồng đã ở chế độ MTA (RPC_E_CHANGED_MODE) thì bỏ qua CoUninitialize.
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        Self { uninit: hr.is_ok() }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.uninit {
            // SAFETY: Khớp 1-1 với lời gọi CoInitializeEx đã trả về S_OK hoặc S_FALSE trên cùng luồng.
            unsafe { CoUninitialize() };
        }
    }
}

thread_local! {
    static WORKER_COM_READY: Cell<bool> = const { Cell::new(false) };
}

/// Khởi tạo COM STA đúng một lần cho luồng nền dùng chung để tránh dựng/huỷ COM lặp lại mỗi việc.
pub(crate) fn ensure_worker_com() {
    WORKER_COM_READY.with(|ready| {
        if !ready.get() {
            // SAFETY: Luồng nền `Worker` sống suốt tiến trình; khởi tạo COM STA một lần giúp giữ ấm cache Shell.
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
            ready.set(true);
        }
    });
}

pub(crate) fn encode_wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(crate) fn looks_like_path(id: &str) -> bool {
    let bytes = id.as_bytes();
    id.contains('\\')
        || id.contains('/')
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
}

struct OwnedBitmap(HBITMAP);

impl Drop for OwnedBitmap {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            // SAFETY: HBITMAP thuộc sở hữu riêng của OwnedBitmap.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(self.0.0));
            }
        }
    }
}

struct OwnedDc(HDC);

impl Drop for OwnedDc {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            // SAFETY: Memory DC tạo bởi CreateCompatibleDC, giải phóng bằng DeleteDC.
            unsafe {
                let _ = DeleteDC(self.0);
            }
        }
    }
}

struct OwnedIcon(HICON);

impl Drop for OwnedIcon {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            // SAFETY: HICON do ExtractIconExW cấp phát riêng cho OwnedIcon.
            unsafe {
                let _ = DestroyIcon(self.0);
            }
        }
    }
}

fn bitmap_dims(hbm: HBITMAP) -> Option<(u32, u32)> {
    let mut bm = BITMAP::default();
    // SAFETY: Truyền đúng kích thước struct BITMAP để đọc thông tin chiều rộng/cao của HBITMAP hợp lệ.
    let got = unsafe {
        GetObjectW(
            HGDIOBJ(hbm.0),
            size_of::<BITMAP>() as i32,
            Some((&raw mut bm).cast()),
        )
    };
    if got == 0 || bm.bmWidth <= 0 || bm.bmHeight == 0 {
        return None;
    }
    let w = bm.bmWidth as u32;
    let h = bm.bmHeight.unsigned_abs();
    if w == 0 || h == 0 || w > MAX_ICON_SIDE || h > MAX_ICON_SIDE {
        return None;
    }
    Some((w, h))
}

fn read_dib_top_down(hbm: HBITMAP, w: u32, h: u32) -> Option<Vec<u8>> {
    let byte_len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
    // SAFETY: Tạo memory DC tương thích với màn hình để gọi GetDIBits.
    let dc = OwnedDc(unsafe { CreateCompatibleDC(None) });
    if dc.0.0.is_null() {
        return None;
    }
    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            // Âm để nhận ảnh theo thứ tự từ trên xuống khớp Direct2D.
            biHeight: -(h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut px = vec![0u8; byte_len];
    // SAFETY: Bộ đệm px có đúng w * h * 4 byte cho định dạng 32-bpp BGRA top-down.
    let lines = unsafe {
        GetDIBits(
            dc.0,
            hbm,
            0,
            h,
            Some(px.as_mut_ptr().cast()),
            &mut bmi,
            DIB_RGB_COLORS,
        )
    };
    (lines > 0).then_some(px)
}

fn premultiply_bgra(px: &mut [u8]) {
    for c in px.as_chunks_mut::<4>().0 {
        let a = u16::from(c[3]);
        if a == 0 {
            c[0] = 0;
            c[1] = 0;
            c[2] = 0;
        } else if a < 255 {
            c[0] = ((u16::from(c[0]) * a + 127) / 255) as u8;
            c[1] = ((u16::from(c[1]) * a + 127) / 255) as u8;
            c[2] = ((u16::from(c[2]) * a + 127) / 255) as u8;
        }
    }
}

fn has_visible_pixel(px: &[u8]) -> bool {
    px.as_chunks::<4>().0.iter().any(|c| c[3] != 0)
}

/// Đổi `HBITMAP` sang `Pic` (BGRA nhân sẵn alpha, thứ tự từ trên xuống).
pub(crate) fn from_hbitmap(hbm: HBITMAP) -> Option<Pic> {
    if hbm.0.is_null() {
        return None;
    }
    let (w, h) = bitmap_dims(hbm)?;
    let mut px = read_dib_top_down(hbm, w, h)?;

    if has_visible_pixel(&px) {
        // IShellItemImageFactory thường trả về BGRA đã nhân sẵn alpha, nhưng vài nguồn cũ trả alpha thẳng.
        let needs_premul = px
            .as_chunks::<4>()
            .0
            .iter()
            .any(|c| c[0] > c[3] || c[1] > c[3] || c[2] > c[3]);
        if needs_premul {
            premultiply_bgra(&mut px);
        }
    } else if px.iter().any(|&b| b != 0) {
        // Ảnh 24-bpp hoặc DIB 32-bpp không mang kênh alpha: coi toàn bộ là đục.
        for c in px.as_chunks_mut::<4>().0 {
            c[3] = 255;
        }
    } else {
        return None;
    }

    Some(Pic(Arc::new(Bitmap { w, h, px })))
}

/// Đổi `HICON` sang `Pic` (BGRA nhân sẵn alpha). Icon kiểu cũ không có kênh alpha thì dựng lại từ mặt nạ.
pub fn from_hicon(h: isize) -> Option<Pic> {
    if h == 0 {
        return None;
    }
    let hicon = HICON(h as *mut c_void);
    let mut info = ICONINFO::default();
    // SAFETY: GetIconInfo tạo bản sao hbmColor và hbmMask thuộc quyền sở hữu của người gọi.
    if unsafe { GetIconInfo(hicon, &mut info) }.is_err() {
        return None;
    }
    let color = OwnedBitmap(info.hbmColor);
    let mask = OwnedBitmap(info.hbmMask);

    if !color.0.0.is_null() {
        let (w, h) = bitmap_dims(color.0)?;
        let mut px = read_dib_top_down(color.0, w, h)?;

        if has_visible_pixel(&px) {
            // HICON 32-bpp tiêu chuẩn lưu kênh màu thẳng (chưa nhân alpha).
            premultiply_bgra(&mut px);
        } else if !mask.0.0.is_null() {
            let mask_px = read_dib_top_down(mask.0, w, h)?;
            for (dst, m) in px
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(mask_px.as_chunks::<4>().0.iter())
            {
                // Trong mặt nạ AND, bit 0 (đen) là điểm đục, bit 1 (trắng) là trong suốt.
                if m[0] == 0 && m[1] == 0 && m[2] == 0 {
                    dst[3] = 255;
                } else {
                    *dst = [0, 0, 0, 0];
                }
            }
        } else if px.iter().any(|&b| b != 0) {
            for c in px.as_chunks_mut::<4>().0 {
                c[3] = 255;
            }
        }

        if !has_visible_pixel(&px) {
            return None;
        }
        return Some(Pic(Arc::new(Bitmap { w, h, px })));
    }

    // Icon đơn sắc không có hbmColor: hbmMask cao gấp đôi, nửa trên là mặt nạ AND, nửa dưới là XOR.
    if mask.0.0.is_null() {
        return None;
    }
    let (w, mask_h) = bitmap_dims(mask.0)?;
    if mask_h < 2 || !mask_h.is_multiple_of(2) {
        return None;
    }
    let h = mask_h / 2;
    let mask_px = read_dib_top_down(mask.0, w, mask_h)?;
    let half = (w * h * 4) as usize;
    let (and_plane, xor_plane) = mask_px.split_at(half);
    let mut px = Vec::with_capacity(half);
    for (a, x) in and_plane
        .as_chunks::<4>()
        .0
        .iter()
        .zip(xor_plane.as_chunks::<4>().0.iter())
    {
        let and_bit = a[0] != 0;
        let xor_bit = x[0] != 0;
        let out = match (and_bit, xor_bit) {
            (false, false) => [0, 0, 0, 255],
            (false, true) | (true, true) => [255, 255, 255, 255],
            (true, false) => [0, 0, 0, 0],
        };
        px.extend_from_slice(&out);
    }
    if !has_visible_pixel(&px) {
        return None;
    }
    Some(Pic(Arc::new(Bitmap { w, h, px })))
}

fn shell_item_icon(parsing_name: &str, px: u32) -> Option<Pic> {
    let wide = encode_wide_nul(parsing_name);
    // SAFETY: COM đã khởi tạo qua ComGuard; wide kết thúc bằng NUL.
    let factory: IShellItemImageFactory =
        unsafe { SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None) }.ok()?;
    let size = SIZE {
        cx: px as i32,
        cy: px as i32,
    };
    // SAFETY: factory là đối tượng COM hợp lệ trên luồng hiện tại; HBITMAP trả về thuộc quyền sở hữu của OwnedBitmap.
    let hbm = unsafe {
        factory
            .GetImage(size, SIIGBF_ICONONLY)
            .or_else(|_| factory.GetImage(size, SIIGBF_RESIZETOFIT))
    }
    .ok()?;
    let owned = OwnedBitmap(hbm);
    from_hbitmap(owned.0)
}

/// Hình tờ giấy trắng Windows đưa ra khi không biết icon, ví dụ với mã thông báo của Edge. So với icon của một file
/// chắc chắn không có loại.
fn is_blank_page(pic: &Pic, px: u32) -> bool {
    static BLANK: Mutex<Vec<(u32, Option<Pic>)>> = Mutex::new(Vec::new());
    let mut known = BLANK.lock().unwrap();
    if !known.iter().any(|k| k.0 == px) {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        known.push((px, shell_item_icon(&format!(r"{root}\System32\drivers\etc\hosts"), px)));
    }
    known.iter().any(|(at, blank)| *at == px && blank.as_ref().is_some_and(|b| b.0.px == pic.0.px))
}

/// Icon Windows hiện cho file này, kể cả khi file không nhúng icon nào.
pub(crate) fn plain_icon(path: &str, px: u32) -> Option<Pic> {
    let _com = ComGuard::init();
    shell_item_icon(path, px)
}

pub(crate) fn icon_from_exe(exe_path: &str, px: u32) -> Option<Pic> {
    if exe_path.is_empty() || px == 0 || !Path::new(exe_path).is_file() {
        return None;
    }
    let wide = encode_wide_nul(exe_path);
    // Kiểm tra file có thật sự nhúng icon hay không để tránh Windows trả về icon mặc định chung.
    // SAFETY: wide kết thúc bằng NUL; chỉ đếm số icon nhúng trong file.
    let embedded = unsafe { ExtractIconExW(PCWSTR(wide.as_ptr()), -1, None, None, 0) };
    if embedded == 0 {
        return None;
    }
    if let Some(pic) = shell_item_icon(exe_path, px) {
        return Some(pic);
    }

    let mut large = HICON::default();
    let mut small = HICON::default();
    // SAFETY: wide kết thúc bằng NUL; large và small sẽ được giải phóng bởi OwnedIcon.
    let count = unsafe {
        ExtractIconExW(
            PCWSTR(wide.as_ptr()),
            0,
            Some(&mut large),
            Some(&mut small),
            1,
        )
    };
    let large = OwnedIcon(large);
    let small = OwnedIcon(small);
    if count == 0 {
        return None;
    }
    let picked = if px >= 24 && !large.0.0.is_null() {
        large.0
    } else if !small.0.0.is_null() {
        small.0
    } else {
        large.0
    };
    from_hicon(picked.0 as isize)
}

/// Lấy icon thật từ chính cửa sổ (`WM_GETICON` có giới hạn thời gian rồi tới icon lớp cửa sổ).
pub(crate) fn from_window(hwnd: HWND) -> Option<Pic> {
    if hwnd.0.is_null() {
        return None;
    }
    for kind in [ICON_BIG, ICON_SMALL2, ICON_SMALL] {
        let mut raw = 0usize;
        // SAFETY: SMTO_ABORTIFHUNG tránh treo nếu cửa sổ đích không phản hồi; icon trả về thuộc sở hữu của cửa sổ đích.
        let ok = unsafe {
            SendMessageTimeoutW(
                hwnd,
                WM_GETICON,
                WPARAM(kind as usize),
                LPARAM(0),
                SMTO_ABORTIFHUNG,
                100,
                Some(&mut raw),
            )
        };
        if ok.0 != 0
            && raw != 0
            && let Some(pic) = from_hicon(raw as isize)
        {
            return Some(pic);
        }
    }
    for idx in [GCLP_HICON, GCLP_HICONSM] {
        // SAFETY: Chỉ đọc handle icon của lớp cửa sổ, không sở hữu hay huỷ handle.
        let raw = unsafe { GetClassLongPtrW(hwnd, idx) };
        if raw != 0
            && let Some(pic) = from_hicon(raw as isize)
        {
            return Some(pic);
        }
    }
    None
}

/// Lấy icon thật của app theo AppUserModelID qua `shell:AppsFolder`, hoặc từ file exe.
/// Không lấy được thì trả về `None`, không thay bằng hình khác.
pub fn icon_of(id: &str, px: u32) -> Option<Pic> {
    if id.is_empty() || px == 0 {
        return None;
    }
    let _com = ComGuard::init();
    if looks_like_path(id) {
        icon_from_exe(id, px)
    } else {
        shell_item_icon(&format!("shell:AppsFolder\\{id}"), px).filter(|pic| !is_blank_page(pic, px))
    }
}

/// Thứ tự lấy icon thật cho app: AppUserModelID qua `shell:AppsFolder`, rồi icon exe, rồi icon cửa sổ.
pub(crate) fn icon_for_app(id: &str, exe: Option<&str>, hwnd: Option<HWND>, px: u32) -> Option<Pic> {
    if let Some(pic) = icon_of(id, px) {
        return Some(pic);
    }
    if let Some(exe_path) = exe
        && !exe_path.eq_ignore_ascii_case(id)
    {
        let _com = ComGuard::init();
        if let Some(pic) = icon_from_exe(exe_path, px) {
            return Some(pic);
        }
    }
    hwnd.and_then(from_window)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_page_is_not_an_app_icon() {
        let _com = ComGuard::init();
        let file = std::env::temp_dir().join(format!("pilune-khong-loai-{}", std::process::id()));
        std::fs::write(&file, b"x").unwrap();
        let page = shell_item_icon(&file.to_string_lossy(), 48).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert!(is_blank_page(&page, 48));
        let real = icon_of("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", 48);
        assert!(!is_blank_page(&real.expect("app Cài đặt của Windows"), 48));
    }
    use windows::Win32::Graphics::Gdi::{CreateBitmap, CreateDIBSection};
    use windows::Win32::UI::WindowsAndMessaging::CreateIconIndirect;

    fn make_dib_32(w: u32, h: u32, bgra: &[[u8; 4]]) -> HBITMAP {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        // SAFETY: Truyền header 32-bpp hợp lệ cho CreateDIBSection và chép đủ w*h điểm ảnh.
        unsafe {
            let hbm = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
                .expect("CreateDIBSection thất bại");
            assert!(!bits.is_null());
            let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
            for (i, px) in bgra.iter().enumerate() {
                dst[i * 4..i * 4 + 4].copy_from_slice(px);
            }
            hbm
        }
    }

    fn make_mono_bitmap(w: u32, h: u32, rows_msb: &[u16]) -> HBITMAP {
        // SAFETY: rows_msb chứa đúng h hàng 16-bit (stride chẵn 2 byte cho w <= 16).
        unsafe { CreateBitmap(w as i32, h as i32, 1, 1, Some(rows_msb.as_ptr().cast())) }
    }

    fn make_test_icon(color: Option<HBITMAP>, mask: HBITMAP) -> OwnedIcon {
        let info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color.unwrap_or_default(),
        };
        // SAFETY: ICONINFO chứa HBITMAP hợp lệ, giải phóng ngay sau khi CreateIconIndirect sao chép.
        unsafe {
            let icon = CreateIconIndirect(&info).expect("CreateIconIndirect thất bại");
            if let Some(c) = color {
                let _ = DeleteObject(HGDIOBJ(c.0));
            }
            let _ = DeleteObject(HGDIOBJ(mask.0));
            OwnedIcon(icon)
        }
    }

    #[test]
    fn from_hicon_null_returns_none() {
        assert!(from_hicon(0).is_none());
    }

    #[test]
    fn from_hicon_premultiplies_32bpp_straight_alpha() {
        let color = make_dib_32(2, 1, &[[200, 100, 255, 128], [255, 255, 255, 0]]);
        let mask = make_mono_bitmap(2, 1, &[0x0000]);
        let icon = make_test_icon(Some(color), mask);

        let pic = from_hicon(icon.0.0 as isize).expect("phải đổi được HICON 32-bpp");
        assert_eq!((pic.0.w, pic.0.h), (2, 1));
        assert_eq!(&pic.0.px[0..4], &[100, 50, 128, 128]);
        assert_eq!(&pic.0.px[4..8], &[0, 0, 0, 0]);
    }

    #[test]
    fn from_hicon_legacy_reconstructs_alpha_from_mask() {
        let color = make_dib_32(2, 1, &[[10, 20, 30, 0], [99, 88, 77, 0]]);
        let mask_bytes: [u16; 1] = [u16::from_le_bytes([0b0100_0000, 0])];
        let mask = make_mono_bitmap(2, 1, &mask_bytes);
        let icon = make_test_icon(Some(color), mask);

        let pic = from_hicon(icon.0.0 as isize).expect("phải dựng được alpha từ mặt nạ");
        assert_eq!((pic.0.w, pic.0.h), (2, 1));
        assert_eq!(&pic.0.px[0..4], &[10, 20, 30, 255]);
        assert_eq!(&pic.0.px[4..8], &[0, 0, 0, 0]);
    }

    #[test]
    fn from_hicon_monochrome_without_color_bitmap() {
        let rows = [
            u16::from_le_bytes([0b0100_0000, 0]),
            u16::from_le_bytes([0b1000_0000, 0]),
        ];
        let mask = make_mono_bitmap(2, 2, &rows);
        let icon = make_test_icon(None, mask);

        let pic = from_hicon(icon.0.0 as isize).expect("phải đổi được icon đơn sắc");
        assert_eq!((pic.0.w, pic.0.h), (2, 1));
        assert_eq!(&pic.0.px[0..4], &[255, 255, 255, 255]);
        assert_eq!(&pic.0.px[4..8], &[0, 0, 0, 0]);
    }

    #[test]
    fn icon_of_missing_returns_none() {
        assert!(icon_of("Pilune.KhongTonTai.AppId!App", 32).is_none());
        assert!(icon_of(r"c:\khong-ton-tai-pilune\khong-co.exe", 32).is_none());
    }

    #[test]
    fn icon_of_system_exe_and_aumid_returns_valid_pic() {
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
        let explorer = Path::new(&windir).join("explorer.exe");
        let explorer_str = explorer.to_str().expect("đường dẫn WINDIR hợp lệ");
        let pic = icon_of(explorer_str, 32).expect("explorer.exe phải có icon nhúng");
        assert!(pic.0.w > 0 && pic.0.h > 0);
        assert_eq!(pic.0.px.len(), (pic.0.w * pic.0.h * 4) as usize);
        assert!(has_visible_pixel(&pic.0.px));

        // File chạy của chính bài test không nhúng icon phải trả về None, không thay bằng hình mặc định.
        if let Ok(self_exe) = std::env::current_exe()
            && let Some(path) = self_exe.to_str()
        {
            assert!(icon_of(path, 32).is_none());
        }
    }
}
