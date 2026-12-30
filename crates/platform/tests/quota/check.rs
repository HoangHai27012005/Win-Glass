use super::*;

#[test]
fn t3_accounts_and_cooldown() {
    assert!(t3_offline("connect ECONNREFUSED"));
    assert!(!t3_offline("invalid response"));
    let (tx, rx) = mpsc::channel();
    let old = quota::codex_session(r#"{"rate_limits":{"primary":{"used_percent":34}}}"#, 1)
        .unwrap()
        .remove(0);
    let a = Quota {
        tool: Tool::Antigravity,
        account: "a".into(),
        source: QuotaSource::T3Code,
        ..old
    };
    let b = Quota {
        account: "b".into(),
        read_at: 2,
        ..a.clone()
    };
    let quotas = Quotas::start(
        &Worker::start(),
        true,
        vec![a.clone(), b.clone()],
        Arc::new(move |ev| tx.send(ev).unwrap()),
    );
    {
        let mut state = quotas.state.lock().unwrap();
        state.t3_last = Some(Instant::now());
    }
    refresh_unlocked(&quotas.state, Why::CardOpened);
    let mut state = quotas.state.lock().unwrap();
    assert!(rx.try_recv().is_err());
    state.distribute(Ok(vec![
        Quota {
            windows: vec![],
            read_at: 3,
            state: QuotaState::NotSignedIn,
            ..b.clone()
        },
        a,
    ]));
    let events: Vec<_> = rx.try_iter().collect();
    assert_eq!(events.len(), 3);
    let Event::Quota(Tool::Antigravity, rows) = &events[2] else {
        panic!()
    };
    assert_eq!(
        rows[0],
        Quota {
            state: QuotaState::NotSignedIn,
            ..b
        }
    );
    assert_eq!(rows[1].state, QuotaState::Ok);
    let stale = failed(
        Tool::Antigravity,
        rows,
        QuotaState::Stale,
        QuotaSource::T3Code,
    );
    assert_eq!(stale.len(), 2);
    assert!(
        stale
            .iter()
            .all(|q| q.state == QuotaState::Stale && q.windows[0].used == 34)
    );
}

#[test]
fn codex_server() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake.cmd");
    let output = invoke(&path, &["server"], CODEX).unwrap();
    assert_eq!(quota::codex(&output, now()).unwrap()[0].windows[0].used, 17);
}

fn fake(mode: &str, cwd: &Path) -> Option<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake.cmd");
    run(&path, &[mode], "", cwd)
}

#[test]
fn caps_output() {
    assert_eq!(LIMIT, 1024 * 1024);
    assert!(fake("flood", &env::temp_dir()).is_none());
    assert_eq!(fake("invalid", &env::temp_dir()).unwrap().trim(), "bad");
}

#[test]
fn kills_descendants() {
    let dir = empty_dir().unwrap();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake.cmd");
    let alive = dir.join("alive");
    let mut ready = None;
    let clock = child_clock(&alive, &mut ready);
    assert!(run_for(&path, &["hang"], "", &dir, Duration::from_secs(3), clock).is_none());
    assert!((3..8).contains(&ready.unwrap().elapsed().as_secs()));
    assert!(released(&alive), "tiến trình con phải đã bị dừng");
    fs::remove_dir(dir).unwrap();
}

#[test]
fn cooldowns() {
    assert!(!due(Tool::Claude, Why::Idle, 299));
    assert!(due(Tool::Codex, Why::AgentFinished, 300));
    assert!(!due(Tool::Antigravity, Why::ResetPassed, 901));
    assert!(!due(Tool::Antigravity, Why::CardOpened, 600));
    assert!(due(Tool::Antigravity, Why::CardOpened, 601));
}

#[test]
fn missing_and_errors() {
    let old =
        quota::codex_session(r#"{"rate_limits":{"primary":{"used_percent":34}}}"#, 1).unwrap();
    assert!(native(Tool::Codex, None, &old, 500).is_empty());
    let rows = failed(Tool::Codex, &old, QuotaState::Unreadable, QuotaSource::Tool);
    assert_eq!(rows[0].windows, old[0].windows);
    assert_eq!(rows[0].read_at, 1);
    assert_eq!(rows[0].state, QuotaState::Unreadable);
}

#[test]
fn t3_manual_and_clock_skew() {
    let fresh = Quota {
        tool: Tool::Antigravity,
        account: "a".into(),
        plan: None,
        windows: vec![],
        source: QuotaSource::T3Code,
        state: QuotaState::Ok,
        read_at: 900,
    };
    let future = Quota {
        read_at: 1050,
        ..fresh.clone()
    };
    let non_t3 = Quota {
        source: QuotaSource::Tool,
        read_at: 999,
        ..fresh.clone()
    };

    assert!(!t3_skip(Why::Manual, Some(Instant::now()), &[], 1000));
    assert!(t3_skip(Why::CardOpened, Some(Instant::now()), &[], 1000));
    assert!(t3_skip(Why::CardOpened, None, std::slice::from_ref(&fresh), 1000));
    assert!(!t3_skip(Why::Manual, None, &[fresh], 1000));
    assert!(!t3_skip(Why::CardOpened, None, &[future], 1000));
    assert!(!t3_skip(Why::CardOpened, None, &[non_t3], 1000));
}
