//! Lưu trạng thái `.pilune-tai.json`, chia phần tải và kiểm tra chỗ trống ổ đĩa.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, MOVEFILE_REPLACE_EXISTING, MoveFileExW};
use windows::core::PCWSTR;

pub const PART_EXT: &str = ".pilune-tai";
pub const STATE_EXT: &str = ".pilune-tai.json";
pub const STATE_VERSION: u8 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Segment {
    pub start: u64,
    /// Biên trên không bao gồm (`[start, end)`).
    pub end: u64,
    /// Vị trí byte tiếp theo cần tải (`start <= cursor <= end`).
    pub cursor: u64,
}

impl Segment {
    pub fn remaining(&self) -> u64 {
        self.end.saturating_sub(self.cursor)
    }

    pub fn done(&self) -> u64 {
        self.cursor.saturating_sub(self.start)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedState {
    pub version: u8,
    pub url: String,
    pub final_url: String,
    pub file_name: String,
    pub total: Option<u64>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub resumable: bool,
    pub segments: Vec<Segment>,
}

impl SavedState {
    pub fn done_bytes(&self) -> u64 {
        self.segments.iter().map(Segment::done).sum()
    }
}

pub fn state_path_for(part_path: &Path) -> PathBuf {
    let mut os = OsString::from(part_path.as_os_str());
    os.push(".json");
    PathBuf::from(os)
}

pub fn part_path_from_state(state_path: &Path) -> Option<PathBuf> {
    let raw = state_path.to_string_lossy();
    let stripped = raw.strip_suffix(".json")?;
    Some(PathBuf::from(stripped))
}

pub fn save_atomic(path: &Path, state: &SavedState) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(state).map_err(io::Error::other)?;
    let mut tmp_os = OsString::from(path.as_os_str());
    tmp_os.push(format!(".{}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp_os);

    let write_res = (|| {
        let mut f = File::create(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        drop(f);
        let src_w: Vec<u16> = tmp.as_os_str().encode_wide().chain([0]).collect();
        let dst_w: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: `src_w` và `dst_w` kết thúc bằng NUL; thay thế nguyên tử file trạng thái cũ.
        unsafe { MoveFileExW(PCWSTR(src_w.as_ptr()), PCWSTR(dst_w.as_ptr()), MOVEFILE_REPLACE_EXISTING) }
            .map_err(|e| io::Error::other(e.to_string()))
    })();
    if write_res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    write_res
}

pub fn load(path: &Path) -> io::Result<SavedState> {
    let bytes = fs::read(path)?;
    let state: SavedState =
        serde_json::from_slice(&bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    if state.version != STATE_VERSION {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "phiên bản trạng thái không hỗ trợ"));
    }
    for seg in &state.segments {
        if seg.start > seg.cursor || seg.cursor > seg.end {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "đoạn trạng thái không hợp lệ"));
        }
        if let Some(total) = state.total
            && seg.end > total
        {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "đoạn trạng thái vượt tổng dung lượng"));
        }
    }
    Ok(state)
}

pub fn free_disk_space(dir: &Path) -> io::Result<u64> {
    let mut probe = dir;
    while !probe.exists() {
        let Some(parent) = probe.parent() else {
            break;
        };
        probe = parent;
    }
    let wide: Vec<u16> = probe.as_os_str().encode_wide().chain([0]).collect();
    let mut free_avail = 0u64;
    // SAFETY: `wide` kết thúc bằng NUL và `free_avail` là vùng ghi 8 byte hợp lệ.
    unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free_avail), None, None) }
        .map_err(|e| io::Error::other(e.to_string()))?;
    Ok(free_avail)
}

pub fn ensure_disk_space(dir: &Path, needed: u64) -> io::Result<()> {
    let free = free_disk_space(dir)?;
    if free < needed {
        return Err(io::Error::new(
            io::ErrorKind::StorageFull,
            "Không đủ dung lượng trống trên ổ đĩa",
        ));
    }
    Ok(())
}

pub fn initial_segments(total: u64, conns: usize, min_chunk: u64) -> Vec<Segment> {
    if total == 0 {
        return Vec::new();
    }
    let min_chunk = min_chunk.max(1);
    let max_by_size = (total / min_chunk).max(1) as usize;
    let count = conns.max(1).min(max_by_size);
    let step = total / count as u64;
    let mut out = Vec::with_capacity(count);
    let mut cur = 0u64;
    for i in 0..count {
        let end = if i + 1 == count { total } else { cur + step };
        out.push(Segment { start: cur, end, cursor: cur });
        cur = end;
    }
    out
}

/// Chia đôi phần còn lại lớn nhất nếu đủ `>= 2 * min_steal`, trả về chỉ số phần mới.
pub fn steal_from(segments: &mut Vec<Segment>, min_steal: u64) -> Option<usize> {
    let min_steal = min_steal.max(1);
    let (best_idx, best_rem) = segments
        .iter()
        .enumerate()
        .map(|(i, s)| (i, s.remaining()))
        .max_by_key(|&(_, rem)| rem)?;
    if best_rem < min_steal.saturating_mul(2) {
        return None;
    }
    let donor = &mut segments[best_idx];
    let mid = donor.cursor + best_rem / 2;
    let old_end = donor.end;
    donor.end = mid;
    let new_idx = segments.len();
    segments.push(Segment { start: mid, end: old_end, cursor: mid });
    Some(new_idx)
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
                "pilune-dl-state-{}-{}",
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
    fn splits_initial_segments_and_steals_largest_remaining() {
        let mut segs = initial_segments(1_000_000, 4, 65_536);
        assert_eq!(segs.len(), 4);
        assert_eq!(segs[0].start, 0);
        assert_eq!(segs.last().unwrap().end, 1_000_000);
        for w in segs.windows(2) {
            assert_eq!(w[0].end, w[1].start);
        }

        // Phần 0 tải xong, phần 2 còn nhiều nhất -> chia đôi phần 2.
        segs[0].cursor = segs[0].end;
        segs[1].cursor = segs[1].start + 100_000;
        segs[3].cursor = segs[3].start + 50_000;
        let idx = steal_from(&mut segs, 65_536).expect("phải chia được phần 2");
        assert_eq!(idx, 4);
        assert_eq!(segs[2].end, segs[4].start);
        assert_eq!(segs[4].cursor, segs[4].start);
        let total: u64 = segs.iter().map(|s| s.end - s.start).sum();
        assert_eq!(total, 1_000_000);
    }

    #[test]
    fn saves_and_loads_state_atomically_and_checks_disk_space() {
        let dir = TempDir::new();
        let part = dir.0.join("app.iso.pilune-tai");
        let st_path = state_path_for(&part);
        assert!(st_path.to_string_lossy().ends_with(".pilune-tai.json"));

        let saved = SavedState {
            version: 1,
            url: "https://example.com/app.iso".into(),
            final_url: "https://cdn.example.com/app.iso".into(),
            file_name: "app.iso".into(),
            total: Some(1024),
            etag: Some("\"v1\"".into()),
            last_modified: Some("Fri, 25 Dec 2026 00:00:00 GMT".into()),
            resumable: true,
            segments: vec![Segment { start: 0, end: 1024, cursor: 512 }],
        };
        save_atomic(&st_path, &saved).unwrap();
        assert_eq!(load(&st_path).unwrap(), saved);

        let free = free_disk_space(&dir.0).unwrap();
        assert!(free > 0);
        assert!(ensure_disk_space(&dir.0, 1024).is_ok());
        assert!(ensure_disk_space(&dir.0, u64::MAX).is_err());
    }
}
