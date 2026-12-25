//! Lịch tháng có âm lịch, sự kiện từ các lịch đã nối, và mặt trăng.

use super::lunar;
use super::time::{self, date_of, day_number, weekday_of};
use super::{Bit, Block, Button, Cell, Day, Do, Face, Glyph, Hero, Line, Mark, Month, Tone};
use crate::app::App;
use crate::msg::Action;
use crate::settings;

/// `None` là tiện ích này không thuộc file này.
pub fn face(app: &App, id: &str) -> Option<Face> {
    match id {
        "lich" => Some(calendar(app)),
        "mat_trang" => Some(moon(app)),
        _ => None,
    }
}

fn event_on_day(ev: &super::ics::CalendarEvent, dn: i64) -> bool {
    if ev.all_day { ev.start_day <= dn && dn < ev.end_day } else { ev.start_day == dn }
}

/// Sự kiện bắt đầu trong vòng 30 phút tới để hiện trên pill (chỉ khi `lich` đang trên thanh hoặc đã nối lịch).
pub(crate) fn pill_event(app: &App) -> Option<crate::pill::CalendarPill> {
    if app.side_of("lich").is_none() && app.config.lich.nguon.is_empty() {
        return None;
    }
    let now_u = app.unix();
    if now_u <= 0 {
        return None;
    }
    let limit = now_u + 30 * 60;
    app.widgets
        .time
        .events
        .iter()
        .filter(|e| !e.all_day && e.start_unix > now_u && e.start_unix <= limit)
        .min_by_key(|e| e.start_unix)
        .map(|e| crate::pill::CalendarPill { title: e.title.clone(), starts_at: e.start_unix })
}

/// Sự kiện có giờ sắp tới trong hôm nay hoặc 12 giờ tới (đang diễn ra hoặc chưa bắt đầu).
fn upcoming_for_chip(app: &App) -> Option<&super::ics::CalendarEvent> {
    let c = &app.clock;
    let now_u = app.unix();
    let today_dn = day_number(c.year, c.month, c.day);
    let horizon = now_u + 12 * 3_600;
    app.widgets
        .time
        .events
        .iter()
        .find(|e| {
            !e.all_day
                && ((e.start_unix >= now_u && (e.start_day == today_dn || e.start_unix <= horizon))
                    || (e.start_unix <= now_u && now_u < e.end_unix))
        })
        .or_else(|| app.widgets.time.events.iter().find(|e| e.all_day && event_on_day(e, today_dn)))
}

fn calendar(app: &App) -> Face {
    let c = &app.clock;
    if c.year == 0 || c.month == 0 || c.day == 0 {
        return Face {
            chip: vec![Bit::Text("Lịch".into(), Tone::Muted)],
            card: vec![Block::Note("Đang chờ đồng hồ hệ thống.".into())],
        };
    }

    let show_lunar = app.config.lich.am_lich;
    let today_lunar = lunar::from_solar(c.year, c.month, c.day);
    let chip = if let Some(ev) = upcoming_for_chip(app) {
        if ev.all_day {
            vec![Bit::Text(ev.title.clone(), Tone::Plain)]
        } else {
            vec![
                Bit::Text(ev.title.clone(), Tone::Plain),
                Bit::Text(format!("{:02}:{:02}", ev.start_hm.0, ev.start_hm.1), Tone::Muted),
            ]
        }
    } else if show_lunar {
        vec![Bit::Text(format!("{}/{} · {}", c.day, c.month, today_lunar.short_label()), Tone::Plain)]
    } else {
        vec![Bit::Text(format!("{}/{}", c.day, c.month), Tone::Plain)]
    };

    let (view_y, view_m) = app.widgets.time.cal_view.unwrap_or((c.year, c.month));
    let picked = app.widgets.time.cal_picked.unwrap_or((c.year, c.month, c.day));
    let events = &app.widgets.time.events;

    // Lưới 6 hàng × 7 ngày bắt đầu từ thứ hai.
    let first_dn = day_number(view_y, view_m, 1);
    let start_dn = first_dn - i64::from(weekday_of(first_dn));
    let mut days = Vec::with_capacity(42);
    for i in 0..42i64 {
        let dn = start_dn + i;
        let (y, m, d) = date_of(dn);
        let l = lunar::from_solar(y, m, d);
        let has_event = !lunar::holidays(y, m, d, l).is_empty() || events.iter().any(|e| event_on_day(e, dn));
        days.push(Day {
            day: d,
            sub: if show_lunar { l.cell_label() } else { String::new() },
            dim: y != view_y || m != view_m,
            today: (y, m, d) == (c.year, c.month, c.day),
            picked: (y, m, d) == picked,
            dot: has_event,
            action: Action::Widget(Do::Time(time::Do::PickDay(y, m, d))),
        });
    }

    let month = Month {
        title: format!("Tháng {view_m}, {view_y}"),
        days,
        back: Action::Widget(Do::Time(time::Do::MonthMove(-1))),
        next: Action::Widget(Do::Time(time::Do::MonthMove(1))),
    };

    let mut card = vec![Block::Month(month)];

    // Phần chi tiết ngày đang chọn.
    let (py, pm, pd) = picked;
    let picked_dn = day_number(py, pm, pd);
    let pw = weekday_of(picked_dn);
    let day_heading = if picked == (c.year, c.month, c.day) {
        format!("Hôm nay, {pd}/{pm}")
    } else if py == c.year {
        format!("{}, {pd}/{pm}", cap_weekday(pw))
    } else {
        format!("{}, {pd}/{pm}/{py}", cap_weekday(pw))
    };
    card.push(Block::Section(day_heading));

    let picked_lunar = lunar::from_solar(py, pm, pd);
    if show_lunar {
        card.push(Block::Note(lunar::full_description(py, pm, pd, picked_lunar)));
    }

    let mut lines: Vec<Line> = lunar::holidays(py, pm, pd, picked_lunar)
        .into_iter()
        .map(|name| Line::new(name, "Ngày lễ").tone(Tone::Accent))
        .collect();

    let multi_source = app.config.lich.nguon.len() > 1;
    let mut day_events: Vec<&super::ics::CalendarEvent> =
        events.iter().filter(|e| event_on_day(e, picked_dn)).collect();
    day_events.sort_by_key(|e| (!e.all_day, e.start_unix));
    for ev in day_events {
        let time_val = if ev.all_day {
            "Cả ngày".to_string()
        } else if ev.end_unix > ev.start_unix {
            format!("{:02}:{:02}–{:02}:{:02}", ev.start_hm.0, ev.start_hm.1, ev.end_hm.0, ev.end_hm.1)
        } else {
            format!("{:02}:{:02}", ev.start_hm.0, ev.start_hm.1)
        };
        let mut line = Line::new(&ev.title, time_val);
        let sub = match (ev.location.is_empty(), multi_source) {
            (false, true) => format!("{} · {}", ev.location, ev.source),
            (false, false) => ev.location.clone(),
            (true, true) => ev.source.clone(),
            (true, false) => String::new(),
        };
        if !sub.is_empty() {
            line = line.under(sub);
        }
        lines.push(line);
    }

    if !lines.is_empty() {
        card.push(Block::Lines(lines));
    } else if !app.config.lich.nguon.is_empty() {
        card.push(Block::Note("Không có sự kiện trong ngày này.".into()));
    }

    if app.widgets.time.cal_failed {
        card.push(Block::Note("Không tải được một số lịch đã nối.".into()));
    }

    if app.config.lich.nguon.is_empty() {
        card.push(Block::Buttons(vec![Button::new(
            "Nối lịch trong Cài đặt",
            Action::Settings(settings::Do::Open(settings::Tab::Clock)),
        )]));
    }

    Face { chip, card }
}

fn cap_weekday(w: u8) -> &'static str {
    match w % 7 {
        0 => "Thứ 2",
        1 => "Thứ 3",
        2 => "Thứ 4",
        3 => "Thứ 5",
        4 => "Thứ 6",
        5 => "Thứ 7",
        _ => "Chủ nhật",
    }
}

fn short_weekday(w: u8) -> &'static str {
    match w % 7 {
        0 => "T2",
        1 => "T3",
        2 => "T4",
        3 => "T5",
        4 => "T6",
        5 => "T7",
        _ => "CN",
    }
}

fn moon(app: &App) -> Face {
    let c = &app.clock;
    if c.year == 0 || c.month == 0 || c.day == 0 {
        return Face {
            chip: vec![Bit::Text("Mặt trăng".into(), Tone::Muted)],
            card: vec![Block::Note("Đang chờ đồng hồ hệ thống.".into())],
        };
    }

    let now_moon = lunar::moon_phase(c.year, c.month, c.day);
    let now_lunar = lunar::from_solar(c.year, c.month, c.day);
    let chip = vec![
        Bit::Glyph(Glyph::Icon(now_moon.icon)),
        Bit::Text(now_moon.name.into(), Tone::Plain),
        Bit::Number(format!("{}%", now_moon.illumination)),
    ];

    let today_dn = day_number(c.year, c.month, c.day);
    let strip: Vec<Cell> = (0..7i64)
        .map(|i| {
            let dn = today_dn + i;
            let (y, m, d) = date_of(dn);
            let mp = lunar::moon_phase(y, m, d);
            Cell {
                top: if i == 0 { "Nay".into() } else { short_weekday(weekday_of(dn)).into() },
                mark: Some(Glyph::Icon(mp.icon)),
                bottom: format!("{}%", mp.illumination),
                on: i == 0,
            }
        })
        .collect();

    let (fy, fm, fd, fdays) = lunar::next_lunar_day(c.year, c.month, c.day, 15);
    let (ny, nm, nd, ndays) = lunar::next_lunar_day(c.year, c.month, c.day, 1);
    let upcoming = |y, m, d, days: i64| {
        let w = cap_weekday(weekday_of(day_number(y, m, d)));
        match days {
            0 => format!("Hôm nay, {d}/{m}"),
            1 => format!("{w}, {d}/{m} · ngày mai"),
            n => format!("{w}, {d}/{m} · {n} ngày nữa"),
        }
    };
    let age = format!("{:.1}", now_moon.age_days).replace('.', ",");

    Face {
        chip,
        card: vec![
            Block::Hero(
                Hero::new(now_moon.name, format!("sáng {}% · ngày {} âm", now_moon.illumination, now_lunar.day))
                    .mark(Mark::Glyph(Glyph::Icon(now_moon.icon))),
            ),
            Block::Strip(strip),
            Block::Lines(vec![
                Line::new("Rằm sắp tới", upcoming(fy, fm, fd, fdays)),
                Line::new("Mùng 1 sắp tới", upcoming(ny, nm, nd, ndays)),
                Line::new("Tuổi trăng", format!("{age} / 29,5 ngày")),
            ]),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::data::{Clock, Saved};
    use crate::msg::{Action, Event, Msg};
    use crate::widget::{Bit, Block, Do};

    fn test_app() -> App {
        let mut app = App::new(Config::default(), Saved::default());
        app.on(0, Msg::Event(Event::Clock(Clock {
            unix: 1_798_182_300,
            year: 2026,
            month: 12,
            day: 25,
            weekday: 4,
            hour: 14,
            minute: 5,
        })));
        app
    }

    #[test]
    fn calendar_chip_and_month_card_show_lunar_and_settings_button() {
        let app = test_app();
        let f = face(&app, "lich").expect("phải có mặt lịch");
        let chip_text: String = f
            .chip
            .iter()
            .filter_map(|b| match b {
                Bit::Text(s, _) | Bit::Number(s) => Some(s.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" ");
        assert!(chip_text.contains("25/12") && chip_text.contains("17/11 âm"), "chip: {chip_text}");

        let month = f
            .card
            .iter()
            .find_map(|b| match b {
                Block::Month(m) => Some(m),
                _ => None,
            })
            .expect("phải có khối lịch tháng");
        assert_eq!(month.title, "Tháng 12, 2026");
        assert_eq!(month.days.len(), 42);
        // 1/12/2026 là thứ 3 (ô index 1).
        assert_eq!(month.days[1].day, 1);
        assert!(!month.days[1].dim);
        // 9/12/2026 là mùng 1 tháng 11 âm nên sub phải ghi cả tháng "1/11".
        let d9 = month.days.iter().find(|d| !d.dim && d.day == 9).unwrap();
        assert_eq!(d9.sub, "1/11");
        // 25/12/2026 là ngày 17 âm, chỉ ghi số ngày.
        let d25 = month.days.iter().find(|d| !d.dim && d.day == 25).unwrap();
        assert!(d25.today);
        assert_eq!(d25.sub, "17");

        // Có tên ngày âm đầy đủ (năm can chi, ngày can chi) và nút mở Cài đặt trang Lịch.
        let all_notes: String = f
            .card
            .iter()
            .filter_map(|b| match b {
                Block::Note(s) => Some(s.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" ");
        assert!(all_notes.contains("Bính Ngọ"), "phải có can chi năm: {all_notes}");
        let has_settings_btn = f.card.iter().any(|b| match b {
            Block::Buttons(btns) => btns.iter().any(|btn| {
                matches!(btn.action, Action::Settings(crate::settings::Do::Open(crate::settings::Tab::Clock)))
            }),
            _ => false,
        });
        assert!(has_settings_btn, "chưa nối lịch phải có nút mở Cài đặt trang Lịch");
    }

    #[test]
    fn calendar_can_switch_month_and_pick_day() {
        let mut app = test_app();
        let f = face(&app, "lich").unwrap();
        let next = f
            .card
            .iter()
            .find_map(|b| match b {
                Block::Month(m) => Some(m.next.clone()),
                _ => None,
            })
            .unwrap();
        app.on(10, Msg::Do(0, next));
        let f2 = face(&app, "lich").unwrap();
        let m2 = f2
            .card
            .iter()
            .find_map(|b| match b {
                Block::Month(m) => Some(m),
                _ => None,
            })
            .unwrap();
        assert_eq!(m2.title, "Tháng 1, 2027");
        // Bấm ngày 1/1/2027 (Tết Dương lịch).
        let d1 = m2.days.iter().find(|d| !d.dim && d.day == 1).unwrap();
        assert!(d1.dot);
        app.on(20, Msg::Do(0, d1.action.clone()));
        let f3 = face(&app, "lich").unwrap();
        let has_new_year = f3.card.iter().any(|b| match b {
            Block::Lines(ls) => ls.iter().any(|l| l.title.contains("Tết Dương lịch")),
            _ => false,
        });
        assert!(has_new_year, "bấm 1/1 phải hiện Tết Dương lịch");
        let _ = Do::Time;
    }

    #[test]
    fn moon_widget_shows_hero_seven_nights_and_upcoming_full_and_new() {
        let app = test_app();
        let f = face(&app, "mat_trang").expect("phải có mặt trăng");
        assert!(!f.chip.is_empty());
        assert!(f.card.iter().any(|b| matches!(b, Block::Hero(_))));
        let strip_len = f
            .card
            .iter()
            .find_map(|b| match b {
                Block::Strip(cells) => Some(cells.len()),
                _ => None,
            })
            .expect("phải có dải bảy đêm tới");
        assert_eq!(strip_len, 7);
        let titles: Vec<&str> = f
            .card
            .iter()
            .flat_map(|b| match b {
                Block::Lines(ls) => ls.iter().map(|l| l.title.as_str()).collect::<Vec<_>>(),
                _ => vec![],
            })
            .collect();
        assert!(titles.iter().any(|t| t.contains("Rằm")), "titles: {titles:?}");
        assert!(titles.iter().any(|t| t.contains("Mùng 1")), "titles: {titles:?}");
    }

    #[test]
    fn calendar_shows_upcoming_event_on_chip_and_selected_day_events_in_card() {
        let mut app = test_app();
        app.config.lich.nguon = vec!["Công việc".into()];
        let ev = crate::widget::ics::CalendarEvent {
            title: "Họp nhóm".into(),
            source: "Công việc".into(),
            location: "Phòng 3A".into(),
            all_day: false,
            start_day: day_number(2026, 12, 25),
            end_day: day_number(2026, 12, 25),
            start_unix: 1_798_182_300 + 25 * 60, // 14:30
            end_unix: 1_798_182_300 + 85 * 60,   // 15:30
            start_hm: (14, 30),
            end_hm: (15, 30),
        };
        app.on(10, Msg::Event(Event::Widget(crate::widget::Data::Time(time::Data::Calendar {
            events: vec![ev],
            failed: false,
        }))));
        let f = face(&app, "lich").unwrap();
        let chip: String = f
            .chip
            .iter()
            .filter_map(|b| match b {
                Bit::Text(s, _) | Bit::Number(s) => Some(s.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" ");
        assert!(chip.contains("Họp nhóm") && chip.contains("14:30"), "chip: {chip}");
        let has_ev = f.card.iter().any(|b| match b {
            Block::Lines(ls) => ls.iter().any(|l| l.title == "Họp nhóm" && l.value.contains("14:30")),
            _ => false,
        });
        assert!(has_ev, "phải hiện sự kiện của ngày đang chọn");
        // Đã nối lịch thì không hiện nút mở Cài đặt nữa.
        let has_btn = f.card.iter().any(|b| matches!(b, Block::Buttons(_)));
        assert!(!has_btn, "đã nối lịch rồi không nên hiện nút nối lịch");
    }

    #[test]
    fn pill_shows_upcoming_event_within_30m_ahead_of_media_and_opens_calendar_on_click() {
        use crate::app::{CalendarPill, Pill};
        use crate::data::{Media, TimerKind};
        use crate::msg::{Card, Place};

        let mut app = test_app();
        let now_u = 1_798_182_300;
        let media = Media {
            title: "Bài hát".into(),
            artist: "Ca sĩ".into(),
            cover: None,
            playing: true,
            position: 0,
            at: 0,
            length: 120_000,
            can_prev: false,
            can_next: false,
        };
        app.on(0, Msg::Event(Event::Media(Some(media.clone()))));

        let ev = crate::widget::ics::CalendarEvent {
            title: "Họp nhóm".into(),
            source: "Công việc".into(),
            location: String::new(),
            all_day: false,
            start_day: day_number(2026, 12, 25),
            end_day: day_number(2026, 12, 25),
            start_unix: now_u + 12 * 60, // 12 phút nữa
            end_unix: now_u + 72 * 60,
            start_hm: (14, 17),
            end_hm: (15, 17),
        };
        app.on(10, Msg::Event(Event::Widget(crate::widget::Data::Time(time::Data::Calendar {
            events: vec![ev.clone()],
            failed: false,
        }))));

        // Chưa đặt `lich` trên thanh và chưa nối lịch -> không hiện nhắc trên pill (vẫn là nhạc).
        assert_eq!(app.pill, Pill::Media(media.clone()));

        // Đã nối lịch -> pill hiện nhắc sự kiện đứng trước nhạc.
        app.config.lich.nguon = vec!["Công việc".into()];
        app.on(20, Msg::Event(Event::Wake));
        assert_eq!(app.pill, Pill::Calendar(CalendarPill { title: "Họp nhóm".into(), starts_at: now_u + 12 * 60 }));
        assert!(!app.pill.is_news(), "nhắc lịch là nội dung nền ngang mục 6");

        // Bấm vào pill mở thẻ Lịch.
        app.on(30, Msg::Do(0, Action::PillClick));
        assert_eq!(app.open.as_ref().map(|o| &o.place), Some(&Place::Card(Card::Widget("lich"))));

        // Hẹn giờ (mục 6) đang chạy -> không bị nhạc đè, ưu tiên giữ Timer.
        app.on(40, Msg::Do(0, Action::StartTimer(TimerKind::Timer, 5)));
        assert!(matches!(app.pill, Pill::Timer(_)));
        app.on(50, Msg::Do(0, Action::StopTimer));
        assert!(matches!(app.pill, Pill::Calendar(_)));

        // Sự kiện còn 35 phút nữa (ngoài cửa sổ 30 phút) -> không hiện trên pill, trả về nhạc.
        let far = crate::widget::ics::CalendarEvent { start_unix: now_u + 35 * 60, ..ev };
        app.on(60, Msg::Event(Event::Widget(crate::widget::Data::Time(time::Data::Calendar {
            events: vec![far],
            failed: false,
        }))));
        assert_eq!(app.pill, Pill::Media(media));
    }
}
