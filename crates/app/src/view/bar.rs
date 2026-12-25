//! Dựng bốn cụm trên thanh (máy tính, hạn mức AI, ứng dụng, trạng thái) và tính chỗ cho từng cụm.

use std::sync::{Arc, OnceLock};

use pilune_core::app::Pill;
use pilune_core::color::{BLACK, MUTED, OK, WARN, WHITE};
use pilune_core::config::Magnify;
use pilune_core::data::{AppEntry, Battery, Bitmap, Pic, Quota, QuotaKind, QuotaState, Rect, TrayClick, TrayIcon, TrayId};
use pilune_core::msg::{Action, Card, Menu, Place, Tab};
use pilune_core::settings::{self, Part};
use pilune_core::widget::{WidgetId, intern};
use pilune_ui::node::{Align, Fill, Gesture, Key, Kind, Len, Motion, Node, Shape, icon, pic, row, shape, stack, text};
use pilune_ui::{RectF, layout};

use super::pill::{LYRIC_MAX_W, LYRIC_W};
use super::{Cx, digits, key_const, library, speaker_icon, tool_logo, widget, wifi_icon};

const FLOAT_H: f32 = 34.0;
const FLOAT_Y: f32 = 10.0;
const NOTCH_H: f32 = 32.0;
const CLUSTER_GAP: f32 = 6.0;
/// Lề hai đầu của một cụm ở dáng Nổi.
const PAD_X: f32 = 11.0;
const APP_ICON_SZ: f32 = 22.0;
const APP_SLOT_W: f32 = 31.0;
const TRAY_ICON_MAX: f32 = 17.0;
const MAX_VISIBLE_APPS: usize = 12;

/// Icon ngay dưới chuột to gấp bấy nhiêu lần.
const ZOOM: f32 = 1.65;
/// Icon cách chuột từ ba ô trở lên thì giữ cỡ thường.
const REACH: f32 = 3.0 * APP_SLOT_W;
/// Khe giữa các icon to nhất hẹp lại bấy nhiêu, để cụm không phình ra tới mức chạm vào pill.
const SQUEEZE: f32 = 6.0;
/// Hàng đứng yên khi icon phóng to, nên icon nở xuống dưới chứ không vượt mép trên của cụm.
const ZOOM_Y: f32 = 3.0;
/// Hàng icon nằm trong khung cao hơn cụm, đủ cho icon to nhất thò xuống.
pub const DOCK_H: f32 = 54.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Cluster {
    Machine,
    Quota,
    Apps,
    Status,
    Project,
    GitHub,
    /// Góc trái: ảnh thu nhỏ của hình nền.
    Walls,
    /// Tiện ích vẽ bằng mặt chung, có sẵn hoặc của plugin.
    Widget(WidgetId),
}

impl Cluster {
    /// Tên trong mục `[thanh]` của file cấu hình.
    pub fn id(self) -> &'static str {
        match self {
            Cluster::Machine => "may_tinh",
            Cluster::Quota => "han_muc",
            Cluster::Apps => "ung_dung",
            Cluster::Status => "trang_thai",
            Cluster::Project => "du_an",
            Cluster::GitHub => "github",
            Cluster::Walls => "hinh_nen",
            Cluster::Widget(id) => id,
        }
    }

    pub fn of(id: WidgetId) -> Self {
        const DRAWN: [Cluster; 6] =
            [Cluster::Machine, Cluster::Quota, Cluster::Apps, Cluster::Project, Cluster::GitHub, Cluster::Walls];
        DRAWN.into_iter().find(|c| c.id() == id).unwrap_or(Cluster::Widget(id))
    }

    /// Có gì để hiện.
    pub(super) fn shows(self, cx: &Cx) -> bool {
        match self {
            Cluster::Quota => !visible_quotas(cx).is_empty(),
            Cluster::Project => cx.app.coding.project.is_some(),
            Cluster::GitHub => cx.app.coding.github.is_some(),
            Cluster::Walls => cx.theme().thumb.is_some(),
            Cluster::Widget(id) => widget::has(cx, id),
            Cluster::Machine | Cluster::Apps | Cluster::Status => true,
        }
    }
}

/// Khoá của nút mũi tên mở khay ẩn, để tầng cửa sổ biết vị trí thả thẻ khay.
pub const ARROW: Key = key_const("tray-arrow");

/// Khoá của một icon đã ghim trên thanh, để tầng cửa sổ biết vị trí báo cho app.
pub fn tray_key(id: TrayId) -> Key {
    Key::at("tray", id)
}

/// Dải mờ cao 32 px phủ suốt chiều ngang màn hình khi thanh ở dáng Notch.
pub fn notch_bar(cx: &Cx, screen_w: f32) -> Node<Action> {
    let fill = match &cx.theme().strip {
        Some(p) => Fill::Pic(p.clone()),
        None => Fill::Color(BLACK.alpha(0.525)),
    };
    Node::new(Kind::Space).size(screen_w, NOTCH_H).fill(fill)
}

/// Dựng cây giao diện của một cụm trên thanh. Cầm vào đâu cũng kéo được cả cụm; hình nền và cụm trạng thái nằm yên ở góc.
pub fn cluster(cx: &Cx, c: Cluster) -> Node<Action> {
    let n = body(cx, c);
    match c {
        Cluster::Status => n.sort(settings::RIGHT_END, None),
        Cluster::Walls => n.on(Gesture::Right, Action::Open(Place::Menu(Menu::Cluster(c.id())))),
        _ => movable(n, c.id()).on(Gesture::Right, Action::Open(Place::Menu(Menu::Cluster(c.id())))),
    }
}

/// Cho kéo `n` như cụm `id` trên thanh.
pub fn movable(n: Node<Action>, id: WidgetId) -> Node<Action> {
    n.sort(settings::code(id), Some(|id, step| Action::Settings(settings::Do::Sort { id, step, bar: true })))
}

fn body(cx: &Cx, c: Cluster) -> Node<Action> {
    match c {
        Cluster::Machine => cluster_machine(cx),
        Cluster::Quota => cluster_quota(cx),
        Cluster::Apps => cluster_apps(cx),
        Cluster::Status => cluster_status(cx),
        Cluster::Project => island(cx, library::project_cluster(cx), PAD_X, 7.0),
        Cluster::GitHub => island(cx, library::github_cluster(cx), PAD_X, 7.0),
        Cluster::Walls => island(cx, library::walls_cluster(cx), 4.0, 4.0),
        Cluster::Widget(id) => island(cx, widget::cluster(cx, id).unwrap_or_else(|| row([])), PAD_X, 7.0),
    }
}

/// Tính vị trí từng cụm trên thanh, tự bỏ cụm không đủ chỗ và không bao giờ để cụm chồng lên pill.
///
/// `pill_w` là bề rộng đo được của [`super::pill`]. Ở dáng Notch, `pill_w` đã gồm hai vai cong 9 px.
pub fn bar(cx: &Cx, screen_w: f32, pill_w: f32) -> Vec<(Cluster, RectF)> {
    let notch = cx.notch();
    let bar_y = if notch { 0.0 } else { FLOAT_Y };
    let bar_h = if notch { NOTCH_H } else { FLOAT_H };
    let edge = if notch { 8.0 } else { 14.0 };
    // Ở dáng Notch, khoảng cách từ thân pill tới cụm là 22 px; trừ 9 px vai cong còn 13 px.
    let pill_gap = if notch { 13.0 } else { 14.0 };

    // Làm tròn lên để khớp `offsetWidth` nguyên của mockup và không để cụm chạm vào mép pill.
    let pill_span = pill_w.ceil();
    let pill_left = (screen_w - pill_span) * 0.5;
    let pill_right = pill_left + pill_span;

    let measure = |c: Cluster| -> f32 {
        let n = cluster(cx, c);
        layout(cx.ink, &n, screen_w, bar_h).rect.w
    };
    // Icon phóng to đẩy hai mép của cụm app ra hai phía, icon dưới chuột đứng yên.
    let nudge = |c: Cluster| match (c, cx.pointer) {
        (Cluster::Apps, Some(p)) => push(p, zoom_most(cx)),
        _ => 0.0,
    };
    let side = |list: &[String]| -> Vec<Cluster> {
        list.iter().map(|id| Cluster::of(intern(id))).filter(|c| c.shows(cx)).collect()
    };
    let (trai, phai) = (side(&cx.app.config.thanh.trai), side(&cx.app.config.thanh.phai));

    // Từ sát pill ra ngoài. Cụm nào không đủ chỗ thì nó và các cụm phía ngoài đều ẩn.
    let mut left = pill_left - pill_gap;
    let mut out = Vec::with_capacity(trai.len() + phai.len() + 1);
    for &c in trai.iter().rev().filter(|&&c| c != Cluster::Walls) {
        let (w, base) = (measure(c), measure_still(cx, c, screen_w, bar_h));
        let x = left - base - nudge(c);
        if x < edge - 0.01 {
            left = 0.0;
            break;
        }
        out.push((c, RectF { x, y: bar_y, w, h: bar_h }));
        left = x - CLUSTER_GAP;
    }
    // Hình nền luôn nằm ở góc, hết chỗ thì ẩn trước.
    if trai.contains(&Cluster::Walls) {
        let w = measure(Cluster::Walls);
        if edge + w <= left + 0.01 {
            out.push((Cluster::Walls, RectF { x: edge, y: bar_y, w, h: bar_h }));
        }
    }
    // Trả về theo thứ tự từ trái sang phải.
    out.reverse();

    // Status luôn còn ở góc phải.
    let sw = measure(Cluster::Status);
    let sx = (screen_w - edge - sw).max(pill_right + pill_gap);
    let status_w = sw.min((screen_w - sx).max(0.0));
    let mut right = pill_right + pill_gap;
    for c in phai {
        let w = measure(c);
        if right + w + CLUSTER_GAP > sx + 0.01 {
            break;
        }
        let x = right - nudge(c);
        out.push((c, RectF { x, y: bar_y, w, h: bar_h }));
        right = x + w + CLUSTER_GAP;
    }
    out.push((Cluster::Status, RectF { x: sx, y: bar_y, w: status_w, h: bar_h }));
    out
}

/// Pill rộng được tới đâu mà mọi cụm đang hiện vẫn đủ chỗ, kể cả lúc hàng app phóng to.
pub fn lyric_room(cx: &Cx, screen_w: f32) -> f32 {
    let at = |pointer| bar(&Cx { pointer, ..*cx }, screen_w, LYRIC_W);
    let spare = |places: &[(Cluster, RectF)], pointer: Option<f32>| {
        let find = |c| places.iter().find(|p| p.0 == c).map(|p| p.1);
        let rest = || places.iter().filter(|p| !matches!(p.0, Cluster::Status | Cluster::Walls)).map(|p| p.1);
        let (middle, half) = (screen_w * 0.5, LYRIC_W * 0.5 + 14.0);
        let first = rest().map(|r| r.x).fold(middle - half, f32::min);
        // `bar` xét chỗ theo bề rộng lúc phóng to, chưa trừ phần cụm app lùi về phía pill.
        let back = pointer.map_or(0.0, |p| push(p, zoom_most(cx)));
        let last = rest().map(|r| r.x + r.w + back).fold(middle + half, f32::max);
        let left = find(Cluster::Walls).map_or(14.0, |r| r.x + r.w + CLUSTER_GAP);
        let right = find(Cluster::Status).map_or(screen_w, |r| r.x) - CLUSTER_GAP;
        (first - left).min(right - last)
    };
    let calm = at(None);
    let mut free = spare(&calm, None);
    if let Some(&(_, apps)) = calm.iter().find(|p| p.0 == Cluster::Apps) {
        for x in [0.0, apps.w * 0.5, apps.w].map(Some) {
            let zoomed = at(x);
            free = if zoomed.len() == calm.len() { free.min(spare(&zoomed, x)) } else { 0.0 };
        }
    }
    (LYRIC_W + 2.0 * free.max(0.0)).floor().min(LYRIC_MAX_W)
}

/// Bề rộng của cụm khi chuột không ở trên hàng app.
fn measure_still(cx: &Cx, c: Cluster, screen_w: f32, bar_h: f32) -> f32 {
    let still = Cx { pointer: None, ..*cx };
    layout(cx.ink, &cluster(&still, c), screen_w, bar_h).rect.w
}

fn apps_pad(cx: &Cx) -> f32 {
    if cx.notch() { 2.5 } else { 6.5 }
}

/// Giá trị cho [`Cx::pointer`] khi pill rộng `pill_w`.
pub fn dock_pointer(cx: &Cx, screen_w: f32, pill_w: f32) -> Option<f32> {
    let dock = cx.app.dock.filter(|d| d.monitor == cx.monitor)?;
    let x = dock.x? as f32;
    if cx.app.config.dock.phong_to == Magnify::Tat {
        return None;
    }
    let still = Cx { pointer: None, ..*cx };
    let apps = bar(&still, screen_w, pill_w).into_iter().find(|p| p.0 == Cluster::Apps)?.1;
    Some(x - apps.x - apps_pad(cx))
}

/// Icon ngay dưới chuột to gấp bấy nhiêu lần.
fn zoom_most(cx: &Cx) -> f32 {
    if cx.app.config.dock.phong_to == Magnify::Vua { 1.0 + (ZOOM - 1.0) * 0.55 } else { ZOOM }
}

/// Độ phóng của icon có tâm cách chuột `away`, như Dock của macOS.
fn icon_zoom(away: f32, most: f32) -> f32 {
    let t = away.clamp(-REACH, REACH) / REACH;
    1.0 + (most - 1.0) * (0.5 + 0.5 * (std::f32::consts::PI * t).cos())
}

/// Điểm cách chuột `away` thì dạt thêm ra xa bấy nhiêu. Đây là tổng phần nở thêm từ chuột tới đó, nên các ô luôn khít nhau.
fn push(away: f32, zoom: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let t = away.clamp(-REACH, REACH);
    let most = (APP_ICON_SZ * (zoom - 1.0) - SQUEEZE) / APP_SLOT_W;
    most * (t * 0.5 + REACH / TAU * (PI * t / REACH).sin())
}

fn island(cx: &Cx, content: Node<Action>, pad_x_float: f32, pad_x_notch: f32) -> Node<Action> {
    let notch = cx.notch();
    if notch {
        content.h(Len::Px(NOTCH_H)).pad(pad_x_notch, 0.0, pad_x_notch, 0.0)
    } else {
        let theme = cx.theme();
        content
            .h(Len::Px(FLOAT_H))
            .pad(pad_x_float, 0.0, pad_x_float, 0.0)
            .fill(Fill::Fade(vec![(0.0, theme.top), (1.0, theme.deep)]))
            .radius(17.0)
    }
}

fn bar_h(cx: &Cx) -> f32 {
    if cx.notch() { NOTCH_H } else { FLOAT_H }
}

fn cluster_machine(cx: &Cx) -> Node<Action> {
    let s = cx.app.sample;
    let shown = cx.app.bar_parts("may_tinh").into_iter().filter(|p| p.1);
    let items = shown.map(|(part, _)| {
        let (tab, name, image, value) = match part {
            Part::Machine(Tab::Gpu) => (Tab::Gpu, "GPU", "k-gpu", s.gpu.unwrap_or(0)),
            Part::Machine(Tab::Ram) => (Tab::Ram, "RAM", "k-ram", s.ram.percent().min(100)),
            _ => (Tab::Cpu, "CPU", "k-cpu", s.cpu),
        };
        row([icon(image, 17.0), percent(cx, &format!("bar-{name}"), value)])
            .h(Len::Px(bar_h(cx)))
            .gap(6.0)
            .button(name, Action::Toggle(Place::Card(Card::Machine(tab))))
    });
    island(cx, row(items.collect::<Vec<_>>()).gap(12.0), PAD_X, 7.0)
}

/// Số dưới 10 vẫn chiếm chỗ của hai chữ số, để cụm không xê dịch mỗi lần CPU lên xuống quanh 10%.
fn percent(cx: &Cx, prefix: &str, value: u8) -> Node<Action> {
    let of = |v: u8| digits(prefix, &format!("{v}%"), 14.5, 600, WHITE);
    if value > 9 {
        return of(value);
    }
    of(value).w(Len::Px(layout(cx.ink, &of(88), 200.0, FLOAT_H).rect.w))
}

fn visible_quotas<'a>(cx: &Cx<'a>) -> Vec<&'a Quota> {
    let shown: Vec<Part> = cx.app.bar_parts("han_muc").into_iter().filter(|p| p.1).map(|p| p.0).collect();
    cx.app.quotas.iter().filter(|q| shown.contains(&Part::Quota(q.tool))).collect()
}

/// Mỗi AI là logo nằm trong vòng của kỳ tuần, kèm số. Kỳ 5 giờ xem trong thẻ, ở đây chỉ đổi màu vòng khi sắp hết.
fn cluster_quota(cx: &Cx) -> Node<Action> {
    const NEARLY: u8 = 90;
    let items = visible_quotas(cx).into_iter().enumerate().map(|(idx, q)| {
        let find = |ok: fn(&QuotaKind) -> bool| q.windows.iter().find(|w| ok(&w.kind)).map(|w| w.used.min(100));
        // Thiếu kỳ nào thì vòng đó trống, không lấy số của kỳ khác hay nhóm khác thế vào.
        let week = find(|k| matches!(k, QuotaKind::Week)).or_else(|| find(|k| matches!(k, QuotaKind::Other(_))));
        let week = week.unwrap_or(0);
        let five = find(|k| matches!(k, QuotaKind::FiveHours)).unwrap_or(0);
        let ring = shape(
            Shape::Ring {
                radius: 9.6,
                width: 2.0,
                value: f32::from(week) / 100.0,
                color: if week.max(five) >= NEARLY { WARN } else { cx.theme().accent_light },
                track: WHITE.alpha(0.18),
            },
            Len::Px(22.0),
            Len::Px(22.0),
        )
        .key(Key::at("quota-w", idx), Motion::Value);
        let logo = row([tool_logo(q.tool, 12.0)]).size(22.0, 22.0).center();
        let number = digits(&format!("quota-d-{idx}"), &format!("{week}%"), 14.5, 600, WHITE);
        row([stack([ring, logo]).size(22.0, 22.0), number])
            .gap(6.0)
            .opacity(if q.state == QuotaState::Stale { 0.55 } else { 1.0 })
    });
    island(cx, row(items.collect::<Vec<_>>()).gap(12.0), PAD_X, 7.0)
}

/// App hiện trên thanh, và app không đủ chỗ. App đã ghim luôn hiện, app chưa ghim ở cuối bị cắt trước.
fn split_apps<'a>(cx: &Cx<'a>) -> (Vec<&'a AppEntry>, Vec<&'a AppEntry>) {
    let pins = cx.app.config.ung_dung.ghim.as_deref().unwrap_or(&[]);
    let pinned = |a: &AppEntry| pins.contains(&a.id);
    let mut room = MAX_VISIBLE_APPS.saturating_sub(cx.app.apps.iter().filter(|a| pinned(a)).count());
    cx.app.apps.iter().partition(|a| {
        if pinned(a) {
            return true;
        }
        let fits = room > 0;
        room = room.saturating_sub(1);
        fits
    })
}

/// App đang mở nhưng không đủ chỗ trên thanh, hiện trong thẻ "Ứng dụng khác".
pub(super) fn overflow<'a>(cx: &Cx<'a>) -> Vec<&'a AppEntry> {
    split_apps(cx).1
}

fn cluster_apps(cx: &Cx) -> Node<Action> {
    let h = bar_h(cx);
    let (visible, trimmed) = split_apps(cx);
    let most = zoom_most(cx);
    // Bề rộng ô thứ `i`, và độ phóng của icon trong ô.
    let size = |i: usize| {
        let x = i as f32 * APP_SLOT_W;
        let zooming = cx.app.dock.is_some_and(|d| d.monitor == cx.monitor);
        match cx.pointer {
            Some(p) => (
                APP_SLOT_W + push(x + APP_SLOT_W - p, most) - push(x - p, most),
                Some(icon_zoom(x + APP_SLOT_W * 0.5 - p, most)),
            ),
            None => (APP_SLOT_W, zooming.then_some(1.0)),
        }
    };

    let start = dock_slot(row([icon("i-windows11", APP_ICON_SZ)]), Key::of("app-start"), vec![], h, size(0), cx.below())
        .button("Start", Action::StartButton)
        .on(Gesture::Right, Action::Open(Place::Menu(Menu::Windows)));

    let mut kids = Vec::with_capacity(visible.len() + 2);
    kids.push(start);
    for entry in &visible {
        kids.push(app_slot(cx, entry, h, size(kids.len())));
    }
    if !trimmed.is_empty() {
        let dots = row([icon("f-more-horizontal", 18.0).color(MUTED)]);
        let more = dock_slot(dots, Key::of("app-more"), vec![], h, size(kids.len()), cx.below())
            .button("Ứng dụng khác", Action::Toggle(Place::Card(Card::Windows(String::new()))));
        kids.push(more);
    }

    // Mỗi ô rộng 31 px (icon 22 px + 4,5 px mỗi bên), nên lề ngang bớt 4,5 px để trùng khít mép mockup.
    let pad = apps_pad(cx);
    island(cx, row(kids).align(Align::Start), pad, pad)
}

/// Một ô trên Dock. Icon là lớp riêng, phóng to quanh hàng [`ZOOM_Y`]. `under` nằm sát đáy ô và bị icon đẩy xuống.
fn dock_slot(
    image: Node<Action>,
    key: Key,
    under: Vec<Node<Action>>,
    h: f32,
    (w, zoom): (f32, Option<f32>),
    below: bool,
) -> Node<Action> {
    let mut image = image.size(APP_SLOT_W, h).center().key(key, Motion::Slide);
    if let Some(z) = zoom {
        image = image.zoom(z, if below { h - ZOOM_Y } else { ZOOM_Y });
    }
    if below {
        // Thanh ở dưới thì icon nở lên trên, vạch báo đang chạy đứng yên ở đáy.
        let mut layers = vec![row([image]).size(w, DOCK_H).justify(Align::Center).align(Align::End)];
        layers.extend(under.into_iter().map(|n| n.size(w, DOCK_H)));
        return stack(layers).size(w, DOCK_H);
    }
    let bottom = (h - APP_ICON_SZ) * 0.5 + APP_ICON_SZ;
    let h = h + (bottom - ZOOM_Y) * (zoom.unwrap_or(1.0) - 1.0);
    let mut layers = vec![row([image]).size(w, h).justify(Align::Center).align(Align::Start)];
    layers.extend(under.into_iter().map(|n| n.size(w, h)));
    stack(layers).size(w, h)
}

fn app_slot(cx: &Cx, entry: &AppEntry, h: f32, size: (f32, Option<f32>)) -> Node<Action> {
    let notch = cx.notch();
    let running = !entry.windows.is_empty();
    let active = entry.windows.iter().any(|w| w.active);
    let attention = entry.windows.iter().any(|w| w.attention);

    let pic_node = match &entry.icon {
        Some(p) => pic(p, APP_ICON_SZ, APP_ICON_SZ),
        None => Node::new(Kind::Space).size(APP_ICON_SZ, APP_ICON_SZ),
    };
    let mut image = vec![row([pic_node]).size(APP_SLOT_W, h).center()];
    if attention {
        let ring = row([Node::new(Kind::Space).size(8.0, 8.0).bg(WARN).radius(4.0)])
            .size(12.0, 12.0)
            .bg(cx.theme().deep)
            .radius(6.0)
            .center();
        let top_pad = if notch { 0.0 } else { 1.0 };
        image.push(
            row([ring])
                .size(APP_SLOT_W, h)
                .justify(Align::End)
                .align(Align::Start)
                .pad(0.0, top_pad, 0.0, 0.0),
        );
    }

    let mut under = vec![];
    if running {
        let (iw, col) = if active { (15.0, WHITE) } else { (5.0, WHITE.alpha(0.55)) };
        let ind = Node::new(Kind::Space)
            .size(iw, 2.5)
            .bg(col)
            .radius(1.25)
            .key(Key::at("app-ind", &entry.id), Motion::Stretch);
        let bottom_pad = if notch { 0.0 } else { 1.0 };
        under.push(row([ind]).justify(Align::Center).align(Align::End).pad(0.0, 0.0, 0.0, bottom_pad));
    }

    let slot = dock_slot(stack(image), Key::at("app", &entry.id), under, h, size, cx.below())
        .button(&entry.name, Action::AppClick(entry.id.clone()))
        .on(Gesture::Middle, Action::AppNew(entry.id.clone()))
        .on(Gesture::Right, Action::Open(Place::Menu(Menu::App(entry.id.clone()))))
        .on(Gesture::Enter, Action::AppEnter(entry.id.clone()))
        .on(Gesture::Leave, Action::AppLeave);
    // App đang mở thì hình xem trước đã có tên cửa sổ.
    if running { slot } else { slot.tip(&entry.name) }
}

fn cluster_status(cx: &Cx) -> Node<Action> {
    let h = bar_h(cx);
    let notch = cx.notch();
    let has_pins = !cx.app.tray_pinned.is_empty();
    // Ghim hết icon vẫn còn mũi tên: thẻ của nó là nơi kéo icon về để ẩn lại.
    let has_arrow = has_pins || !cx.app.tray_hidden.is_empty();

    let mut outer_kids = Vec::new();

    // Phần khay: mũi tên (28 px) và các icon ghim (28×28, gap 2).
    // Khi cả hai cùng hiện, `pins` chồng 2 px mép phải `trb` để khớp `margin-right:-7 + gap:8 + margin-left:-3`.
    match (has_arrow, has_pins) {
        (true, true) => {
            let arrow = tray_arrow(h);
            let pins = row(cx.app.tray_pinned.iter().map(tray_pin_cell).collect::<Vec<_>>())
                .gap(2.0)
                .pad(26.0, 0.0, 0.0, 0.0);
            outer_kids.push(
                stack([arrow, pins])
                    .h(Len::Px(h))
                    .justify(Align::Start)
                    .align(Align::Center),
            );
        }
        (true, false) => {
            outer_kids.push(tray_arrow(h));
        }
        (false, true) => {
            let pins = row(cx.app.tray_pinned.iter().map(tray_pin_cell).collect::<Vec<_>>()).gap(2.0);
            outer_kids.push(pins);
        }
        (false, false) => {}
    }

    // Phần trạng thái hệ thống (bấm mở cài đặt nhanh, tách khỏi mũi tên và icon khay).
    let mut info_kids = Vec::new();

    if !cx.app.privacy.mic.is_empty() {
        let tip = format!("{} đang dùng micro", cx.app.privacy.mic.join(", "));
        info_kids.push(icon("f-mic", 16.0).color(WARN).tip(tip));
    }
    if !cx.app.privacy.camera.is_empty() {
        let tip = format!("{} đang dùng camera", cx.app.privacy.camera.join(", "));
        info_kids.push(icon("k-camera", 16.0).tip(tip));
    }

    if let Some(kb) = &cx.app.keyboard {
        info_kids.push(typing_badge(kb, kb == "VI").button("Đổi bàn phím", Action::NextKeyboard).tip("Đổi bàn phím"));
    }

    info_kids.push(icon(wifi_icon(cx.app.net), 17.0).color(WHITE));
    info_kids.push(icon(speaker_icon(cx.app.volume), 17.0).color(WHITE));

    if let Some(bat) = cx.app.battery {
        info_kids.push(digits("bar-bat", &bat.percent.min(100).to_string(), 14.5, 600, WHITE));
        info_kids.push(battery_widget(bat));
    }

    // Pill đang hiện ngày thì cụm trạng thái bỏ phần ngày để không lặp. Bảng chính đang mở cũng vậy,
    // nhờ thế còn chỗ cho các cụm dạt sang.
    let panel = cx.app.open.as_ref().is_some_and(|o| o.monitor == cx.monitor && matches!(o.place, Place::Panel(_)));
    if !panel && !matches!(cx.app.pill, Pill::Date) {
        let c = &cx.app.clock;
        let date_str = format!("{} {}/{}", short_weekday(c.weekday), c.day, c.month);
        let date_color = if notch { WHITE.alpha(0.82) } else { MUTED };
        info_kids.push(text(date_str, 14.5, 500).color(date_color));
    }

    let time_str = format!("{:02}:{:02}", cx.app.clock.hour, cx.app.clock.minute);
    info_kids.push(digits("bar-time", &time_str, 14.5, 600, WHITE));

    // Khoảng cách từ phần khay sang phần trạng thái theo CSS `.trb` (`-7`) và `.pins` (`-3`).
    let info_pad_l = match (has_arrow, has_pins) {
        (_, true) => 5.0,
        (true, false) => 1.0,
        (false, false) => 0.0,
    };
    let info_pad_r = if notch { 7.0 } else { 13.0 };
    let status_btn = row(info_kids)
        .h(Len::Px(h))
        .gap(8.0)
        .pad(info_pad_l, 0.0, info_pad_r, 0.0)
        .button("Trạng thái", Action::StatusClick);
    outer_kids.push(status_btn);

    let pad_l = match (has_arrow, has_pins, notch) {
        (true, _, false) => 2.0,
        (true, _, true) => 0.0,
        (false, true, false) => 10.0,
        (false, true, true) => 4.0,
        (false, false, false) => 13.0,
        (false, false, true) => 7.0,
    };

    let mut root = row(outer_kids)
        .h(Len::Px(h))
        .gap(0.0)
        .pad(pad_l, 0.0, 0.0, 0.0)
        .wheel(Action::Scroll)
        // Icon kéo từ thẻ khay, thả đâu trên cụm này cũng được ghim. Thả trúng một icon thì đứng trước icon đó.
        .accept(0, |id, _| Action::TrayDrop { id, pinned: true, before: None });
    if !notch {
        let theme = cx.theme();
        root = root
            .fill(Fill::Fade(vec![(0.0, theme.top), (1.0, theme.deep)]))
            .radius(17.0);
    }
    root
}

fn tray_arrow(h: f32) -> Node<Action> {
    row([icon("f-chevron-down", 14.0).color(MUTED)])
        .size(28.0, h)
        .center()
        .key(ARROW, Motion::Slide)
        .button("Biểu tượng ẩn", Action::Toggle(Place::Card(Card::Tray)))
}

/// Ngôn ngữ đang gõ, như ô bộ gõ trên thanh menu của macOS. Nền trắng là đang gõ tiếng Việt.
fn typing_badge(code: &str, vietnamese: bool) -> Node<Action> {
    let (back, ink) = if vietnamese { (WHITE.alpha(0.94), BLACK) } else { (WHITE.alpha(0.20), WHITE) };
    row([text(code, 11.5, 700).color(ink)]).size(24.0, 17.0).center().radius(5.0).bg(back)
}

fn tray_pin_cell(t: &TrayIcon) -> Node<Action> {
    let zero_rect = Rect { x: 0, y: 0, w: 0, h: 0 };
    let (image, tip) = match t.vietnamese() {
        Some(true) => (typing_badge("VI", true), "Đang gõ tiếng Việt, bấm để chuyển sang tiếng Anh"),
        Some(false) => (typing_badge("EN", false), "Đang gõ tiếng Anh, bấm để chuyển sang tiếng Việt"),
        None => (super::tray_image(t, TRAY_ICON_MAX), t.tip.as_str()),
    };
    row([image])
        .size(28.0, 28.0)
        .radius(8.0)
        .hover(WHITE.alpha(0.14))
        .center()
        .key(tray_key(t.id), Motion::Slide)
        .button(tip, Action::TrayClick(t.id, TrayClick::Left, zero_rect))
        .on(Gesture::Right, Action::TrayClick(t.id, TrayClick::Right, zero_rect))
        .on(Gesture::Middle, Action::TrayClick(t.id, TrayClick::Middle, zero_rect))
        .on(Gesture::Double, Action::TrayClick(t.id, TrayClick::Double, zero_rect))
        .on(Gesture::Enter, Action::TrayClick(t.id, TrayClick::HoverIn, zero_rect))
        .on(Gesture::Leave, Action::TrayClick(t.id, TrayClick::HoverOut, zero_rect))
        .carry(t.id)
        .accept(t.id, |carried, slot| Action::TrayDrop { id: carried, pinned: true, before: Some(slot) })
        .tip(tip)
}

fn battery_widget(bat: Battery) -> Node<Action> {
    let pct = f32::from(bat.percent.min(100)) / 100.0;
    let fill_w = (20.6 * pct).max(0.0);
    let fill_col = if bat.charging {
        OK
    } else if bat.percent < 20 {
        WARN
    } else {
        WHITE
    };
    let bar = Node::new(Kind::Space)
        .size(fill_w, 8.0)
        .bg(fill_col)
        .radius(2.0)
        .key(Key::of("bat-fill"), Motion::Value);
    let fill_layer = row([bar]).pad(2.7, 3.0, 0.0, 0.0);

    // Chiều cao chẵn 14 px để canh vào lưới pixel nguyên trên thanh 34/32 px, tránh mờ viền 1 px.
    // Rộng 31 px (thân 26 + đầu cực + 5 px chừa khoảng cách) để cộng gap 8 = 13 px khớp mockup.
    stack([pic(battery_shell_pic(), 29.0, 14.0), fill_layer]).size(31.0, 14.0)
}

fn battery_shell_pic() -> &'static Pic {
    static CACHE: OnceLock<Pic> = OnceLock::new();
    CACHE.get_or_init(build_battery_shell)
}

fn build_battery_shell() -> Pic {
    // Khớp `.bat` (26×13, bo 4,5 px, viền trắng 50%) đặt tại y = 1..14 trong khung 29×14 để viền khớp hàng pixel.
    const SCALE: u32 = 4;
    const W: u32 = 29 * SCALE;
    const H: u32 = 14 * SCALE;
    let mut px = vec![0u8; (W * H * 4) as usize];

    let sd_rrect = |x: f32, y: f32, x0: f32, y0: f32, rw: f32, rh: f32, r: f32| -> f32 {
        let cx = x0 + rw * 0.5;
        let cy = y0 + rh * 0.5;
        let qx = (x - cx).abs() - (rw * 0.5 - r);
        let qy = (y - cy).abs() - (rh * 0.5 - r);
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
    };

    for y in 0..H {
        let ly = (y as f32 + 0.5) / SCALE as f32;
        for x in 0..W {
            let lx = (x as f32 + 0.5) / SCALE as f32;
            let outer = sd_rrect(lx, ly, 0.0, 1.0, 26.0, 13.0, 4.5);
            let inner = sd_rrect(lx, ly, 1.0, 2.0, 24.0, 11.0, 3.5);
            let border_cov = ((0.5 - outer).clamp(0.0, 1.0) - (0.5 - inner).clamp(0.0, 1.0)).clamp(0.0, 1.0);

            // Đầu cực bên phải: x = 27.0..28.7, y = 5.0..9.0, bo góc phải 1.7.
            let nub_d = sd_rrect(lx, ly, 25.5, 5.0, 3.2, 4.0, 1.7);
            let nub_cov = if lx >= 27.0 { (0.5 - nub_d).clamp(0.0, 1.0) } else { 0.0 };

            let a = (border_cov.max(nub_cov) * 0.5).clamp(0.0, 1.0);
            let v = (a * 255.0).round() as u8;
            let i = ((y * W + x) * 4) as usize;
            // Trắng nhân sẵn alpha: B=G=R=A.
            px[i] = v;
            px[i + 1] = v;
            px[i + 2] = v;
            px[i + 3] = v;
        }
    }
    Pic(Arc::new(Bitmap { w: W, h: H, px }))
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
