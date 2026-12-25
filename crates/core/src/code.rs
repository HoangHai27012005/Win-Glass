//! Tìm mã đăng nhập (OTP 4–8 chữ số) trong tiêu đề và nội dung thông báo.

/// Khoảng cách tối đa (theo số ký tự) giữa từ khoá và dãy số mã đăng nhập.
const MAX_DISTANCE: usize = 80;

const NEGATIVE_PHRASES: &[&str] = &[
    "mã giảm giá",
    "mã khuyến mãi",
    "mã ưu đãi",
    "mã đơn hàng",
    "mã vận đơn",
    "mã giao dịch",
    "mã hóa đơn",
    "mã hoá đơn",
    "mã số thuế",
    "mã bưu chính",
    "mã vùng",
    "mã zip",
    "mã giới thiệu",
    "mã sản phẩm",
    "mã khách hàng",
    "ma giam gia",
    "ma khuyen mai",
    "ma don hang",
    "ma van don",
    "promo code",
    "discount code",
    "coupon code",
    "voucher code",
    "gift code",
    "referral code",
    "zip code",
    "postal code",
    "area code",
    "country code",
    "order code",
    "tracking code",
    "error code",
    "status code",
    "exit code",
    "source code",
    "qr code",
    "bar code",
];

const POSITIVE_KEYWORDS: &[&str] = &[
    "mã xác minh",
    "mã xác thực",
    "mã đăng nhập",
    "mã bảo mật",
    "mã kích hoạt",
    "mã otp",
    "mã pin",
    "mã 2fa",
    "mã bí mật",
    "mã một lần",
    "ma xac minh",
    "ma xac thuc",
    "ma dang nhap",
    "ma otp",
    "xác minh",
    "xác thực",
    "xac minh",
    "xac thuc",
    "mã",
    "otp",
    "code",
    "passcode",
    "verification",
    "verify",
    "2fa",
    "mfa",
    "one-time",
    "onetime",
    "auth",
    "authentication",
    "security",
    "confirmation",
];

/// Tìm chuỗi 4–8 chữ số nằm gần từ khoá xác minh / OTP trong `title` và `body`.
pub fn find(title: &str, body: &str) -> Option<String> {
    let combined = match (title.is_empty(), body.is_empty()) {
        (true, true) => return None,
        (true, false) => body.to_lowercase(),
        (false, true) => title.to_lowercase(),
        (false, false) => format!("{title}\n{body}").to_lowercase(),
    };
    let chars: Vec<char> = combined.chars().collect();
    if chars.is_empty() {
        return None;
    }

    // Che các cụm loại trừ như "mã giảm giá", "promo code" để không kích hoạt từ "mã"/"code".
    let mut blocked = vec![false; chars.len()];
    for phrase in NEGATIVE_PHRASES {
        let pat: Vec<char> = phrase.chars().collect();
        for (start, end) in find_word_matches(&chars, &pat) {
            for slot in &mut blocked[start..end] {
                *slot = true;
            }
        }
    }

    let mut keywords: Vec<(usize, usize)> = Vec::new();
    for kw in POSITIVE_KEYWORDS {
        let pat: Vec<char> = kw.chars().collect();
        for (start, end) in find_word_matches(&chars, &pat) {
            if !blocked[start..end].iter().any(|&b| b) {
                keywords.push((start, end));
            }
        }
    }
    if keywords.is_empty() {
        return None;
    }

    let candidates = find_candidates(&chars);
    let mut best: Option<((bool, usize, usize), String)> = None;

    for (start, end, digits) in candidates {
        let Some(dist) = keywords.iter().map(|&(ks, ke)| span_distance(start, end, ks, ke)).min() else {
            continue;
        };
        if dist > MAX_DISTANCE {
            continue;
        }
        let likely_year = digits.len() == 4
            && digits.parse::<u32>().ok().is_some_and(|y| (1900..=2099).contains(&y));
        let rank = (likely_year, dist, start);
        if best.as_ref().is_none_or(|(b, _)| rank < *b) {
            best = Some((rank, digits));
        }
    }

    best.map(|(_, code)| code)
}

fn find_word_matches(chars: &[char], pat: &[char]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let plen = pat.len();
    if plen == 0 || plen > chars.len() {
        return out;
    }
    for i in 0..=(chars.len() - plen) {
        if chars[i..i + plen] == *pat {
            let left_ok = i == 0 || !chars[i - 1].is_alphanumeric();
            let right_ok = i + plen == chars.len() || !chars[i + plen].is_alphanumeric();
            if left_ok && right_ok {
                out.push((i, i + plen));
            }
        }
    }
    out
}

fn find_candidates(chars: &[char]) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    let n = chars.len();
    let mut i = 0;

    while i < n {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }

        let start = i;
        let mut g0_end = i;
        while g0_end < n && chars[g0_end].is_ascii_digit() {
            g0_end += 1;
        }

        if !valid_left_boundary(chars, start) {
            i = g0_end;
            continue;
        }

        // Thử gom các nhóm chữ số đều nhau ngăn bằng '-' hoặc ' ' (ví dụ 48-29-13, 482 913).
        let sep = if g0_end < n && matches!(chars[g0_end], '-' | ' ') { Some(chars[g0_end]) } else { None };
        let mut groups = vec![(start, g0_end)];
        if let Some(s) = sep {
            let mut pos = g0_end;
            while pos + 1 < n && chars[pos] == s && chars[pos + 1].is_ascii_digit() {
                let gs = pos + 1;
                let mut ge = gs;
                while ge < n && chars[ge].is_ascii_digit() {
                    ge += 1;
                }
                groups.push((gs, ge));
                pos = ge;
            }
        }

        if groups.len() >= 2 {
            let first_len = g0_end - start;
            let equal_groups = groups.iter().all(|&(a, b)| b - a == first_len);
            let total_digits: usize = groups.iter().map(|&(a, b)| b - a).sum();
            let last_end = groups.last().map_or(g0_end, |&(_, e)| e);

            if equal_groups && (4..=8).contains(&total_digits) && valid_right_boundary(chars, last_end) {
                let mut digits = String::with_capacity(total_digits);
                for (a, b) in groups {
                    for &c in &chars[a..b] {
                        digits.push(c);
                    }
                }
                out.push((start, last_end, digits));
                i = last_end;
                continue;
            }

            // Chuỗi nối bằng '-' nhưng khác độ dài (như ngày 2026-12-24): bỏ cả cụm để không cắt nhầm năm.
            if sep == Some('-') {
                i = last_end;
                continue;
            }
        }

        // Nhóm đơn 4–8 chữ số liền nhau.
        let len0 = g0_end - start;
        if (4..=8).contains(&len0) && valid_right_boundary(chars, g0_end) {
            let digits: String = chars[start..g0_end].iter().collect();
            out.push((start, g0_end, digits));
        }
        i = g0_end;
    }

    out
}

fn valid_left_boundary(chars: &[char], start: usize) -> bool {
    if start == 0 {
        return true;
    }
    let prev = chars[start - 1];
    if prev.is_alphanumeric() || matches!(prev, '+' | '$' | '€' | '£' | '₫') {
        return false;
    }
    if matches!(prev, '.' | ',' | ':') && start >= 2 && chars[start - 2].is_ascii_digit() {
        return false;
    }
    true
}

fn valid_right_boundary(chars: &[char], end: usize) -> bool {
    if end >= chars.len() {
        return true;
    }
    let next = chars[end];
    if next.is_alphanumeric() {
        return false;
    }
    if matches!(next, '.' | ',' | ':') && end + 1 < chars.len() && chars[end + 1].is_ascii_digit() {
        return false;
    }
    true
}

fn span_distance(a_start: usize, a_end: usize, b_start: usize, b_end: usize) -> usize {
    if a_start >= b_end { a_start - b_end } else { b_start.saturating_sub(a_end) }
}

#[cfg(test)]
mod tests {
    use super::find;

    #[test]
    fn finds_vietnamese_verification_code() {
        assert_eq!(find("", "Mã xác minh của bạn là 482913").as_deref(), Some("482913"));
    }

    #[test]
    fn finds_hyphen_and_space_grouped_code_near_keyword() {
        assert_eq!(find("", "Your code is 48-29-13").as_deref(), Some("482913"));
        assert_eq!(find("", "Your code is 482 913").as_deref(), Some("482913"));
        assert_eq!(find("Login code", "482 913").as_deref(), Some("482913"));
        assert_eq!(find("", "482 913 is your code").as_deref(), Some("482913"));
    }

    #[test]
    fn finds_short_otp_code() {
        assert_eq!(find("", "OTP: 7391").as_deref(), Some("7391"));
    }

    #[test]
    fn rejects_non_otp_numbers_and_promo_codes() {
        assert_eq!(find("", "Đơn hàng 482913 đã giao"), None);
        assert_eq!(find("", "Gọi 0912345678"), None);
        assert_eq!(find("", "Mã giảm giá SALE50"), None);
        assert_eq!(find("", "Mã giảm giá 482913"), None);
        assert_eq!(find("", "OTP: 123456789"), None);
        assert_eq!(find("Pin yếu", "Pin tai nghe còn 1200 mAh"), None);
        assert_eq!(find("", "Mã PIN: 7391").as_deref(), Some("7391"));
    }

    #[test]
    fn ignores_date_and_picks_code_with_unicode() {
        assert_eq!(
            find("Bảo mật 🔒", "Ngày 2026-12-24: mã xác thực 654321 của bạn").as_deref(),
            Some("654321")
        );
    }
}
