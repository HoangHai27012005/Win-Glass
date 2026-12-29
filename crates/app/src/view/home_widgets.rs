use pilune_core::color::{BAD, BLACK, Color, MUTED, OK, TILE, WARN, WHITE};
use pilune_core::data::{MediaKey, Net, TimerKind, Tool};
use pilune_core::fmt;
use pilune_core::home::{Do, HomeMenuTarget, HomeWidgetKind};
use pilune_core::msg::{Action, Card, Hot, Page, Place, Sys};
use pilune_core::widget::{Tone, days, lunar, online, time};
use pilune_core::{t, tf};
use pilune_ui::node::{
    Align, Fill, Font, Gesture, Key, Kind, Len, Motion, Node, Shape, TextStyle, col, icon, pic,
    row, shape, stack, text,
};

use super::{Cx, ellipsis, speaker_icon, tool_logo, wifi_icon};

const NOTE_ACCENT: Color = Color::rgb(0xf5c451);
const NIGHT_ACTIVE: Color = Color::rgb(0xffa22e);
const DARK_INK: Color = Color::rgb(0x0b0e14);

pub(crate) fn ink_on(bg: Color) -> Color {
    if pilune_core::look::contrast_ratio(WHITE, bg) >= pilune_core::look::contrast_ratio(DARK_INK, bg) {
        WHITE
    } else {
        DARK_INK
    }
}

pub(crate) fn bar_color(cx: &Cx, pct: f32) -> Color {
    if pct >= 90.0 {
        BAD
    } else if pct >= 70.0 {
        WARN
    } else {
        cx.theme().accent_light
    }
}

fn styled_text(
    s: impl Into<String>,
    size: f32,
    weight: u32,
    line: f32,
    spacing: f32,
    lines: u32,
) -> Node<Action> {
    Node::new(Kind::Text(
        s.into(),
        TextStyle {
            font: Font::Normal,
            size,
            weight,
            spacing,
            line,
            lines,
        },
    ))
}

fn weekday_full(wd: u8) -> &'static str {
    match wd {
        0 => t!("Thứ Hai", "Monday"),
        1 => t!("Thứ Ba", "Tuesday"),
        2 => t!("Thứ Tư", "Wednesday"),
        3 => t!("Thứ Năm", "Thursday"),
        4 => t!("Thứ Sáu", "Friday"),
        5 => t!("Thứ Bảy", "Saturday"),
        _ => t!("Chủ Nhật", "Sunday"),
    }
}

fn month_short(m: u8) -> &'static str {
    match m {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        12 => "Dec",
        _ => "",
    }
}

fn date_lunar_label(cx: &Cx) -> String {
    let c = &cx.app.clock;
    if c.year == 0 || c.month == 0 || c.day == 0 {
        return String::new();
    }
    let ld = lunar::from_solar(c.year, c.month, c.day);
    let solar = if pilune_core::lang::english() {
        format!("{}, {} {}", weekday_full(c.weekday), month_short(c.month), c.day)
    } else {
        format!("{}, {}/{}", weekday_full(c.weekday), c.day, c.month)
    };
    format!("{} · {}", solar, ld.short_label())
}

fn aqi_info(cx: &Cx) -> Option<(u16, &'static str, Color)> {
    let air = cx.app.widgets.online.weather.as_ref()?.air.as_ref()?;
    let (label, tone) = online::weather::aqi_level(air.us_aqi);
    let dot = match tone {
        Tone::Good => OK,
        Tone::Warn => WARN,
        Tone::Bad => BAD,
        _ => MUTED,
    };
    Some((air.us_aqi, label, dot))
}

fn fmt_mmss(secs: u32) -> String {
    let m = secs / 60;
    let s = secs % 60;
    format!("{m:02}:{s:02}")
}

fn fmt_ms(ms: u64) -> String {
    let total_s = (ms / 1000) as u32;
    format!("{}:{:02}", total_s / 60, total_s % 60)
}

fn tool_name(tool: Tool) -> &'static str {
    match tool {
        Tool::Claude => "Claude",
        Tool::Codex => "Codex",
        Tool::Antigravity => "Antigravity",
        Tool::Cursor => "Cursor",
        Tool::OpenCode => "OpenCode",
        Tool::Other => t!("Khác", "Other"),
    }
}

fn fmt_rate(bps: u64) -> String {
    const KB: f64 = 1_024.0;
    const MB: f64 = 1_048_576.0;
    const GB: f64 = 1_073_741_824.0;
    let b = bps as f64;
    let fmt1 = |v: f64| format!("{v:.1}").replace('.', t!(",", "."));
    if b >= GB {
        format!("{} GB/s", fmt1(b / GB))
    } else if b >= MB {
        format!("{} MB/s", fmt1(b / MB))
    } else if b >= KB {
        format!("{} KB/s", fmt1(b / KB))
    } else {
        format!("{bps} B/s")
    }
}

fn used_ratio(free: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        (total.saturating_sub(free) as f64 / total as f64).clamp(0.0, 1.0) as f32
    }
}

fn empty_hint(msg: impl Into<String>) -> Node<Action> {
    row([ellipsis(msg.into(), 12.5, 500).color(MUTED)])
        .grow()
        .h(Len::Fill(1.0))
        .center()
}

fn metric_bar(value: f32, color: Color, h: f32) -> Node<Action> {
    shape(
        Shape::Bar {
            value: value.clamp(0.0, 1.0),
            color,
            track: WHITE.alpha(0.14),
        },
        Len::Fill(1.0),
        Len::Px(h),
    )
}

pub fn hero_header(cx: &Cx, w: f32, h: f32, hide_weather: bool) -> Node<Action> {
    let c = &cx.app.clock;
    let clock_size = (h * 0.36).clamp(68.0, 76.0);
    let clock_str = format!("{:02}:{:02}", c.hour, c.minute);
    let clock_node = styled_text(clock_str, clock_size, 300, 1.0, -1.5, 1)
        .color(WHITE)
        .key(Key::of("home-hero-clock"), Motion::Slide);

    let date_text = date_lunar_label(cx);
    let date_pill = row([ellipsis(date_text, 14.0, 500).color(WHITE.alpha(0.95))])
        .pad(10.0, 4.0, 10.0, 4.0)
        .bg(BLACK.alpha(0.56))
        .radius(12.0);

    let bottom_pill = if hide_weather {
        let user = cx.app.name.trim();
        let greeting = if user.is_empty() {
            fmt::greeting(c.hour).to_string()
        } else {
            format!("{}, {user}", fmt::greeting(c.hour))
        };
        row([ellipsis(greeting, 13.0, 500).color(WHITE.alpha(0.92))])
            .h(Len::Px(28.0))
            .pad(12.0, 0.0, 12.0, 0.0)
            .bg(BLACK.alpha(0.56))
            .radius(14.0)
            .align(Align::Center)
    } else if let Some(hw) = online::home_weather(cx.app) {
        let mut items: Vec<Node<Action>> = vec![
            icon(hw.icon, 20.0),
            text(hw.temp, 14.5, 600).color(WHITE),
            ellipsis(hw.condition, 13.0, 500).color(WHITE.alpha(0.90)),
        ];
        if let Some((aqi, _label, dot_color)) = aqi_info(cx) {
            items.push(
                row([
                    Node::new(Kind::Space).size(7.0, 7.0).bg(dot_color).radius(3.5),
                    text(format!("AQI {aqi}"), 12.0, 600).color(WHITE),
                ])
                .gap(5.0)
                .pad(8.0, 3.0, 8.0, 3.0)
                .bg(WHITE.alpha(0.14))
                .radius(10.0)
                .align(Align::Center),
            );
        }
        row(items)
            .gap(8.0)
            .h(Len::Px(32.0))
            .pad(11.0, 0.0, 8.0, 0.0)
            .bg(BLACK.alpha(0.56))
            .hover(BLACK.alpha(0.66))
            .radius(16.0)
            .align(Align::Center)
            .button(t!("Mở thời tiết", "Open weather"), Action::Open(Place::Card(Card::Widget("weather"))))
    } else {
        row([
            icon("k-w-partly-cloudy-day", 18.0),
            ellipsis(t!("Xem thời tiết", "Open weather"), 13.0, 500).color(WHITE.alpha(0.90)),
        ])
        .gap(7.0)
        .h(Len::Px(32.0))
        .pad(11.0, 0.0, 12.0, 0.0)
        .bg(BLACK.alpha(0.56))
        .hover(BLACK.alpha(0.66))
        .radius(16.0)
        .align(Align::Center)
        .button(t!("Mở thời tiết", "Open weather"), Action::Open(Place::Card(Card::Widget("weather"))))
    };

    let scrim = Node::new(Kind::Space)
        .size(w, h)
        .fill(Fill::Fade(vec![
            (0.0, BLACK.alpha(0.08)),
            (0.55, BLACK.alpha(0.24)),
            (1.0, BLACK.alpha(0.06)),
        ]))
        .radius(24.0);

    let body = col([
        clock_node,
        row([date_pill]).align(Align::Center),
        row([bottom_pill]).align(Align::Center),
    ])
    .size(w, h)
    .pad(16.0, 12.0, 14.0, 12.0)
    .gap(8.0)
    .justify(Align::Center)
    .align(Align::Start);

    stack([scrim, body]).size(w, h)
}

pub fn widget_content(cx: &Cx, kind: HomeWidgetKind, w: f32, h: f32) -> Node<Action> {
    widget_content_inner(cx, kind, w, h, None)
}

pub fn widget_content_with_rec(
    cx: &Cx,
    kind: HomeWidgetKind,
    w: f32,
    h: f32,
    rec: &[String],
) -> Node<Action> {
    widget_content_inner(cx, kind, w, h, Some(rec))
}

fn widget_content_inner(
    cx: &Cx,
    kind: HomeWidgetKind,
    w: f32,
    h: f32,
    rec: Option<&[String]>,
) -> Node<Action> {
    match kind {
        HomeWidgetKind::ClockLarge => clock_large(cx, w, h),
        HomeWidgetKind::WeatherCard => weather_card(cx, w, h),
        HomeWidgetKind::MusicCard => music_card(cx, w, h),
        HomeWidgetKind::NotesCard => notes_card(cx, w, h),
        HomeWidgetKind::SystemCard => system_card(cx, w, h),
        HomeWidgetKind::FocusCard => focus_card(cx, w, h),
        HomeWidgetKind::CalendarCard => calendar_card(cx, w, h),
        HomeWidgetKind::QuotaCard => quota_card(cx, w, h),
        HomeWidgetKind::SuggestedApps => suggested_apps_card(cx, w, h, rec),
        HomeWidgetKind::StorageCard => storage_card(cx, w, h),
        HomeWidgetKind::NetworkCard => network_card(cx, w, h),
        HomeWidgetKind::VolumeCard => volume_card(cx, w, h),
        HomeWidgetKind::ClipboardCard => clipboard_card(cx, w, h),
        HomeWidgetKind::QuickClean => quick_clean(cx, w, h),
        HomeWidgetKind::QuickLock => quick_lock(cx, w, h),
        HomeWidgetKind::QuickWifi => quick_wifi(cx, w, h),
        HomeWidgetKind::QuickNight => quick_night(cx, w, h),
        HomeWidgetKind::QuickSnap => quick_snap(cx, w, h),
        HomeWidgetKind::QuickBluetooth => quick_bluetooth(cx, w, h),
    }
}

fn clock_large(cx: &Cx, w: f32, h: f32) -> Node<Action> {
    let c = &cx.app.clock;
    let time_sz = (h * 0.34).clamp(44.0, 62.0);
    let time_node = styled_text(format!("{:02}:{:02}", c.hour, c.minute), time_sz, 300, 1.0, -1.2, 1)
        .color(WHITE);
    let sub_node = ellipsis(date_lunar_label(cx), 13.5, 500).color(MUTED);

    let left_kids = vec![time_node, sub_node];
    let left = col(left_kids)
        .grow()
        .gap(6.0)
        .justify(Align::Center)
        .align(Align::Start);

    let world_city = cx
        .app
        .config
        .world_clock
        .places
        .first()
        .and_then(|name| time::city_now(cx.app, name).map(|((hh, mm), about)| (name.clone(), format!("{hh:02}:{mm:02}"), about)));

    let mut cols = vec![left];
    if let Some((city, hhmm, _about)) = world_city {
        let right = col([
            icon("f-globe", 16.0).color(cx.theme().accent_light),
            ellipsis(time::zones::display_name(&city), 12.0, 500).color(MUTED),
            text(hhmm, 24.0, 500).color(WHITE),
        ])
        .w(Len::Px((w * 0.32).clamp(110.0, 156.0)))
        .pad(12.0, 10.0, 12.0, 10.0)
        .gap(4.0)
        .bg(TILE)
        .radius(16.0)
        .justify(Align::Center)
        .align(Align::Start);
        cols.push(right);
    }

    row(cols)
        .size(w, h)
        .pad(20.0, 16.0, 20.0, 16.0)
        .gap(14.0)
        .align(Align::Center)
        .hover(WHITE.alpha(0.06))
        .radius(26.0)
        .button(t!("Mở đồng hồ & hẹn giờ", "Open clock & timer"), Action::Open(Place::Panel(Page::Timer)))
}

fn weather_card(cx: &Cx, w: f32, h: f32) -> Node<Action> {
    let Some(hw) = online::home_weather(cx.app) else {
        return col([
            row([
                icon("k-w-partly-cloudy-day", 26.0),
                text(t!("Thời tiết", "Weather"), 14.0, 600).color(WHITE),
            ])
            .gap(8.0)
            .align(Align::Center),
            empty_hint(t!("Chưa có dữ liệu thời tiết. Bấm để chọn thành phố.", "No weather data yet. Click to pick a city.")),
        ])
        .size(w, h)
        .pad(18.0, 16.0, 18.0, 16.0)
        .gap(8.0)
        .button(t!("Mở thời tiết", "Open weather"), Action::Open(Place::Card(Card::Widget("weather"))));
    };

    let mut top_right: Vec<Node<Action>> = vec![
        ellipsis(hw.city, 14.0, 600).color(WHITE),
        ellipsis(hw.condition, 12.5, 500).color(MUTED),
    ];
    if let Some((aqi, label, dot)) = aqi_info(cx) {
        top_right.push(
            row([
                Node::new(Kind::Space).size(6.0, 6.0).bg(dot).radius(3.0),
                ellipsis(format!("AQI {aqi} · {label}"), 11.5, 600).color(WHITE.alpha(0.9)),
            ])
            .gap(5.0)
            .align(Align::Center),
        );
    }

    let top_row = row([
        row([
            icon(hw.icon, 42.0),
            styled_text(hw.temp, 38.0, 300, 1.0, -0.8, 1).color(WHITE),
        ])
        .gap(8.0)
        .align(Align::Center),
        col(top_right).grow().gap(2.0).align(Align::End),
    ])
    .w(Len::Fill(1.0))
    .justify(Align::Between)
    .align(Align::Center);

    let forecast_cols: Vec<Node<Action>> = hw
        .next_hours
        .into_iter()
        .take(4)
        .map(|(hr, ic, tmp)| {
            col([
                text(hr, 11.5, 500).color(MUTED),
                icon(ic, 20.0),
                text(tmp, 13.0, 600).color(WHITE),
            ])
            .grow()
            .pad(6.0, 6.0, 6.0, 6.0)
            .gap(3.0)
            .bg(TILE)
            .radius(12.0)
            .center()
        })
        .collect();

    let mut kids = vec![top_row];
    if !forecast_cols.is_empty() {
        kids.push(row(forecast_cols).w(Len::Fill(1.0)).gap(8.0));
    }

    col(kids)
        .size(w, h)
        .pad(18.0, 14.0, 18.0, 14.0)
        .gap(12.0)
        .justify(Align::Between)
        .button(t!("Mở thời tiết", "Open weather"), Action::Open(Place::Card(Card::Widget("weather"))))
}

fn music_card(cx: &Cx, w: f32, h: f32) -> Node<Action> {
    let Some(m) = cx.app.media.as_ref() else {
        return col([
            row([
                row([icon("f-speaker-2", 24.0).color(cx.theme().accent_light)])
                    .size(52.0, 52.0)
                    .bg(TILE)
                    .radius(14.0)
                    .center(),
                col([
                    text(t!("Chưa phát nhạc", "Nothing playing"), 15.0, 600).color(WHITE),
                    ellipsis(t!("Mở trình phát để điều khiển", "Start media to control here"), 12.5, 500).color(MUTED),
                ])
                .grow()
                .gap(3.0),
            ])
            .w(Len::Fill(1.0))
            .gap(12.0)
            .align(Align::Center),
            row([
                row([icon("f-previous", 16.0).color(MUTED)])
                    .size(32.0, 32.0)
                    .bg(TILE)
                    .hover(WHITE.alpha(0.14))
                    .radius(16.0)
                    .center()
                    .button(t!("Bài trước", "Previous track"), Action::Media(MediaKey::Prev)),
                row([icon("f-play", 18.0).color(WHITE)])
                    .size(36.0, 36.0)
                    .bg(WHITE.alpha(0.16))
                    .hover(WHITE.alpha(0.24))
                    .radius(18.0)
                    .center()
                    .button(t!("Phát nhạc", "Play"), Action::Media(MediaKey::Toggle)),
                row([icon("f-next", 16.0).color(MUTED)])
                    .size(32.0, 32.0)
                    .bg(TILE)
                    .hover(WHITE.alpha(0.14))
                    .radius(16.0)
                    .center()
                    .button(t!("Bài tiếp", "Next track"), Action::Media(MediaKey::Next)),
            ])
            .w(Len::Fill(1.0))
            .gap(12.0)
            .center(),
        ])
        .size(w, h)
        .pad(18.0, 16.0, 18.0, 16.0)
        .gap(10.0)
        .justify(Align::Between);
    };

    let cover = if let Some(p) = &m.cover {
        pic(p, 56.0, 56.0).radius(14.0)
    } else {
        row([icon("f-speaker-2", 26.0).color(cx.theme().accent_light)])
            .size(56.0, 56.0)
            .bg(TILE)
            .radius(14.0)
            .center()
    };

    let pos_ms = if m.playing {
        m.position.saturating_add(cx.app.now.saturating_sub(m.at))
    } else {
        m.position
    };
    let pos_clamped = if m.length > 0 { pos_ms.min(m.length) } else { pos_ms };
    let pos_sec = (pos_clamped / 1000) * 1000;
    let progress = if m.length > 0 {
        ((pos_sec as f32 / m.length as f32) * 200.0).round() / 200.0
    } else {
        0.0
    };

    let meta = col([
        ellipsis(&m.title, 15.0, 600).color(WHITE),
        ellipsis(&m.artist, 12.5, 500).color(MUTED),
    ])
    .grow()
    .gap(3.0)
    .align(Align::Start);

    let header = row([cover, meta])
        .w(Len::Fill(1.0))
        .gap(12.0)
        .align(Align::Center)
        .button(t!("Mở trình phát nhạc", "Open media panel"), Action::Open(Place::Panel(Page::Home)));

    let bar_row = col([
        metric_bar(progress.clamp(0.0, 1.0), cx.theme().accent_light, 4.0),
        row([
            text(fmt_ms(pos_sec), 11.0, 500).color(MUTED),
            text(if m.length > 0 { fmt_ms(m.length) } else { "--:--".into() }, 11.0, 500).color(MUTED),
        ])
        .w(Len::Fill(1.0))
        .justify(Align::Between),
    ])
    .w(Len::Fill(1.0))
    .gap(4.0)
    .key(Key::of("home-music-progress"), Motion::Jump);

    let toggle_icon = if m.playing { "f-pause" } else { "f-play" };
    let toggle_label = if m.playing { t!("Tạm dừng", "Pause") } else { t!("Phát", "Play") };
    let accent = cx.theme().accent;
    let controls = row([
        row([icon("f-previous", 16.0).color(WHITE)])
            .size(32.0, 32.0)
            .bg(TILE)
            .hover(WHITE.alpha(0.16))
            .radius(16.0)
            .center()
            .button(t!("Bài trước", "Previous track"), Action::Media(MediaKey::Prev)),
        row([icon(toggle_icon, 18.0).color(ink_on(accent))])
            .size(36.0, 36.0)
            .bg(accent)
            .hover(accent.alpha(0.86))
            .radius(18.0)
            .center()
            .button(toggle_label, Action::Media(MediaKey::Toggle)),
        row([icon("f-next", 16.0).color(WHITE)])
            .size(32.0, 32.0)
            .bg(TILE)
            .hover(WHITE.alpha(0.16))
            .radius(16.0)
            .center()
            .button(t!("Bài tiếp", "Next track"), Action::Media(MediaKey::Next)),
    ])
    .w(Len::Fill(1.0))
    .gap(14.0)
    .center();

    col([header, bar_row, controls])
        .size(w, h)
        .pad(18.0, 14.0, 18.0, 14.0)
        .gap(8.0)
        .justify(Align::Between)
}

fn notes_card(cx: &Cx, w: f32, h: f32) -> Node<Action> {
    let accent_pad = if cx.app.home.editing { 22.0 } else { 0.0 };
    let accent_bar = row([
        Node::new(Kind::Space)
            .w(Len::Fill(1.0))
            .h(Len::Px(4.0))
            .bg(NOTE_ACCENT)
            .radius(2.0),
    ])
    .w(Len::Fill(1.0))
    .pad(accent_pad, 0.0, 0.0, 0.0);

    let add_btn = row([icon("f-add", 15.0).color(WHITE)])
        .size(28.0, 28.0)
        .bg(TILE)
        .hover(WHITE.alpha(0.16))
        .radius(9.0)
        .center()
        .button(t!("Thêm ghi chú", "Add note"), Action::Open(Place::Card(Card::Widget("notes"))));

    let header = row([
        ellipsis(t!("Ghi chú", "Notes"), 14.0, 600).color(WHITE).grow(),
        add_btn,
    ])
    .w(Len::Fill(1.0))
    .gap(8.0)
    .align(Align::Center);

    let mut lines: Vec<Node<Action>> = Vec::new();
    for note in cx.app.saved.widgets.tools.notes.iter().take(4) {
        let first = note.lines().find(|l| !l.trim().is_empty()).unwrap_or(note).trim();
        lines.push(
            row([
                Node::new(Kind::Space).size(5.0, 5.0).bg(NOTE_ACCENT).radius(2.5),
                ellipsis(first, 12.5, 500).color(WHITE.alpha(0.92)).grow(),
            ])
            .w(Len::Fill(1.0))
            .gap(8.0)
            .align(Align::Center),
        );
    }

    if lines.len() < 4 {
        let need = 4 - lines.len();
        for todo in cx.app.saved.todos.iter().filter(|t| !t.done).take(need) {
            lines.push(
                row([
                    Node::new(Kind::Space)
                        .size(8.0, 8.0)
                        .bg(WHITE.alpha(0.16))
                        .radius(4.0),
                    ellipsis(&todo.text, 12.5, 500).color(WHITE.alpha(0.88)).grow(),
                ])
                .w(Len::Fill(1.0))
                .gap(8.0)
                .align(Align::Center),
            );
        }
    }

    let list_body = if lines.is_empty() {
        empty_hint(t!("Chưa có ghi chú", "No notes yet"))
    } else {
        col(lines).w(Len::Fill(1.0)).grow().gap(6.0).align(Align::Start)
    };

    col([accent_bar, header, list_body])
        .size(w, h)
        .pad(14.0, 12.0, 14.0, 12.0)
        .gap(8.0)
        .align(Align::Stretch)
        .button(t!("Mở ghi chú", "Open notes"), Action::Open(Place::Card(Card::Widget("notes"))))
}

fn system_card(cx: &Cx, w: f32, h: f32) -> Node<Action> {
    let s = &cx.app.sample;
    let ram_pct = s.ram.percent();

    let metric_row = |label: &'static str, pct: u8| -> Node<Action> {
        let col_bar = bar_color(cx, f32::from(pct));
        col([
            row([
                text(label, 12.0, 600).color(MUTED).grow(),
                text(format!("{pct}%"), 12.5, 600).color(WHITE),
            ])
            .w(Len::Fill(1.0))
            .align(Align::Center),
            metric_bar(f32::from(pct) / 100.0, col_bar, 6.0),
        ])
        .w(Len::Fill(1.0))
        .gap(4.0)
    };

    let mut rows = vec![
        row([
            icon("f-gauge", 16.0).color(cx.theme().accent_light),
            ellipsis(t!("Hệ thống", "System"), 14.0, 600).color(WHITE).grow(),
        ])
        .w(Len::Fill(1.0))
        .gap(7.0)
        .align(Align::Center),
        metric_row("CPU", s.cpu),
        metric_row("RAM", ram_pct),
    ];

    if let Some(gpu) = s.gpu {
        rows.push(metric_row("GPU", gpu));
    }

    col(rows)
        .size(w, h)
        .pad(14.0, 12.0, 14.0, 12.0)
        .gap(8.0)
        .justify(Align::Between)
        .button(t!("Mở Trình quản lý tác vụ", "Open Task Manager"), Action::Sys(Sys::TaskManager))
}

fn focus_card(cx: &Cx, w: f32, h: f32) -> Node<Action> {
    let now_unix = cx.app.unix();
    let timer = cx.app.saved.timer.as_ref().filter(|t| t.kind == TimerKind::Focus);
    let (running, rem_secs, progress) = if let Some(tm) = timer {
        let rem = (tm.ends_at - now_unix).max(0) as u32;
        let prog = if tm.total > 0 {
            (1.0 - rem as f32 / tm.total as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (true, rem, prog)
    } else {
        (false, 25 * 60, 0.0)
    };

    let ring_color = if running { cx.theme().accent_light } else { WHITE.alpha(0.35) };
    let ring = stack([
        shape(
            Shape::Ring {
                radius: 17.0,
                width: 3.5,
                value: if running { progress } else { 0.0 },
                color: ring_color,
                track: WHITE.alpha(0.14),
            },
            Len::Px(42.0),
            Len::Px(42.0),
        ),
        row([icon("f-timer", 16.0).color(WHITE)]).size(42.0, 42.0).center(),
    ])
    .size(42.0, 42.0);

    let label = if running {
        t!("Đang tập trung", "Focusing")
    } else {
        t!("Tập trung", "Focus")
    };
    let info = col([
        ellipsis(label, 12.0, 500).color(MUTED),
        text(fmt_mmss(rem_secs), 18.0, 600).color(WHITE),
    ])
    .grow()
    .gap(1.0)
    .align(Align::Start);

    let body_btn = row([ring, info])
        .grow()
        .h(Len::Fill(1.0))
        .gap(10.0)
        .align(Align::Center)
        .hover(WHITE.alpha(0.06))
        .radius(14.0)
        .pad(4.0, 0.0, 6.0, 0.0)
        .button(t!("Mở hẹn giờ tập trung", "Open focus timer"), Action::Open(Place::Panel(Page::Focus)));

    let accent = cx.theme().accent;
    let btn = if running {
        row([icon("f-pause", 15.0).color(ink_on(BAD))])
            .size(34.0, 34.0)
            .bg(BAD.alpha(0.85))
            .hover(BAD)
            .radius(17.0)
            .center()
            .button(t!("Dừng tập trung", "Stop focus"), Action::StopTimer)
    } else {
        row([icon("f-play", 15.0).color(ink_on(accent))])
            .size(34.0, 34.0)
            .bg(accent)
            .hover(accent.alpha(0.86))
            .radius(17.0)
            .center()
            .button(t!("Bắt đầu tập trung 25 phút", "Start 25m focus"), Action::StartTimer(TimerKind::Focus, 25))
    };

    row([body_btn, btn])
        .size(w, h)
        .pad(14.0, 8.0, 14.0, 8.0)
        .gap(10.0)
        .align(Align::Center)
}

fn calendar_card(cx: &Cx, w: f32, h: f32) -> Node<Action> {
    let c = &cx.app.clock;
    let lunar_text = if c.year != 0 && c.month != 0 && c.day != 0 {
        lunar::from_solar(c.year, c.month, c.day).short_label()
    } else {
        String::new()
    };

    let month_text = if c.month == 0 || c.year == 0 {
        String::new()
    } else if pilune_core::lang::english() {
        format!("{} {}", month_short(c.month), c.year)
    } else {
        format!("Tháng {}", c.month)
    };

    let mut left_kids = vec![
        ellipsis(weekday_full(c.weekday), 12.5, 600).color(cx.theme().accent_light),
        styled_text(format!("{}", c.day.max(1)), 44.0, 300, 1.0, -1.0, 1).color(WHITE),
    ];
    if !month_text.is_empty() {
        left_kids.push(ellipsis(month_text, 12.0, 500).color(MUTED));
    }
    if !lunar_text.is_empty() {
        left_kids.push(ellipsis(lunar_text, 11.5, 500).color(WHITE.alpha(0.75)));
    }
    let left = col(left_kids)
    .w(Len::Px((w * 0.34).clamp(112.0, 152.0)))
    .h(Len::Fill(1.0))
    .pad(10.0, 10.0, 10.0, 10.0)
    .gap(3.0)
    .bg(TILE)
    .radius(16.0)
    .justify(Align::Center)
    .align(Align::Start);

    let now_unix = cx.app.unix();
    let upcoming: Vec<_> = days::merged_events(cx.app)
        .into_iter()
        .filter(|e| e.end_unix >= now_unix || now_unix == 0)
        .take(3)
        .collect();

    let right = if upcoming.is_empty() {
        col([
            ellipsis(t!("Sự kiện sắp tới", "Upcoming events"), 13.0, 600).color(WHITE),
            empty_hint(t!("Không có sự kiện nào", "No upcoming events")),
        ])
        .grow()
        .h(Len::Fill(1.0))
        .gap(6.0)
    } else {
        let mut items: Vec<Node<Action>> = vec![
            ellipsis(t!("Sự kiện sắp tới", "Upcoming events"), 13.0, 600).color(WHITE),
        ];
        for ev in upcoming {
            let when = if ev.all_day {
                t!("Cả ngày", "All day").to_string()
            } else {
                format!("{:02}:{:02}", ev.start_hm.0, ev.start_hm.1)
            };
            items.push(
                row([
                    Node::new(Kind::Space)
                        .size(4.0, 26.0)
                        .bg(cx.theme().accent_light)
                        .radius(2.0),
                    col([
                        ellipsis(&ev.title, 12.5, 600).color(WHITE),
                        text(when, 11.0, 500).color(MUTED),
                    ])
                    .grow()
                    .gap(1.0),
                ])
                .w(Len::Fill(1.0))
                .gap(8.0)
                .align(Align::Center),
            );
        }
        col(items).grow().h(Len::Fill(1.0)).gap(8.0).justify(Align::Start)
    };

    row([left, right])
        .size(w, h)
        .pad(14.0, 14.0, 16.0, 14.0)
        .gap(14.0)
        .align(Align::Center)
        .button(t!("Mở lịch", "Open calendar"), Action::Open(Place::Card(Card::Widget("calendar"))))
}

fn quota_card(cx: &Cx, w: f32, h: f32) -> Node<Action> {
    use pilune_core::data::{QuotaKind, QuotaState};
    use pilune_core::quota;

    let tool = cx.app.saved.quota_tool.unwrap_or(Tool::Antigravity);
    let accounts: Vec<_> = cx.app.quotas.iter().filter(|q| q.tool == tool).collect();
    let count = accounts.len();
    let pages = count.div_ceil(2).max(1);
    let page = cx.app.home.quota_page.min(pages - 1);
    let now = cx.app.unix();

    let nav_btn = |ic: &'static str, lbl: &'static str, step: i8| -> Node<Action> {
        row([icon(ic, 13.0).color(WHITE)])
            .size(28.0, 28.0)
            .center()
            .radius(14.0)
            .bg(WHITE.alpha(0.08))
            .hover(WHITE.alpha(0.18))
            .button(lbl, Action::Home(Do::QuotaToolStep(step)))
    };

    let mut title_items = vec![
        tool_logo(tool, 15.0),
        ellipsis(tool_name(tool), 13.0, 600).color(WHITE),
    ];
    if count >= 2 {
        title_items.push(
            row([text(count.to_string(), 11.0, 700).color(cx.theme().accent_light)])
                .h(Len::Px(18.0))
                .pad(6.0, 0.0, 6.0, 0.0)
                .bg(cx.theme().accent_light.alpha(0.18))
                .radius(9.0)
                .center(),
        );
    }
    let header = row([
        nav_btn("f-chevron-left", t!("Nền tảng AI trước", "Previous AI provider"), -1),
        row(title_items).grow().gap(5.0).center(),
        nav_btn("f-chevron-right", t!("Nền tảng AI tiếp", "Next AI provider"), 1),
    ])
    .w(Len::Fill(1.0))
    .h(Len::Px(28.0))
    .gap(4.0)
    .align(Align::Center);

    let body = if accounts.is_empty() {
        let msg = match tool {
            Tool::Cursor | Tool::OpenCode => t!(
                "Chưa có nguồn CLI hạn mức",
                "No local quota CLI source"
            ),
            _ => t!(
                "Bấm để kiểm tra & thêm tài khoản",
                "Click to check & manage accounts"
            ),
        };
        empty_hint(msg)
    } else {
        let start = page * 2;
        let rows: Vec<Node<Action>> = accounts
            .iter()
            .skip(start)
            .take(2)
            .enumerate()
            .map(|(idx, q)| {
                let name = if q.account.trim().is_empty() {
                    q.plan
                        .clone()
                        .unwrap_or_else(|| tf!("Tài khoản {}", "Account {}", start + idx + 1))
                } else {
                    q.account.clone()
                };
                let dot_color = match q.state {
                    QuotaState::Ok => OK,
                    QuotaState::Stale => MUTED,
                    QuotaState::NotSignedIn | QuotaState::Unreadable => WARN,
                };
                let w5 = q
                    .windows
                    .iter()
                    .find(|win| win.kind == QuotaKind::FiveHours)
                    .map(|win| quota::effective_used(win, now));
                let ww = q
                    .windows
                    .iter()
                    .find(|win| win.kind == QuotaKind::Week)
                    .map(|win| quota::effective_used(win, now));
                let summary = match (w5, ww) {
                    (Some(u5), Some(uw)) => tf!("5h {u5}% · Tuần {uw}%", "5h {u5}% · Wk {uw}%"),
                    (Some(u5), None) => format!("5h {u5}%"),
                    (None, Some(uw)) => tf!("Tuần {uw}%", "Wk {uw}%"),
                    (None, None) => match q.state {
                        QuotaState::NotSignedIn => t!("Chưa đăng nhập", "Signed out").into(),
                        QuotaState::Stale => t!("Chờ đồng bộ", "Pending").into(),
                        QuotaState::Unreadable => t!("Lỗi đọc dữ liệu", "Read error").into(),
                        _ => t!("Chưa có số", "No data").into(),
                    },
                };
                let bars = match (w5, ww) {
                    (Some(u5), Some(uw)) => row([
                        metric_bar(f32::from(u5) / 100.0, bar_color(cx, f32::from(u5)), 5.0),
                        metric_bar(f32::from(uw) / 100.0, bar_color(cx, f32::from(uw)), 5.0),
                    ])
                    .w(Len::Fill(1.0))
                    .gap(6.0),
                    (Some(u5), None) => metric_bar(f32::from(u5) / 100.0, bar_color(cx, f32::from(u5)), 5.0),
                    (None, Some(uw)) => metric_bar(f32::from(uw) / 100.0, bar_color(cx, f32::from(uw)), 5.0),
                    (None, None) => metric_bar(0.0, WHITE.alpha(0.18), 5.0),
                };
                col([
                    row([
                        Node::new(Kind::Space).size(6.0, 6.0).bg(dot_color).radius(3.0),
                        ellipsis(name, 11.5, 600).color(WHITE).grow(),
                    ])
                    .w(Len::Fill(1.0))
                    .gap(5.0)
                    .align(Align::Center),
                    ellipsis(summary, 11.0, 500).color(MUTED),
                    bars,
                ])
                .w(Len::Fill(1.0))
                .gap(3.0)
                .opacity(if q.state == QuotaState::Stale { 0.80 } else { 1.0 })
            })
            .collect();
        col(rows).w(Len::Fill(1.0)).grow().gap(6.0).justify(Align::Center)
    };

    let body_btn = body
        .w(Len::Fill(1.0))
        .grow()
        .button(t!("Mở chi tiết hạn mức AI", "Open AI quota details"), Action::Open(Place::HomeQuota));

    let mut kids = vec![header, body_btn];
    if pages > 1 {
        let extra = count.saturating_sub(2);
        let pager = row([
            ellipsis(
                tf!("Trang {}/{pages} · +{extra} TK", "Page {}/{pages} · +{extra}", page + 1),
                10.5,
                500,
            )
            .color(MUTED),
        ])
        .h(Len::Px(28.0))
        .pad(10.0, 0.0, 10.0, 0.0)
        .bg(WHITE.alpha(0.08))
        .hover(WHITE.alpha(0.16))
        .radius(14.0)
        .center()
        .button(t!("Trang tài khoản kế tiếp", "Next account page"), Action::Home(Do::QuotaPageStep(1)));
        kids.push(row([pager]).w(Len::Fill(1.0)).justify(Align::Center));
    }

    col(kids)
        .size(w, h)
        .pad(10.0, 9.0, 10.0, 9.0)
        .gap(5.0)
        .align(Align::Stretch)
        .wheel(|d| Action::Home(Do::QuotaPageStep(if d < 0 { 1 } else { -1 })))
}

fn suggested_apps_card(cx: &Cx, w: f32, h: f32, precomputed: Option<&[String]>) -> Node<Action> {
    let badge = row([
        icon("f-sparkle", 14.0).color(cx.theme().accent_light),
        ellipsis(t!("Đề xuất", "Suggested"), 12.0, 600).color(WHITE),
    ])
    .gap(5.0)
    .h(Len::Px(28.0))
    .pad(10.0, 0.0, 10.0, 0.0)
    .bg(TILE)
    .radius(14.0)
    .align(Align::Center);

    let owned;
    let ids: &[String] = match precomputed {
        Some(list) => &list[..list.len().min(4)],
        None => {
            owned = cx.app.recommended_apps(4);
            &owned
        }
    };
    if ids.is_empty() {
        return row([
            badge,
            empty_hint(t!("Chưa có đề xuất ứng dụng", "No app suggestions yet")),
        ])
        .size(w, h)
        .pad(14.0, 8.0, 14.0, 8.0)
        .gap(12.0)
        .align(Align::Center);
    }

    let tiles: Vec<Node<Action>> = ids
        .iter()
        .cloned()
        .map(|id| {
            let name = cx.app.app_display_name(&id);
            let running = cx.app.app_running(&id);
            let dot = if running {
                Node::new(Kind::Space)
                    .size(5.0, 5.0)
                    .bg(cx.theme().accent_light)
                    .radius(2.5)
            } else {
                Node::new(Kind::Space).size(5.0, 5.0)
            };
            col([super::home::glass_app_tile(cx, &id, 42.0), dot])
                .grow()
                .h(Len::Px(56.0))
                .gap(4.0)
                .hover(WHITE.alpha(0.08))
                .radius(12.0)
                .center()
                .button(name, Action::AppOpen(id.clone()))
                .on(
                    Gesture::Right,
                    Action::Home(Do::OpenContextMenu(HomeMenuTarget::App(id))),
                )
        })
        .collect();

    row([badge, row(tiles).grow().gap(6.0).align(Align::Center)])
        .size(w, h)
        .pad(14.0, 6.0, 12.0, 6.0)
        .gap(12.0)
        .align(Align::Center)
}

fn storage_card(cx: &Cx, w: f32, h: f32) -> Node<Action> {
    let header = row([
        icon("f-hard-drive", 16.0).color(cx.theme().accent_light),
        ellipsis(t!("Ổ đĩa", "Drives"), 14.0, 600).color(WHITE).grow(),
    ])
    .w(Len::Fill(1.0))
    .gap(7.0)
    .align(Align::Center);

    let drives = &cx.app.widgets.machine.drives;
    let body = if drives.is_empty() {
        empty_hint(t!("Đang đọc ổ đĩa...", "Reading drives..."))
    } else {
        let mut items: Vec<Node<Action>> = drives
            .iter()
            .take(2)
            .map(|d| {
                let ratio = used_ratio(d.free, d.total);
                let pct = ratio * 100.0;
                col([
                    row([
                        text(&d.letter, 12.5, 600).color(WHITE).grow(),
                        ellipsis(
                            tf!("còn {}", "{} free", fmt::bytes(d.free)),
                            11.5,
                            500,
                        )
                        .color(MUTED),
                    ])
                    .w(Len::Fill(1.0))
                    .gap(6.0)
                    .align(Align::Center),
                    metric_bar(ratio, bar_color(cx, pct), 5.0),
                ])
                .w(Len::Fill(1.0))
                .gap(4.0)
            })
            .collect();

        if let Some(bin) = &cx.app.widgets.machine.bin {
            let summary = if bin.items == 0 {
                t!("Thùng rác trống", "Recycle bin empty").to_string()
            } else {
                tf!("{} mục · {}", "{} items · {}", bin.items, fmt::bytes(bin.bytes))
            };
            items.push(
                row([
                    icon("f-delete", 13.0).color(MUTED),
                    ellipsis(summary, 11.5, 500).color(WHITE.alpha(0.84)).grow(),
                ])
                .w(Len::Fill(1.0))
                .gap(6.0)
                .align(Align::Center),
            );
        }

        col(items)
            .w(Len::Fill(1.0))
            .grow()
            .gap(8.0)
            .justify(Align::Center)
    };

    col([header, body])
        .size(w, h)
        .pad(14.0, 12.0, 14.0, 12.0)
        .gap(8.0)
        .align(Align::Stretch)
        .button(
            t!("Mở ổ đĩa", "Open drives"),
            Action::Open(Place::Card(Card::Widget("disks"))),
        )
}

fn network_card(cx: &Cx, w: f32, h: f32) -> Node<Action> {
    let header_icon = match cx.app.net {
        Net::Airplane => "f-wifi-off",
        net => wifi_icon(net),
    };
    let header = row([
        icon(header_icon, 16.0).color(cx.theme().accent_light),
        ellipsis(t!("Mạng", "Network"), 14.0, 600).color(WHITE).grow(),
    ])
    .w(Len::Fill(1.0))
    .gap(7.0)
    .align(Align::Center);

    let st = &cx.app.widgets.machine;
    let body = if let Some(net) = &st.net {
        let hist = &st.down_history;
        let max = hist.iter().copied().max().unwrap_or(0);
        let points: Vec<f32> = if max == 0 {
            vec![0.0; hist.len().max(2)]
        } else if hist.len() == 1 {
            let v = (hist[0] as f64 / max as f64).clamp(0.0, 1.0) as f32;
            vec![v, v]
        } else {
            hist.iter()
                .map(|&v| (v as f64 / max as f64).clamp(0.0, 1.0) as f32)
                .collect()
        };

        let speeds = row([
            ellipsis(format!("↓ {}", fmt_rate(net.down)), 12.0, 600)
                .color(WHITE)
                .grow(),
            ellipsis(format!("↑ {}", fmt_rate(net.up)), 12.0, 500).color(MUTED),
        ])
        .w(Len::Fill(1.0))
        .gap(6.0)
        .align(Align::Center);

        let accent_light = cx.theme().accent_light;
        let spark = shape(
            Shape::Line {
                points,
                width: 2.0,
                color: accent_light,
                area: Some(accent_light.alpha(0.20)),
            },
            Len::Fill(1.0),
            Len::Px(34.0),
        );

        let state_label = match cx.app.net {
            Net::Wifi(_) => {
                if net.adapter.is_empty() {
                    "Wi-Fi"
                } else {
                    net.adapter.as_str()
                }
            }
            Net::Ethernet => "Ethernet",
            Net::Airplane | Net::Offline => t!("Ngoại tuyến", "Offline"),
        };

        col([
            speeds,
            spark,
            ellipsis(state_label, 11.5, 500).color(MUTED),
        ])
        .w(Len::Fill(1.0))
        .grow()
        .gap(6.0)
        .justify(Align::Between)
        .align(Align::Stretch)
    } else {
        let offline = matches!(cx.app.net, Net::Airplane | Net::Offline);
        let hint_msg = if offline {
            t!("Không có kết nối mạng", "No network connection")
        } else {
            t!("Đang đọc mạng...", "Reading network...")
        };
        let state_label = match cx.app.net {
            Net::Wifi(_) => "Wi-Fi",
            Net::Ethernet => "Ethernet",
            Net::Airplane | Net::Offline => t!("Ngoại tuyến", "Offline"),
        };
        col([
            empty_hint(hint_msg),
            ellipsis(state_label, 11.5, 500).color(MUTED),
        ])
        .w(Len::Fill(1.0))
        .grow()
        .gap(4.0)
    };

    col([header, body])
        .size(w, h)
        .pad(14.0, 12.0, 14.0, 12.0)
        .gap(8.0)
        .align(Align::Stretch)
        .button(
            t!("Mở mạng", "Open network"),
            Action::Open(Place::Card(Card::Widget("network"))),
        )
}

fn volume_card(cx: &Cx, w: f32, h: f32) -> Node<Action> {
    let vol = cx.app.volume;
    let is_muted = vol.muted || vol.level == 0;
    let mute_bg = if is_muted { BAD.alpha(0.88) } else { TILE };
    let mute_fg = if is_muted { ink_on(BAD) } else { WHITE };
    let mute_label = if vol.muted {
        t!("Bật tiếng", "Unmute")
    } else {
        t!("Tắt tiếng", "Mute")
    };

    let mute_btn = row([icon(speaker_icon(vol), 16.0).color(mute_fg)])
        .size(32.0, 32.0)
        .bg(mute_bg)
        .hover(if is_muted { BAD } else { WHITE.alpha(0.18) })
        .radius(16.0)
        .center()
        .button(mute_label, Action::Hot(Hot::VolumeMute));

    let bar_col = if vol.muted {
        MUTED
    } else {
        cx.theme().accent_light
    };
    let level_col = col([
        row([
            ellipsis(t!("Âm lượng", "Volume"), 11.5, 500)
                .color(MUTED)
                .grow(),
            text(format!("{}%", vol.level), 13.0, 600).color(WHITE),
        ])
        .w(Len::Fill(1.0))
        .gap(4.0)
        .align(Align::Center),
        metric_bar(f32::from(vol.level) / 100.0, bar_col, 5.0),
    ])
    .grow()
    .h(Len::Px(36.0))
    .pad(6.0, 4.0, 6.0, 4.0)
    .radius(10.0)
    .hover(WHITE.alpha(0.07))
    .justify(Align::Center)
    .gap(5.0)
    .align(Align::Stretch)
    .button(
        t!("Mở cài đặt âm thanh", "Open sound settings"),
        Action::Open(Place::Card(Card::Control(pilune_core::msg::ControlPage::Sound))),
    );

    let down_btn = row([icon("f-subtract", 14.0).color(WHITE)])
        .size(30.0, 30.0)
        .bg(TILE)
        .hover(WHITE.alpha(0.18))
        .radius(15.0)
        .center()
        .button(t!("Giảm âm lượng", "Volume down"), Action::Hot(Hot::VolumeDown));

    let up_btn = row([icon("f-add", 14.0).color(WHITE)])
        .size(30.0, 30.0)
        .bg(TILE)
        .hover(WHITE.alpha(0.18))
        .radius(15.0)
        .center()
        .button(t!("Tăng âm lượng", "Volume up"), Action::Hot(Hot::VolumeUp));

    row([mute_btn, level_col, row([down_btn, up_btn]).gap(6.0)])
        .size(w, h)
        .pad(12.0, 8.0, 12.0, 8.0)
        .gap(10.0)
        .align(Align::Center)
        .wheel(Action::Scroll)
}

fn clipboard_card(cx: &Cx, w: f32, h: f32) -> Node<Action> {
    let open_btn = row([icon("f-open", 14.0).color(WHITE)])
        .size(28.0, 28.0)
        .bg(TILE)
        .hover(WHITE.alpha(0.16))
        .radius(9.0)
        .center()
        .button(
            t!("Mở kho tạm", "Open clipboard"),
            Action::Open(Place::Panel(Page::Clips)),
        );

    let header = row([
        icon("f-clipboard", 16.0).color(cx.theme().accent_light),
        ellipsis(t!("Kho tạm", "Clipboard"), 14.0, 600)
            .color(WHITE)
            .grow(),
        open_btn,
    ])
    .w(Len::Fill(1.0))
    .gap(7.0)
    .align(Align::Center);

    let clips: Vec<Node<Action>> = cx
        .app
        .coding
        .clips
        .iter()
        .take(3)
        .map(|clip| {
            let text_label = if clip.line.trim().is_empty() {
                t!("Mục kho tạm", "Clipboard item").to_string()
            } else {
                clip.line.clone()
            };
            let lead = if clip.pinned {
                icon("f-pin", 12.0).color(cx.theme().accent_light)
            } else {
                Node::new(Kind::Space)
                    .size(5.0, 5.0)
                    .bg(WHITE.alpha(0.28))
                    .radius(2.5)
            };
            row([
                lead,
                ellipsis(&text_label, 12.0, 500)
                    .color(WHITE.alpha(0.92))
                    .grow(),
            ])
            .w(Len::Fill(1.0))
            .h(Len::Px(30.0))
            .pad(8.0, 0.0, 8.0, 0.0)
            .gap(7.0)
            .bg(TILE)
            .hover(WHITE.alpha(0.14))
            .radius(9.0)
            .align(Align::Center)
            .button(
                tf!("Chép {text_label}", "Copy {text_label}"),
                Action::ClipCopy(clip.id),
            )
        })
        .collect();

    let body = if clips.is_empty() {
        empty_hint(t!("Kho tạm đang trống", "Clipboard is empty"))
    } else {
        col(clips)
            .w(Len::Fill(1.0))
            .grow()
            .gap(6.0)
            .justify(Align::Center)
            .align(Align::Stretch)
    };

    col([header, body])
        .size(w, h)
        .pad(14.0, 12.0, 14.0, 12.0)
        .gap(8.0)
        .align(Align::Stretch)
}

fn quick_clean(cx: &Cx, w: f32, h: f32) -> Node<Action> {
    let ram_pct = cx.app.sample.ram.percent();
    let tight = h < 68.0;
    let icon_sz = if tight { 17.0 } else { 22.0 };
    let gap = if tight { 1.0 } else { 3.0 };
    let pct_sz = if tight { 13.0 } else { 15.0 };
    col([
        icon("f-broom", icon_sz).color(cx.theme().accent_light),
        text(format!("{ram_pct}%"), pct_sz, 700).color(WHITE),
        ellipsis(t!("Dọn RAM", "Clean"), 11.0, 500).color(MUTED),
    ])
    .size(w, h)
    .gap(gap)
    .center()
    .hover(WHITE.alpha(0.10))
    .radius(20.0)
    .button(tf!("Dọn RAM ({ram_pct}%)", "Clean RAM ({ram_pct}%)"), Action::Home(Do::QuickClean))
}

fn quick_lock(_cx: &Cx, w: f32, h: f32) -> Node<Action> {
    col([
        icon("f-lock-closed", 22.0).color(WHITE),
        ellipsis(t!("Khóa", "Lock"), 11.5, 600).color(WHITE.alpha(0.9)),
    ])
    .size(w, h)
    .gap(5.0)
    .center()
    .hover(WHITE.alpha(0.10))
    .radius(20.0)
    .button(t!("Khóa máy", "Lock PC"), Action::Home(Do::QuickLock))
}

fn quick_wifi(cx: &Cx, w: f32, h: f32) -> Node<Action> {
    let (title, sub, active, ic, label) = match (cx.app.control.radios.wifi, cx.app.net) {
        (Some(true), net) => {
            let sub = if matches!(net, Net::Wifi(_)) {
                t!("Đang nối", "Connected")
            } else {
                t!("Đang bật", "On")
            };
            let ic = if matches!(net, Net::Airplane) {
                "f-wifi-off"
            } else {
                wifi_icon(net)
            };
            (t!("Wi-Fi", "Wi-Fi"), sub, true, ic, t!("Bật hoặc tắt Wi-Fi", "Toggle Wi-Fi"))
        }
        (Some(false), Net::Ethernet) => (
            "Ethernet",
            t!("Đã nối", "Connected"),
            true,
            wifi_icon(Net::Ethernet),
            t!("Mở cài đặt mạng", "Open network settings"),
        ),
        (Some(false), net) => (
            "Wi-Fi",
            t!("Tắt", "Off"),
            false,
            if matches!(net, Net::Airplane) { "f-wifi-off" } else { wifi_icon(net) },
            t!("Bật hoặc tắt Wi-Fi", "Toggle Wi-Fi"),
        ),
        (None, Net::Wifi(bars)) => (
            "Wi-Fi",
            t!("Đang nối", "Connected"),
            true,
            wifi_icon(Net::Wifi(bars)),
            t!("Bật hoặc tắt Wi-Fi", "Toggle Wi-Fi"),
        ),
        (None, Net::Ethernet) => (
            "Ethernet",
            t!("Đã nối", "Connected"),
            true,
            wifi_icon(Net::Ethernet),
            t!("Mở cài đặt mạng", "Open network settings"),
        ),
        (None, Net::Airplane | Net::Offline) => (
            t!("Mạng", "Network"),
            t!("Ngoại tuyến", "Offline"),
            false,
            wifi_icon(Net::Offline),
            t!("Mở cài đặt mạng", "Open network settings"),
        ),
    };
    let accent = cx.theme().accent;
    let bg = if active { accent } else { BLACK.alpha(0.0) };
    let fg = if active { ink_on(accent) } else { WHITE };
    col([
        icon(ic, 22.0).color(fg),
        ellipsis(title, 11.5, 600).color(fg),
        ellipsis(sub, 10.5, 500).color(fg.alpha(0.84)),
    ])
    .size(w, h)
    .gap(2.0)
    .bg(bg)
    .hover(if active { accent.alpha(0.86) } else { WHITE.alpha(0.10) })
    .radius(20.0)
    .center()
    .button(label, Action::Home(Do::QuickWifi))
}

fn quick_night(cx: &Cx, w: f32, h: f32) -> Node<Action> {
    let active = cx.app.control.power.night.unwrap_or(false);
    let bg = if active { NIGHT_ACTIVE } else { BLACK.alpha(0.0) };
    let fg = if active { ink_on(NIGHT_ACTIVE) } else { WHITE };
    let sub = if active { t!("Đang bật", "On") } else { t!("Tắt", "Off") };
    col([
        icon("f-weather-moon", 22.0).color(fg),
        ellipsis(t!("Đêm", "Night"), 11.5, 600).color(fg),
        ellipsis(sub, 10.5, 500).color(fg.alpha(0.82)),
    ])
    .size(w, h)
    .gap(2.0)
    .bg(bg)
    .hover(if active { NIGHT_ACTIVE.alpha(0.88) } else { WHITE.alpha(0.10) })
    .radius(20.0)
    .center()
    .button(t!("Bật hoặc tắt ánh sáng đêm", "Toggle Night light"), Action::Home(Do::QuickNight))
}

fn quick_snap(_cx: &Cx, w: f32, h: f32) -> Node<Action> {
    col([
        icon("f-screenshot", 22.0).color(WHITE),
        ellipsis(t!("Chụp màn", "Capture"), 11.0, 600).color(WHITE.alpha(0.92)),
    ])
    .size(w, h)
    .gap(5.0)
    .center()
    .hover(WHITE.alpha(0.10))
    .radius(20.0)
    .button(t!("Chụp màn hình", "Take screenshot"), Action::Hot(Hot::Snap))
}

fn quick_bluetooth(cx: &Cx, w: f32, h: f32) -> Node<Action> {
    let bt_state = cx.app.control.radios.bluetooth;
    let on = bt_state.unwrap_or(false);
    let connected = cx.app.control.devices.iter().filter(|d| d.connected).count();
    let ic = if connected > 0 {
        "f-bluetooth-connected"
    } else {
        "f-bluetooth"
    };
    let sub = if connected > 0 {
        tf!("{connected} đã nối", "{connected} linked")
    } else if on {
        t!("Đang bật", "On").to_string()
    } else if bt_state == Some(false) {
        t!("Tắt", "Off").to_string()
    } else {
        t!("Cài đặt", "Settings").to_string()
    };
    let accent = cx.theme().accent;
    let bg = if on { accent } else { BLACK.alpha(0.0) };
    let fg = if on { ink_on(accent) } else { WHITE };
    col([
        icon(ic, 22.0).color(fg),
        ellipsis("Bluetooth", 11.0, 600).color(fg),
        ellipsis(sub, 10.5, 500).color(fg.alpha(0.84)),
    ])
    .size(w, h)
    .gap(2.0)
    .bg(bg)
    .hover(if on { accent.alpha(0.86) } else { WHITE.alpha(0.10) })
    .radius(20.0)
    .center()
    .button(t!("Bật hoặc tắt Bluetooth", "Toggle Bluetooth"), Action::Home(Do::QuickBluetooth))
}
