//! Màu và bộ màu lấy từ hình nền.

use std::sync::Arc;

use crate::data::{Bitmap, Pic};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    /// 0 là trong suốt, 1 là đặc.
    pub a: f32,
}

impl Color {
    pub const fn rgb(hex: u32) -> Self {
        Self { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8, a: 1.0 }
    }
    pub const fn alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }
}

pub const WHITE: Color = Color::rgb(0xffffff);
/// Chữ phụ.
pub const MUTED: Color = WHITE.alpha(0.7);
pub const BLACK: Color = Color::rgb(0x000000);
/// Nền ô trong bảng chính, và nền ô nhỏ trong thẻ.
pub const TILE: Color = WHITE.alpha(0.085);
pub const TILE2: Color = WHITE.alpha(0.07);
/// Bốn màu này chỉ dùng để báo trạng thái.
pub const OK: Color = Color::rgb(0x3fd07c);
pub const WARN: Color = Color::rgb(0xffa22e);
pub const BAD: Color = Color::rgb(0xff6259);
pub const INFO: Color = Color::rgb(0x4aa8ff);

/// Bộ màu của một màn hình, tính từ hình nền của chính màn hình đó.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// Màu nhấn (`--ac`).
    pub accent: Color,
    /// Màu nhấn nhạt dùng trên thanh (`--acl`): 58% màu nhấn trộn với trắng.
    pub accent_light: Color,
    /// Màu thẻ ở mép trên (`--t1`) và màu nền tối nhất (`--t2`).
    pub top: Color,
    pub deep: Color,
    /// Hình nền thu nhỏ rồi làm mờ, dùng cho nền bảng chính.
    pub backdrop: Option<Pic>,
    /// Nền của dải Notch ở mép trên và mép dưới, xem [`strip`]. `None` khi hình nền là một màu hoặc chưa đọc xong.
    pub strip: Option<[Pic; 2]>,
    /// Hình nền thu rất nhỏ, cho cụm ở góc trái. `None` khi chưa đọc xong.
    pub thumb: Option<Pic>,
}

const FALLBACK_ACCENT: Color = Color::rgb(0x8ab4ff);
const FALLBACK_TOP: Color = Color::rgb(0x202020);
const FALLBACK_DEEP: Color = Color::rgb(0x101010);

/// Tính bộ màu từ ảnh nền BGRA (nhân sẵn alpha). Ảnh xám hoặc rỗng dùng `#8ab4ff` trên nền xám đen.
pub fn theme(bgra: &Bitmap, backdrop: Option<Pic>) -> Theme {
    let fallback = || Theme {
        accent: FALLBACK_ACCENT,
        accent_light: mix_white(FALLBACK_ACCENT, 0.58),
        top: FALLBACK_TOP,
        deep: FALLBACK_DEEP,
        backdrop: backdrop.clone(),
        strip: None,
        thumb: None,
    };

    let Some(expected) = (bgra.w as usize).checked_mul(bgra.h as usize).and_then(|n| n.checked_mul(4)) else {
        return fallback();
    };
    if bgra.w == 0 || bgra.h == 0 || bgra.px.len() < expected {
        return fallback();
    }

    // Lấy mẫu lưới tối đa 32×18 và gom theo 18 khoảng tông màu (mỗi khoảng 20°).
    const BINS: usize = 18;
    let sw = bgra.w.min(32);
    let sh = bgra.h.min(18);
    let mut bins = [(0.0f32, 0.0f32, 0.0f32, 0.0f32); BINS]; // (đếm, cos, sin, tổng bão hoà)
    let mut opaque = 0u32;
    let mut chromatic = 0u32;

    for iy in 0..sh {
        let y = ((iy as u64 * bgra.h as u64 + bgra.h as u64 / 2) / sh as u64).min(bgra.h as u64 - 1) as usize;
        for ix in 0..sw {
            let x = ((ix as u64 * bgra.w as u64 + bgra.w as u64 / 2) / sw as u64).min(bgra.w as u64 - 1) as usize;
            let i = (y * bgra.w as usize + x) * 4;
            let (mut b, mut g, mut r, a) = (bgra.px[i], bgra.px[i + 1], bgra.px[i + 2], bgra.px[i + 3]);
            if a == 0 {
                continue;
            }
            if a < 255 {
                let a16 = u16::from(a);
                r = ((u16::from(r) * 255) / a16).min(255) as u8;
                g = ((u16::from(g) * 255) / a16).min(255) as u8;
                b = ((u16::from(b) * 255) / a16).min(255) as u8;
            }
            opaque += 1;

            let chroma = r.max(g).max(b) - r.min(g).min(b);
            let (h, s, l) = rgb_to_hsl(r, g, b);
            if chroma < 10 || !(0.06..=0.94).contains(&l) {
                continue;
            }
            chromatic += 1;
            let bi = ((h / (360.0 / BINS as f32)) as usize) % BINS;
            let rad = h.to_radians();
            bins[bi].0 += 1.0;
            bins[bi].1 += rad.cos();
            bins[bi].2 += rad.sin();
            bins[bi].3 += s;
        }
    }

    // Ít hơn 5% điểm có màu rõ rệt thì coi là ảnh xám.
    if opaque == 0 || chromatic * 20 < opaque {
        return fallback();
    }

    let mut best = 0;
    let mut best_score = -1.0f32;
    for i in 0..BINS {
        let prev = (i + BINS - 1) % BINS;
        let next = (i + 1) % BINS;
        let score = bins[i].0 + 0.5 * bins[prev].0 + 0.5 * bins[next].0;
        if score > best_score {
            best_score = score;
            best = i;
        }
    }

    let prev = (best + BINS - 1) % BINS;
    let next = (best + 1) % BINS;
    let w = bins[best].0 + 0.5 * bins[prev].0 + 0.5 * bins[next].0;
    let sx = bins[best].1 + 0.5 * bins[prev].1 + 0.5 * bins[next].1;
    let sy = bins[best].2 + 0.5 * bins[prev].2 + 0.5 * bins[next].2;
    let s_sum = bins[best].3 + 0.5 * bins[prev].3 + 0.5 * bins[next].3;

    let hue = sy.atan2(sx).to_degrees().rem_euclid(360.0);
    let sat = ((s_sum / w) * 1.45).clamp(0.50, 0.60);
    let accent = hsl_to_color(hue, sat, 0.68);

    Theme {
        accent,
        accent_light: mix_white(accent, 0.58),
        top: hsl_to_color(hue, 0.43, 0.124),
        deep: hsl_to_color(hue, 0.42, 0.061),
        backdrop,
        strip: None,
        thumb: None,
    }
}

/// Dải nền của thanh ở dáng Notch: mép trên hoặc mép dưới của hình nền đã làm mờ, tươi hơn một chút, và tối vừa đủ để chữ trắng luôn
/// đọc rõ, như thanh menu của macOS. Ảnh chỉ cao một pixel vì dải đã mờ theo chiều dọc.
pub fn strip(b: &Bitmap) -> Option<[Pic; 2]> {
    let (w, h) = (b.w as usize, b.h as usize);
    if w == 0 || h == 0 || b.px.len() < w * h * 4 {
        return None;
    }
    // Ảnh cao hơn màn hình 16:9 thì Windows cắt đều trên dưới.
    let seen = h.min(w * 9 / 16).max(1);
    let (top, rows) = ((h - seen) / 2, (seen / 12).max(1));
    Some([top, top + seen - rows].map(|from| edge(b, from, rows)))
}

/// Một mép của [`strip`]: gộp `rows` hàng từ hàng `top`.
fn edge(b: &Bitmap, top: usize, rows: usize) -> Pic {
    const N: usize = 60;
    // Độ sáng cao nhất của nền: chữ trắng tương phản ít nhất 7:1.
    const BRIGHTEST: f32 = 0.10;
    let w = b.w as usize;
    let mut row: Vec<[f32; 3]> = (0..N)
        .map(|i| {
            let (from, to) = (i * w / N, ((i + 1) * w / N).max(i * w / N + 1));
            let mut sum = [0.0; 3];
            for p in (top..top + rows).flat_map(|y| (from..to).map(move |x| (y * w + x) * 4)) {
                (0..3).for_each(|c| sum[c] += f32::from(b.px[p + c]));
            }
            sum.map(|v| v / (rows * (to - from)) as f32 / 255.0)
        })
        .collect();
    // Ba lượt trung bình cộng cho ra gần như một vệt mờ Gauss, không để lại sọc dọc.
    const BLUR: isize = 5;
    for _ in 0..3 {
        let near = |i: isize, c| (i - BLUR..=i + BLUR).map(|j| row[j.clamp(0, N as isize - 1) as usize][c]).sum::<f32>();
        row = (0..N as isize).map(|i| [0, 1, 2].map(|c| near(i, c) / (2 * BLUR + 1) as f32)).collect();
    }
    let px = row.into_iter().flat_map(|[blue, green, red]| {
        let gray = 0.114 * blue + 0.587 * green + 0.299 * red;
        let mut v = [blue, green, red].map(|c| (gray + (c - gray) * 1.4).clamp(0.0, 1.0) * 0.82);
        let light = 0.0722 * v[0].powf(2.2) + 0.7152 * v[1].powf(2.2) + 0.2126 * v[2].powf(2.2);
        if light > BRIGHTEST {
            let dim = (BRIGHTEST / light).powf(1.0 / 2.2);
            v = v.map(|c| c * dim);
        }
        let [blue, green, red] = v.map(|c| (c * 255.0).round() as u8);
        [blue, green, red, 255]
    });
    Pic(Arc::new(Bitmap { w: N as u32, h: 1, px: px.collect() }))
}

/// Đọc `#8ab4ff` hoặc `8ab4ff`.
pub fn hex(s: &str) -> Option<Color> {
    let s = s.trim().trim_start_matches('#');
    (s.len() == 6).then(|| u32::from_str_radix(s, 16).ok()).flatten().map(Color::rgb)
}

impl Theme {
    /// Giữ nền theo hình nền, chỉ thay màu nhấn.
    pub fn with_accent(&self, accent: Color) -> Theme {
        Theme { accent, accent_light: mix_white(accent, 0.58), ..self.clone() }
    }
}

fn mix_white(c: Color, weight: f32) -> Color {
    let mix = |v: u8| (v as f32 * weight + 255.0 * (1.0 - weight)).round().clamp(0.0, 255.0) as u8;
    Color { r: mix(c.r), g: mix(c.g), b: mix(c.b), a: 1.0 }
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let l = (mx + mn) * 0.5;
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if (mx - r).abs() < f32::EPSILON {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (mx - g).abs() < f32::EPSILON {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    ((h * 60.0).rem_euclid(360.0), s, l)
}

fn hsl_to_color(h: f32, s: f32, l: f32) -> Color {
    let h = h.rem_euclid(360.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c * 0.5;
    let (r, g, b) = match h as u32 {
        0..60 => (c, x, 0.0),
        60..120 => (x, c, 0.0),
        120..180 => (0.0, c, x),
        180..240 => (0.0, x, c),
        240..300 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to_u8 = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Color { r: to_u8(r), g: to_u8(g), b: to_u8(b), a: 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notch_strip_keeps_white_text_readable_on_any_wallpaper() {
        for bgr in [[255u8, 255, 255], [175, 195, 160], [0, 0, 255], [20, 20, 20]] {
            let px = [bgr[0], bgr[1], bgr[2], 255].repeat(64 * 36);
            let [strip, _] = strip(&Bitmap { w: 64, h: 36, px }).unwrap();
            assert_eq!((strip.0.w, strip.0.h, strip.0.px.len()), (60, 1, 240));
            for p in strip.0.px.as_chunks::<4>().0 {
                let lin = |v: u8| (f32::from(v) / 255.0).powf(2.2);
                let light = 0.0722 * lin(p[0]) + 0.7152 * lin(p[1]) + 0.2126 * lin(p[2]);
                assert!(1.05 / (light + 0.05) >= 6.9, "{bgr:?} ra {p:?}");
                assert_eq!(p[3], 255);
            }
        }
        assert!(strip(&Bitmap { w: 0, h: 0, px: vec![] }).is_none());
    }

    #[test]
    fn each_edge_takes_its_own_side_of_the_wallpaper() {
        // Nửa trên xanh dương, nửa dưới đỏ.
        let px = [[200u8, 0, 0, 255].repeat(64 * 18), [0, 0, 200, 255].repeat(64 * 18)].concat();
        let [top, bottom] = strip(&Bitmap { w: 64, h: 36, px }).unwrap();
        assert!(top.0.px[0] > top.0.px[2] && bottom.0.px[2] > bottom.0.px[0]);
    }
}
