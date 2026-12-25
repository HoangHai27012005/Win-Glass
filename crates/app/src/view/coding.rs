//! Các trang của Đợt 3 trong bảng chính: Dự án, Cổng dev, Server, Kho tạm, Thời gian code, gắn agent.

use pilune_core::color::{BAD, MUTED, OK, TILE, WHITE};
use pilune_core::data::{Clip, ClipKind, Container, Hooked, Port, Project, Site, Tool, Unix};
use pilune_core::msg::{Action, Page, Place};
use pilune_ui::node::{
    Align, Fill, Key, Kind, Len, Motion, Node, Shape, TextStyle, col, icon, pic, row, shape, text,
};

use super::panel::{empty_state, short_ago, sub_header, sub_header_with, sub_page, tile_frame};
use super::{Cx, cards, ellipsis, icon_button, library, small_button, tool_badge};

// ---- Điều kiện hiện và các ô trên bảng chính ----

pub(super) fn has_ports(cx: &Cx) -> bool {
    !cx.app.coding.ports.is_empty()
        || cx.app.coding.containers.as_ref().is_some_and(|c| !c.is_empty())
}

pub(super) fn has_clips(cx: &Cx) -> bool {
    cx.app.config.kho_tam.bat && !cx.app.coding.clips.is_empty()
}

pub(super) fn has_code(cx: &Cx) -> bool {
    cx.app.config.thoi_gian_code.bat && cx.app.code_week().iter().any(|(_, s)| *s > 0)
}

fn tile_val(s: impl AsRef<str>, muted: bool) -> Node<Action> {
    let (w, c) = if muted { (500, MUTED) } else { (600, WHITE) };
    row([ellipsis(s, 16.0, w).color(c).grow()]).h(Len::Px(20.0))
}

pub(super) fn tile_agent_setup() -> Node<Action> {
    tile_frame(
        "f-bot",
        "Agent",
        None,
        tile_val("Bật báo trạng thái agent", true),
        "Agent",
        Action::Open(Place::Panel(Page::Hooks)),
    )
}

pub(super) fn tile_project(p: &Project) -> Node<Action> {
    let right = if p.repo.dirty > 0 {
        Some(format!("{} file", p.repo.dirty))
    } else if p.repo.ahead > 0 {
        Some(format!("{} chưa đẩy", p.repo.ahead))
    } else if !p.repo.branch.is_empty() {
        Some(p.repo.branch.clone())
    } else {
        None
    };
    tile_frame("f-branch", "Dự án", right, tile_val(&p.repo.name, false), "Dự án", Action::Open(Place::Panel(Page::Project)))
}

pub(super) fn tile_ports(cx: &Cx) -> Node<Action> {
    let ports = &cx.app.coding.ports;
    let (right, summary) = if !ports.is_empty() {
        let mut list: Vec<String> = ports.iter().filter(|p| p.web).map(|p| p.port.to_string()).collect();
        if list.is_empty() {
            list = ports.iter().map(|p| p.port.to_string()).collect();
        }
        (Some(format!("{} cổng", ports.len())), list.join(", "))
    } else {
        let cs = cx.app.coding.containers.as_deref().unwrap_or(&[]);
        (Some(format!("{} container", cs.len())), cs.first().map_or("Docker", |c| c.name.as_str()).into())
    };
    tile_frame("f-plug-connected", "Cổng dev", right, tile_val(summary, false), "Cổng dev", Action::Open(Place::Panel(Page::Ports)))
}

pub(super) fn tile_clips(cx: &Cx) -> Node<Action> {
    let clips = &cx.app.coding.clips;
    let right = (!clips.is_empty()).then(|| format!("{} mục", clips.len()));
    let val = match clips.first() {
        Some(c) => tile_val(&c.line, false),
        None => tile_val("Chưa chép gì", true),
    };
    tile_frame("f-clipboard", "Kho tạm", right, val, "Kho tạm", Action::Open(Place::Panel(Page::Clips)))
}

pub(super) fn tile_code(cx: &Cx) -> Node<Action> {
    let today: u32 = cx.app.code_today().iter().map(|(_, s)| *s).sum();
    let val = if today > 0 { tile_val(fmt_hm(today), false) } else { tile_val("0 phút", true) };
    tile_frame("f-code", "Thời gian code", None, val, "Thời gian code", Action::Open(Place::Panel(Page::Code)))
}

pub(super) fn tile_sites(cx: &Cx) -> Node<Action> {
    let sites = &cx.app.coding.sites;
    let down = sites.iter().filter(|s| s.down.is_some()).count();
    let right = Some(if down > 0 { format!("{down} lỗi") } else { format!("{} ổn", sites.len()) });
    let lead = sites.iter().find(|s| s.down.is_some()).map_or("Đều ổn", |s| s.name.as_str());
    tile_frame("f-server", "Server", right, tile_val(lead, false), "Server", Action::Open(Place::Panel(Page::Sites)))
}

// ---- Trang Dự án ----

/// `max_h` là chiều cao tối đa của cả trang, gồm phần đầu có nút quay lại.
pub(super) fn project(cx: &Cx, max_h: f32) -> Node<Action> {
    sub_page("project", sub_header("Dự án", None), library::project(cx), 2.0, max_h)
}

// ---- Trang Cổng dev và Docker ----

pub(super) fn ports(cx: &Cx, max_h: f32) -> Node<Action> {
    let list = &cx.app.coding.ports;
    let header = sub_header("Cổng dev", (!list.is_empty()).then(|| format!("{} cổng", list.len())));
    let containers = cx.app.coding.containers.as_deref().filter(|c| !c.is_empty());
    if list.is_empty() && containers.is_none() {
        return sub_page("ports", header, vec![empty_state("Chưa có cổng nào đang mở")], 2.0, max_h);
    }

    let mut items: Vec<Node<Action>> = list
        .iter()
        .map(|p| port_row(p, cx.app.coding.confirm == Some((p.port, p.pid))))
        .collect();

    if let Some(cs) = containers {
        if !items.is_empty() {
            items.push(vgap(16.0));
        }
        items.push(text("Docker", 13.0, 600).color(MUTED));
        items.push(vgap(7.0));
        let now = cx.app.unix();
        items.extend(cs.iter().map(|c| container_row(c, now)));
    }

    sub_page("ports", header, items, 2.0, max_h)
}

fn port_row(p: &Port, confirm: bool) -> Node<Action> {
    let inner = if let Some(logo) = p.logo {
        icon(logo, 19.0)
    } else if let Some(ic) = &p.icon {
        pic(ic, 19.0, 19.0)
    } else {
        Node::new(Kind::Space).size(19.0, 19.0)
    };
    let badge = row([inner]).size(27.0, 27.0).bg(WHITE.alpha(0.12)).radius(8.0).center();
    let sub = match (p.name.is_empty(), p.place.is_empty()) {
        (false, false) => format!("{}, {}", p.name, p.place),
        (false, true) => p.name.clone(),
        _ => p.place.clone(),
    };
    let info = two_lines(&p.port.to_string(), &sub);

    let mut kids = vec![badge, info];
    if p.web {
        kids.push(small_button("Mở", Action::PortOpen(p.port)));
    }
    let kill = if confirm {
        row([text("Tắt?", 13.0, 600).color(BAD)])
            .h(Len::Px(28.0))
            .pad(11.0, 0.0, 11.0, 0.0)
            .bg(WHITE.alpha(0.12))
            .hover(WHITE.alpha(0.18))
            .radius(9.0)
            .center()
            .button(format!("Xác nhận tắt cổng {}", p.port), Action::PortKill(p.port))
    } else {
        icon_button("f-dismiss", 16.0, format!("Tắt cổng {}", p.port), Action::PortKill(p.port))
    };
    kids.push(kill);

    row(kids).gap(11.0).pad(0.0, 8.0, 0.0, 8.0).key(Key::at("port", p.port), Motion::Slide)
}

fn container_row(c: &Container, now: Unix) -> Node<Action> {
    let badge = row([icon("i-docker", 19.0)]).size(27.0, 27.0).bg(WHITE.alpha(0.12)).radius(8.0).center();
    let mut parts = Vec::with_capacity(3);
    if !c.image.is_empty() {
        parts.push(c.image.clone());
    }
    parts.push(c.since.map_or_else(|| "đã dừng".into(), |s| fmt_running(s, now)));
    if !c.ports.is_empty() {
        let joined = c.ports.iter().map(u16::to_string).collect::<Vec<_>>().join(", ");
        parts.push(format!("cổng {joined}"));
    }
    let btn = if c.since.is_some() {
        small_button("Dừng", Action::ContainerRun(c.id.clone(), false))
    } else {
        small_button("Chạy", Action::ContainerRun(c.id.clone(), true))
    };

    row([badge, two_lines(&c.name, &parts.join(", ")), btn])
        .gap(11.0)
        .pad(0.0, 8.0, 0.0, 8.0)
        .key(Key::at("container", &c.id), Motion::Slide)
}

// ---- Trang Server ----

pub(super) fn sites(cx: &Cx, max_h: f32) -> Node<Action> {
    let list = &cx.app.coding.sites;
    let down = list.iter().filter(|s| s.down.is_some()).count();
    let right = if down > 0 {
        Some(format!("{down} lỗi"))
    } else if !list.is_empty() {
        Some("Đều ổn".into())
    } else {
        None
    };
    let header = sub_header("Server", right);

    let now = cx.app.unix();
    let mut items: Vec<Node<Action>> = if list.is_empty() {
        vec![empty_state("Chưa theo dõi server nào")]
    } else {
        list.iter().map(|s| site_row(cx, s, now)).collect()
    };
    items.push(vgap(13.0));
    items.push(footer("Hỏi mỗi phút một lần. Thêm địa chỉ trong file cấu hình"));

    sub_page("sites", header, items, 2.0, max_h)
}

fn site_row(cx: &Cx, s: &Site, now: Unix) -> Node<Action> {
    let dot_col = if s.down.is_some() { BAD } else if s.history.is_empty() { MUTED } else { OK };
    let dot = Node::new(Kind::Space).size(7.0, 7.0).bg(dot_col).radius(3.5);

    let start = s.history.len().saturating_sub(16);
    let bars: Vec<Node<Action>> = s.history[start..]
        .iter()
        .map(|sample| match *sample {
            Some(ms) => {
                let h = ((ms as f32 / 18.0).round()).clamp(3.0, 16.0);
                Node::new(Kind::Space).size(3.0, h).bg(cx.theme().accent_light).radius(1.5)
            }
            None => Node::new(Kind::Space).size(3.0, 22.0).bg(BAD).radius(1.5),
        })
        .collect();
    let spark = row(bars).size(78.0, 22.0).gap(2.0).align(Align::End).justify(Align::End);

    let right_text = if let Some(down) = s.down {
        short_ago(down, now)
    } else if let Some(Some(ms)) = s.history.last() {
        format!("{ms} ms")
    } else if matches!(s.history.last(), Some(None)) {
        "Lỗi".into()
    } else {
        "—".into()
    };
    let ms = row([ellipsis(right_text, 13.0, 600).color(WHITE)]).w(Len::Px(62.0)).justify(Align::End);

    row([dot, two_lines(&s.name, &s.host), spark, ms])
        .gap(11.0)
        .pad(0.0, 8.0, 0.0, 8.0)
        .radius(12.0)
        .hover(WHITE.alpha(0.08))
        .key(Key::at("site", &s.url), Motion::Slide)
        .button(&s.name, Action::Url(s.url.clone()))
}

// ---- Trang Kho tạm ----

pub(super) fn clips(cx: &Cx, max_h: f32) -> Node<Action> {
    let list = &cx.app.coding.clips;
    let clear = (!list.is_empty()).then(|| {
        row([
            Node::new(Kind::Space).size(4.0, 1.0),
            text("Xoá hết", 14.0, 500).color(MUTED),
            Node::new(Kind::Space).size(4.0, 1.0),
        ])
        .h(Len::Px(28.0))
        .center()
        .radius(9.0)
        .hover(WHITE.alpha(0.10))
        .button("Xoá hết", Action::ClipClear)
    });
    let header = sub_header_with("Kho tạm", clear);

    if list.is_empty() {
        return sub_page("clips", header, vec![empty_state("Chưa chép gì")], 2.0, max_h);
    }

    let now = cx.app.unix();
    let mut items: Vec<Node<Action>> = list.iter().map(|c| clip_row(c, now)).collect();
    // Chừa 12,75 px để tổng cao khớp 399 px của bang3-kho.json thay vì làm tròn lên 400.
    items.push(vgap(12.75));
    items.push(footer("Chỉ giữ trong RAM, mất khi thoát Pilune"));

    sub_page("clips", header, items, 2.0, max_h)
}

fn clip_row(c: &Clip, now: Unix) -> Node<Action> {
    let thumb = match &c.kind {
        ClipKind::Color(col) => Node::new(Kind::Space).size(32.0, 32.0).bg(*col).radius(9.0),
        ClipKind::Image(_, _) => match &c.thumb {
            Some(p) => Node::new(Kind::Space).size(32.0, 32.0).fill(Fill::Pic(p.clone())).radius(9.0),
            None => clip_icon("f-image"),
        },
        ClipKind::Command => clip_icon("f-window-console"),
        ClipKind::Link => clip_icon("f-globe"),
        ClipKind::Text => clip_icon("f-document"),
        ClipKind::Files(_) => clip_icon("f-folder"),
    };

    let mut left_kids = vec![thumb, ellipsis(&c.line, 14.0, 600).color(WHITE).grow()];
    if now.saturating_sub(c.at) >= 60 {
        left_kids.push(text(short_ago(c.at, now), 13.0, 500).color(MUTED));
    }
    let copy = row(left_kids).h(Len::Px(48.0)).gap(12.0).grow().button(&c.line, Action::ClipCopy(c.id));

    // shortcut: `crates/ui::Node` chưa hỗ trợ ẩn/hiện con theo hover của cha nên nút xoá luôn hiện như trang Việc cần làm.
    let del = row([icon("f-dismiss", 14.0).color(MUTED)])
        .size(28.0, 28.0)
        .radius(8.0)
        .hover(WHITE.alpha(0.14))
        .center()
        .button("Xoá mục", Action::ClipDrop(c.id));

    row([copy, del])
        .h(Len::Px(48.0))
        .pad(10.0, 0.0, 8.0, 0.0)
        .gap(4.0)
        .radius(14.0)
        .hover(TILE)
        .key(Key::at("clip", c.id), Motion::Slide)
}

fn clip_icon(name: &'static str) -> Node<Action> {
    row([icon(name, 17.0).color(WHITE)]).size(32.0, 32.0).bg(WHITE.alpha(0.12)).radius(9.0).center()
}

// ---- Trang Thời gian code ----

pub(super) fn code(cx: &Cx, max_h: f32) -> Node<Action> {
    let week = cx.app.code_week();
    // "tuần này" tính từ ngày đầu tuần (`[lich] dau_tuan`) tới hôm nay.
    let since_start = usize::from(cx.app.config.lich.dau_tuan.offset(cx.app.clock.weekday)) + 1;
    let week_secs: u32 = week[7 - since_start..].iter().map(|(_, s)| *s).sum();
    let right = if week_secs >= 3_600 {
        Some(format!("tuần này {} giờ", week_secs / 3_600))
    } else if week_secs > 0 {
        Some(format!("tuần này {}", fmt_hm(week_secs)))
    } else {
        None
    };
    let header = sub_header("Thời gian code", right);

    let (today_secs, yest_secs) = (week[6].1, week[5].1);
    let big_style = TextStyle { size: 27.0, weight: 700, spacing: -0.27, line: 1.25, lines: 1 };
    let big = Node::new(Kind::Text(fmt_hm(today_secs), big_style)).color(WHITE);
    let sub = ellipsis(compare_yesterday(today_secs, yest_secs), 13.0, 500).color(MUTED);

    let max_day = week.iter().map(|(_, s)| *s).max().unwrap_or(0);
    let cols: Vec<Node<Action>> = week
        .iter()
        .enumerate()
        .map(|(i, &(wd, secs))| {
            let today = i == 6;
            let bar_h = if max_day > 0 && secs > 0 {
                ((secs as f32 / max_day as f32) * 74.0).round().clamp(3.0, 74.0)
            } else {
                3.0
            };
            let bar = Node::new(Kind::Space)
                .w(Len::Fill(1.0))
                .h(Len::Px(bar_h))
                .bg(if today { cx.theme().accent } else { WHITE.alpha(0.16) })
                .radius(6.0);
            let lbl = text(short_weekday(wd), 12.0, 500).color(if today { WHITE } else { MUTED });
            col([bar, lbl]).grow().h(Len::Px(104.0)).gap(6.0).justify(Align::End).align(Align::Center)
        })
        .collect();
    let mut items = vec![big, sub, vgap(14.0), row(cols).h(Len::Px(104.0)).gap(8.0)];

    let apps = cx.app.code_today();
    if !apps.is_empty() {
        items.push(vgap(16.0));
        items.push(text("Hôm nay", 13.0, 600).color(MUTED));
        // Chừa 6,75 px để tổng cao khớp 373 px của bang3-code.json thay vì làm tròn lên 374.
        items.push(vgap(6.75));
        let top_secs = apps.iter().map(|(_, s)| *s).max().unwrap_or(1).max(1);
        for (name, secs) in apps {
            let ic = cx
                .app
                .apps
                .iter()
                .find(|a| a.name == *name)
                .and_then(|a| a.icon.as_ref())
                .map_or_else(|| Node::new(Kind::Space).size(19.0, 19.0), |p| pic(p, 19.0, 19.0));
            let bar = shape(
                Shape::Bar {
                    value: (*secs as f32 / top_secs as f32).clamp(0.0, 1.0),
                    color: cx.theme().accent,
                    track: WHITE.alpha(0.12),
                },
                Len::Px(56.0),
                Len::Px(6.0),
            )
            .key(Key::at("code-bar", name), Motion::Value);
            items.push(
                row([ic, ellipsis(name, 14.0, 500).color(WHITE).grow(), text(fmt_hm(*secs), 14.0, 600).color(WHITE), bar])
                    .h(Len::Px(28.0))
                    .gap(10.0)
                    .key(Key::at("code-app", name), Motion::Slide),
            );
        }
    }

    sub_page("code", header, items, 2.0, max_h)
}

fn compare_yesterday(today_secs: u32, yest_secs: u32) -> String {
    if yest_secs == 0 {
        return "hôm nay".into();
    }
    let to_min = |s: u32| if s == 0 { 0 } else { (s / 60).max(1) };
    let (t, y) = (to_min(today_secs), to_min(yest_secs));
    if t > y {
        format!("hôm nay, nhiều hơn hôm qua {}", fmt_hm((t - y) * 60))
    } else if t < y {
        format!("hôm nay, ít hơn hôm qua {}", fmt_hm((y - t) * 60))
    } else {
        "hôm nay, bằng hôm qua".into()
    }
}

// ---- Trang Gắn agent ----

pub(super) fn hooks(cx: &Cx, max_h: f32) -> Node<Action> {
    let header = sub_header("Agent", None);
    let intro_style = TextStyle { size: 14.0, weight: 500, spacing: 0.0, line: 1.25, lines: 3 };
    let intro = row([Node::new(Kind::Text(
        "Bật công cụ nào thì Pilune báo khi công cụ đó xong việc hoặc chờ bạn duyệt.".into(),
        intro_style,
    ))
    .color(MUTED)
    .grow()])
    .pad(2.0, 0.0, 2.0, 8.0);

    let mut items = vec![intro];
    if cx.app.coding.hooks.is_empty() {
        items.push(empty_state("Chưa thấy công cụ AI nào hỗ trợ"));
    } else {
        items.extend(cx.app.coding.hooks.iter().map(|h| hook_row(cx, *h)));
    }
    items.push(vgap(13.0));
    items.push(footer("Pilune thêm một dòng vào cấu hình của công cụ và giữ bản sao cũ. Tắt là gỡ sạch"));

    sub_page("hooks", header, items, 2.0, max_h)
}

fn hook_row(cx: &Cx, h: Hooked) -> Node<Action> {
    let name = hook_tool_name(h.tool);
    let sub = if h.on { "Đã gắn" } else { "Chưa gắn" };
    let sw = cards::switch(cx, &format!("hook-{}", h.tool as u8), h.on);
    row([tool_badge(h.tool, false), two_lines(name, sub), sw])
        .gap(11.0)
        .pad(0.0, 8.0, 0.0, 8.0)
        .radius(12.0)
        .hover(WHITE.alpha(0.08))
        .key(Key::at("hook", h.tool as u8), Motion::Slide)
        .button(name, Action::Hook(h.tool, !h.on))
}

// ---- Tiện ích định dạng ----

fn vgap(h: f32) -> Node<Action> {
    Node::new(Kind::Space).size(1.0, h)
}

fn two_lines(top: &str, sub: &str) -> Node<Action> {
    col([ellipsis(top, 14.0, 600).color(WHITE), ellipsis(sub, 13.0, 500).color(MUTED)]).gap(0.0).grow()
}

fn footer(msg: &'static str) -> Node<Action> {
    let st = TextStyle { size: 13.0, weight: 500, spacing: 0.0, line: 1.25, lines: 3 };
    Node::new(Kind::Text(msg.into(), st)).color(MUTED)
}

fn fmt_hm(secs: u32) -> String {
    if secs == 0 {
        return "0 phút".into();
    }
    let mins = (secs / 60).max(1);
    match (mins / 60, mins % 60) {
        (0, m) => format!("{m} phút"),
        (h, 0) => format!("{h} giờ"),
        (h, m) => format!("{h} giờ {m} phút"),
    }
}

fn fmt_running(since: Unix, now: Unix) -> String {
    let diff = now.saturating_sub(since).max(0);
    if since <= 0 {
        // Docker không cho biết chạy từ lúc nào.
        "đang chạy".into()
    } else if diff < 60 {
        "mới chạy".into()
    } else if diff < 3_600 {
        format!("chạy {} phút", diff / 60)
    } else if diff < 86_400 {
        format!("chạy {} giờ", diff / 3_600)
    } else {
        format!("chạy {} ngày", diff / 86_400)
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

fn hook_tool_name(tool: Tool) -> &'static str {
    match tool {
        Tool::Claude => "Claude Code",
        Tool::Codex => "Codex",
        Tool::Antigravity => "Antigravity",
        Tool::OpenCode => "OpenCode",
        Tool::Other => "Công cụ khác",
    }
}
