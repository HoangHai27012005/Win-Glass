//! Chỉ đo số liệu, không gọi bất kỳ lệnh dọn hoặc nâng quyền nào.
use pilune_core::msg::{Event, Tab};
use pilune_platform::{
    machine::{Machine, probe},
    worker::Worker,
};
use std::{
    collections::HashMap,
    process::ExitCode,
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};
use windows::{Win32::System::Performance::*, core::w};

fn reference(counter: PDH_HCOUNTER, gpu: bool) -> Option<f64> {
    let (mut bytes, mut count) = (0, 0);
    // SAFETY: Dữ liệu và chuỗi tên nằm trong cùng vùng nhớ căn hàng theo kiểu PDH.
    unsafe {
        if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, None)
            != PDH_MORE_DATA
        {
            return None;
        }
        let mut buf = vec![
            PDH_FMT_COUNTERVALUE_ITEM_W::default();
            (bytes as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>())
        ];
        if PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut bytes,
            &mut count,
            Some(buf.as_mut_ptr()),
        ) != 0
        {
            return None;
        }
        let mut engines = HashMap::<String, f64>::new();
        for item in buf.iter().take(count as usize) {
            if item.FmtValue.CStatus > 1 {
                continue;
            }
            let value = item.FmtValue.Anonymous.doubleValue;
            if !gpu {
                return Some(value);
            }
            let name = item.szName.to_string().ok()?;
            if let Some((_, engine)) = name.split_once("_luid_") {
                *engines.entry(engine.into()).or_default() += value
            }
        }
        engines.into_values().reduce(f64::max)
    }
}

fn thread_cpu() -> Duration {
    use windows::Win32::{
        Foundation::FILETIME,
        System::Threading::{GetCurrentThread, GetThreadTimes},
    };
    let (mut c, mut e, mut k, mut u) = Default::default();
    // SAFETY: Đọc chính luồng đang chạy vào bốn FILETIME độc lập.
    unsafe { GetThreadTimes(GetCurrentThread(), &mut c, &mut e, &mut k, &mut u).unwrap() }
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    Duration::from_nanos((ticks(k) + ticks(u)) * 100)
}
fn main() -> ExitCode {
    if std::env::args().any(|s| s == "--probe") {
        return probe();
    }
    // Chỉ dùng thủ công khi nghiệm thu, không chạy trong phép đo hay cargo test.
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let detail = match args.as_slice() {
        [] => false,
        [arg] if arg == "--detail" => true,
        [arg] if arg == "--enable-admin-task" => {
            return match pilune_platform::clean::enable_admin_task() {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::FAILURE,
            };
        }
        [arg]
            if matches!(
                arg.as_str(),
                "--manual-zone1" | "--manual-uac" | "--manual-task"
            ) =>
        {
            use pilune_core::data::Zone;
            let (tx, rx) = mpsc::channel();
            let mut zones = vec![Zone::AppMemory];
            if arg != "--manual-zone1" {
                zones.push(Zone::FileCache);
            }
            pilune_platform::clean::clean(
                &zones,
                &[],
                arg == "--manual-task",
                Arc::new(move |e| {
                    if let Event::Cleaned(c) = e {
                        let _ = tx.send(c);
                    }
                }),
            );
            for after in [false, true] {
                let Ok(c) = rx.recv_timeout(Duration::from_secs(70)) else {
                    return ExitCode::FAILURE;
                };
                if c.freed_after.is_some() != after {
                    return ExitCode::FAILURE;
                }
                println!("{}", c.freed_after.unwrap_or(c.freed));
            }
            return ExitCode::SUCCESS;
        }
        _ => return ExitCode::FAILURE,
    };
    let (mut query, mut cpu, mut gpu) = Default::default();
    // SAFETY: Các handle thuộc query này và còn sống tới khi đo xong.
    unsafe {
        assert_eq!(PdhOpenQueryW(None, 0, &mut query), 0);
        assert_eq!(
            PdhAddEnglishCounterW(
                query,
                w!(r"\Processor(_Total)\% Processor Time"),
                0,
                &mut cpu
            ),
            0
        );
        assert_eq!(
            PdhAddEnglishCounterW(
                query,
                w!(r"\GPU Engine(*)\Utilization Percentage"),
                0,
                &mut gpu
            ),
            0
        );
    }
    let worker = Worker::start();
    worker.pause(true);
    let start = Arc::new(Mutex::new((Instant::now(), thread_cpu())));
    let clock = start.clone();
    let _before = worker.every(1, move || {
        *clock.lock().unwrap() = (Instant::now(), thread_cpu())
    });
    let (tx, rx) = mpsc::channel();
    let machine = Machine::start(
        &worker,
        Arc::new(move |e| {
            let (t, cpu) = *start.lock().unwrap();
            let _ = tx.send((e, t.elapsed(), thread_cpu().saturating_sub(cpu)));
        }),
    );
    worker.pause(false);
    if detail {
        for tab in [Tab::Cpu, Tab::Gpu, Tab::Ram, Tab::Clean] {
            machine.watch(Some(tab));
            for step in 0..6 {
                let (event, _, _) = rx.recv_timeout(Duration::from_secs(8)).unwrap();
                if let Event::Detail(d) = event {
                    if matches!(tab, Tab::Cpu | Tab::Gpu) && step < 4 {
                        continue;
                    }
                    use pilune_core::data::Detail;
                    match d {
                        Detail::Cpu {
                            cores,
                            mhz,
                            temp,
                            top,
                        } => println!(
                            "detail cpu {} {mhz} {} {}",
                            cores.len(),
                            temp.is_some(),
                            top.len()
                        ),
                        Detail::Ram { top } => println!("detail ram {}", top.len()),
                        Detail::Gpu { gpus, top } => println!(
                            "detail gpu {} {} {}",
                            gpus.len(),
                            gpus.iter().filter(|g| g.percent.is_some()).count(),
                            top.len()
                        ),
                        Detail::Clean { sizes } => {
                            println!("detail clean {}", sizes.iter().flatten().count())
                        }
                    }
                    break;
                }
            }
        }
        machine.watch(None);
    }
    let mut peak = Duration::ZERO;
    let mut errors = [0.0_f64; 2];
    let mut valid = [0; 2];
    for i in 0..=10 {
        let (e, elapsed, cpu_time) = rx.recv_timeout(Duration::from_secs(6)).unwrap();
        let Event::Sample(sample) = e else {
            return ExitCode::FAILURE;
        };
        // SAFETY: Không luồng nào khác đóng query trong lúc đo.
        unsafe { assert_eq!(PdhCollectQueryData(query), 0) }
        if i == 0 {
            continue;
        }
        // Thời gian thực chặn trên thời gian CPU, kể cả khi GetThreadTimes làm tròn về 0.
        peak = peak.max(elapsed);
        let a = reference(cpu, false);
        let b = reference(gpu, true);
        println!(
            "sample {i} {} {a:.1?} {:?} {b:.1?} wall {}us thread {cpu_time:?}",
            sample.cpu,
            sample.gpu,
            elapsed.as_micros()
        );
        for (j, (actual, expected)) in [(Some(sample.cpu), a), (sample.gpu, b)]
            .into_iter()
            .enumerate()
        {
            if let (Some(x), Some(y)) = (actual, expected) {
                errors[j] = errors[j].max((f64::from(x) - y).abs());
                valid[j] += 1;
            }
        }
    }
    // SAFETY: Đóng query một lần sau phép đo cuối.
    unsafe {
        PdhCloseQuery(query);
    }
    println!(
        "CPU {:.2} ({}/10) GPU {:.2} ({}/10) tick wall {}us",
        errors[0],
        valid[0],
        errors[1],
        valid[1],
        peak.as_micros()
    );
    if valid == [10, 10] && errors[0] <= 3. && errors[1] <= 5. && peak < Duration::from_millis(1) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
