//! Tách và làm sạch tên file tải về, chống thoát thư mục, đổi tên không ghi đè và gắn Mark of the Web.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS};
use windows::Win32::Storage::FileSystem::{MOVE_FILE_FLAGS, MoveFileExW};
use windows::core::PCWSTR;

const DEFAULT_NAME: &str = "tai-xuong";
const MAX_NAME_CHARS: usize = 180;

const RESERVED_DEVICES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM0", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
    "COM8", "COM9", "LPT0", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Lấy tên file từ tiêu đề `Content-Disposition` (ưu tiên `filename*` theo RFC 5987 trước `filename`).
pub fn parse_content_disposition(header: &str) -> Option<String> {
    let mut ext_name = None;
    let mut plain_name = None;
    for part in split_params(header) {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        if key.eq_ignore_ascii_case("filename*") {
            let unquoted = strip_quotes(val);
            // Định dạng RFC 5987: charset'language'value
            let encoded = unquoted.split_once('\'').and_then(|(_, rest)| rest.split_once('\'').map(|(_, v)| v));
            let decoded = percent_decode(encoded.unwrap_or(&unquoted));
            if !decoded.trim().is_empty() {
                ext_name = Some(decoded);
            }
        } else if key.eq_ignore_ascii_case("filename") && plain_name.is_none() {
            let unquoted = strip_quotes(val);
            if !unquoted.trim().is_empty() {
                plain_name = Some(unquoted);
            }
        }
    }
    ext_name.or(plain_name)
}

fn split_params(header: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut in_quotes = false;
    let mut escaped = false;
    for (i, ch) in header.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_quotes => escaped = true,
            '"' => in_quotes = !in_quotes,
            ';' if !in_quotes => {
                out.push(&header[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    if start <= header.len() {
        out.push(&header[start..]);
    }
    out
}

fn strip_quotes(val: &str) -> String {
    let inner = val
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(val);
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\'
            && let Some(next) = chars.next()
        {
            out.push(next);
        } else {
            out.push(c);
        }
    }
    out
}

/// Lấy tên file từ đoạn cuối đường dẫn URL (có giải mã phần trăm UTF-8).
pub fn from_url(url: &str) -> Option<String> {
    let no_frag = url.split('#').next().unwrap_or(url);
    let no_query = no_frag.split('?').next().unwrap_or(no_frag);
    let rest = no_query.split_once("://").map_or(no_query, |(_, r)| r);
    let path = rest.find('/').map(|i| &rest[i..])?;
    let last = path.rsplit('/').find(|seg| !seg.is_empty())?;
    let decoded = percent_decode(last);
    (!decoded.trim().is_empty()).then_some(decoded)
}

/// Loại bỏ ký tự cấm của Windows, đường dẫn đi ngược, dấu chấm cuối và tên thiết bị (`CON`, `NUL`, ...).
pub fn sanitize(raw: &str) -> String {
    // Chỉ giữ phần cuối sau dấu phân cách đường dẫn để chặn tuyệt đối `../` và đường dẫn tuyệt đối.
    let tail = raw
        .split(['/', '\\'])
        .rfind(|s| !s.trim().is_empty())
        .unwrap_or("");
    let mut cleaned: String = tail
        .chars()
        .filter(|&c| {
            !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
                && !c.is_control()
        })
        .collect();
    cleaned = cleaned.trim().trim_end_matches(['.', ' ']).trim().to_string();
    if cleaned.is_empty() || cleaned.chars().all(|c| c == '.') {
        return DEFAULT_NAME.into();
    }
    let stem = cleaned.split('.').next().unwrap_or("");
    if RESERVED_DEVICES.iter().any(|r| stem.eq_ignore_ascii_case(r)) {
        cleaned.insert(0, '_');
    }
    if cleaned.chars().count() > MAX_NAME_CHARS {
        let (base, ext) = split_ext(&cleaned);
        let ext_chars = ext.chars().count();
        if ext_chars < MAX_NAME_CHARS - 8 {
            let keep = MAX_NAME_CHARS - ext_chars;
            let short_base: String = base.chars().take(keep).collect();
            cleaned = format!("{}{ext}", short_base.trim_end_matches(['.', ' ']));
        } else {
            cleaned = cleaned.chars().take(MAX_NAME_CHARS).collect();
        }
        cleaned = cleaned.trim_end_matches(['.', ' ']).to_string();
    }
    if cleaned.is_empty() { DEFAULT_NAME.into() } else { cleaned }
}

/// Tách `(tên gốc, phần mở rộng kèm dấu chấm)` với đuôi ngắn hợp lệ.
pub(crate) fn split_ext(name: &str) -> (&str, &str) {
    if let Some(dot) = name.rfind('.')
        && dot > 0
        && name.len() - dot <= 16
    {
        return (&name[..dot], &name[dot..]);
    }
    (name, "")
}

/// Chọn tên file an toàn từ `Content-Disposition` rồi đến URL, mặc định `"tai-xuong"`.
pub fn choose(content_disposition: Option<&str>, final_url: &str) -> String {
    let raw = content_disposition
        .and_then(parse_content_disposition)
        .or_else(|| from_url(final_url))
        .unwrap_or_default();
    sanitize(&raw)
}

/// Ghép tên đã làm sạch vào `dir` và bảo đảm đích luôn nằm trực tiếp bên trong `dir`.
pub fn safe_child_path(dir: &Path, safe_name: &str) -> io::Result<PathBuf> {
    let name = sanitize(safe_name);
    let mut comps = Path::new(&name).components();
    match (comps.next(), comps.next()) {
        (Some(Component::Normal(_)), None) => {}
        _ => return Err(io::Error::new(io::ErrorKind::InvalidInput, "tên file không hợp lệ")),
    }
    let path = dir.join(&name);
    if path.parent() != Some(dir) {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "đường dẫn vượt ra ngoài thư mục đích"));
    }
    Ok(path)
}

fn wide_path(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}

/// Đổi tên file tạm sang tên đích trong `dir`; trùng tên thì thêm ` (1)`, ` (2)`... mà không ghi đè file có sẵn.
pub fn rename_unique(temp_path: &Path, dir: &Path, safe_name: &str) -> io::Result<PathBuf> {
    let safe = sanitize(safe_name);
    let (stem, ext) = split_ext(&safe);
    let src_w = wide_path(temp_path);

    for n in 0..10_000u32 {
        let candidate = if n == 0 { safe.clone() } else { format!("{stem} ({n}){ext}") };
        let dst = safe_child_path(dir, &candidate)?;
        let dst_w = wide_path(&dst);
        // SAFETY: `src_w` và `dst_w` kết thúc NUL; cờ `0` không ghi đè nếu đích đã tồn tại.
        match unsafe { MoveFileExW(PCWSTR(src_w.as_ptr()), PCWSTR(dst_w.as_ptr()), MOVE_FILE_FLAGS(0)) } {
            Ok(()) => return Ok(dst),
            Err(e)
                if e.code() == ERROR_ALREADY_EXISTS.to_hresult()
                    || e.code() == ERROR_FILE_EXISTS.to_hresult() =>
            {
                continue;
            }
            Err(e) => return Err(io::Error::other(e.to_string())),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "không tìm được tên file trống"))
}

/// Gắn luồng thay thế `:Zone.Identifier` (`ZoneId=3`) đánh dấu file tải từ mạng.
pub fn write_motw(path: &Path, source_url: &str) -> io::Result<()> {
    let mut ads = OsString::from(path.as_os_str());
    ads.push(":Zone.Identifier");
    let clean_url = strip_url_userinfo(source_url);
    let mut content = String::from("[ZoneTransfer]\r\nZoneId=3\r\n");
    if !clean_url.is_empty() {
        content.push_str("HostUrl=");
        content.push_str(&clean_url);
        content.push_str("\r\n");
    }
    fs::write(PathBuf::from(ads), content.as_bytes())
}

fn strip_url_userinfo(url: &str) -> String {
    let cleaned: String = url.chars().filter(|&c| c != '\r' && c != '\n' && c != '\0').collect();
    let Some((scheme, rest)) = cleaned.split_once("://") else {
        return String::new();
    };
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return String::new();
    }
    let slash = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..slash];
    let tail = &rest[slash..];
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    format!("{scheme}://{host}{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            static ID: AtomicUsize = AtomicUsize::new(0);
            let p = std::env::temp_dir().join(format!(
                "pilune-dl-name-{}-{}",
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

    #[test]
    fn parses_content_disposition_with_rfc5987_priority() {
        assert_eq!(
            parse_content_disposition(
                r#"attachment; filename="fallback.txt"; filename*=UTF-8''b%C3%A1o%20c%C3%A1o.pdf"#
            )
            .as_deref(),
            Some("báo cáo.pdf")
        );
        assert_eq!(
            parse_content_disposition(r#"attachment; filename="hello.zip""#).as_deref(),
            Some("hello.zip")
        );
        assert_eq!(
            parse_content_disposition("inline; filename=plain.tar.gz").as_deref(),
            Some("plain.tar.gz")
        );
    }

    #[test]
    fn extracts_name_from_url_and_decodes_utf8() {
        assert_eq!(
            from_url("https://example.com/files/t%C3%A0i%20li%E1%BB%87u.pdf?dl=1#top").as_deref(),
            Some("tài liệu.pdf")
        );
        assert_eq!(from_url("https://example.com/"), None);
    }

    #[test]
    fn sanitizes_malicious_filenames_and_reserved_device_names() {
        let dir = TempDir::new();
        for evil in [
            "../../evil.exe",
            r"..\..\..\Windows\System32\cmd.exe",
            r"C:\Windows\win.ini",
            "/etc/passwd",
            "CON",
            "con.txt",
            "NUL",
            "nul.tar.gz",
            "PRN",
            "AUX",
            "COM1",
            "LPT9.log",
            "report.pdf...",
            "trailing   .  ",
            "bad<>:\"/\\|?*\0name.zip",
            "...",
            "   ",
            "",
        ] {
            let safe = sanitize(evil);
            assert!(!safe.is_empty(), "evil={evil:?}");
            assert!(
                !safe.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|', '\0']),
                "evil={evil:?} -> {safe:?}"
            );
            assert!(!safe.ends_with('.') && !safe.ends_with(' '), "evil={evil:?} -> {safe:?}");
            assert_ne!(safe, "..", "evil={evil:?}");
            assert_ne!(safe, ".", "evil={evil:?}");
            let stem = safe.split('.').next().unwrap_or("");
            assert!(
                !matches!(
                    stem.to_ascii_uppercase().as_str(),
                    "CON"
                        | "PRN"
                        | "AUX"
                        | "NUL"
                        | "COM1"
                        | "COM2"
                        | "COM3"
                        | "COM4"
                        | "COM5"
                        | "COM6"
                        | "COM7"
                        | "COM8"
                        | "COM9"
                        | "LPT1"
                        | "LPT2"
                        | "LPT3"
                        | "LPT4"
                        | "LPT5"
                        | "LPT6"
                        | "LPT7"
                        | "LPT8"
                        | "LPT9"
                ),
                "tên thiết bị cấm lọt qua: {evil:?} -> {safe:?}"
            );
            let child = safe_child_path(&dir.0, &safe).unwrap();
            assert_eq!(child.parent(), Some(dir.0.as_path()), "thoát thư mục: {evil:?} -> {child:?}");
        }
        assert_eq!(
            choose(Some(r#"attachment; filename*=UTF-8''..%2F..%2Fhack.bat"#), "https://x.test/a"),
            "hack.bat"
        );
    }

    #[test]
    fn renames_uniquely_and_writes_mark_of_the_web() {
        let dir = TempDir::new();
        fs::write(dir.0.join("bao-cao.pdf"), b"existing").unwrap();
        let tmp = dir.0.join("bao-cao.pdf.pilune-tai");
        fs::write(&tmp, b"new-body").unwrap();

        let dest = rename_unique(&tmp, &dir.0, "bao-cao.pdf").unwrap();
        assert_eq!(dest.file_name().unwrap().to_str().unwrap(), "bao-cao (1).pdf");
        assert_eq!(fs::read(dir.0.join("bao-cao.pdf")).unwrap(), b"existing");
        assert_eq!(fs::read(&dest).unwrap(), b"new-body");

        write_motw(&dest, "https://example.com/bao-cao.pdf").unwrap();
        let ads = format!("{}:Zone.Identifier", dest.display());
        let zone = fs::read_to_string(ads).unwrap();
        assert!(zone.contains("[ZoneTransfer]"), "{zone}");
        assert!(zone.contains("ZoneId=3"), "{zone}");
        assert!(zone.contains("HostUrl=https://example.com/bao-cao.pdf"), "{zone}");
    }
}
