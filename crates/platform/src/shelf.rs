//! Lưu trữ `%LOCALAPPDATA%\Pilune\ke.json`, đọc thông tin và icon thật của file trên Kệ file.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use pilune_core::data::{Pic, ShelfItem};
use pilune_core::msg::{Emit, Event};
use pilune_core::shelf::{MAX_ITEMS, merge_paths, name_and_folder, remove_path, unique_paths};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{DeleteObject, HBITMAP, HGDIOBJ};
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::UI::Shell::{
    ILFree, IShellItemImageFactory, SHCreateItemFromParsingName, SHFILEINFOW, SHGFI_ICON,
    SHGFI_LARGEICON, SHGetFileInfoW, SHOpenFolderAndSelectItems, SHParseDisplayName,
    SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, SW_SHOWNORMAL};
use windows::core::{HSTRING, PCWSTR, w};

use crate::icons::{ComGuard, encode_wide_nul, ensure_worker_com, from_hbitmap, from_hicon};
use crate::worker::Worker;

const ICON_PX: u32 = 48;

struct OwnedBitmap(HBITMAP);

impl Drop for OwnedBitmap {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            // SAFETY: HBITMAP thuộc quyền sở hữu riêng của `OwnedBitmap`.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(self.0.0));
            }
        }
    }
}

#[derive(Default)]
struct Inner {
    paths: Vec<String>,
    icons: HashMap<String, Option<Pic>>,
    /// Tăng mỗi lần danh sách đổi, để bản đọc dở của danh sách cũ không ghi đè lên giao diện.
    turn: u64,
}

pub struct Shelf {
    worker: Worker,
    store: PathBuf,
    emit: Emit,
    inner: Arc<Mutex<Inner>>,
}

impl Shelf {
    pub fn start(worker: &Worker, store: PathBuf, emit: Emit) -> Self {
        let mut paths = load_paths(&store);
        paths = unique_paths(&paths);
        paths.truncate(MAX_ITEMS);
        let shelf = Self {
            worker: worker.clone(),
            store,
            emit,
            inner: Arc::new(Mutex::new(Inner { paths, ..Inner::default() })),
        };
        shelf.schedule_sync(false);
        shelf
    }

    pub fn add(&self, incoming: Vec<String>) {
        {
            let mut st = self.inner.lock().unwrap();
            if merge_paths(&mut st.paths, &incoming) == 0 {
                return;
            }
            st.turn += 1;
        }
        self.save();
        self.schedule_sync(false);
    }

    pub fn remove(&self, path: String) {
        {
            let mut st = self.inner.lock().unwrap();
            if !remove_path(&mut st.paths, &path) {
                return;
            }
            st.icons.remove(&path.trim().to_lowercase());
            st.turn += 1;
        }
        self.save();
        self.schedule_sync(false);
    }

    pub fn clear(&self) {
        {
            let mut st = self.inner.lock().unwrap();
            st.paths.clear();
            st.icons.clear();
            st.turn += 1;
        }
        self.save();
        (self.emit)(Event::Shelf(Vec::new()));
    }

    /// Ghi danh sách hiện tại ở luồng nền, vì lần ghi nào cũng chờ ổ đĩa ghi xong.
    fn save(&self) {
        let (inner, store) = (self.inner.clone(), self.store.clone());
        self.worker.run(move || {
            let paths = inner.lock().unwrap().paths.clone();
            let _ = save_paths(&store, &paths);
        });
    }

    pub fn refresh(&self) {
        self.schedule_sync(true);
    }

    fn schedule_sync(&self, recheck_icons: bool) {
        let inner = self.inner.clone();
        let emit = self.emit.clone();
        self.worker.run(move || {
            ensure_worker_com();
            let (turn, snapshot) = {
                let st = inner.lock().unwrap();
                let known = |p: &String| if recheck_icons { None } else { st.icons.get(&p.to_lowercase()).cloned() };
                (st.turn, st.paths.iter().map(|p| (p.clone(), known(p))).collect::<Vec<_>>())
            };

            let mut updated_icons = Vec::new();
            let mut items = Vec::with_capacity(snapshot.len());
            for (path, cached_icon) in snapshot {
                let (name, folder) = name_and_folder(&path);
                let (exists, size) = match fs::metadata(&path) {
                    Ok(meta) => (true, meta.is_file().then_some(meta.len())),
                    Err(_) => (false, None),
                };
                let icon = if !exists {
                    updated_icons.push((path.to_lowercase(), None));
                    None
                } else if let Some(cached) = cached_icon {
                    cached
                } else {
                    let loaded = file_icon_in_com(&path, ICON_PX);
                    updated_icons.push((path.to_lowercase(), loaded.clone()));
                    loaded
                };
                items.push(ShelfItem { path, name, folder, size, exists, icon });
            }

            {
                let mut st = inner.lock().unwrap();
                let keep: std::collections::HashSet<String> =
                    st.paths.iter().map(|p| p.to_lowercase()).collect();
                for (k, v) in updated_icons {
                    if keep.contains(&k) {
                        st.icons.insert(k, v);
                    }
                }
                st.icons.retain(|k, _| keep.contains(k));
                if st.turn != turn {
                    return;
                }
            }
            emit(Event::Shelf(items));
        });
    }
}

fn load_paths(store: &Path) -> Vec<String> {
    let Ok(bytes) = fs::read(store) else {
        return Vec::new();
    };
    match serde_json::from_slice::<Vec<String>>(&bytes) {
        Ok(list) => list,
        Err(_) => {
            let _ = fs::rename(store, store.with_extension("hong.json"));
            Vec::new()
        }
    }
}

fn save_paths(store: &Path, paths: &[String]) -> io::Result<()> {
    if let Some(dir) = store.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let bytes = serde_json::to_vec(paths).map_err(io::Error::other)?;
    let tmp = store.with_added_extension(format!("{}.tmp", std::process::id()));
    let mut f = File::create(&tmp)?;
    let res = (|| {
        f.write_all(&bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, store)
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res
}

/// Mở thư mục chứa file trong Explorer và chọn sẵn file đó. File không còn thì mở thư mục cha nếu còn.
pub fn reveal(path: &str) -> io::Result<()> {
    let _com = ComGuard::init();
    let wide = encode_wide_nul(path);
    let mut pidl = std::ptr::null_mut();
    // SAFETY: `wide` kết thúc bằng NUL, `pidl` được giải phóng bằng `ILFree` ngay sau lời gọi.
    let parsed = unsafe { SHParseDisplayName(PCWSTR(wide.as_ptr()), None, &mut pidl, 0, None) };
    if parsed.is_ok() && !pidl.is_null() {
        // SAFETY: `pidl` là PIDL đầy đủ hợp lệ do `SHParseDisplayName` cấp phát.
        let opened = unsafe { SHOpenFolderAndSelectItems(pidl, None, 0) };
        // SAFETY: Giải phóng đúng con trỏ do `SHParseDisplayName` cấp.
        unsafe { ILFree(Some(pidl)) };
        if opened.is_ok() {
            return Ok(());
        }
    }
    if let Some(parent) = Path::new(path).parent()
        && parent.is_dir()
    {
        let dir = HSTRING::from(parent);
        // SAFETY: Các chuỗi sống hết lời gọi `ShellExecuteW`.
        let r = unsafe { ShellExecuteW(None, w!("open"), &dir, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
        if r.0 as usize > 32 {
            return Ok(());
        }
    }
    Err(io::Error::new(io::ErrorKind::NotFound, "không tìm thấy thư mục chứa file"))
}

/// Lấy icon thật của một file hoặc thư mục đang tồn tại trên đĩa.
pub fn file_icon(path: &str, px: u32) -> Option<Pic> {
    let _com = ComGuard::init();
    file_icon_in_com(path, px)
}

fn file_icon_in_com(path: &str, px: u32) -> Option<Pic> {
    if path.is_empty() || px == 0 || !Path::new(path).exists() {
        return None;
    }
    let wide = encode_wide_nul(path);
    // SAFETY: COM STA đã khởi tạo trên luồng hiện tại; `wide` kết thúc bằng NUL.
    if let Ok(factory) = unsafe { SHCreateItemFromParsingName::<_, _, IShellItemImageFactory>(PCWSTR(wide.as_ptr()), None) } {
        let size = SIZE { cx: px as i32, cy: px as i32 };
        // SAFETY: `factory` hợp lệ trên luồng hiện tại; HBITMAP trả về được dọn bởi `OwnedBitmap`.
        let hbm = unsafe {
            factory
                .GetImage(size, SIIGBF_ICONONLY)
                .or_else(|_| factory.GetImage(size, SIIGBF_RESIZETOFIT))
        };
        if let Ok(hbm) = hbm {
            let owned = OwnedBitmap(hbm);
            if let Some(pic) = from_hbitmap(owned.0) {
                return Some(pic);
            }
        }
    }

    let mut sfi = SHFILEINFOW::default();
    // SAFETY: `wide` kết thúc bằng NUL, `sfi` hợp lệ; nếu có `hIcon` thì huỷ ngay sau khi sao chép sang `Pic`.
    let got = unsafe {
        SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut sfi),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    if got != 0 && !sfi.hIcon.0.is_null() {
        let pic = from_hicon(sfi.hIcon.0 as isize);
        // SAFETY: `SHGFI_ICON` giao quyền huỷ `hIcon` cho người gọi.
        unsafe {
            let _ = DestroyIcon(sfi.hIcon);
        }
        return pic;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use pilune_core::msg::Event;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::time::Duration;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            static ID: AtomicUsize = AtomicUsize::new(0);
            let p = std::env::temp_dir().join(format!(
                "pilune-shelf-{}-{}",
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

    fn recv_shelf(rx: &mpsc::Receiver<Event>) -> Vec<ShelfItem> {
        let ev = rx.recv_timeout(Duration::from_secs(5)).expect("chờ Event::Shelf");
        match ev {
            Event::Shelf(items) => items,
            other => panic!("tin bất ngờ: {other:?}"),
        }
    }

    #[test]
    fn shelf_persists_loads_icons_detects_missing_and_clears() {
        let dir = TempDir::new();
        let store = dir.0.join("ke.json");
        let file_a = dir.0.join("tai-lieu.txt");
        fs::write(&file_a, b"xin chao pilune").unwrap();
        let missing = dir.0.join("da-xoa.pdf");
        let path_a = file_a.to_string_lossy().into_owned();
        let path_missing = missing.to_string_lossy().into_owned();

        let worker = Worker::start();
        let (tx, rx) = mpsc::channel();
        let emit: Emit = Arc::new(move |ev| {
            let _ = tx.send(ev);
        });

        let shelf = Shelf::start(&worker, store.clone(), emit.clone());
        assert!(recv_shelf(&rx).is_empty());

        shelf.add(vec![path_a.clone(), path_missing.clone()]);
        let items = recv_shelf(&rx);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "tai-lieu.txt");
        assert!(items[0].exists);
        assert_eq!(items[0].size, Some(15));
        assert!(items[0].icon.is_some(), "file thật phải lấy được icon");
        assert_eq!(items[1].name, "da-xoa.pdf");
        assert!(!items[1].exists);
        assert_eq!(items[1].size, None);

        // Xoá file A trên đĩa rồi refresh -> dòng chuyển sang không còn.
        fs::remove_file(&file_a).unwrap();
        shelf.refresh();
        let refreshed = recv_shelf(&rx);
        assert!(!refreshed[0].exists);
        assert_eq!(refreshed[0].size, None);

        // Khởi tạo lại Shelf từ cùng file ke.json -> khôi phục đủ danh sách đường dẫn.
        let shelf2 = Shelf::start(&worker, store.clone(), emit);
        let loaded = recv_shelf(&rx);
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].path, path_a);

        // Bỏ 1 mục rồi bỏ hết.
        shelf2.remove(path_a);
        let after_rem = recv_shelf(&rx);
        assert_eq!(after_rem.len(), 1);
        assert_eq!(after_rem[0].path, path_missing);

        shelf2.clear();
        assert!(recv_shelf(&rx).is_empty());
        // Ổ đĩa được ghi ở luồng nền, theo thứ tự hàng đợi.
        let (done, wait) = mpsc::channel();
        worker.run(move || _ = done.send(()));
        wait.recv_timeout(Duration::from_secs(5)).unwrap();
        let saved: Vec<String> = serde_json::from_slice(&fs::read(&store).unwrap()).unwrap();
        assert!(saved.is_empty());
    }
}
