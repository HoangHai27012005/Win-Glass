//! Bật và tắt khởi động cùng Windows qua khoá Run của người dùng hiện tại.

use std::env;
use std::io;
use std::path::Path;

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW,
};
use windows::core::{HSTRING, PCWSTR, w};

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: PCWSTR = w!("Pilune");

struct RegKey(HKEY);

impl Drop for RegKey {
    fn drop(&mut self) {
        // SAFETY: Handle registry được mở hoặc tạo hợp lệ trong mô-đun này.
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

fn win32_err(err: WIN32_ERROR) -> io::Error {
    io::Error::from_raw_os_error(err.0 as i32)
}

fn command_for(exe: &Path) -> String {
    format!("\"{}\" --guard", exe.display())
}

fn encode_wide_nul(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect()
}

pub fn enabled() -> bool {
    enabled_at(RUN_KEY)
}

pub(crate) fn enabled_at(subkey: &str) -> bool {
    let subkey = HSTRING::from(subkey);
    let mut size = 0u32;
    // SAFETY: Truy vấn kích thước giá trị REG_SZ tại khoá Run đã chỉ định.
    let err = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &subkey,
            VALUE_NAME,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
    };
    if err != ERROR_SUCCESS || size <= 2 {
        return false;
    }
    let mut buf = vec![0u16; (size as usize).div_ceil(2)];
    let mut bytes = (buf.len() * 2) as u32;
    // SAFETY: buf có đúng kích thước bytes đã báo cho RegGetValueW.
    let err = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &subkey,
            VALUE_NAME,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if err != ERROR_SUCCESS {
        return false;
    }
    let units = (bytes as usize / 2).min(buf.len());
    let end = buf[..units].iter().position(|&c| c == 0).unwrap_or(units);
    !String::from_utf16_lossy(&buf[..end]).trim().is_empty()
}

pub fn set(on: bool) -> io::Result<()> {
    if on {
        let exe = env::current_exe()?;
        set_at(RUN_KEY, &exe, true)
    } else {
        set_at(RUN_KEY, Path::new(""), false)
    }
}

pub(crate) fn set_at(subkey: &str, exe: &Path, on: bool) -> io::Result<()> {
    let subkey = HSTRING::from(subkey);
    if on {
        let data = encode_wide_nul(&command_for(exe));
        let mut raw = HKEY::default();
        // SAFETY: Mở hoặc tạo khoá Run trong HKCU với quyền ghi giá trị.
        let err = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                &subkey,
                None,
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut raw,
                None,
            )
        };
        if err != ERROR_SUCCESS {
            return Err(win32_err(err));
        }
        let key = RegKey(raw);
        // SAFETY: key hợp lệ và data là chuỗi UTF-16LE kết thúc bằng NUL.
        let err = unsafe { RegSetValueExW(key.0, VALUE_NAME, None, REG_SZ, Some(&data)) };
        if err != ERROR_SUCCESS {
            return Err(win32_err(err));
        }
        Ok(())
    } else {
        let mut raw = HKEY::default();
        // SAFETY: Mở khoá Run trong HKCU để xoá giá trị Pilune nếu có.
        let err =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &subkey, None, KEY_SET_VALUE, &mut raw) };
        if err == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        if err != ERROR_SUCCESS {
            return Err(win32_err(err));
        }
        let key = RegKey(raw);
        // SAFETY: key hợp lệ, xoá giá trị Pilune nếu tồn tại.
        let err = unsafe { RegDeleteValueW(key.0, VALUE_NAME) };
        if err == ERROR_SUCCESS || err == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(win32_err(err))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_quotes_path_with_spaces() {
        let with_space = Path::new(r"C:\Program Files\Pilune App\pilune.exe");
        assert_eq!(
            command_for(with_space),
            r#""C:\Program Files\Pilune App\pilune.exe" --guard"#
        );

        let plain = Path::new(r"C:\Pilune\pilune.exe");
        assert_eq!(command_for(plain), r#""C:\Pilune\pilune.exe" --guard"#);
    }

    #[test]
    fn encode_wide_nul_adds_utf16_terminator() {
        let bytes = encode_wide_nul("Ađ");
        assert_eq!(bytes, [b'A', 0, 0x11, 0x01, 0, 0]);
    }
}
