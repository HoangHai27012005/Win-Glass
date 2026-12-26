//! Trang lời. Chỉ dựng vùng nhìn và vài câu đệm ở hai mép.
use super::panel::{media_ctl_btn, seek_bar};
use super::{Cx, ellipsis, icon_button, small_button};
use pilune_core::color::{BLACK, WHITE};
use pilune_core::data::MediaKey;
use pilune_core::lyrics::{LEAD, LyricDo as Do, Lyrics, media_position, track_key};
use pilune_core::msg::Action;
use pilune_core::t;
use pilune_ui::layout;
use pilune_ui::node::{
    Align, Gesture, Key, Kind, Len, Motion, Node, Sweep, TextStyle, col, icon, pic, row, space, text,
};

fn animating(cx: &Cx) -> bool {
    let app = cx.app;
    app.config.thanh.truot != 0
        && !app.reduced_motion
        && !app.away
        && !app.fullscreen.get(cx.monitor).copied().unwrap_or(false)
}

fn header(cx: &Cx, w: f32) -> Node<Action> {
    // Là một trang của pill thì vuốt sang trang khác, không cần nút quay lại.
    let back = cx
        .app
        .lyrics_from_media()
        .then(|| icon_button("f-chevron-left", 16., t!("Quay lại", "Back"), Action::Back).radius(14.));
    let Some(m) = &cx.app.media else {
        return row(back.into_iter().chain([text(t!("Lời bài hát", "Lyrics"), 17., 600)]).collect::<Vec<_>>()).gap(12.).size(w, 72.).pad(18., 0., 18., 0.);
    };
    let cover = m
        .cover
        .as_ref()
        .map_or_else(|| row([icon("f-mic", 20.)]).size(44., 44.).center().bg(WHITE.alpha(0.1)), |p| pic(p, 44., 44.))
        .radius(10.);
    let info =
        col([ellipsis(&m.title, 16., 650), ellipsis(&m.artist, 13., 500).color(WHITE.alpha(0.68))]).gap(2.).grow();
    let controls = row([
        media_ctl_btn("f-rewind", t!("Bài trước", "Previous"), MediaKey::Prev, m.can_prev),
        media_ctl_btn(
            if m.playing { "f-pause" } else { "f-play" },
            if m.playing { t!("Tạm dừng", "Pause") } else { t!("Phát", "Play") },
            MediaKey::Toggle,
            true,
        ),
        media_ctl_btn("f-fast-forward", t!("Bài sau", "Next"), MediaKey::Next, m.can_next),
    ]);
    let top = row(back.into_iter().chain([cover, info, controls]).collect::<Vec<_>>()).gap(11.).size(w, 64.).pad(18., 14., 18., 0.);
    if m.length == 0 {
        return col([top]).size(w, 82.);
    }
    let elapsed = media_position(m, cx.app.now);
    let fraction = elapsed as f32 / m.length as f32;
    let remaining = if m.playing && animating(cx) && !cx.app.seeking() {
        (m.length - elapsed).min(u32::MAX as u64) as u32
    } else {
        0
    };
    let seek = row([seek_bar(cx, m, fraction, Some(remaining))]).size(w, 28.).pad(24., 0., 24., 0.);
    col([top, seek]).size(w, 92.)
}

fn status(message: &'static str, action: Option<(&'static str, Do)>) -> Node<Action> {
    let mut nodes = vec![text(message, 18., 600).color(WHITE.alpha(0.8))];
    if let Some((label, a)) = action {
        nodes.push(small_button(label, Action::Lyric(a)));
    }
    col(nodes).center().gap(16.).pad(0., 0., 0., 36.)
}

pub fn lyrics(cx: &Cx, w: f32, max_h: f32) -> Node<Action> {
    let h = max_h.min(510.);
    let header = header(cx, w);
    let room = h - layout(cx.ink, &header, w, h).rect.h;
    let app = cx.app;
    let body = if !app.config.nhac.loi {
        status(t!("Đã tắt lời bài hát", "Lyrics are off"), Some((t!("Bật lời", "Enable lyrics"), Do::Enable)))
    } else if let Some(m) = &app.media
        && let Some(key) = track_key(m)
    {
        match app.lyrics.get(&key) {
            None if !m.playing => status(t!("Nhạc đang tạm dừng", "Music paused"), None),
            None => status(t!("Đang tìm lời…", "Looking for lyrics…"), None),
            Some(Some(lyr)) if !lyr.lines.is_empty() => {
                let offset = app.lyric_offset(&key);
                let elapsed = media_position(m, app.now);
                let pos = i128::from(elapsed) + i128::from(offset);
                let footer_h = 54_f32.min(room * 0.45);
                let view = verses(cx, lyr, pos, key.id(), w, room - footer_h);
                col([view, footer(cx, lyr.plain, offset).size(w, footer_h)])
            }
            _ => {
                let msg = if app.lyrics.failed(&key) {
                    t!("Không kết nối được LRCLIB", "Cannot reach LRCLIB")
                } else {
                    t!("Không có lời bài hát", "No lyrics found")
                };
                status(msg, Some((t!("Tìm lại", "Try again"), Do::Retry)))
            }
        }
    } else {
        status(t!("Chưa phát nhạc", "No music playing"), None)
    };
    col([header, body.size(w, room)]).size(w, h).color(WHITE).bg(BLACK.alpha(0.38))
}

fn footer(cx: &Cx, plain: bool, offset: i32) -> Node<Action> {
    let state = &cx.app.lyrics;
    let mut kids = Vec::new();
    if let Some(i) = state.menu {
        kids.push(small_button(t!("Chép câu", "Copy line"), Action::Lyric(Do::Copy(false))));
        kids.push(small_button(t!("Chép cả bài", "Copy all"), Action::Lyric(Do::Copy(true))));
        kids.push(icon_button("f-dismiss", 14., t!("Đóng", "Close"), Action::Lyric(Do::Menu(i))));
    } else if plain {
        kids.push(text(t!("Lời không theo nhạc", "Unsynced lyrics"), 13., 500).color(WHITE.alpha(0.72)));
    } else {
        if state.preview.is_some() {
            kids.push(small_button(t!("Theo nhạc", "Follow"), Action::Lyric(Do::Follow)));
        } else {
            kids.push(text("LRCLIB", 12., 600).color(WHITE.alpha(0.56)));
        }
        kids.push(space());
        let label = format!("{:+.1} s", offset as f32 / 1000.).replace('.', t!(",", "."));
        kids.push(small_button(t!("−0,5 s", "−0.5 s"), Action::Lyric(Do::Adjust(-500))));
        kids.push(text(label, 13., 600).w(Len::Px(55.)).justify(Align::Center));
        kids.push(small_button(t!("+0,5 s", "+0.5 s"), Action::Lyric(Do::Adjust(500))));
    }
    row(kids).gap(8.).center().pad(24., 0., 24., 10.)
}

fn verses(cx: &Cx, lyr: &Lyrics, pos: i128, id: u64, w: f32, h: f32) -> Node<Action> {
    let app = cx.app;
    let m = app.media.as_ref().unwrap();
    let animated = app.config.thanh.truot != 0 && !app.reduced_motion;
    let moving = m.playing && animating(cx);
    let time = pos + if moving { i128::from(LEAD) } else { 0 };
    let active = lyr.lines.partition_point(|l| i128::from(l.at) <= time).checked_sub(1);
    let focus = app.lyrics.preview.unwrap_or(if lyr.plain { 0 } else { active.unwrap_or(0) }).min(lyr.lines.len() - 1);
    let intro = !lyr.plain && active.is_none() && app.lyrics.preview.is_none();
    let style = TextStyle { lines: 12, line: 1.26, ..TextStyle::new(24., 700) };
    let mut items = Vec::new();
    let mut top = if lyr.plain { 0. } else { h * 0.37 };
    // Đo từ mốc giữa ra hai phía, không đo hay tạo lớp cho 500 câu mỗi lần đổi.
    let make = |i: usize| {
        let line = &lyr.lines[i];
        let value = if line.text.is_empty() { "•  •  •" } else { &line.text };
        let mut n = Node::new(Kind::Text(value.into(), style))
            .w(Len::Px(w))
            .pad(26., 9., 26., 9.)
            .align(Align::Start)
            .color(WHITE)
            .key(
                Key::at("lyric-line", id.wrapping_add(i as u64)),
                if animated { Motion::Lyric((i.abs_diff(focus).min(5) * 15) as u16) } else { Motion::Jump },
            );
        if !line.text.is_empty() {
            n = n.on(Gesture::Right, Action::Lyric(Do::Menu(i)));
            if !lyr.plain && m.can_seek && m.length > 0 {
                n = n.button(&line.text, Action::Lyric(Do::Seek(id, i))).hover(WHITE.alpha(0.06)).radius(10.);
            }
        }
        let height = layout(cx.ink, &n, w, f32::INFINITY).rect.h;
        (n.h(Len::Px(height)), height)
    };
    let (center, ch) = make(focus);
    if !lyr.plain {
        top = (top - ch * 0.5).max(0.);
    }
    if intro {
        top += 46.;
    }
    let mut bottom = top + ch;
    items.push((focus, center, top, ch));
    for i in (0..focus).rev() {
        if top < -70. {
            break;
        }
        let (node, height) = make(i);
        top -= height;
        items.push((i, node, top, height));
    }
    items.reverse();
    for i in focus + 1..lyr.lines.len() {
        if bottom > h + 70. {
            break;
        }
        let (node, height) = make(i);
        items.push((i, node, bottom, height));
        bottom += height;
    }
    let mut nodes = Vec::new();
    if intro {
        top -= 46.;
        nodes.push(
            text("•  •  •", 20., 600).h(Len::Px(46.)).pad(26., 0., 0., 0.)
                .key(Key::of("lyric-intro"), if animated { Motion::Slide } else { Motion::Jump }),
        );
    }
    for (i, mut n, y, height) in items {
        let selected = !lyr.plain && Some(i) == active;
        let mid = y + height * 0.5;
        let edge = if lyr.plain || selected && app.lyrics.preview.is_none() {
            1.
        } else {
            (mid.min(h - mid) / 62.).clamp(0.06, 1.)
        };
        let alpha = if selected {
            1.
        } else if lyr.plain {
            0.88
        } else {
            (0.77 - i.abs_diff(focus) as f32 * 0.115).max(0.24)
        };
        n = n.opacity(alpha * edge).zoom(if selected || lyr.plain { 1. } else { 0.95 }, height / 2.);
        if selected && animated && !lyr.lines[i].words.is_empty() {
            n.sweep = Some(Box::new(Sweep {
                position: pos.max(0) as u64,
                playing: moving,
                marks: lyr.lines[i].words.clone(),
            }));
        }
        nodes.push(n);
    }
    col(nodes)
        .size(w, h)
        .pad(0., top, 0., 0.)
        .scroll()
        .wheel(|n| Action::Lyric(Do::Scroll(n)))
        .key(Key::of("lyrics-viewport"), Motion::Jump)
}
