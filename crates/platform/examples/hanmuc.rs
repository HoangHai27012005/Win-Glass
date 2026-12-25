use pilune_core::msg::{Event, Why};
use pilune_platform::{agents::T3, quota::Quotas, worker::Worker};
use std::{
    sync::{Arc, mpsc},
    time::Duration,
};

fn main() {
    let worker = Worker::start();
    let (tx, rx) = mpsc::channel();
    let args: Vec<_> = std::env::args().collect();
    if args.iter().any(|a| a == "--agents") {
        let Some(t3) = T3::start(
            &worker,
            Arc::new(move |ev| {
                let _ = tx.send(ev);
            }),
        ) else {
            return;
        };
        if let Ok(Event::Agents(rows)) = rx.recv_timeout(Duration::from_secs(5)) {
            match rows {
                Some(list) => println!("Agent: {}", list.len()),
                None => println!("Không đọc được"),
            }
        }
        if let Some(id) = args
            .iter()
            .position(|a| a == "--open")
            .and_then(|i| args.get(i + 1))
        {
            t3.open(id);
        }
        return;
    }
    let quotas = Quotas::start(
        &worker,
        args.iter().any(|a| a == "--t3"),
        vec![],
        Arc::new(move |ev| {
            let _ = tx.send(ev);
        }),
    );
    quotas.refresh(Why::CardOpened);
    for _ in 0..3 {
        let Ok(Event::Quota(tool, rows)) = rx.recv_timeout(Duration::from_secs(65)) else {
            break;
        };
        for q in rows {
            print!("{tool:?} {:?}", q.state);
            for window in q.windows {
                print!(" {}%", window.used);
            }
            println!();
        }
    }
}
