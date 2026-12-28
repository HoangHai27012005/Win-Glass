//! Hai ngôn ngữ giao diện. Mỗi câu ghi tiếng Việt và tiếng Anh cạnh nhau ngay chỗ dùng, nên không có file dịch nào bị lệch.
//!
//! - `t!("Đang tải", "Loading")` cho câu cố định, trả về `&str`.
//! - `tf!("Còn {n} phút", "{n} min left")` cho câu có số liệu, trả về `String`, viết như `format!`.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn set_english(on: bool) {
    ENGLISH.store(on, Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Relaxed)
}

#[macro_export]
macro_rules! t {
    ($vi:expr, $en:expr $(,)?) => {
        if $crate::lang::english() { $en } else { $vi }
    };
}

#[macro_export]
macro_rules! tf {
    ($vi:literal, $en:literal $(, $($arg:tt)*)?) => {
        if $crate::lang::english() { format!($en $(, $($arg)*)?) } else { format!($vi $(, $($arg)*)?) }
    };
}


/// Hai bảng tĩnh dùng chung mã và thứ tự. Chọn lại mỗi lần đọc, không cấp phát.
pub struct Table<T: 'static> {
    pub(crate) vi: &'static [T],
    pub(crate) en: &'static [T],
}

impl<T> std::ops::Deref for Table<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        crate::t!(self.vi, self.en)
    }
}

impl<T: Copy> IntoIterator for Table<T> {
    type Item = T;
    type IntoIter = std::iter::Copied<std::slice::Iter<'static, T>>;
    fn into_iter(self) -> Self::IntoIter {
        crate::t!(self.vi, self.en).iter().copied()
    }
}

impl<'a, T> IntoIterator for &'a Table<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

// Khai báo một lần để hai bảng luôn có cùng cấu trúc.
macro_rules! table {
    ($label:ident, $items:expr) => {
        $crate::lang::Table {
            vi: {
                const fn $label(vi: &'static str, _: &'static str) -> &'static str { vi }
                &$items
            },
            en: {
                const fn $label(_: &'static str, en: &'static str) -> &'static str { en }
                &$items
            },
        }
    };
}
pub(crate) use table;

#[test]
fn both_languages_side_by_side() {
    let n = 5;
    let read = || (t!("Đang tải", "Loading"), tf!("Còn {n} phút", "{n} min left"), tf!("{} trên {}", "{1} of {0}", 1, 2));
    assert_eq!(read(), ("Đang tải", "Còn 5 phút".into(), "1 trên 2".into()));
}

#[test]
fn switch_language_and_search() {
    // Cờ dùng chung, chạy riêng để không đổi ngôn ngữ của các bài khác.
    if std::env::var_os("PILUNE_LANG_TEST").is_none() {
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "lang::switch_language_and_search"])
            .env("PILUNE_LANG_TEST", "1")
            .status().unwrap();
        assert!(result.success());
        return;
    }
    use crate::{data::Clock, fmt, settings, widget};
    for english in [true, false] {
        set_english(english);
        assert_eq!(widget::find("clipboard").unwrap().name, if english { "Clipboard" } else { "Kho tạm" });
        for q in ["Clipboard", "Kho tạm"] {
            assert!(settings::search(q).iter().any(|i| i.id == "clipboard"));
        }
        let clock = Clock { weekday: 0, month: 12, day: 26, ..Default::default() };
        let src = crate::search::Source {
            apps: &[], repos: &[], pinned: &[], hidden: &[], uses: &[], plugins: &[], now: 0, clock,
        };
        use crate::search::{Found, Setting, find};
        for q in ["Clipboard", "kho tam"] {
            assert!(find(q, &src).contains(&Found::Widget("clipboard")));
        }
        for q in ["Free up RAM", "Dọn RAM"] {
            assert!(find(q, &src).contains(&Found::Setting(Setting::CleanRam)));
        }
        let page = &crate::windows_pages::PAGES[0];
        assert_eq!(page.name(), if english { page.en } else { page.vi });
        for q in [page.name(), page.alternate_name()] {
            assert!(find(q, &src).contains(&Found::WindowsPage(0)));
        }
        for q in ["Nhật Bản", "Japan"] {
            assert!(widget::zones::search(q, &[]).iter().any(|city| city.name == "Tokyo"));
        }
        let mut app = crate::app::App::new(Default::default(), Default::default());
        app.clock = clock;
        app.config.clock.weekday = true;
        app.config.clock.date = crate::config::DateStyle::Text;
        assert_eq!(app.bar_date(), if english { "Mon, Dec 26" } else { "T2 26 thg 12" });
        assert_eq!(fmt::group_thousands("1234567"), if english { "1,234,567" } else { "1.234.567" });
        let amount = if english { "1.234" } else { "1,234" };
        assert_eq!(widget::online::money::parse_amount(amount), Some(1.234));
        assert_eq!(widget::online::money::fmt_amount(1.234), amount);
        assert_eq!(fmt::date(&clock), if english { "Mon, Dec 26" } else { "Thứ 2, 26 tháng 12" });
        assert_eq!(fmt::bytes(3 << 29), if english { "1.5 GB" } else { "1,5 GB" });
    }
}
