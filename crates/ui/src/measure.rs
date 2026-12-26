//! Đồng hồ riêng của luồng thử. Trừ thời gian khâu con khỏi khâu cha.
use std::{
    cell::RefCell,
    collections::BTreeMap,
    time::{Duration, Instant},
};

#[derive(Default)]
struct Stats {
    totals: BTreeMap<&'static str, (usize, Duration)>,
    stack: Vec<Duration>,
}

thread_local! {
    static STATS: RefCell<Stats> = RefCell::default();
}

pub struct Span(&'static str, Instant);

pub fn span(name: &'static str) -> Span {
    STATS.with_borrow_mut(|s| s.stack.push(Duration::ZERO));
    Span(name, Instant::now())
}

impl Drop for Span {
    fn drop(&mut self) {
        let dt = self.1.elapsed();
        STATS.with_borrow_mut(|s| {
            let children = s.stack.pop().unwrap();
            if let Some(parent) = s.stack.last_mut() {
                *parent += dt;
            }
            let (n, total) = s.totals.entry(self.0).or_default();
            *n += 1;
            *total += dt - children;
        });
    }
}

pub fn take() -> BTreeMap<&'static str, (usize, Duration)> {
    STATS.with_borrow_mut(|s| std::mem::take(&mut s.totals))
}

/// Chỉ ghi tên chặng cố định và thời gian tích luỹ, không ghi đường dẫn hoặc nội dung.
pub fn startup(stage: &'static str) {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let elapsed = START.get_or_init(Instant::now).elapsed();
    eprintln!("[startup] {stage} {elapsed:.2?}");
}
