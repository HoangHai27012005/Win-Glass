#![cfg_attr(not(test), windows_subsystem = "windows")]
use std::process::ExitCode;
use windows::{
    Win32::{
        Foundation::*,
        Security::*,
        Storage::FileSystem::*,
        System::{
            Environment::*, LibraryLoader::*, Memory::SetSystemFileCacheSize,
            SystemInformation::GetSystemDirectoryW, Threading::*, WindowsProgramming::DRIVE_FIXED,
        },
    },
    core::{Error, PCWSTR, Result},
};

fn dispatch(args: &[&str], mut run: impl FnMut(u8) -> Result<()>) -> Result<()> {
    let [list] = args else {
        return Err(E_INVALIDARG.into());
    };
    let mut selected = [false; 9];
    for token in list.split(',') {
        let [n @ b'2'..=b'8'] = token.as_bytes() else {
            return Err(E_INVALIDARG.into());
        };
        if std::mem::replace(&mut selected[(n - b'0') as usize], true) {
            return Err(E_INVALIDARG.into());
        }
    }
    for zone in 2..=8 {
        if selected[zone as usize] {
            run(zone)?
        }
    }
    Ok(())
}

fn isolate() -> Result<()> {
    // SAFETY: Chạy trước khi tạo luồng; cả hai chuỗi đều kết thúc bằng NUL.
    unsafe {
        SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)?;
        SetEnvironmentStringsW(PCWSTR([0, 0].as_ptr())).ok()?;
        let mut dir = [0; 32768];
        let n = GetSystemDirectoryW(Some(&mut dir)) as usize;
        if n == 0 || n >= dir.len() {
            return Err(E_FAIL.into());
        }
        SetCurrentDirectoryW(PCWSTR(dir.as_ptr())).ok()
    }
}

fn privileged(name: PCWSTR, run: impl FnOnce() -> Result<()>) -> Result<()> {
    // SAFETY: Token riêng của helper, chỉ điều chỉnh một quyền, đóng cả khi có lỗi.
    unsafe {
        let mut luid = LUID::default();
        LookupPrivilegeValueW(None, name, &mut luid)?;
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES, &mut token)?;
        let adjust = |attr| {
            let state = TOKEN_PRIVILEGES {
                PrivilegeCount: 1,
                Privileges: [LUID_AND_ATTRIBUTES {
                    Luid: luid,
                    Attributes: attr,
                }],
            };
            AdjustTokenPrivileges(token, false, Some(&state), 0, None, None)?;
            GetLastError().ok()
        };
        let result = adjust(SE_PRIVILEGE_ENABLED).and_then(|_| {
            let result = run();
            adjust(TOKEN_PRIVILEGES_ATTRIBUTES(0))?;
            result
        });
        CloseHandle(token)?;
        result
    }
}

// Chỉ mở thiết bị đĩa cố định theo GUID Windows trả về, không đọc file.
fn flush_volumes() -> Result<()> {
    // SAFETY: Bộ đệm đủ cho tên volume; bỏ dấu gạch cuối khi mở thiết bị, đóng từng handle.
    unsafe {
        let mut buf = [0; 128];
        let find = FindFirstVolumeW(&mut buf)?;
        let result = (|| {
            loop {
                if GetDriveTypeW(PCWSTR(buf.as_ptr())) == DRIVE_FIXED {
                    let end = buf
                        .iter()
                        .position(|&x| x == 0)
                        .ok_or(Error::from(E_FAIL))?;
                    if end == 0 || buf[end - 1] != 92 {
                        return Err(E_FAIL.into());
                    }
                    buf[end - 1] = 0;
                    let disk = CreateFileW(
                        PCWSTR(buf.as_ptr()),
                        GENERIC_WRITE.0,
                        FILE_SHARE_READ | FILE_SHARE_WRITE,
                        None,
                        OPEN_EXISTING,
                        FILE_FLAGS_AND_ATTRIBUTES(0),
                        None,
                    )?;
                    let flushed = FlushFileBuffers(disk);
                    CloseHandle(disk)?;
                    flushed?;
                }
                if let Err(e) = FindNextVolumeW(find, &mut buf) {
                    return if e.code() == ERROR_NO_MORE_FILES.to_hresult() {
                        Ok(())
                    } else {
                        Err(e)
                    };
                }
            }
        })();
        FindVolumeClose(find)?;
        result
    }
}

// Nguồn ABI: phnt/ntexapi.h, SYSTEM_INFORMATION_CLASS, SYSTEM_MEMORY_LIST_COMMAND, MEMORY_COMBINE_INFORMATION.
#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtSetSystemInformation(class: u32, data: *mut std::ffi::c_void, len: u32) -> NTSTATUS;
}
#[repr(C)]
#[derive(Default)]
struct Combine {
    handle: usize,
    pages: usize,
}

fn run(zone: u8) -> Result<()> {
    // SAFETY: Mỗi lớp nhận đúng kiểu và kích thước trong suốt lời gọi đồng bộ.
    unsafe {
        match zone {
            2 => privileged(SE_INCREASE_QUOTA_NAME, || {
                SetSystemFileCacheSize(usize::MAX, usize::MAX, 0)
            }),
            3 => flush_volumes(),
            4..=6 => privileged(SE_PROF_SINGLE_PROCESS_NAME, || {
                let mut command = u32::from(zone) - 1;
                NtSetSystemInformation(80, (&raw mut command).cast(), 4).ok()
            }),
            7 => NtSetSystemInformation(155, std::ptr::null_mut(), 0).ok(),
            8 => privileged(SE_PROF_SINGLE_PROCESS_NAME, || {
                let mut data = Combine::default();
                NtSetSystemInformation(130, (&raw mut data).cast(), size_of::<Combine>() as u32)
                    .ok()
            }),
            _ => Err(E_INVALIDARG.into()),
        }
    }
}

fn main() -> ExitCode {
    if isolate().is_err() {
        return ExitCode::FAILURE;
    }
    let mut args = std::env::args_os().skip(1);
    let Some(list) = args.next() else {
        return ExitCode::FAILURE;
    };
    if args.next().is_none() && list.to_str().is_some_and(|s| dispatch(&[s], run).is_ok()) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_before_any_action() {
        for args in [
            vec![],
            vec!["2", "3"],
            vec!["2,9"],
            vec!["1"],
            vec![""],
            vec!["2,"],
            vec!["2,2"],
            vec!["02"],
            vec!["-2"],
            vec!["2, 3"],
            vec!["2,3/a"],
        ] {
            assert!(dispatch(&args, |_| panic!("không được chạy")).is_err());
        }
    }
    #[test]
    fn ordered() {
        let mut seen = vec![];
        dispatch(&["8,2,6"], |z| {
            seen.push(z);
            Ok(())
        })
        .unwrap();
        assert_eq!(seen, [2, 6, 8]);
    }
}
