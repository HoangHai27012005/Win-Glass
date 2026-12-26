//! Luồng nền dùng chung. Mọi việc đọc lặp lại đều chạy trong cùng một nhịp 2 giây.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};

pub const TICK: Duration = Duration::from_secs(2);

type Job = Box<dyn FnOnce() + Send>;

struct Poll {
    job: Weak<Mutex<dyn FnMut() + Send>>,
    bar_only: bool,
    every: u32,
    left: u32,
}

#[derive(Default)]
struct State {
    jobs: VecDeque<Job>,
    polls: Vec<Poll>,
    slow: VecDeque<Job>,
    slow_running: bool,
    paused: bool,
    bar_hidden: bool,
    refresh_bar: bool,
    closed: bool,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    wake: Condvar,
}

// Luồng chỉ giữ hàng đợi. Chủ cuối cùng đánh thức nó để thoát sau các việc đã nhận.
struct Owner {
    queue: Arc<Shared>,
}

impl Drop for Owner {
    fn drop(&mut self) {
        self.queue.state.lock().unwrap_or_else(|e| e.into_inner()).closed = true;
        self.queue.wake.notify_one();
    }
}

#[derive(Clone)]
pub struct Worker(Arc<Owner>);

/// Bỏ nguồn là nhả ngay dữ liệu của nó, kể cả khi đang khoá máy.
/// Một lượt đã bắt đầu vẫn được chạy xong bên ngoài khoá hàng đợi.
pub struct PollHandle {
    _job: Arc<Mutex<dyn FnMut() + Send>>,
    _worker: Worker,
}

/// Chạy một việc có thể đứng chờ rất lâu trên luồng riêng của nó.
pub fn aside(job: impl FnOnce() + Send + 'static) {
    let spawned = thread::Builder::new().name("rieng".into()).spawn(move || {
        let _com = crate::icons::ComGuard::init();
        job();
    });
    drop(spawned);
}

impl Worker {
    pub fn start() -> Self {
        let shared = Arc::new(Shared::default());
        let s = shared.clone();
        thread::Builder::new().name("nen".into()).spawn(move || run(&s)).expect("không tạo được luồng nền");
        Self(Arc::new(Owner { queue: shared }))
    }

    /// Xếp một việc ngắn vào hàng đợi của luồng nền.
    pub fn run(&self, job: impl FnOnce() + Send + 'static) {
        self.0.queue.state.lock().unwrap().jobs.push_back(Box::new(job));
        self.0.queue.wake.notify_one();
    }

    /// Xếp một việc lâu, ví dụ chạy công cụ bên ngoài. Các việc lâu chạy lần lượt trên một luồng riêng,
    /// luồng đó tự hết khi không còn việc.
    pub fn slow(&self, job: impl FnOnce() + Send + 'static) {
        let mut st = self.0.queue.state.lock().unwrap();
        st.slow.push_back(Box::new(job));
        if !std::mem::replace(&mut st.slow_running, true) {
            let s = self.0.queue.clone();
            thread::Builder::new().name("cham".into()).spawn(move || run_slow(&s)).expect("không tạo được luồng chậm");
        }
    }

    /// Chạy `job` ngay lần đầu, rồi lặp lại sau mỗi `every` nhịp 2 giây.
    #[must_use]
    pub fn every(&self, every: u32, job: impl FnMut() + Send + 'static) -> PollHandle {
        self.register(every, false, job)
    }

    /// Chỉ lấy số liệu khi còn thấy thanh. Các việc như tải file và nhắc lịch
    /// vẫn chạy khi chơi game, trừ lúc máy khoá hoặc tắt màn hình.
    #[must_use]
    pub(crate) fn on_bar(&self, every: u32, job: impl FnMut() + Send + 'static) -> PollHandle {
        self.register(every, true, job)
    }

    fn register(&self, every: u32, bar_only: bool, job: impl FnMut() + Send + 'static) -> PollHandle {
        let h: Arc<Mutex<dyn FnMut() + Send>> = Arc::new(Mutex::new(job));
        self.0.queue.state.lock().unwrap().polls.push(Poll {
            job: Arc::downgrade(&h),
            bar_only,
            every: every.max(1),
            left: 0,
        });
        self.0.queue.wake.notify_one();
        PollHandle { _job: h, _worker: self.clone() }
    }

    /// Khoá máy hoặc tắt màn hình thì dừng mọi việc lặp. Việc trong hàng đợi vẫn chạy.
    pub fn pause(&self, on: bool) {
        self.0.queue.state.lock().unwrap().paused = on;
        self.0.queue.wake.notify_one();
    }

    pub fn hide_bar(&self, hidden: bool) {
        let mut st = self.0.queue.state.lock().unwrap();
        if st.bar_hidden != hidden {
            st.bar_hidden = hidden;
            st.refresh_bar = !hidden;
            self.0.queue.wake.notify_one();
        }
    }
}

fn run(s: &Shared) {
    let mut next = Instant::now();
    loop {
        let mut st = s.state.lock().unwrap();
        loop {
            st.polls.retain(|p| p.job.strong_count() > 0);
            if !st.jobs.is_empty() {
                break;
            }
            if st.closed { return; }
            // Việc lặp mới thêm chạy ngay, không chờ hết nhịp.
            if st.refresh_bar {
                for p in &mut st.polls {
                    if p.bar_only { p.left = 0; }
                }
                st.refresh_bar = false;
            }
            let enabled = |p: &Poll| !p.bar_only || !st.bar_hidden;
            if !st.paused && st.polls.iter().any(enabled) {
                let now = Instant::now();
                if now >= next || st.polls.iter().any(|p| p.left == 0 && enabled(p)) {
                    break;
                }
                st = s.wake.wait_timeout(st, next - now).unwrap().0;
            } else {
                st = s.wake.wait(st).unwrap();
            }
        }
        if let Some(j) = st.jobs.pop_front() {
            drop(st);
            j();
            continue;
        }
        let ticked = Instant::now() >= next;
        if ticked {
            next = Instant::now() + TICK;
        }
        // Lấy ra khỏi khoá để việc lặp gọi lại `Worker` được.
        let bar_hidden = st.bar_hidden;
        let mut polls = std::mem::take(&mut st.polls);
        drop(st);
        for p in &mut polls {
            if bar_hidden && p.bar_only { continue; }
            if p.left > 0 && ticked {
                p.left -= 1;
            }
            if p.left == 0 && let Some(job) = p.job.upgrade() {
                (job.lock().unwrap())();
                p.left = p.every;
            }
        }
        let mut st = s.state.lock().unwrap();
        polls.append(&mut st.polls);
        st.polls = polls;
    }
}

fn run_slow(s: &Shared) {
    loop {
        let job = {
            let mut st = s.state.lock().unwrap();
            match st.slow.pop_front() {
                Some(j) => j,
                None => {
                    st.slow_running = false;
                    return;
                }
            }
        };
        job();
    }
}

#[cfg(test)]
pub(crate) fn measure_poll<T>(name: &str, per_min: u64, n: u64, mut job: impl FnMut() -> T) {
    use windows::Win32::{Foundation::FILETIME, System::{Threading::{GetCurrentThread, GetThreadTimes}, WindowsProgramming::QueryThreadCycleTime}};
    let read = || {
        let mut k = FILETIME::default();
        let mut u = FILETIME::default();
        let mut cycles = 0;
        // SAFETY: Chỉ đo luồng thử hiện tại, mọi đầu ra còn sống tới hết lời gọi.
        unsafe {
            let h = GetCurrentThread();
            GetThreadTimes(h, &mut FILETIME::default(), &mut FILETIME::default(), &mut k, &mut u).unwrap();
            QueryThreadCycleTime(h, &mut cycles).unwrap();
        }
        let ticks = |v: FILETIME| (u64::from(v.dwHighDateTime) << 32) | u64::from(v.dwLowDateTime);
        (ticks(k) + ticks(u), cycles)
    };
    std::hint::black_box(job());
    let (t, c) = read();
    let start = Instant::now();
    for _ in 0..n {
        std::hint::black_box(job());
    }
    let elapsed = start.elapsed();
    let (end, cycles) = read();
    let ns = (end - t) * 100 / n;
    eprintln!("{name}: {n} lượt / {elapsed:?}, {ns} ns CPU x {per_min} = {} ns/min, {} cycles/call", ns * per_min, (cycles - c) / n);
}

#[test]
#[ignore]
fn perf_poll_idle() {
    measure_poll("idle", 2, 100000, crate::idle::still_ms);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::mpsc;

    #[test]
    fn drop_releases_paused_source_and_stops_after_queued_jobs() {
        let w = Worker::start();
        let queue = Arc::downgrade(&w.0.queue);
        w.pause(true);
        let pic = Arc::new(());
        let weak = Arc::downgrade(&pic);
        let h = w.every(1, move || { std::hint::black_box(&pic); });
        drop(h);
        assert!(weak.upgrade().is_none());
        let (tx, rx) = mpsc::channel();
        w.run(move || tx.send(()).unwrap());
        drop(w);
        rx.recv_timeout(Duration::from_secs(10)).unwrap();
        let until = Instant::now() + Duration::from_secs(10);
        while queue.strong_count() > 0 {
            assert!(Instant::now() < until);
            thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn hidden_bar_sleeps_until_revealed_without_blocking_background_work() {
        let w = Worker::start();
        w.hide_bar(true);
        let (tx, rx) = mpsc::channel();
        let other = tx.clone();
        let _bar = w.on_bar(30, move || tx.send("bar").unwrap());
        let _background = w.every(30, move || other.send("other").unwrap());
        assert_eq!(rx.recv_timeout(TICK).unwrap(), "other");
        assert!(rx.recv_timeout(Duration::from_millis(80)).is_err());
        w.hide_bar(false);
        assert_eq!(rx.recv_timeout(TICK).unwrap(), "bar");
        w.pause(true);
        w.hide_bar(true);
        w.hide_bar(false);
        assert!(rx.recv_timeout(Duration::from_millis(80)).is_err());
        w.pause(false);
        assert_eq!(rx.recv_timeout(TICK).unwrap(), "bar");
    }

    #[test]
    fn runs_jobs_in_order() {
        let w = Worker::start();
        let (tx, rx) = mpsc::channel();
        for i in 0..5 {
            let tx = tx.clone();
            w.run(move || tx.send(i).unwrap());
        }
        let got: Vec<i32> = (0..5).map(|_| rx.recv_timeout(Duration::from_secs(1)).unwrap()).collect();
        assert_eq!(got, [0, 1, 2, 3, 4]);
    }

    #[test]
    fn poll_runs_at_once_then_stops_when_dropped() {
        let w = Worker::start();
        let n = Arc::new(AtomicU32::new(0));
        let m = n.clone();
        let h = w.every(1, move || {
            m.fetch_add(1, Ordering::SeqCst);
        });
        thread::sleep(Duration::from_millis(200));
        assert_eq!(n.load(Ordering::SeqCst), 1);
        drop(h);
        thread::sleep(TICK + Duration::from_millis(300));
        assert_eq!(n.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn slow_job_does_not_block_quick_job() {
        let w = Worker::start();
        let (tx, rx) = mpsc::channel();
        w.slow(|| thread::sleep(Duration::from_millis(600)));
        w.run(move || tx.send(()).unwrap());
        rx.recv_timeout(Duration::from_millis(300)).unwrap();
    }
}

#[test]
#[ignore = "Đo chi phí xếp việc như hạn mức, không gọi dịch vụ"]
fn perf_startup_slow() {
    let worker = Worker::start();
    let (tx, rx) = std::sync::mpsc::channel();
    let start = Instant::now();
    worker.slow(move || tx.send(()).unwrap());
    eprintln!("Xếp việc chậm {:?}", start.elapsed());
    rx.recv().unwrap();
}
