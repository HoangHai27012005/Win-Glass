//! Thực thi kế hoạch và hoàn tác bằng handle (`FileRenameInfoEx`), chép khác ổ an toàn và `IFileOperation` cho Thùng rác.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use pilune_core::sort::{
    FileId, HistoryEntry, MoveRecord, Plan, PlanItem, RunStatus, Skipped, ending_after,
    normalize_path, split_ext,
};
use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, ERROR_DISK_FULL, ERROR_FILE_EXISTS, ERROR_NOT_SAME_DEVICE, HANDLE,
    WIN32_ERROR,
};
use windows::Win32::Storage::FileSystem::{
    DELETE, FILE_ATTRIBUTE_READONLY, FILE_DISPOSITION_FLAG_DELETE,
    FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE, FILE_DISPOSITION_INFO_EX,
    FILE_DISPOSITION_INFO_EX_FLAGS, FILE_READ_ATTRIBUTES, FILE_RENAME_INFO, FileDispositionInfoEx,
    FileRenameInfoEx, SetFileAttributesW, SetFileInformationByHandle, SetFileTime, SYNCHRONIZE,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::{
    FOF_ALLOWUNDO, FOF_NO_CONNECTED_ELEMENTS, FOF_NO_UI, FOFX_EARLYFAILURE, FOFX_RECYCLEONDELETE,
    FileOperation, IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl,
    IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
};
use windows::core::{HRESULT, PCWSTR, Ref, implement};

use super::journal::{JournalStore, JournalWriter, PlannedMove, flush_file};
use super::scan::{
    FileStat, SHARE_ALL, SHARE_PIN, file_info, is_reparse, now_unix, open_no_follow,
    read_zone_bytes, strip_extended, to_extended, to_wide_shell,
};

const TEMP_PREFIX: &str = ".pilune-sort-tmp-";
const USER_MOVED_MSG: &str = "Bạn đã dời file này";

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Giao diện tách riêng Thùng rác để kiểm thử không bao giờ đụng Thùng rác thật của Windows.
pub(crate) trait Trash: Send + Sync {
    fn recycle(&self, path: &Path) -> io::Result<Option<PathBuf>>;
}

pub(crate) struct ShellTrash;

#[implement(IFileOperationProgressSink)]
struct RecycleSink {
    trashed: Mutex<Option<PathBuf>>,
}

#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for RecycleSink_Impl {
    fn StartOperations(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _hrresult: HRESULT) -> windows_core::Result<()> {
        Ok(())
    }
    fn PreRenameItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<'_, IShellItem>,
        _psznewname: &PCWSTR,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PostRenameItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<'_, IShellItem>,
        _psznewname: &PCWSTR,
        _hrrename: HRESULT,
        _psinewlycreated: Ref<'_, IShellItem>,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PreMoveItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<'_, IShellItem>,
        _psidestinationfolder: Ref<'_, IShellItem>,
        _psznewname: &PCWSTR,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<'_, IShellItem>,
        _psidestinationfolder: Ref<'_, IShellItem>,
        _psznewname: &PCWSTR,
        _hrmove: HRESULT,
        _psinewlycreated: Ref<'_, IShellItem>,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PreCopyItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<'_, IShellItem>,
        _psidestinationfolder: Ref<'_, IShellItem>,
        _psznewname: &PCWSTR,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<'_, IShellItem>,
        _psidestinationfolder: Ref<'_, IShellItem>,
        _psznewname: &PCWSTR,
        _hrcopy: HRESULT,
        _psinewlycreated: Ref<'_, IShellItem>,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    /// File lớn hơn Thùng rác, hoặc ổ đã tắt Thùng rác, thì Windows xoá hẳn mà không hỏi vì đang chạy không giao diện.
    /// Thà không làm: chỉ cho đi tiếp khi Windows báo là bỏ vào Thùng rác được.
    fn PreDeleteItem(&self, dwflags: u32, _psiitem: Ref<'_, IShellItem>) -> windows_core::Result<()> {
        if dwflags & windows::Win32::UI::Shell::TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            return Err(windows::Win32::Foundation::E_ABORT.into());
        }
        Ok(())
    }
    fn PostDeleteItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<'_, IShellItem>,
        hrdelete: HRESULT,
        psinewlycreated: Ref<'_, IShellItem>,
    ) -> windows_core::Result<()> {
        if hrdelete.is_ok()
            && let Some(item) = psinewlycreated.as_ref()
        {
            // SAFETY: `item` là `IShellItem` hợp lệ từ Shell; chuỗi `SIGDN_FILESYSPATH` giải phóng bằng `CoTaskMemFree`.
            unsafe {
                if let Ok(pw) = item.GetDisplayName(SIGDN_FILESYSPATH) {
                    if let Ok(text) = pw.to_string() {
                        *self.trashed.lock().unwrap() = Some(PathBuf::from(text));
                    }
                    CoTaskMemFree(Some(pw.0.cast()));
                }
            }
        }
        Ok(())
    }
    fn PreNewItem(
        &self,
        _dwflags: u32,
        _psidestinationfolder: Ref<'_, IShellItem>,
        _psznewname: &PCWSTR,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _dwflags: u32,
        _psidestinationfolder: Ref<'_, IShellItem>,
        _psznewname: &PCWSTR,
        _psztemplatename: &PCWSTR,
        _dwfileattributes: u32,
        _hrnew: HRESULT,
        _psinewitem: Ref<'_, IShellItem>,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _iworktotal: u32, _iworksofar: u32) -> windows_core::Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> windows_core::Result<()> {
        Ok(())
    }
}

impl Trash for ShellTrash {
    fn recycle(&self, path: &Path) -> io::Result<Option<PathBuf>> {
        let _com = crate::icons::ComGuard::init();
        let wide = to_wide_shell(path);
        let sink_obj = RecycleSink { trashed: Mutex::new(None) };
        let sink_iface: IFileOperationProgressSink = sink_obj.into();
        // SAFETY: COM STA đã khởi tạo; `wide` kết thúc bằng NUL; mọi đối tượng COM được quản lý đúng vòng đời.
        unsafe {
            let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)
                .map_err(io::Error::from)?;
            let flags = FOF_NO_UI
                | FOF_ALLOWUNDO
                | FOFX_RECYCLEONDELETE
                | FOF_NO_CONNECTED_ELEMENTS
                | FOFX_EARLYFAILURE;
            op.SetOperationFlags(flags).map_err(io::Error::from)?;
            let cookie = op.Advise(&sink_iface).map_err(io::Error::from)?;
            let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None)
                .map_err(io::Error::from)?;
            let res = (|| -> io::Result<()> {
                op.DeleteItem(&item, None).map_err(io::Error::from)?;
                op.PerformOperations().map_err(io::Error::from)?;
                if op.GetAnyOperationsAborted().map_err(io::Error::from)?.as_bool() {
                    return Err(io::Error::other("Thao tác chuyển vào Thùng rác bị hủy"));
                }
                Ok(())
            })();
            let _ = op.Unadvise(cookie);
            res?;
            // Đọc đường dẫn trong Thùng rác từ sink nếu Windows có trả về.
            let impl_ref: &RecycleSink = windows_core::AsImpl::as_impl(&sink_iface);
            let out = impl_ref.trashed.lock().unwrap().clone();
            Ok(out)
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ExecOpts {
    pub force_cross_drive: bool,
    pub max_copy_bytes: Option<u64>,
}

fn is_exists_err(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::AlreadyExists
        || matches!(
            e.raw_os_error().map(|c| WIN32_ERROR(c as u32)),
            Some(ERROR_ALREADY_EXISTS | ERROR_FILE_EXISTS)
        )
}

fn is_cross_device_err(e: &io::Error) -> bool {
    e.raw_os_error().map(|c| WIN32_ERROR(c as u32)) == Some(ERROR_NOT_SAME_DEVICE)
}

/// Đổi tên/di chuyển file qua chính handle đã kiểm tra bằng `FileRenameInfoEx` (Flags = 0, tuyệt đối không ghi đè).
/// Win32 `SetFileInformationByHandle` đòi `RootDirectory = NULL` và đường dẫn đầy đủ trong `FileName`;
/// `dest_dir_handle` vẫn được mở song song để ghim thư mục đích đã xác minh không phải junction.
fn rename_by_handle(
    src_handle: &File,
    dest_dir: &Path,
    _dest_dir_handle: &File,
    dest_leaf: &str,
) -> io::Result<()> {
    if dest_leaf.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Tên file đích trống"));
    }
    let full_dest = to_extended(&dest_dir.join(dest_leaf));
    let wide: Vec<u16> = full_dest.as_os_str().encode_wide().collect();
    let name_bytes = wide.len() * 2;
    let header_off = std::mem::offset_of!(FILE_RENAME_INFO, FileName);
    let total_bytes = (header_off + name_bytes + 2).max(size_of::<FILE_RENAME_INFO>());
    let words = total_bytes.div_ceil(size_of::<u64>());
    let mut buf = vec![0u64; words];

    // SAFETY: `buf` căn theo `u64` (đủ cho `FILE_RENAME_INFO`) và có dung lượng `>= total_bytes`.
    unsafe {
        let info = buf.as_mut_ptr().cast::<FILE_RENAME_INFO>();
        (*info).Anonymous.Flags = 0;
        (*info).RootDirectory = HANDLE::default();
        (*info).FileNameLength = name_bytes as u32;
        let dst_name = buf.as_mut_ptr().cast::<u8>().add(header_off).cast::<u16>();
        std::ptr::copy_nonoverlapping(wide.as_ptr(), dst_name, wide.len());
        *dst_name.add(wide.len()) = 0;

        SetFileInformationByHandle(
            HANDLE(src_handle.as_raw_handle()),
            FileRenameInfoEx,
            buf.as_ptr().cast(),
            total_bytes as u32,
        )
        .map_err(io::Error::from)
    }
}

/// Xoá nguồn qua chính handle đang giữ (xử lý được cả file chỉ đọc như `sweep/guard.rs`).
fn delete_by_handle(f: &File) -> io::Result<()> {
    let info = FILE_DISPOSITION_INFO_EX {
        Flags: FILE_DISPOSITION_INFO_EX_FLAGS(
            FILE_DISPOSITION_FLAG_DELETE.0 | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE.0,
        ),
    };
    // SAFETY: `f` là handle mở với quyền `DELETE`, `info` sống suốt lời gọi `SetFileInformationByHandle`.
    unsafe {
        SetFileInformationByHandle(
            HANDLE(f.as_raw_handle()),
            FileDispositionInfoEx,
            (&raw const info).cast(),
            size_of_val(&info) as u32,
        )
        .map_err(io::Error::from)
    }
}

/// Kiểm tra từng đoạn từ gốc ổ xuống `dest_dir`: không cho junction/reparse point và không cho file thế chỗ thư mục.
/// Tạo các thư mục còn thiếu, ghi nhận vào `created` và sổ, rồi trả về handle đã ghim của `dest_dir`.
fn ensure_safe_dir(
    dest_dir: &Path,
    created: &mut Vec<String>,
    mut jw: Option<&mut JournalWriter>,
) -> Result<(File, FileStat), String> {
    let clean = normalize_path(&strip_extended(dest_dir));
    let mut cur = PathBuf::new();
    let mut has_prefix = false;

    for comp in Path::new(&clean).components() {
        match comp {
            Component::Prefix(p) => {
                cur.push(p.as_os_str());
                has_prefix = true;
            }
            Component::RootDir => {
                cur.push(r"\");
            }
            Component::Normal(seg) => {
                if !has_prefix {
                    return Err("Đường dẫn đích thiếu ổ đĩa".into());
                }
                cur.push(seg);
                let ext = to_extended(&cur);
                match open_no_follow(&cur, FILE_READ_ATTRIBUTES.0, SHARE_ALL) {
                    Ok(h) => {
                        let st = file_info(&h)
                            .map_err(|e| format!("Không kiểm tra được thư mục đích: {e}"))?;
                        if is_reparse(st.attrs) {
                            return Err("Đường dẫn đích chứa liên kết hoặc junction".into());
                        }
                        if !st.is_dir() {
                            return Err("Thư mục đích bị thay bằng file".into());
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {
                        fs::create_dir(&ext)
                            .map_err(|e| format!("Không tạo được thư mục đích: {e}"))?;
                        let h = open_no_follow(&cur, FILE_READ_ATTRIBUTES.0, SHARE_ALL)
                            .map_err(|e| format!("Không mở được thư mục vừa tạo: {e}"))?;
                        let st = file_info(&h)
                            .map_err(|e| format!("Không kiểm tra được thư mục vừa tạo: {e}"))?;
                        if is_reparse(st.attrs) || !st.is_dir() {
                            return Err("Thư mục đích vừa tạo không hợp lệ".into());
                        }
                        let norm = normalize_path(&strip_extended(&cur));
                        if !created.iter().any(|c| c.eq_ignore_ascii_case(&norm)) {
                            created.push(norm.clone());
                            if let Some(w) = jw.as_deref_mut() {
                                let _ = w.record_mkdir(&norm);
                            }
                        }
                    }
                    Err(e) => return Err(format!("Không truy cập được thư mục đích: {e}")),
                }
            }
            Component::CurDir | Component::ParentDir => {
                return Err("Đường dẫn đích chứa thành phần không hợp lệ".into());
            }
        }
    }

    let final_h = open_no_follow(Path::new(&clean), FILE_READ_ATTRIBUTES.0, SHARE_ALL)
        .map_err(|e| format!("Không mở được thư mục đích: {e}"))?;
    let final_st =
        file_info(&final_h).map_err(|e| format!("Không đọc được thông tin thư mục đích: {e}"))?;
    if is_reparse(final_st.attrs) {
        return Err("Đường dẫn đích chứa liên kết hoặc junction".into());
    }
    if !final_st.is_dir() {
        return Err("Thư mục đích bị thay bằng file".into());
    }
    Ok((final_h, final_st))
}

fn copy_zone_identifier(src_bytes: &[u8], dest_path: &Path) {
    if src_bytes.is_empty() {
        return;
    }
    let mut stream = to_extended(dest_path).into_os_string();
    stream.push(":Zone.Identifier");
    let _ = fs::write(stream, src_bytes);
}

fn set_readonly(path: &Path, readonly: bool) {
    if !readonly {
        return;
    }
    let wide: Vec<u16> = to_extended(path).as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: `wide` kết thúc NUL và chỉ đặt cờ chỉ đọc lên file tạm vừa tạo.
    unsafe {
        let _ = SetFileAttributesW(PCWSTR(wide.as_ptr()), FILE_ATTRIBUTE_READONLY);
    }
}

/// Chép khác ổ: ghi sang tên tạm cạnh đích, kiểm tra cỡ, giữ giờ và `Zone.Identifier`, đổi tên không ghi đè, rồi mới xoá nguồn.
#[allow(clippy::too_many_arguments)]
fn move_cross_drive(
    src_path: &Path,
    src_handle: &File,
    src_stat: &FileStat,
    dest_dir: &Path,
    dest_dir_handle: &File,
    dest_leaf: &str,
    orig_leaf: &str,
    opts: ExecOpts,
) -> Result<String, io::Error> {
    if src_stat.is_dir() {
        return Err(io::Error::other("Không hỗ trợ chép thư mục khác ổ đĩa"));
    }
    let zone = read_zone_bytes(src_path).unwrap_or_default();
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!("{TEMP_PREFIX}{}-{seq}.tmp", std::process::id());
    let tmp_path = dest_dir.join(&tmp_name);

    let result = (|| -> io::Result<String> {
        let mut reader = File::open(to_extended(src_path))?;
        let mut writer = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(to_extended(&tmp_path))?;

        let mut buf = [0u8; 64 * 1024];
        let mut total = 0u64;
        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            if let Some(limit) = opts.max_copy_bytes
                && total.saturating_add(n as u64) > limit
            {
                return Err(io::Error::from_raw_os_error(ERROR_DISK_FULL.0 as i32));
            }
            writer.write_all(&buf[..n])?;
            total = total.saturating_add(n as u64);
        }

        // So cỡ đã chép và xác nhận file nguồn không thay đổi trong lúc chép.
        let now_src = file_info(src_handle)?;
        if total != src_stat.size || now_src.size != src_stat.size || now_src.modified != src_stat.modified {
            return Err(io::Error::other("File thay đổi trong lúc sao chép"));
        }

        // Giữ giờ tạo, truy cập và sửa cuối, ép ghi xuống đĩa trước khi đổi tên.
        // SAFETY: `writer` là handle mở có quyền ghi, ba con trỏ `FILETIME` hợp lệ trên stack.
        unsafe {
            let _ = SetFileTime(
                HANDLE(writer.as_raw_handle()),
                Some(&src_stat.created_ft),
                Some(&src_stat.accessed_ft),
                Some(&src_stat.modified_ft),
            );
        }
        flush_file(&mut writer)?;
        drop(writer);
        drop(reader);

        copy_zone_identifier(&zone, &tmp_path);
        set_readonly(&tmp_path, src_stat.is_readonly());

        // Đổi tên file tạm thành đích bằng `FileRenameInfoEx` (không ghi đè, tự tăng số trên tên gốc nếu trùng).
        let tmp_handle = open_no_follow(&tmp_path, DELETE.0 | FILE_READ_ATTRIBUTES.0 | SYNCHRONIZE.0, SHARE_PIN)?;
        let (stem, ext) = split_ext(orig_leaf);
        let mut chosen = dest_leaf.to_string();
        let mut n = 1usize;
        loop {
            match rename_by_handle(&tmp_handle, dest_dir, dest_dir_handle, &chosen) {
                Ok(()) => break,
                Err(e) if is_exists_err(&e) && n < 10_000 => {
                    n += 1;
                    chosen = format!("{stem} {n}{ext}");
                }
                Err(e) => return Err(e),
            }
        }
        drop(tmp_handle);

        // Chỉ xoá nguồn SAU KHI đích đã có mặt đầy đủ trên đĩa.
        let final_dest = dest_dir.join(&chosen);
        if let Err(del_err) = delete_by_handle(src_handle) {
            let _ = fs::remove_file(to_extended(&final_dest));
            return Err(del_err);
        }
        Ok(chosen)
    })();

    if result.is_err() {
        let _ = fs::remove_file(to_extended(&tmp_path));
    }
    result
}

struct OpenedMember<'a> {
    item: &'a PlanItem,
    handle: File,
    stat: FileStat,
}

fn verify_and_open_item<'a>(item: &'a PlanItem) -> Result<OpenedMember<'a>, String> {
    let from = Path::new(&item.from);
    let h = open_no_follow(from, DELETE.0 | FILE_READ_ATTRIBUTES.0 | SYNCHRONIZE.0, SHARE_PIN)
        .map_err(|_| "File đang được chương trình khác mở hoặc không truy cập được".to_string())?;
    let st = file_info(&h).map_err(|e| format!("Không đọc được thông tin file: {e}"))?;
    if is_reparse(st.attrs) {
        return Err("File là liên kết hoặc reparse point".into());
    }
    if st.file_id != item.file_id {
        return Err("File đã bị thay thế sau khi xem trước".into());
    }
    if !item.is_dir && (st.size != item.size || st.modified != item.modified) {
        return Err("File đã thay đổi sau khi xem trước".into());
    }
    if !st.final_path.eq_ignore_ascii_case(&normalize_path(&item.from)) {
        return Err("Đường dẫn file đã thay đổi sau khi xem trước".into());
    }
    Ok(OpenedMember { item, handle: h, stat: st })
}

fn leaf_name(path: &str) -> &str {
    path.rsplit_once(['\\', '/']).map_or(path, |(_, name)| name)
}

fn parent_dir(path: &str) -> Option<&str> {
    path.rsplit_once(['\\', '/']).map(|(dir, _)| dir)
}

/// Thực thi kế hoạch cho các mục được chọn. Ghi sổ trước khi chuyển file đầu tiên, Thùng rác chạy sau cùng.
pub(crate) fn execute_plan(
    plan: &Plan,
    selected_ids: &[String],
    auto: bool,
    store: &JournalStore,
    trash: &dyn Trash,
    opts: ExecOpts,
) -> Result<HistoryEntry, String> {
    let selected: HashSet<&str> = selected_ids.iter().map(String::as_str).collect();
    let chosen: Vec<&PlanItem> = plan.items.iter().filter(|i| selected.contains(i.id.as_str())).collect();

    let at = now_unix();
    let run_id = store.new_run_id(at);
    let planned: Vec<PlannedMove> = chosen
        .iter()
        .map(|i| PlannedMove {
            from: i.from.clone(),
            to: i.to.clone(),
            trash: i.trash,
            is_dir: i.is_dir,
            size: i.size,
            modified: i.modified,
            file_id: i.file_id,
        })
        .collect();

    let mut jw = JournalWriter::create(&store.dir, &run_id, &plan.folder, at, auto, None, planned)
        .map_err(|e| format!("Không ghi được sổ giao dịch: {e}"))?;

    // Gom theo nhóm file đi chung (file chính đứng đầu) và tách riêng nhóm vào Thùng rác để chạy sau cùng.
    let mut regular_groups: Vec<Vec<&PlanItem>> = Vec::new();
    let mut trash_groups: Vec<Vec<&PlanItem>> = Vec::new();
    let mut group_pos: HashMap<&str, (bool, usize)> = HashMap::new();

    for item in chosen {
        let lead = item.leader.as_deref().unwrap_or(&item.source);
        if let Some(&(is_trash, idx)) = group_pos.get(lead) {
            let list = if is_trash { &mut trash_groups[idx] } else { &mut regular_groups[idx] };
            if item.leader.is_none() {
                list.insert(0, item);
            } else {
                list.push(item);
            }
        } else if item.trash {
            let idx = trash_groups.len();
            trash_groups.push(vec![item]);
            group_pos.insert(lead, (true, idx));
        } else {
            let idx = regular_groups.len();
            regular_groups.push(vec![item]);
            group_pos.insert(lead, (false, idx));
        }
    }

    let mut moves = Vec::new();
    let mut created_dirs = Vec::new();
    let mut skipped = Vec::new();
    let mut dest_cache: HashMap<String, (File, FileStat)> = HashMap::new();

    // 1. Chuyển các nhóm file thường trước.
    for group in regular_groups {
        // Kiểm tra và mở handle cho TẤT CẢ file trong nhóm đi chung trước khi chuyển bất kỳ file nào.
        let mut opened = Vec::with_capacity(group.len());
        let mut group_err: Option<String> = None;
        for item in &group {
            match verify_and_open_item(item) {
                Ok(m) => opened.push(m),
                Err(why) => {
                    group_err = Some(why);
                    break;
                }
            }
        }
        if let Some(reason) = group_err {
            drop(opened);
            for item in group {
                let s = Skipped { name: item.source.clone(), reason: reason.clone() };
                let _ = jw.record_skip(&s);
                skipped.push(s);
            }
            continue;
        }

        let Some(dest_dir_str) = parent_dir(&group[0].to) else {
            for item in group {
                let s = Skipped { name: item.source.clone(), reason: "Đường dẫn đích không hợp lệ".into() };
                let _ = jw.record_skip(&s);
                skipped.push(s);
            }
            continue;
        };
        let dest_key = dest_dir_str.to_lowercase();
        if !dest_cache.contains_key(&dest_key) {
            match ensure_safe_dir(Path::new(dest_dir_str), &mut created_dirs, Some(&mut jw)) {
                Ok(pair) => {
                    dest_cache.insert(dest_key.clone(), pair);
                }
                Err(reason) => {
                    drop(opened);
                    for item in group {
                        let s = Skipped { name: item.source.clone(), reason: reason.clone() };
                        let _ = jw.record_skip(&s);
                        skipped.push(s);
                    }
                    continue;
                }
            }
        }
        let (dest_handle, dest_stat) = &dest_cache[&dest_key];

        // Dùng tên gốc của file chính để nếu phát sinh trùng tên lúc chạy sẽ tăng thành `tên 3.pdf` thay vì `tên 2 2.pdf`.
        let lead_src = opened[0].item.source.as_str();
        let (lead_stem, lead_ext) = if opened[0].item.is_dir {
            (lead_src, "")
        } else {
            split_ext(lead_src)
        };
        let endings: Vec<String> = opened
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let src_name = m.item.source.as_str();
                if i == 0 {
                    lead_ext.to_string()
                } else {
                    ending_after(lead_src, src_name)
                        .unwrap_or_else(|| split_ext(src_name).1)
                        .to_string()
                }
            })
            .collect();

        let cross_drive = opts.force_cross_drive
            || opened.iter().any(|m| m.stat.file_id.volume != dest_stat.file_id.volume);

        if cross_drive {
            // Chép khác ổ từng file trong nhóm.
            let mut moved_group: Vec<MoveRecord> = Vec::new();
            let mut fail_reason: Option<String> = None;
            for m in &opened {
                let leaf = leaf_name(&m.item.to);
                match move_cross_drive(
                    Path::new(&m.item.from),
                    &m.handle,
                    &m.stat,
                    Path::new(dest_dir_str),
                    dest_handle,
                    leaf,
                    &m.item.source,
                    opts,
                ) {
                    Ok(chosen_leaf) => {
                        let actual_to = format!("{dest_dir_str}\\{chosen_leaf}");
                        let new_id = open_no_follow(Path::new(&actual_to), FILE_READ_ATTRIBUTES.0, SHARE_ALL)
                            .and_then(|f| file_info(&f))
                            .map_or(m.stat.file_id, |s| s.file_id);
                        moved_group.push(MoveRecord {
                            from: m.item.from.clone(),
                            to: actual_to,
                            trash: false,
                            trashed: String::new(),
                            is_dir: m.item.is_dir,
                            size: m.stat.size,
                            modified: m.stat.modified,
                            file_id: new_id,
                            undone: false,
                        });
                    }
                    Err(e) => {
                        fail_reason = Some(format!("Không chuyển được sang ổ khác: {e}"));
                        break;
                    }
                }
            }
            drop(opened);
            // Lỗi giữa nhóm thì phần đã sang tới nơi vẫn phải có trong sổ, không thì hết đường hoàn tác.
            if let Some(reason) = fail_reason {
                for item in group.iter().filter(|i| moved_group.iter().all(|m| m.from != i.from)) {
                    let s = Skipped { name: item.source.clone(), reason: reason.clone() };
                    let _ = jw.record_skip(&s);
                    skipped.push(s);
                }
            }
            for rec in moved_group {
                let _ = jw.record_done(&rec);
                moves.push(rec);
            }
            continue;
        }

        // Cùng ổ đĩa: đổi tên nguyên tử bằng `FileRenameInfoEx`.
        let mut suffix = 1usize;
        let mut final_names: Vec<String> = opened.iter().map(|m| leaf_name(&m.item.to).to_string()).collect();
        let mut moved_indices: Vec<(usize, String)> = Vec::new();
        let mut group_failed: Option<String> = None;

        'attempt: loop {
            moved_indices.clear();
            let mut collision = false;
            for (i, m) in opened.iter().enumerate() {
                match rename_by_handle(&m.handle, Path::new(dest_dir_str), dest_handle, &final_names[i]) {
                    Ok(()) => moved_indices.push((i, final_names[i].clone())),
                    Err(e) if is_exists_err(&e) => {
                        collision = true;
                        break;
                    }
                    Err(e) if is_cross_device_err(&e) => {
                        group_failed = Some(format!("Không thể đổi tên qua ổ đĩa khác: {e}"));
                        break;
                    }
                    Err(e) => {
                        group_failed = Some(format!("Không chuyển được file: {e}"));
                        break;
                    }
                }
            }
            if !collision && group_failed.is_none() {
                break 'attempt;
            }
            // Trả các thành viên đã đổi tên trong cùng nhóm về chỗ cũ trước khi thử số tiếp theo hoặc bỏ qua.
            if let Ok(src_dir_h) = open_no_follow(Path::new(&plan.folder), FILE_READ_ATTRIBUTES.0, SHARE_ALL) {
                for &(idx, _) in moved_indices.iter().rev() {
                    let _ = rename_by_handle(
                        &opened[idx].handle,
                        Path::new(&plan.folder),
                        &src_dir_h,
                        &opened[idx].item.source,
                    );
                }
            }
            if group_failed.is_some() {
                break 'attempt;
            }
            suffix += 1;
            if suffix >= 10_000 {
                group_failed = Some("Quá nhiều file trùng tên ở đích".into());
                break 'attempt;
            }
            final_names = endings
                .iter()
                .map(|end| format!("{lead_stem} {suffix}{end}"))
                .collect();
        }

        if let Some(reason) = group_failed {
            drop(opened);
            for item in group {
                let s = Skipped { name: item.source.clone(), reason: reason.clone() };
                let _ = jw.record_skip(&s);
                skipped.push(s);
            }
        } else {
            let mut records = Vec::with_capacity(opened.len());
            for (m, dest_leaf) in opened.iter().zip(final_names) {
                let actual_to = format!("{dest_dir_str}\\{dest_leaf}");
                records.push(MoveRecord {
                    from: m.item.from.clone(),
                    to: actual_to,
                    trash: false,
                    trashed: String::new(),
                    is_dir: m.item.is_dir,
                    size: m.stat.size,
                    modified: m.stat.modified,
                    file_id: m.stat.file_id,
                    undone: false,
                });
            }
            drop(opened);
            for rec in records {
                let _ = jw.record_done(&rec);
                moves.push(rec);
            }
        }
    }

    // Thả handle thư mục đích để không giữ chân thư mục nếu cần dọn thư mục rỗng.
    drop(dest_cache);

    // 2. Thùng rác chạy SAU CÙNG.
    for group in trash_groups {
        let mut verified = Vec::with_capacity(group.len());
        let mut group_err = None;
        for item in &group {
            match verify_and_open_item(item) {
                Ok(m) => verified.push((item, m.stat)),
                Err(why) => {
                    group_err = Some(why);
                    break;
                }
            }
        }
        if let Some(reason) = group_err {
            for item in group {
                let s = Skipped { name: item.source.clone(), reason: reason.clone() };
                let _ = jw.record_skip(&s);
                skipped.push(s);
            }
            continue;
        }
        // Đã kiểm tra xong toàn bộ nhóm và đóng handle trước khi gọi `IFileOperation`.
        for (item, st) in verified {
            match trash.recycle(Path::new(&item.from)) {
                Ok(trashed_path) => {
                    let trashed_str = trashed_path
                        .as_deref()
                        .map(|p| normalize_path(&strip_extended(p)))
                        .unwrap_or_default();
                    let new_id = (!trashed_str.is_empty())
                        .then(|| {
                            open_no_follow(Path::new(&trashed_str), FILE_READ_ATTRIBUTES.0, SHARE_ALL)
                                .and_then(|f| file_info(&f))
                                .ok()
                                .map(|s| s.file_id)
                        })
                        .flatten()
                        .unwrap_or(st.file_id);
                    let rec = MoveRecord {
                        from: item.from.clone(),
                        to: String::new(),
                        trash: true,
                        trashed: trashed_str,
                        is_dir: item.is_dir,
                        size: st.size,
                        modified: st.modified,
                        file_id: new_id,
                        undone: false,
                    };
                    let _ = jw.record_done(&rec);
                    moves.push(rec);
                }
                Err(e) => {
                    let s = Skipped {
                        name: item.source.clone(),
                        reason: format!("Không chuyển được vào Thùng rác: {e}"),
                    };
                    let _ = jw.record_skip(&s);
                    skipped.push(s);
                }
            }
        }
    }

    // Xoá các thư mục mình vừa tạo nhưng cuối cùng rỗng (chẳng hạn mọi file vào đó đều bị bỏ qua).
    remove_empty_dirs(&created_dirs);
    created_dirs.retain(|d| to_extended(Path::new(d)).exists());

    jw.commit(RunStatus::Done)
        .map_err(|e| format!("Không chốt được sổ giao dịch: {e}"))?;
    store.prune();

    Ok(HistoryEntry {
        id: run_id,
        folder: plan.folder.clone(),
        at,
        auto,
        undo_of: None,
        status: RunStatus::Done,
        moves,
        created_dirs,
        skipped,
    })
}

fn forget_recycle_meta(trashed: &Path) {
    if let Some(name) = trashed.file_name().and_then(|n| n.to_str())
        && let Some(rest) = name.strip_prefix("$R")
    {
        let _ = fs::remove_file(to_extended(&trashed.with_file_name(format!("$I{rest}"))));
    }
}

fn move_back_one(
    cur_path: &Path,
    orig_from: &Path,
    expected_id: FileId,
    is_trash: bool,
    opts: ExecOpts,
) -> Result<MoveRecord, String> {
    let h = open_no_follow(cur_path, DELETE.0 | FILE_READ_ATTRIBUTES.0 | SYNCHRONIZE.0, SHARE_PIN)
        .map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                USER_MOVED_MSG.to_string()
            } else {
                format!("Không mở được file để hoàn tác: {e}")
            }
        })?;
    let st = file_info(&h).map_err(|e| format!("Không đọc được thông tin file: {e}"))?;
    if is_reparse(st.attrs) {
        return Err("File tại đích là liên kết, không hoàn tác".into());
    }
    if expected_id.index != 0 && st.file_id != expected_id {
        return Err(USER_MOVED_MSG.into());
    }
    if to_extended(orig_from).exists() {
        return Err("Tên cũ đã có file khác, không ghi đè".into());
    }
    let Some(parent) = orig_from.parent() else {
        return Err("Đường dẫn cũ không hợp lệ".into());
    };
    let mut ignored_created = Vec::new();
    let (dest_h, dest_st) = ensure_safe_dir(parent, &mut ignored_created, None)?;
    let leaf = leaf_name(&orig_from.to_string_lossy()).to_string();

    if opts.force_cross_drive || st.file_id.volume != dest_st.file_id.volume {
        move_cross_drive(cur_path, &h, &st, parent, &dest_h, &leaf, &leaf, opts)
            .map_err(|e| format!("Không đưa file về ổ cũ được: {e}"))?;
    } else {
        rename_by_handle(&h, parent, &dest_h, &leaf).map_err(|e| {
            if is_exists_err(&e) {
                "Tên cũ đã có file khác, không ghi đè".into()
            } else {
                format!("Không đưa file về chỗ cũ được: {e}")
            }
        })?;
    }
    drop(h);
    if is_trash {
        forget_recycle_meta(cur_path);
    }
    Ok(MoveRecord {
        from: normalize_path(&strip_extended(cur_path)),
        to: normalize_path(&strip_extended(orig_from)),
        trash: false,
        trashed: String::new(),
        is_dir: st.is_dir(),
        size: st.size,
        modified: st.modified,
        file_id: st.file_id,
        undone: false,
    })
}

fn remove_empty_dirs(dirs: &[String]) {
    // Xoá từ thư mục sâu nhất lên trước; `remove_dir` chỉ xoá khi thực sự rỗng.
    let mut sorted = dirs.to_vec();
    sorted.sort_by_key(|d| std::cmp::Reverse(d.len()));
    for d in sorted {
        let _ = fs::remove_dir(to_extended(Path::new(&d)));
    }
}

/// Hoàn tác cả một lần xếp hoặc một file riêng lẻ (`only_to`).
pub(crate) fn execute_undo(
    run_id: &str,
    only_to: Option<&str>,
    store: &JournalStore,
    opts: ExecOpts,
) -> Result<HistoryEntry, String> {
    let orig = store
        .find(run_id)
        .ok_or_else(|| format!("Không tìm thấy lần xếp {run_id}"))?;
    if orig.entry.status != RunStatus::Done {
        return Err("Chỉ hoàn tác được lần xếp đã hoàn tất".into());
    }

    let targets: Vec<&MoveRecord> = orig
        .entry
        .moves
        .iter()
        .filter(|m| !m.undone)
        .filter(|m| {
            only_to.is_none_or(|want| {
                m.to.eq_ignore_ascii_case(want)
                    || (!m.trashed.is_empty() && m.trashed.eq_ignore_ascii_case(want))
                    || m.from.eq_ignore_ascii_case(want)
            })
        })
        .collect();

    let at = now_unix();
    if targets.is_empty() {
        return Ok(HistoryEntry {
            id: store.new_run_id(at),
            folder: orig.entry.folder,
            at,
            auto: false,
            undo_of: Some(run_id.to_string()),
            status: RunStatus::Done,
            moves: vec![],
            created_dirs: vec![],
            skipped: vec![Skipped {
                name: orig.entry.id,
                reason: "Lần xếp này đã được hoàn tác".into(),
            }],
        });
    }

    let undo_id = store.new_run_id(at);
    let planned: Vec<PlannedMove> = targets
        .iter()
        .rev()
        .map(|m| PlannedMove {
            from: if m.trash { m.trashed.clone() } else { m.to.clone() },
            to: m.from.clone(),
            trash: false,
            is_dir: m.is_dir,
            size: m.size,
            modified: m.modified,
            file_id: m.file_id,
        })
        .collect();

    let mut jw = JournalWriter::create(
        &store.dir,
        &undo_id,
        &orig.entry.folder,
        at,
        false,
        Some(run_id.to_string()),
        planned,
    )
    .map_err(|e| format!("Không ghi được sổ hoàn tác: {e}"))?;

    let mut moves = Vec::new();
    let mut skipped = Vec::new();

    for m in targets.into_iter().rev() {
        let cur = if m.trash {
            if m.trashed.is_empty() {
                let s = Skipped {
                    name: leaf_name(&m.from).into(),
                    reason: "File nằm trong Thùng rác và không rõ đường dẫn khôi phục".into(),
                };
                let _ = jw.record_skip(&s);
                skipped.push(s);
                continue;
            }
            m.trashed.as_str()
        } else {
            m.to.as_str()
        };

        match move_back_one(Path::new(cur), Path::new(&m.from), m.file_id, m.trash, opts) {
            Ok(rec) => {
                let _ = jw.record_done(&rec);
                moves.push(rec);
            }
            Err(reason) => {
                let s = Skipped { name: leaf_name(&m.from).into(), reason };
                let _ = jw.record_skip(&s);
                skipped.push(s);
            }
        }
    }

    remove_empty_dirs(&orig.entry.created_dirs);

    jw.commit(RunStatus::Done)
        .map_err(|e| format!("Không chốt được sổ hoàn tác: {e}"))?;
    store.prune();

    Ok(HistoryEntry {
        id: undo_id,
        folder: orig.entry.folder,
        at,
        auto: false,
        undo_of: Some(run_id.to_string()),
        status: RunStatus::Done,
        moves,
        created_dirs: vec![],
        skipped,
    })
}

fn clean_leftover_temps(dirs: &[String]) {
    for dir in dirs {
        if let Ok(rd) = fs::read_dir(to_extended(Path::new(dir))) {
            for e in rd.flatten() {
                if e.file_name().to_string_lossy().starts_with(TEMP_PREFIX) {
                    let _ = fs::remove_file(e.path());
                }
            }
        }
    }
}

/// Xử lý sổ dở dang lúc mở app: `rollback = true` ("Trả về chỗ cũ") hoặc `false` ("Để nguyên").
pub(crate) fn execute_recover(
    run_id: &str,
    rollback: bool,
    store: &JournalStore,
) -> Result<HistoryEntry, String> {
    let run = store
        .find(run_id)
        .ok_or_else(|| format!("Không tìm thấy sổ dở dang {run_id}"))?;
    if run.entry.status != RunStatus::Pending {
        return Ok(run.entry);
    }

    // Gom mọi thư mục đích có thể còn sót file tạm của bản chép khác ổ.
    let mut dest_dirs: Vec<String> = run.entry.created_dirs.clone();
    for p in &run.planned {
        if let Some(dir) = parent_dir(&p.to)
            && !dest_dirs.iter().any(|d| d.eq_ignore_ascii_case(dir))
        {
            dest_dirs.push(dir.to_string());
        }
    }
    clean_leftover_temps(&dest_dirs);

    if !rollback {
        store
            .append_commit(&run.file_path, RunStatus::Dismissed)
            .map_err(|e| format!("Không cập nhật được sổ: {e}"))?;
        store.prune();
        let mut entry = run.entry;
        entry.status = RunStatus::Dismissed;
        return Ok(entry);
    }

    // Gom các file đã chuyển: cả những dòng `done` lẫn các mục `planned` thực tế đã nằm ở đích trước khi mất điện.
    let mut to_restore: Vec<(String, String, FileId, bool)> = Vec::new();
    let mut seen_from: HashSet<String> = HashSet::new();

    for m in run.entry.moves.iter().rev() {
        let cur = if m.trash { m.trashed.clone() } else { m.to.clone() };
        if !cur.is_empty() && seen_from.insert(m.from.to_lowercase()) {
            to_restore.push((cur, m.from.clone(), m.file_id, m.trash));
        }
    }
    for p in run.planned.iter().rev() {
        if p.trash || p.to.is_empty() || !seen_from.insert(p.from.to_lowercase()) {
            continue;
        }
        // Nếu mất điện xảy ra ngay sau khi đổi tên trên NTFS nhưng trước khi kịp ghi dòng `done`, file đang nằm ở `p.to` với đúng `file_id`.
        if !to_extended(Path::new(&p.from)).exists()
            && let Ok(h) = open_no_follow(Path::new(&p.to), FILE_READ_ATTRIBUTES.0, SHARE_ALL)
            && let Ok(st) = file_info(&h)
            && st.file_id == p.file_id
        {
            to_restore.push((p.to.clone(), p.from.clone(), p.file_id, false));
        }
    }

    let mut restored = Vec::new();
    let mut skipped = Vec::new();
    for (cur, orig_from, fid, is_trash) in to_restore {
        match move_back_one(Path::new(&cur), Path::new(&orig_from), fid, is_trash, ExecOpts::default()) {
            Ok(rec) => restored.push(rec),
            Err(reason) => skipped.push(Skipped { name: leaf_name(&orig_from).into(), reason }),
        }
    }

    // Xoá các thư mục con rỗng trong thư mục gốc đã tạo trong lần dở dang đó.
    let root_lower = normalize_path(&run.entry.folder).to_lowercase();
    let mut dirs_to_clean = run.entry.created_dirs.clone();
    for d in dest_dirs {
        let dl = normalize_path(&d).to_lowercase();
        if dl.starts_with(&root_lower)
            && dl.len() > root_lower.len()
            && !dirs_to_clean.iter().any(|x| x.eq_ignore_ascii_case(&d))
        {
            dirs_to_clean.push(d);
        }
    }
    remove_empty_dirs(&dirs_to_clean);

    store
        .append_commit(&run.file_path, RunStatus::RolledBack)
        .map_err(|e| format!("Không chốt được sổ khôi phục: {e}"))?;
    store.prune();

    Ok(HistoryEntry {
        id: run.entry.id,
        folder: run.entry.folder,
        at: run.entry.at,
        auto: run.entry.auto,
        undo_of: run.entry.undo_of,
        status: RunStatus::RolledBack,
        moves: restored,
        created_dirs: vec![],
        skipped,
    })
}
