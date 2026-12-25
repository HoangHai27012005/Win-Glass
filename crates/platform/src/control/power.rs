//! Chế độ nguồn, thời lượng pin, Không làm phiền và ánh sáng đêm.
use crate::worker::{PollHandle, Worker};
use pilune_core::{
    data::{Power, PowerMode},
    msg::{ControlPage, Emit, Event, Set},
};
use std::{
    ffi::c_void,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use windows::{
    Win32::System::{
        Com::{CLSCTX_ALL, CoCreateInstance},
        LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
        Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
        Registry::*,
    },
    core::{GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, Interface, PCWSTR, PWSTR, s, w},
};

pub struct PowerPlan {
    worker: Worker,
    emit: Emit,
    poll: Mutex<Option<(PollHandle, Arc<()>)>>,
}
impl PowerPlan {
    pub fn start(worker: &Worker, emit: Emit) -> Self {
        Self { worker: worker.clone(), emit, poll: Mutex::new(None) }
    }
    pub fn watch(&self, page: Option<ControlPage>) {
        let mut poll = self.poll.lock().unwrap();
        if page != Some(ControlPage::Main) {
            *poll = None;
            return;
        }
        if poll.is_none() {
            let emit = self.emit.clone();
            let page = Arc::new(());
            let active = Arc::downgrade(&page);
            let handle = self.worker.every(5, move || {
                if active.strong_count() == 0 {
                    return;
                }
                let power = read();
                if active.strong_count() > 0 {
                    emit(Event::Power(power));
                }
            });
            *poll = Some((handle, page));
        }
    }
    pub fn set(&self, set: Set) {
        let emit = self.emit.clone();
        let active = self.poll.lock().unwrap().as_ref().map(|(_, p)| Arc::downgrade(p));
        self.worker.run(move || {
            // Đóng thẻ ngay sau khi bấm thì lệnh vẫn phải chạy, chỉ khỏi báo lại.
            let mut quiet = None;
            match set {
                Set::Mode(m) => {
                    overlay(Some(m));
                }
                Set::Quiet(on) => {
                    quiet = set_quiet(on).map(|()| on);
                }
                Set::Night(on) => {
                    night(Some(on));
                }
                _ => return,
            }
            if active.is_some_and(|a| a.strong_count() > 0) {
                let mut power = read();
                // Windows đổi ngay nhưng vài trăm mili giây sau mới ghi bản ghi mà `read` đọc.
                power.quiet = quiet.or(power.quiet);
                emit(Event::Power(power));
            }
        });
    }
}
fn read() -> Power {
    let mut p = SYSTEM_POWER_STATUS::default();
    // SAFETY: Bộ đệm đúng kiểu, chỉ đọc sau khi Windows điền thành công.
    let ok = unsafe { GetSystemPowerStatus(&mut p) }.is_ok();
    Power {
        left: (ok && p.ACLineStatus == 0 && p.BatteryFlag & 0x88 == 0 && p.BatteryLifeTime != u32::MAX)
            .then_some(p.BatteryLifeTime / 60),
        mode: overlay(None),
        quiet: quiet(),
        night: night(None),
    }
}
fn guid(m: PowerMode) -> GUID {
    GUID::from_u128(match m {
        PowerMode::Balanced => 0,
        PowerMode::Performance => 0xded574b5_45a0_4f42_8737_46345c09c238,
        PowerMode::Saver => 0x961cc777_2547_4f9d_8174_7d86181b8a7a,
    })
}
fn mode(id: GUID) -> Option<PowerMode> {
    [PowerMode::Saver, PowerMode::Balanced, PowerMode::Performance].into_iter().find(|m| guid(*m) == id)
}
fn overlay(set: Option<PowerMode>) -> Option<PowerMode> {
    type Overlay = unsafe extern "system" fn(*mut GUID) -> u32;
    // SAFETY: Chỉ nạp DLL hệ thống và giữ nó tới khi gọi xong các hàm nhận GUID.
    unsafe {
        let dll = LoadLibraryExW(w!("powrprof.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let result = (|| {
            let get: Overlay = std::mem::transmute(GetProcAddress(dll, s!("PowerGetActualOverlayScheme"))?);
            let put: Overlay = std::mem::transmute(GetProcAddress(dll, s!("PowerSetActiveOverlayScheme"))?);
            let mut id = GUID::zeroed();
            if get(&mut id) != 0 {
                return None;
            }
            let current = mode(id)?;
            if let Some(m) = set
                && m != current
                && put(&mut guid(m)) == 0
            {
                return Some(m);
            }
            Some(current)
        })();
        let _ = windows::Win32::Foundation::FreeLibrary(dll);
        result
    }
}

const ROOT: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\DefaultAccount\\Current");
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: Mỗi Key sở hữu một khoá đã mở thành công.
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}
/// Đọc một bản ghi, và ghi đè khi `change` trả bản mới. Trả bản đang nằm trong registry sau đó.
fn record(suffix: &str, change: impl FnOnce(&[u8]) -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    // SAFETY: Mở khoá đã có, giới hạn kích thước tên và dữ liệu theo bộ đệm cấp sẵn.
    unsafe {
        let mut root = HKEY::default();
        RegOpenKeyExW(HKEY_CURRENT_USER, ROOT, None, KEY_ENUMERATE_SUB_KEYS, &mut root).ok().ok()?;
        let root = Key(root);
        let mut path = None;
        for i in 0.. {
            let mut name = [0u16; 256];
            let mut n = name.len() as u32;
            let status = RegEnumKeyExW(root.0, i, Some(PWSTR(name.as_mut_ptr())), &mut n, None, None, None, None);
            if status == windows::Win32::Foundation::ERROR_NO_MORE_ITEMS {
                break;
            }
            status.ok().ok()?;
            let name = String::from_utf16(&name[..n as usize]).ok()?;
            if name.split_once('$').is_some_and(|(_, s)| s == suffix) {
                if path.is_some() {
                    return None;
                }
                path = Some(HSTRING::from(format!("{name}\\{suffix}")));
            }
        }
        let mut key = HKEY::default();
        RegOpenKeyExW(root.0, &path?, None, KEY_QUERY_VALUE | KEY_SET_VALUE, &mut key).ok().ok()?;
        let key = Key(key);
        let mut buf = [0u8; 256];
        let mut n = buf.len() as u32;
        RegGetValueW(key.0, None, w!("Data"), RRF_RT_REG_BINARY, None, Some(buf.as_mut_ptr().cast()), Some(&mut n))
            .ok()
            .ok()?;
        let data = buf.get(..n as usize)?;
        let Some(new) = change(data) else { return Some(data.into()) };
        RegSetValueExW(key.0, w!("Data"), None, REG_BINARY, Some(&new)).ok().ok()?;
        Some(new)
    }
}

const QUIET_OFF: PCWSTR = w!("Microsoft.QuietHoursProfile.Unrestricted");
const QUIET_ON: PCWSTR = w!("Microsoft.QuietHoursProfile.PriorityOnly");

/// Đang bật "Không làm phiền" ở mức nào cũng là bật.
fn quiet() -> Option<bool> {
    read_quiet(&record("windows.data.donotdisturb.quiethourssettings", |_| None)?)
}
fn read_quiet(data: &[u8]) -> Option<bool> {
    let (_, payload) = unwrap(data)?;
    if payload.is_empty() {
        return Some(false);
    }
    let names = |what: &str| {
        let what: Vec<u8> = what.encode_utf16().flat_map(u16::to_le_bytes).collect();
        payload.windows(what.len()).any(|w| w == what)
    };
    names("Microsoft.QuietHoursProfile.").then(|| !names("Profile.Unrestricted"))
}

/// Tự ghi bản ghi thì Windows không để ý, nên nhờ chính thành phần mà trang Cài đặt dùng. Không có tài liệu chính thức.
fn set_quiet(on: bool) -> Option<()> {
    #[repr(C)]
    struct Vtbl {
        base: IUnknown_Vtbl,
        get_profile: usize,
        put_profile: unsafe extern "system" fn(*mut c_void, PCWSTR) -> HRESULT,
    }
    const CLASS: GUID = GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf);
    const QUIET_HOURS: GUID = GUID::from_u128(0x6bff4732_81ec_4ffb_ae67_b6c1bc29631f);
    let _com = crate::icons::ComGuard::init();
    // SAFETY: Chỉ gọi khi đối tượng nhận đúng IID. Bảng hàm đã đối chiếu trên Windows 11 26300: hai hàm đầu sau
    // IUnknown là đọc và đặt mức đang chọn.
    unsafe {
        let object: IUnknown = CoCreateInstance(&CLASS, None, CLSCTX_ALL).ok()?;
        let mut raw = std::ptr::null_mut();
        object.query(&QUIET_HOURS, &mut raw).ok().ok()?;
        let quiet = IUnknown::from_raw(raw);
        let table = &**raw.cast::<*const Vtbl>();
        (table.put_profile)(quiet.as_raw(), if on { QUIET_ON } else { QUIET_OFF }).ok().ok()
    }
}

fn night(set: Option<bool>) -> Option<bool> {
    // Có cả bản `bluelightreductionstateperdevice`, nhưng Windows 11 26300 chỉ đọc và ghi bản này.
    let data = record("windows.data.bluelightreduction.bluelightreductionstate", |data| {
        let on = set.filter(|on| read_night(data) == Some(!on))?;
        with_night(data, on, SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs())
    })?;
    read_night(&data)
}

/// Có trường nào lạ thì thôi, để không ghi đè thứ mình không hiểu.
fn read_night(data: &[u8]) -> Option<bool> {
    let (_, payload) = unwrap(data)?;
    if payload.is_empty() {
        return Some(false);
    }
    let body = payload.strip_prefix(BOND)?;
    let (on, mut end) = body.strip_prefix(&[0x10, 0]).map_or((false, body), |b| (true, b));
    // Trường đầu chỉ có khi người dùng tự bấm, không có khi bật theo lịch.
    for field in [[0xd0, 0x0a], [0xc6, 0x14]] {
        if let Some(mut rest) = end.strip_prefix(&field) {
            number(&mut rest)?;
            end = rest;
        }
    }
    (end == [0]).then_some(on)
}

fn with_night(data: &[u8], on: bool, now: u64) -> Option<Vec<u8>> {
    read_night(data)?;
    let (last, _) = unwrap(data)?;
    let mut p = BOND.to_vec();
    if on {
        p.extend([0x10, 0]);
    }
    p.extend([0xd0, 0x0a, 2, 0xc6, 0x14]);
    push_time(&mut p, (now + UNIX_TO_1601) * 10_000_000);
    p.push(0);
    // Windows bỏ qua bản ghi không mới hơn bản nó đang có, mà mốc của nó có thể đi trước đồng hồ.
    Some(wrap(&p, now.max(last.saturating_add(2))))
}

/// Đầu của mỗi khối dữ liệu Bond.
const BOND: &[u8] = &[0x43, 0x42, 1, 0];
/// Số giây từ năm 1601 tới năm 1970.
const UNIX_TO_1601: u64 = 11_644_473_600;
const HEADER: &[u8] = &[0x43, 0x42, 1, 0, 0x0a, 2, 1, 0, 0x2a, 6];
/// Bản ghi của tính năng chưa bật lần nào.
const EMPTY: &[u8] = &[0x43, 0x42, 1, 0, 0x0a, 2, 1, 0, 0x2a, 0x2a, 0, 0, 0];

/// Lấy mốc thời gian và phần ruột của một bản ghi.
fn unwrap(data: &[u8]) -> Option<(u64, &[u8])> {
    if data == EMPTY {
        return Some((0, &[]));
    }
    let mut rest = data.strip_prefix(HEADER)?;
    let time = number(&mut rest)?;
    let (len, tail) = rest.strip_prefix(&[0x2a, 0x2b, 0x0e])?.split_first()?;
    let payload = tail.strip_suffix(&[0, 0, 0])?;
    (payload.len() == usize::from(*len)).then_some((time, payload))
}

/// Số viết theo nhóm 7 bit, nhóm thấp trước.
fn number(rest: &mut &[u8]) -> Option<u64> {
    let n = rest.iter().take(10).position(|b| *b < 128)? + 1;
    let (digits, tail) = rest.split_at(n);
    *rest = tail;
    Some(digits.iter().enumerate().fold(0, |v, (i, b)| v | u64::from(b & 127) << (7 * i)))
}
fn push_time(buf: &mut Vec<u8>, mut n: u64) {
    while n >= 128 {
        buf.push(n as u8 | 128);
        n >>= 7;
    }
    buf.push(n as u8);
}
fn wrap(payload: &[u8], now: u64) -> Vec<u8> {
    let mut data = HEADER.to_vec();
    push_time(&mut data, now);
    data.extend([0x2a, 0x2b, 0x0e, payload.len() as u8]);
    data.extend(payload);
    data.extend([0, 0, 0]);
    data
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlay_guid_to_mode() {
        for m in [PowerMode::Balanced, PowerMode::Performance, PowerMode::Saver] {
            assert_eq!(mode(guid(m)), Some(m));
        }
        assert_eq!(mode(GUID::from_u128(1)), None);
    }
    fn bytes(hex: &str) -> Vec<u8> {
        hex.split(' ').map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
    }

    /// Hai bản ghi do chính Windows 11 26300 ghi khi bật rồi tắt trong Cài đặt.
    const NIGHT_ON: &str = "43 42 01 00 0a 02 01 00 2a 06 bd d9 b4 d9 06 2a 2b 0e 15 43 42 01 00 10 00 d0 0a 02 c6 14 \
                            88 c7 e2 a4 b7 f6 e4 ee 01 00 00 00 00";
    const NIGHT_OFF: &str = "43 42 01 00 0a 02 01 00 2a 06 c1 d9 b4 d9 06 2a 2b 0e 13 43 42 01 00 d0 0a 02 c6 14 \
                             ad d2 a1 b9 b7 f6 e4 ee 01 00 00 00 00";

    #[test]
    fn night_records_match_windows() {
        let (on, off) = (bytes(NIGHT_ON), bytes(NIGHT_OFF));
        assert_eq!((read_night(&on), read_night(&off)), (Some(true), Some(false)));
        // Ghi vào đúng giây đó thì chỉ khác phần lẻ dưới một giây của mốc bên trong.
        let time = |data: &[u8]| {
            let mut rest = &data[data.len() - 13..];
            number(&mut rest).unwrap() / 10_000_000
        };
        for (from, on, to) in [(&off, true, &on), (&on, false, &off), (&EMPTY.to_vec(), true, &on)] {
            let unix = time(to) - UNIX_TO_1601;
            let got = with_night(from, on, unix).unwrap();
            assert_eq!(got.len(), to.len());
            assert_eq!(time(&got), time(to));
            let head = got.len() - 13;
            assert_eq!(got[15..head], to[15..head]);
            assert_eq!(got[got.len() - 4..], to[to.len() - 4..]);
        }
    }

    #[test]
    fn records_round_trip_and_unknown_ones_are_left_alone() {
        // Bật theo lịch thì không có trường "tự bấm".
        let schedule = [BOND, &[0xc6, 0x14, 0x80, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 1, 0]].concat();
        for mut data in [EMPTY.to_vec(), bytes(NIGHT_OFF), wrap(&schedule, 1_700_000_000)] {
            let mut last = unwrap(&data).unwrap().0;
            for on in [true, false, true] {
                assert_eq!(read_night(&data), Some(!on));
                // Bấm hai lần trong cùng một giây thì mốc vẫn phải tiến lên.
                data = with_night(&data, on, 1_700_000_001).unwrap();
                assert_eq!(read_night(&data), Some(on));
                let (time, _) = unwrap(&data).unwrap();
                assert!(time > last, "{time} không mới hơn {last}");
                last = time;
            }
            for i in 0..data.len() {
                assert!(with_night(&data[..i], true, 1).is_none());
            }
            data[0] = 0;
            assert!(with_night(&data, true, 1).is_none());
        }
        let odd = wrap(&[BOND, &[0x10, 0, 0xca, 0x32, 0, 0]].concat(), 1);
        assert!(with_night(&odd, true, 2).is_none());
        // Mốc hỏng không được làm tràn số.
        assert!(with_night(&wrap(&[BOND, &[0]].concat(), u64::MAX), true, 2).is_some());
    }

    #[test]
    fn quiet_is_on_at_any_level() {
        let record = |level: &str| {
            let name = format!("Microsoft.QuietHoursProfile.{level}");
            let mut p = vec![0x43, 0x42, 1, 0, 0xc2, 10, 1, 0xd2, 20, name.len() as u8];
            p.extend(name.encode_utf16().flat_map(u16::to_le_bytes));
            p.extend([0xca, 40, 0, 0]);
            wrap(&p, 1_700_000_000)
        };
        assert_eq!(read_quiet(&record("Unrestricted")), Some(false));
        assert_eq!(read_quiet(&record("PriorityOnly")), Some(true));
        assert_eq!(read_quiet(&record("AlarmsOnly")), Some(true));
        assert_eq!((read_quiet(EMPTY), read_quiet(&[]), read_quiet(&wrap(BOND, 1))), (Some(false), None, None));
    }
}
