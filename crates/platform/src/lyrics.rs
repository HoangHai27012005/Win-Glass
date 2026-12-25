//! Hỏi lời bài hát từ `lrclib.net` với `User-Agent: Pilune`.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use pilune_core::lyrics::{Lyrics, TrackKey, parse_lrc};
use pilune_core::msg::{Emit, Event};
use serde::Deserialize;

use crate::http::{self, Redirects, Reply, percent_encode};
use crate::worker;

const TIMEOUT: Duration = Duration::from_secs(8);
const MAX_BODY: usize = 512 * 1024;
const MAX_DURATION_DIFF_SECS: f64 = 3.0;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrcReply {
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    instrumental: bool,
    #[serde(default)]
    synced_lyrics: Option<String>,
}

pub struct LyricsSource {
    emit: Emit,
    seq: Arc<AtomicU64>,
    base_url: String,
}

impl LyricsSource {
    pub fn start(emit: Emit) -> Self {
        Self::with_base(emit, "https://lrclib.net")
    }

    pub fn with_base(emit: Emit, base_url: impl Into<String>) -> Self {
        Self { emit, seq: Arc::new(AtomicU64::new(0)), base_url: base_url.into() }
    }

    pub fn fetch(&self, key: TrackKey) {
        let ticket = self.seq.fetch_add(1, Ordering::Relaxed) + 1;
        let seq = self.seq.clone();
        let emit = self.emit.clone();
        let base = self.base_url.clone();
        worker::aside(move || {
            let cancelled = || seq.load(Ordering::Relaxed) != ticket;
            let result = fetch_from(&base, &key, cancelled);
            if !cancelled() {
                emit(Event::Lyrics(key, result));
            }
        });
    }
}

/// Tìm lời khớp nhất từ một địa chỉ gốc LRCLIB (dùng được với server giả trong test).
pub fn fetch_from(base: &str, key: &TrackKey, cancelled: impl Fn() -> bool) -> Option<Lyrics> {
    let base = base.trim_end_matches('/');
    if cancelled() {
        return None;
    }

    if key.duration_s > 0 && !key.artist.is_empty() {
        let url = format!(
            "{base}/api/get?artist_name={}&track_name={}&duration={}",
            percent_encode(&key.artist),
            percent_encode(&key.title),
            key.duration_s
        );
        if let Ok(reply) = http_get(&url)
            && reply.status == 200
            && let Ok(parsed) = serde_json::from_slice::<LrcReply>(&reply.body)
        {
            if parsed.instrumental {
                return None;
            }
            if let Some(lyrics) = parse_synced(&parsed) {
                return Some(lyrics);
            }
        }
    }

    if cancelled() {
        return None;
    }

    let search_url = if key.artist.is_empty() {
        format!("{base}/api/search?track_name={}", percent_encode(&key.title))
    } else {
        format!(
            "{base}/api/search?artist_name={}&track_name={}",
            percent_encode(&key.artist),
            percent_encode(&key.title)
        )
    };
    let reply = http_get(&search_url).ok()?;
    if reply.status != 200 {
        return None;
    }
    let list: Vec<LrcReply> = serde_json::from_slice(&reply.body).ok()?;
    pick_search(&list, key.duration_s)
}

fn parse_synced(item: &LrcReply) -> Option<Lyrics> {
    if item.instrumental {
        return None;
    }
    let raw = item.synced_lyrics.as_deref()?;
    let lyr = parse_lrc(raw);
    lyr.lines.iter().any(|l| !l.text.is_empty()).then_some(lyr)
}

fn pick_search(list: &[LrcReply], duration_s: u32) -> Option<Lyrics> {
    if duration_s == 0 {
        return list.iter().find_map(parse_synced);
    }
    let target = f64::from(duration_s);
    let mut best: Option<(f64, Lyrics)> = None;
    for item in list {
        let Some(dur) = item.duration else { continue };
        let diff = (dur - target).abs();
        if diff >= MAX_DURATION_DIFF_SECS {
            continue;
        }
        let Some(lyr) = parse_synced(item) else { continue };
        if best.as_ref().is_none_or(|(best_diff, _)| diff < *best_diff) {
            best = Some((diff, lyr));
        }
    }
    best.map(|(_, lyr)| lyr)
}

fn http_get(url: &str) -> io::Result<Reply> {
    http::send("GET", url, &[("User-Agent", "Pilune")], None, MAX_BODY, TIMEOUT, Redirects::Follow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::thread;

    fn start_mock(responses: Vec<(u16, String)>) -> (String, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for (status, body) in responses {
                let Ok((mut s, _)) = listener.accept() else { break };
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let _ = tx.send(String::from_utf8_lossy(&buf[..n]).into_owned());
                let reason = if status == 200 { "OK" } else { "Not Found" };
                let reply = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = s.write_all(reply.as_bytes());
            }
        });
        (format!("http://127.0.0.1:{port}"), rx)
    }

    #[test]
    fn percent_encode_escapes_vietnamese_and_reserved_chars() {
        assert_eq!(percent_encode("A & B+C"), "A%20%26%20B%2BC");
        assert_eq!(percent_encode("Đêm"), "%C4%90%C3%AAm");
    }

    #[test]
    fn fetch_uses_pilune_ua_and_get_endpoint_first() {
        let body = r#"{"duration":200.0,"instrumental":false,"syncedLyrics":"[00:10.00] Xin chào"}"#.into();
        let (base, rx) = start_mock(vec![(200, body)]);
        let key = TrackKey { title: "Bài hát".into(), artist: "Ca sĩ".into(), duration_s: 200 };

        let lyr = fetch_from(&base, &key, || false).expect("phải lấy được lời từ /api/get");
        assert_eq!(lyr.line_at(10_000), Some("Xin chào"));

        let req = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(req.starts_with("GET /api/get?"), "phải gọi /api/get trước: {req}");
        assert!(req.contains("duration=200"), "{req}");
        assert!(req.contains("User-Agent: Pilune\r\n"), "phải gửi User-Agent: Pilune: {req}");
    }

    #[test]
    fn fetch_falls_back_to_search_and_picks_synced_within_3_seconds() {
        let search_body = r#"[
            {"duration":205.0,"instrumental":false,"syncedLyrics":"[00:01.00] Lệch quá 3 giây"},
            {"duration":201.0,"instrumental":false,"syncedLyrics":null},
            {"duration":202.4,"instrumental":false,"syncedLyrics":"[00:05.00] Khớp gần đúng"},
            {"duration":200.5,"instrumental":false,"syncedLyrics":"[00:05.00] Khớp sát nhất"}
        ]"#.into();
        let (base, rx) = start_mock(vec![(404, "{}".into()), (200, search_body)]);
        let key = TrackKey { title: "Song".into(), artist: "Band".into(), duration_s: 200 };

        let lyr = fetch_from(&base, &key, || false).expect("phải tìm được bản khớp từ /api/search");
        assert_eq!(lyr.line_at(5_000), Some("Khớp sát nhất"));

        let req1 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let req2 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(req1.starts_with("GET /api/get?"));
        assert!(req2.starts_with("GET /api/search?"));
        assert!(req2.contains("User-Agent: Pilune\r\n"));
    }
}
