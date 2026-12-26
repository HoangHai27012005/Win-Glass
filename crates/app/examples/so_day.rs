//! Sáu mươi ô số đổi ngẫu nhiên, so điểm ảnh với bản vừa dựng. Cửa sổ nằm ngoài vùng nhìn thấy.
//!
//! `so_day <thư mục ảnh> <hạt> <n|h|r>`: `n` bình thường, `h` xen lúc ẩn, `r` xen lúc Windows tắt hiệu ứng động. Chạy 50 giây, phải ra 0 ô lệch.

use std::time::{Duration, Instant};

use pilune_core::color::{Color, WHITE};
use pilune_ui::node::{Fill, Key, Motion, Node, col, row, text};
use pilune_ui::{Frame, RectF, Shadow, Ui, Win, save_png};
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW};

const N: usize = 60;

fn pump(ms: u64) {
    let until = Instant::now() + Duration::from_millis(ms);
    let mut msg = MSG::default();
    loop {
        // SAFETY: Chỉ phát tin của luồng thử.
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
        }
        if Instant::now() >= until { return; }
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn cell(i: usize, v: u32) -> Node<()> {
    let s = format!("{v}%");
    let len = s.len();
    let kids: Vec<Node<()>> = s.chars().enumerate().map(|(k, ch)| {
        let n = text(ch.to_string(), 14.5, 600).color(WHITE);
        if ch.is_ascii_digit() { n.key(Key::at(&format!("o{i}"), len - 1 - k), Motion::Roll) } else { n }
    }).collect();
    row([row(kids)]).size(60.0, 24.0)
}

fn frame(v: &[u32]) -> Vec<Frame<()>> {
    let rows: Vec<Node<()>> = v.chunks(10).enumerate().map(|(r, c)| row(c.iter().enumerate().map(|(k, &x)| cell(r * 10 + k, x)).collect::<Vec<_>>())).collect();
    vec![Frame {
        id: Key::of("khung"), rect: RectF { x: 0.0, y: 0.0, w: 600.0, h: 144.0 }, radius: [0.0; 4], fill: Fill::Color(Color::rgb(0x101010)),
        shadow: Shadow::None, opacity: 1.0, from: None, into: None, content: col(rows), enter: None, leave: None,
    }]
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (out, mut rng, mode) = (std::path::PathBuf::from(&a[1]), a[2].parse::<u64>().unwrap(), a[3].clone());
    let seed = rng;
    let mut next = |n: u64| { rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (rng >> 33) % n };
    let ui = Ui::new().unwrap();
    let win = Win::<()>::new(&ui, false, |_| {}).unwrap();
    win.origin(-9000, -3000 + seed as i32 * 300, 1.0);
    let mut v = vec![5u32; N];
    let mut last = vec![Vec::<(u32, u128)>::new(); N];
    win.set(frame(&v));
    win.visible(true);
    let start = Instant::now();
    let (mut round, mut changes, mut wrong) = (0, 0, 0);
    while start.elapsed() < Duration::from_secs(50) {
        round += 1;
        for _ in 0..12 {
            for _ in 0..next(12) {
                let i = next(N as u64) as usize;
                v[i] = [0, 7, 8, 9, 10, 13, 58, 99, 100][next(9) as usize];
                last[i].push((v[i], start.elapsed().as_millis()));
                changes += 1;
            }
            if mode == "r" { ui.reduced_motion(next(4) == 0); }
            if mode == "h" && next(5) == 0 { win.visible(false); pump(next(60)); }
            win.set(frame(&v));
            win.visible(true);
            pump([0, 0, 5, 16, 33, 90, 250, 700][next(8) as usize]);
        }
        ui.reduced_motion(false);
        pump(1100);
        let fresh = Win::<()>::new(&ui, false, |_| {}).unwrap();
        fresh.origin(-7000, -3000 + seed as i32 * 300, 1.0);
        fresh.set(frame(&v));
        fresh.visible(true);
        pump(450);
        let shot = |w: &Win<()>| pilune_platform::snap::capture_window_wgc(w.hwnd());
        let (Ok(p), Ok(q)) = (shot(&win), shot(&fresh)) else { println!("không chụp được"); continue };
        if (p.w, p.h) != (q.w, q.h) { println!("khác cỡ {}x{} {}x{}", p.w, p.h, q.w, q.h); continue; }
        let mut cells = std::collections::BTreeMap::new();
        for (n, (x, y)) in p.px.chunks(4).zip(q.px.chunks(4)).enumerate() {
            if x.iter().zip(y).any(|(a, b)| a.abs_diff(*b) > 90) {
                let (px, py) = (n as u32 % p.w, n as u32 / p.w);
                *cells.entry((py / 24 * 10 + px / 60) as usize).or_insert(0) += 1;
            }
        }
        cells.retain(|_, n| *n > 8);
        if !cells.is_empty() {
            wrong += cells.len();
            for (i, n) in cells.iter().take(4) { println!("vòng {round} ô {i} lệch {n} điểm: {:?}", last.get(*i).map(|l| &l[l.len().saturating_sub(5)..])); }
            if wrong < 30 { save_png(&p, &out.join(format!("day-{mode}-{seed}-{round}.png"))).unwrap(); }
            win.set(vec![]);
            pump(300);
            win.set(frame(&v));
        }
        last.iter_mut().for_each(Vec::clear);
    }
    println!("{mode} hạt {seed}: {round} vòng, {changes} lần đổi, {wrong} ô lệch");
}
