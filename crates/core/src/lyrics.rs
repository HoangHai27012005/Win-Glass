//! Đọc lời bài hát định dạng LRC, lưu đệm 30 bài trong RAM và hẹn đúng lúc đổi câu.

use std::collections::VecDeque;

use crate::data::{Media, Ms};

/// Số bài gần nhất giữ lời trong RAM.
pub const CACHE_MAX: usize = 30;

/// Khoá định danh một bài hát để hỏi và lưu đệm lời.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TrackKey {
    pub title: String,
    pub artist: String,
    /// Độ dài làm tròn theo giây. `0` là không biết.
    pub duration_s: u32,
}

/// Một mốc lời trong file LRC. `text` rỗng là đoạn không lời.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LyricLine {
    pub at: Ms,
    pub text: String,
}

/// Lời bài hát đã sắp theo thời gian tăng dần.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lyrics {
    pub lines: Vec<LyricLine>,
}

/// Tạo khoá tìm lời từ thông tin bài đang phát. Trả `None` khi chưa có tên bài.
pub fn track_key(media: &Media) -> Option<TrackKey> {
    let title = media.title.trim();
    if title.is_empty() {
        return None;
    }
    let artist = media.artist.trim().to_string();
    let duration_s = (media.length.saturating_add(500) / 1_000) as u32;
    Some(TrackKey { title: title.to_string(), artist, duration_s })
}

/// Tính vị trí hiện tại của bài hát (mili giây) từ [`Media::position`] và [`Media::at`].
pub fn media_position(media: &Media, now: Ms) -> Ms {
    let pos = if media.playing {
        media.position.saturating_add(now.saturating_sub(media.at))
    } else {
        media.position
    };
    if media.length > 0 { pos.min(media.length) } else { pos }
}

/// Đọc chuỗi LRC (`syncedLyrics`) thành danh sách câu theo thời gian.
pub fn parse_lrc(raw: &str) -> Lyrics {
    let mut offset_ms: i64 = 0;
    let mut entries: Vec<(Ms, String)> = Vec::new();

    for line in raw.lines() {
        let mut rest = line.trim();
        if rest.is_empty() {
            continue;
        }
        let mut stamps = Vec::new();
        let mut handled_meta = false;
        while let Some(after_open) = rest.strip_prefix('[') {
            let Some(close) = after_open.find(']') else {
                break;
            };
            let tag = after_open[..close].trim();
            if let Some(ms) = parse_timestamp(tag) {
                stamps.push(ms);
                rest = &after_open[close + 1..];
            } else {
                if let Some((k, v)) = tag.split_once(':')
                    && k.trim().eq_ignore_ascii_case("offset")
                    && let Ok(val) = v.trim().parse::<i64>()
                {
                    offset_ms = val;
                }
                handled_meta = true;
                break;
            }
        }
        if stamps.is_empty() || handled_meta {
            continue;
        }
        let text = rest.trim().to_string();
        for ms in stamps {
            entries.push((ms, text.clone()));
        }
    }

    let mut lines: Vec<LyricLine> = entries
        .into_iter()
        .map(|(ms, text)| {
            // Theo chuẩn LRC, offset dương đẩy lời sớm hơn.
            let shifted = (ms as i64 - offset_ms).max(0) as Ms;
            LyricLine { at: shifted, text }
        })
        .collect();
    lines.sort_by_key(|l| l.at);

    // Trùng đúng mốc thời gian thì giữ dòng sau cùng.
    let mut deduped: Vec<LyricLine> = Vec::with_capacity(lines.len());
    for line in lines {
        if let Some(last) = deduped.last_mut()
            && last.at == line.at
        {
            last.text = line.text;
        } else {
            deduped.push(line);
        }
    }
    Lyrics { lines: deduped }
}

fn parse_timestamp(tag: &str) -> Option<Ms> {
    let (min_str, sec_part) = tag.split_once(':')?;
    if min_str.is_empty() || !min_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mins: u64 = min_str.parse().ok()?;
    let (sec_str, frac_str) = match sec_part.split_once(['.', ':']) {
        Some((s, f)) => (s, Some(f)),
        None => (sec_part, None),
    };
    if sec_str.is_empty() || !sec_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let secs: u64 = sec_str.parse().ok()?;
    let frac_ms: u64 = match frac_str {
        None | Some("") => 0,
        Some(f) => {
            if !f.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let b = f.as_bytes();
            let d0 = u64::from(b[0] - b'0');
            let d1 = b.get(1).map_or(0, |&c| u64::from(c - b'0'));
            let d2 = b.get(2).map_or(0, |&c| u64::from(c - b'0'));
            d0 * 100 + d1 * 10 + d2
        }
    };
    Some(mins.saturating_mul(60_000).saturating_add(secs.saturating_mul(1_000)).saturating_add(frac_ms))
}

impl Lyrics {
    /// Câu đang hát ở vị trí `pos`. `None` trước câu đầu hoặc ở đoạn không lời.
    pub fn line_at(&self, pos: Ms) -> Option<&str> {
        let idx = self.lines.partition_point(|l| l.at <= pos);
        if idx == 0 {
            return None;
        }
        let text = self.lines[idx - 1].text.as_str();
        (!text.is_empty()).then_some(text)
    }

    /// Mốc vị trí (mili giây trong bài) tiếp theo mà nội dung hiển thị thay đổi.
    pub fn next_change(&self, pos: Ms) -> Option<Ms> {
        let cur = self.line_at(pos);
        let idx = self.lines.partition_point(|l| l.at <= pos);
        for line in &self.lines[idx..] {
            let next = (!line.text.is_empty()).then_some(line.text.as_str());
            if next != cur {
                return Some(line.at);
            }
        }
        None
    }
}

/// Bộ nhớ đệm lời của 30 bài gần nhất và yêu cầu đang chờ.
#[derive(Default)]
pub struct LyricsState {
    cache: VecDeque<(TrackKey, Option<Lyrics>)>,
    pending: Option<TrackKey>,
}

impl LyricsState {
    pub fn get(&self, key: &TrackKey) -> Option<&Option<Lyrics>> {
        self.cache.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// Nếu bài chưa có trong đệm và chưa đang hỏi thì đánh dấu đang hỏi và trả về khoá.
    pub fn request_if_needed(&mut self, key: TrackKey) -> Option<TrackKey> {
        if let Some(pos) = self.cache.iter().position(|(k, _)| k == &key) {
            if pos > 0
                && let Some(entry) = self.cache.remove(pos)
            {
                self.cache.push_front(entry);
            }
            return None;
        }
        if self.pending.as_ref() == Some(&key) {
            return None;
        }
        self.pending = Some(key.clone());
        Some(key)
    }

    /// Lưu kết quả từ nguồn vào đầu đệm (tối đa [`CACHE_MAX`] bài).
    pub fn insert(&mut self, key: TrackKey, lyrics: Option<Lyrics>) {
        if self.pending.as_ref() == Some(&key) {
            self.pending = None;
        }
        if let Some(pos) = self.cache.iter().position(|(k, _)| k == &key) {
            self.cache.remove(pos);
        }
        self.cache.push_front((key, lyrics));
        self.cache.truncate(CACHE_MAX);
    }

    /// Câu đang hát của `media` tại mốc `now`.
    pub fn current_line(&self, media: &Media, now: Ms) -> Option<&str> {
        let key = track_key(media)?;
        let lyr = self.get(&key)?.as_ref()?;
        lyr.line_at(media_position(media, now))
    }

    /// Câu dùng để chọn bề rộng pill cho cả bài: chín phần mười số câu không dài hơn nó. Vài câu dài khác thường
    /// thì không tính, để cả bài khỏi phải rộng theo.
    pub fn typical_long_line(&self, media: &Media) -> Option<&str> {
        let lyr = self.get(&track_key(media)?)?.as_ref()?;
        let mut lines: Vec<_> = lyr.lines.iter().map(|l| (l.text.chars().count(), l.text.as_str())).collect();
        lines.retain(|l| l.0 > 0);
        lines.sort_unstable();
        lines.get(lines.len() * 9 / 10).map(|l| l.1)
    }

    /// Mốc đồng hồ `Ms` tiếp theo cần dựng lại pill khi câu đổi. `None` khi dừng nhạc hoặc hết câu.
    pub fn next_wake(&self, media: &Media, now: Ms) -> Option<Ms> {
        if !media.playing {
            return None;
        }
        let key = track_key(media)?;
        let lyr = self.get(&key)?.as_ref()?;
        let pos = media_position(media, now);
        let target = lyr.next_change(pos)?;
        if media.length > 0 && target > media.length {
            return None;
        }
        Some(now.saturating_add(target.saturating_sub(pos)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::config::Config;
    use crate::data::Saved;
    use crate::msg::{Effect, Event, Msg};

    fn sample_media(title: &str, pos: Ms, at: Ms, playing: bool) -> Media {
        Media {
            title: title.into(),
            artist: "Ca sĩ".into(),
            album: String::new(),
            cover: None,
            playing,
            position: pos,
            at,
            length: 200_000,
            can_prev: true,
            can_next: true,
            can_seek: true,
        }
    }

    #[test]
    fn parse_lrc_supports_multi_tags_precision_offset_and_instrumental() {
        let raw = "\
[ar:Demo]
[ti:Song]
[offset:500]
[00:10.50] Câu đầu tiên
[00:15.5][00:30.250] Điệp khúc
[00:20.00]
[00:25.00] Câu sau đoạn nhạc
";
        let lyr = parse_lrc(raw);
        // offset +500 ms -> mọi mốc sớm hơn 500 ms.
        assert_eq!(lyr.line_at(9_999), None);
        assert_eq!(lyr.line_at(10_000), Some("Câu đầu tiên"));
        assert_eq!(lyr.line_at(15_000), Some("Điệp khúc"));
        assert_eq!(lyr.line_at(19_500), None);
        assert_eq!(lyr.line_at(24_500), Some("Câu sau đoạn nhạc"));
        assert_eq!(lyr.line_at(29_750), Some("Điệp khúc"));

        assert_eq!(lyr.next_change(0), Some(10_000));
        assert_eq!(lyr.next_change(10_000), Some(15_000));
        assert_eq!(lyr.next_change(15_000), Some(19_500));
        assert_eq!(lyr.next_change(19_500), Some(24_500));
        assert_eq!(lyr.next_change(29_750), None);
    }

    #[test]
    fn cache_keeps_30_tracks_and_queries_each_once() {
        let mut st = LyricsState::default();
        let k = |i: u32| TrackKey { title: format!("Bài {i}"), artist: "A".into(), duration_s: 180 };

        // Hỏi cùng một bài nhiều lần khi đang chờ hoặc đã lưu thì chỉ phát yêu cầu 1 lần.
        assert_eq!(st.request_if_needed(k(0)), Some(k(0)));
        assert_eq!(st.request_if_needed(k(0)), None);
        st.insert(k(0), None);
        assert_eq!(st.request_if_needed(k(0)), None);

        // Chèn thêm 30 bài mới -> tổng vẫn tối đa 30, bài 0 bị đẩy ra.
        for i in 1..=30 {
            st.insert(k(i), Some(parse_lrc("[00:01.00] hi")));
        }
        assert_eq!(st.cache.len(), CACHE_MAX);
        assert!(st.get(&k(0)).is_none());
        assert!(st.get(&k(30)).is_some());
    }

    #[test]
    fn app_fetches_lyrics_wakes_on_line_change_respects_seek_pause_away_and_toggle() {
        let mut app = App::new(Config::default(), Saved::default());
        let m = sample_media("Đêm mưa", 5_000, 1_000, true);
        let key = track_key(&m).unwrap();

        // Khi `config.nhac.loi` bật và nhạc đang phát: hỏi lời đúng 1 lần.
        let fx = app.on(1_000, Msg::Event(Event::Media(Some(m.clone()))));
        assert!(fx.contains(&Effect::FetchLyrics(key.clone())));
        // Mọi màn hình đều đang toàn màn hình thì không hỏi, vì không ai thấy lời.
        let mut hidden = App::new(Config::default(), Saved::default());
        hidden.fullscreen = vec![true, true];
        let fx = hidden.on(1_000, Msg::Event(Event::Media(Some(m.clone()))));
        assert!(!fx.iter().any(|e| matches!(e, Effect::FetchLyrics(_))));
        let fx2 = app.on(1_100, Msg::Event(Event::Media(Some(sample_media("Đêm mưa", 5_100, 1_100, true)))));
        assert!(!fx2.iter().any(|e| matches!(e, Effect::FetchLyrics(_))));

        // Nhận lời: câu 1 lúc 10s, không lời lúc 15s, câu 2 lúc 20s.
        let lyr = parse_lrc("[00:10.00] Câu một\n[00:15.00]\n[00:20.00] Câu hai");
        let fx3 = app.on(1_200, Msg::Event(Event::Lyrics(key, Some(lyr))));
        // Ở t=1200: pos = 5100 + (1200 - 1100) = 5200 -> trước câu đầu -> None, hẹn Wake đúng lúc pos=10000 (t=6000).
        assert_eq!(app.current_lyric(), None);
        assert!(fx3.contains(&Effect::Wake(Some(6_000))));

        // Tới t=6000: hiện "Câu một", hẹn câu tiếp (không lời) lúc pos=15000 (t=11000).
        let fx4 = app.on(6_000, Msg::Event(Event::Wake));
        assert_eq!(app.current_lyric(), Some("Câu một"));
        assert!(fx4.contains(&Effect::Wake(Some(11_000))));

        // Tới t=11000: đoạn không lời -> None (hiện tên bài), hẹn câu 2 lúc pos=20000 (t=16000).
        let fx5 = app.on(11_000, Msg::Event(Event::Wake));
        assert_eq!(app.current_lyric(), None);
        assert!(fx5.contains(&Effect::Wake(Some(16_000))));

        // Tua nhanh tới 21s lúc t=12000 -> lập tức ra "Câu hai".
        app.on(12_000, Msg::Event(Event::Media(Some(sample_media("Đêm mưa", 21_000, 12_000, true)))));
        assert_eq!(app.current_lyric(), Some("Câu hai"));

        // Tua ngược về 11s lúc t=13000 -> lập tức quay về "Câu một", hẹn đổi lúc t=17000.
        let fx_seek = app.on(13_000, Msg::Event(Event::Media(Some(sample_media("Đêm mưa", 11_000, 13_000, true)))));
        assert_eq!(app.current_lyric(), Some("Câu một"));
        assert!(fx_seek.contains(&Effect::Wake(Some(17_000))));

        // Dừng nhạc -> không hẹn Wake cho lời.
        let fx_pause = app.on(13_500, Msg::Event(Event::Media(Some(sample_media("Đêm mưa", 11_500, 13_500, false)))));
        assert!(!fx_pause.contains(&Effect::Wake(Some(17_000))));

        // Phát lại rồi khoá máy -> không hẹn Wake nào.
        app.on(14_000, Msg::Event(Event::Media(Some(sample_media("Đêm mưa", 11_500, 14_000, true)))));
        let fx_away = app.on(14_100, Msg::Event(Event::Away(true)));
        assert!(fx_away.contains(&Effect::Wake(None)));

        // Tắt `config.nhac.loi` -> trả None và không hỏi lời cho bài mới.
        app.on(15_000, Msg::Event(Event::Away(false)));
        let mut cfg = app.config.clone();
        cfg.nhac.loi = false;
        app.on(15_100, Msg::Event(Event::Config(Box::new(cfg))));
        assert_eq!(app.current_lyric(), None);
        let fx_off = app.on(15_200, Msg::Event(Event::Media(Some(sample_media("Bài mới", 0, 15_200, true)))));
        assert!(!fx_off.iter().any(|e| matches!(e, Effect::FetchLyrics(_))));
    }
}
