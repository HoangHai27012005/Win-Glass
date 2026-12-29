use crate::data::{Clock, Unix};

const MINUTE: i64 = 60;
const HOUR: i64 = 3_600;
const DAY: i64 = 86_400;

const KB: u64 = 1 << 10;
const MB: u64 = 1 << 20;
const GB: u64 = 1 << 30;
const TB: u64 = 1 << 40;

pub fn until(from: Unix, to: Unix) -> String {
    let diff = to.saturating_sub(from);
    if diff <= 0 {
        return crate::t!("0 phút", "0 min").into();
    }
    if diff >= DAY {
        return crate::tf!("{} ngày", "{}d", diff / DAY);
    }
    let mins = (diff / MINUTE).max(1);
    let h = mins / 60;
    let m = mins % 60;
    match (h, m) {
        (0, m) => crate::tf!("{m} phút", "{m} min"),
        (h, 0) => crate::tf!("{h} giờ", "{h} hr"),
        (h, m) => crate::tf!("{h} giờ {m} phút", "{h} hr {m} min"),
    }
}

pub fn ago(from: Unix, now: Unix) -> String {
    let diff = now.saturating_sub(from);
    if diff < MINUTE {
        crate::t!("vừa xong", "just now").into()
    } else if diff < HOUR {
        crate::tf!("{} phút trước", "{} min ago", diff / MINUTE)
    } else if diff < DAY {
        crate::tf!("{} giờ trước", "{} hr ago", diff / HOUR)
    } else if diff < 2 * DAY {
        crate::t!("hôm qua", "yesterday").into()
    } else {
        crate::tf!("{} ngày trước", "{}d ago", diff / DAY)
    }
}

pub fn reset(now: &Clock, at: Unix) -> String {
    let now_sec_in_day = i64::from(now.hour) * HOUR + i64::from(now.minute) * MINUTE + now.unix.rem_euclid(MINUTE);
    let midnight = now.unix.saturating_sub(now_sec_in_day);
    let rel = at.saturating_sub(midnight);
    let day_diff = rel.div_euclid(DAY);
    let sec = rel.rem_euclid(DAY);
    let hh = sec / HOUR;
    let mm = (sec % HOUR) / MINUTE;
    if day_diff == 0 {
        format!("{hh:02}:{mm:02}")
    } else {
        let w = (i64::from(now.weekday) + day_diff).rem_euclid(7) as u8;
        format!("{hh:02}:{mm:02} {}", weekday(w))
    }
}

pub fn bytes(n: u64) -> String {
    if n >= TB {
        format!("{:.1} TB", n as f64 / TB as f64).replace('.', crate::t!(",", "."))
    } else if n >= GB {
        format!("{:.1} GB", n as f64 / GB as f64).replace('.', crate::t!(",", "."))
    } else if n >= MB {
        format!("{} MB", (n + MB / 2) / MB)
    } else if n >= KB {
        format!("{} KB", (n + KB / 2) / KB)
    } else {
        format!("{n} B")
    }
}

pub fn weekday(i: u8) -> &'static str {
    match i % 7 {
        0 => crate::t!("thứ 2", "Mon"),
        1 => crate::t!("thứ 3", "Tue"),
        2 => crate::t!("thứ 4", "Wed"),
        3 => crate::t!("thứ 5", "Thu"),
        4 => crate::t!("thứ 6", "Fri"),
        5 => crate::t!("thứ 7", "Sat"),
        _ => crate::t!("chủ nhật", "Sun"),
    }
}

pub fn month(m: u8) -> &'static str {
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
        .get(usize::from(m.wrapping_sub(1))).copied().unwrap_or("")
}

pub fn date(c: &Clock) -> String {
    if crate::lang::english() {
        return format!("{}, {} {}", weekday(c.weekday), month(c.month), c.day);
    }
    let w = match c.weekday % 7 {
        0 => "Thứ 2",
        1 => "Thứ 3",
        2 => "Thứ 4",
        3 => "Thứ 5",
        4 => "Thứ 6",
        5 => "Thứ 7",
        _ => "Chủ nhật",
    };
    format!("{w}, {} tháng {}", c.day, c.month)
}

pub fn greeting(hour: u8) -> &'static str {
    match hour {
        4..=10 => crate::t!("Chào buổi sáng", "Good morning"),
        11..=12 => crate::t!("Chào buổi trưa", "Good afternoon"),
        13..=17 => crate::t!("Chào buổi chiều", "Good afternoon"),
        _ => crate::t!("Chào buổi tối", "Good evening"),
    }
}

pub(crate) fn group_thousands(digits: &str) -> String {
    let len = digits.len();
    let mut out = String::with_capacity(len + len / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push(crate::t!('.', ','));
        }
        out.push(ch);
    }
    out
}
