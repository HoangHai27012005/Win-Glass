//! Ảnh mẫu chỉ dùng lời tự viết. Đặt RA để xuất PNG.
use pilune::{view, view::Cx};
use pilune_core::{
    lyrics::{LyricDo as Do, parse_lrc, parse_plain, track_key},
    msg::{Action, Msg, Page, Place},
    sample,
};
use pilune_ui::{
    Ink, Laid,
    layer::{self, LayerOp},
    layout,
    node::{Key, Motion, Node},
    paint, sample_pic, save_png,
};

fn check_buttons(name: &str, n: &Node<Action>, laid: &Laid) {
    use pilune_ui::hit::{at, build, rect_contains};
    let tree = build(n, laid, (0., 0.), &Default::default());
    let mut checked = 0;
    for t in &tree.targets {
        let Some(label) = &t.label else { continue };
        let x = t.rect.x + t.rect.w * 0.5;
        let y = t.rect.y + t.rect.h * 0.5;
        if !t.is_clickable() || !rect_contains(laid.rect, x, y) || t.clip.is_some_and(|clip| !rect_contains(clip, x, y))
        {
            continue;
        }
        let hit = at(&tree, x, y);
        assert_eq!(hit.map(|h| h.id), Some(t.id), "{name}: {label} trúng {:?}", hit.map(|h| (&h.label, &h.on)));
        checked += 1;
    }
    assert!(checked > 0, "{name}: chưa thử nút nào");
}

const SONG: &str = "[00:00]Sáng nay phố gấp đôi
[00:03]Tờ lịch ngồi trên mái
[00:06]Mây xếp thành con thuyền
[00:09]<00:09>Chở <00:10>mùa <00:11>qua <00:12>ô <00:13>cửa<00:14>
[00:14]Một hôm tôi gặp chiếc đồng hồ cất cả chiều mưa trong ngăn áo
[00:19]窓辺で雲がほどける
[00:23]바람이 접은 지도 🌙
[00:27]
[00:37]Đèn nghiêng soi vệt nắng
[00:40]Màu xanh vừa ghé qua
[00:43]Cây bàng còn thức giấc
[00:46]Bên kia một dòng sông";

#[test]
fn lyrics_gallery_and_clicks() {
    let ink = Ink::new().unwrap();
    let mut app = sample::app(&|name| sample_pic(&ink, name));
    let m = app.media.as_mut().unwrap();
    m.title = "Thành phố giấy".into();
    m.artist = "Vòm Xanh".into();
    m.length = 57000;
    m.position = 0;
    m.at = 0;
    let key = track_key(m).unwrap();
    app.on(0, Msg::Do(0, Action::Open(Place::Panel(Page::Lyrics))));
    for english in [false, true] {
        pilune_core::lang::set_english(english);
        let show = |app: &pilune_core::app::App, name: &str| {
            let n = view::panel(&Cx::new(app, 0, &ink), Page::Lyrics);
            let l = layout(&ink, &n, 438., 600.);
            assert_eq!(l.rect.h, 510.);
            check_buttons(name, &n, &l);
            let bitmap = paint(&ink, &n, &l, 1.);
            if name == "nua-cau" {
                let peak = |left: usize| {
                    (212..242)
                        .flat_map(|y| (left..left + 56).map(move |x| (y * 438 + x) * 4))
                        .map(|i| bitmap.px[i + 2])
                        .max()
                        .unwrap()
                };
                assert!(peak(30) > 235 && peak(190) < 180, "đầu {}, cuối {}", peak(30), peak(190));
            }
            if let Some(dir) = std::env::var_os("RA") {
                let dir = std::path::Path::new(&dir);
                std::fs::create_dir_all(dir).unwrap();
                let lang = if english { "en" } else { "vi" };
                save_png(&bitmap, &dir.join(format!("{lang}-{name}.png"))).unwrap();
            }
        };
        app.lyrics.retry(&key);
        show(&app, "tim");
        app.lyrics.insert(key.clone(), None);
        show(&app, "trong");
        app.lyrics.fail(key.clone());
        show(&app, "mang");
        app.config.nhac.loi = false;
        show(&app, "tat");
        app.config.nhac.loi = true;
        app.lyrics.insert(key.clone(), Some(parse_lrc(SONG)));
        for (time, name) in
            [(6500, "hat"), (11500, "nua-cau"), (15000, "dai"), (19500, "nhat"), (23000, "han"), (28000, "nhac-dem")]
        {
            app.now = time;
            show(&app, name);
        }
        app.on(28100, Msg::Do(0, Action::Lyric(Do::Scroll(-1))));
        show(&app, "cuon");
        app.on(28200, Msg::Do(0, Action::Lyric(Do::Menu(8))));
        show(&app, "chep");
        app.lyrics.follow();
        app.lyrics.insert(key.clone(), parse_plain("Giấy gấp thành phố\nĐèn gấp thành sao\nCửa sổ đung đưa"));
        show(&app, "thuong");
        let old = app.media.take();
        show(&app, "dung");
        app.media = old;
    }
    pilune_core::lang::set_english(false);
}

#[test]
fn lyrics_180_seconds_on_500_lines() {
    let ink = Ink::new().unwrap();
    let mut app = sample::app(&|name| sample_pic(&ink, name));
    let m = app.media.as_mut().unwrap();
    m.title = "Đường mây".into();
    m.artist = "Bức tường giấy".into();
    (m.at, m.position, m.length) = (0, 0, 1_500_000);
    let key = track_key(m).unwrap();
    let raw: String = (0..500).map(|i| format!("[{:02}:{:02}]Gấp mây thành phố {i}\n", i / 20, i % 20 * 3)).collect();
    let song = parse_lrc(&raw);
    assert_eq!(song.lines.len(), 500);
    app.lyrics.insert(key, Some(song));
    let mut old = layer::LayerTree::default();
    let (mut paints, mut peak, mut count) = (0, 0, 0);
    for ms in (0..180_000).step_by(100) {
        app.now = ms;
        let n = view::lyrics(&Cx::new(&app, 0, &ink), 438., 510.);
        let laid = layout(&ink, &n, 438., 510.);
        let new = layer::extract(Key::of("page"), &n, &laid);
        let mut bytes = 0;
        let mut live = 0;
        for l in &new.layers {
            if matches!(l.motion, Motion::Lyric(_)) {
                live += 1;
                bytes += (l.rect.w.ceil() as usize + 2) * (l.rect.h.ceil() as usize + 2) * 4;
            }
        }
        peak = peak.max(bytes);
        count = count.max(live);
        for op in layer::diff(&old, &new) {
            match op {
                LayerOp::Repaint { motion: Motion::Lyric(_), .. } => panic!("vẽ lại câu {op:?}"),
                LayerOp::FadeIn { motion: Motion::Lyric(_), .. } => paints += 1,
                _ => {}
            }
        }
        old = new;
    }
    println!("180 s / 500 câu, 1800 lần dựng: {paints} lần vẽ câu, tối đa {count} lớp, {peak} byte BGRA ở 100%");
    assert!((60..=70).contains(&paints) && count <= 14);
}

#[test]
fn instant_lyrics_do_not_schedule_line_slides_in_either_view() {
    let ink = Ink::new().unwrap();
    let mut app = sample::app(&|name| sample_pic(&ink, name));
    app.config.pill.trang = vec![pilune_core::config::PillPage { id: "loi".into(), ..Default::default() }];
    app.pill_page = 1;
    app.config.thanh.truot = 0;
    let m = app.media.as_mut().unwrap();
    m.position = 11000;
    m.at = 0;
    app.lyrics.insert(track_key(m).unwrap(), Some(parse_lrc(SONG)));
    for page in [Page::Home, Page::Lyrics] {
        app.on(0, Msg::Do(0, Action::Open(Place::Panel(page))));
        let n = view::panel(&Cx::new(&app, 0, &ink), page);
        let l = layout(&ink, &n, 438., 600.);
        let layers = layer::extract(Key(0), &n, &l);
        assert!(layers.layers.iter().any(|s| s.key == Key::of("lyrics-viewport")));
        assert!(!layers.layers.iter().any(|s| matches!(s.motion, Motion::Lyric(_) | Motion::Progress(1..))));
    }
}

#[test]
fn held_lyric_and_seek_bar_belong_to_the_original_track() {
    use pilune_core::msg::Event;
    use pilune_ui::{hit, node::Gesture};
    let ink = Ink::new().unwrap();
    let mut app = sample::app(&|name| sample_pic(&ink, name));
    app.on(0, Msg::Do(0, Action::Open(Place::Panel(Page::Lyrics))));
    let mut m = app.media.clone().unwrap();
    m.can_seek = true;
    m.length = 57000;
    m.position = 0;
    let mut controls = |title: &str| {
        m.title = title.into();
        app.on(0, Msg::Event(Event::Media(Some(m.clone()))));
        app.lyrics.insert(track_key(&m).unwrap(), Some(parse_lrc(SONG)));
        let n = view::panel(&Cx::new(&app, 0, &ink), Page::Lyrics);
        let l = layout(&ink, &n, 438., 600.);
        let tree = hit::build(&n, &l, (0., 0.), &Default::default());
        let line = tree.targets.iter().find(|t| t.label.as_deref() == Some("Tờ lịch ngồi trên mái")).unwrap();
        let slot = tree.targets.iter().find_map(|t| t.drag.as_ref().map(|d| d.slot)).unwrap();
        (line.gesture(Gesture::Click).unwrap().clone(), slot)
    };
    let (click, old) = controls("Gió");
    let (_, new) = controls("Mây");
    app.on(1, Msg::Do(0, click));
    assert_eq!((app.seeking(), old == new), (false, false));
}

#[test]
fn lyrics_entry_points_and_reduced_motion() {
    use pilune_ui::{hit, node::Gesture};
    let ink = Ink::new().unwrap();
    let mut app = sample::app(&|name| sample_pic(&ink, name));
    let m = app.media.as_mut().unwrap();
    m.title = "Phố mây".into();
    m.artist = "Bút chì".into();
    m.position = 11000;
    m.at = 0;
    app.now = 0;
    app.pill = pilune_core::app::Pill::Media(m.clone());
    app.lyrics.insert(track_key(m).unwrap(), Some(parse_lrc(SONG)));
    let cx = Cx::new(&app, 0, &ink);
    for n in [view::pill_body(&cx), view::panel(&cx, Page::Home)] {
        let l = layout(&ink, &n, 900., 1500.);
        let tree = hit::build(&n, &l, (0., 0.), &Default::default());
        let t = tree
            .targets
            .iter()
            .find(|t| matches!(t.gesture(Gesture::Click), Some(Action::Open(Place::Panel(Page::Lyrics)))))
            .unwrap();
        let r = t.rect;
        assert_eq!(hit::at(&tree, r.x + r.w * 0.5, r.y + r.h * 0.5).unwrap().id, t.id);
    }
    app.reduced_motion = true;
    app.media.as_mut().unwrap().can_seek = false;
    let n = view::lyrics(&Cx::new(&app, 0, &ink), 438., 320.);
    let l = layout(&ink, &n, 438., 320.);
    assert!(l.rect.h <= 320.);
    let tree = hit::build(&n, &l, (0., 0.), &Default::default());
    assert!(!tree.targets.iter().any(|t| matches!(t.gesture(Gesture::Click), Some(Action::Lyric(Do::Seek(..))))));
    assert!(!layer::extract(Key(0), &n, &l).layers.iter().any(|l| matches!(l.motion,Motion::Progress(t) if t>0)));
}
