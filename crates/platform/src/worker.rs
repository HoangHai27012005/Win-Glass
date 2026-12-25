//! Luồng nền dùng chung. Mọi việc đọc lặp lại đều chạy trong cùng một nhịp 2 giây.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};

pub const TICK: Duration = Duration::from_secs(2);

type Job = Box<dyn FnOnce() + Send>;

struct Poll {
    alive: Weak<()>,
    every: u32,
    left: u32,
    job: Box<dyn FnMut() + Send>,
}

#[derive(Default)]
struct State {
    jobs: VecDeque<Job>,
    polls: Vec<Poll>,
    slow: VecDeque<Job>,
    slow_running: bool,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    wake: Condvar,
    paused: AtomicBool,
}

#[derive(Clone)]
pub struct Worker(Arc<Shared>);

/// Còn giữ thì việc lặp còn chạy, bỏ đi thì thôi.
pub struct PollHandle(#[allow(dead_code)] Arc<()>);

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
        Self(shared)
    }

    /// Xếp một việc ngắn vào hàng đợi của luồng nền.
    pub fn run(&self, job: impl FnOnce() + Send + 'static) {
        self.0.state.lock().unwrap().jobs.push_back(Box::new(job));
        self.0.wake.notify_one();
    }

    /// Xếp một việc lâu, ví dụ chạy công cụ bên ngoài. Các việc lâu chạy lần lượt trên một luồng riêng,
    /// luồng đó tự hết khi không còn việc.
    pub fn slow(&self, job: impl FnOnce() + Send + 'static) {
        let mut st = self.0.state.lock().unwrap();
        st.slow.push_back(Box::new(job));
        if !std::mem::replace(&mut st.slow_running, true) {
            let s = self.0.clone();
            thread::Builder::new().name("cham".into()).spawn(move || run_slow(&s)).expect("không tạo được luồng chậm");
        }
    }

    /// Chạy `job` ngay lần đầu, rồi lặp lại sau mỗi `every` nhịp 2 giây.
    #[must_use]
    pub fn every(&self, every: u32, job: impl FnMut() + Send + 'static) -> PollHandle {
        let h = Arc::new(());
        self.0.state.lock().unwrap().polls.push(Poll {
            alive: Arc::downgrade(&h),
            every: every.max(1),
            left: 0,
            job: Box::new(job),
        });
        self.0.wake.notify_one();
        PollHandle(h)
    }

    /// Khoá máy hoặc tắt màn hình thì dừng mọi việc lặp. Việc trong hàng đợi vẫn chạy.
    pub fn pause(&self, on: bool) {
        self.0.paused.store(on, Ordering::Relaxed);
        self.0.wake.notify_one();
    }
}

fn run(s: &Shared) {
    let mut next = Instant::now();
    loop {
        let mut st = s.state.lock().unwrap();
        loop {
            st.polls.retain(|p| p.alive.strong_count() > 0);
            if !st.jobs.is_empty() {
                break;
            }
            // Việc lặp mới thêm chạy ngay, không chờ hết nhịp.
            if !s.paused.load(Ordering::Relaxed) && !st.polls.is_empty() {
                let now = Instant::now();
                if now >= next || st.polls.iter().any(|p| p.left == 0) {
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
        let mut polls = std::mem::take(&mut st.polls);
        drop(st);
        for p in &mut polls {
            if p.left > 0 && ticked {
                p.left -= 1;
            }
            if p.left == 0 && p.alive.strong_count() > 0 {
                (p.job)();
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
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;
    use std::sync::mpsc;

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
