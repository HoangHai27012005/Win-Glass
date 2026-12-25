//! Cây mô tả giao diện. Dữ liệu thuần, không gọi Windows. Mọi số đo là pixel ở tỉ lệ 100%.
//!
//! Hai lần dựng liên tiếp được so với nhau. Nút có [`Node::key`] nằm trên một lớp hình riêng: đổi chỗ hay đổi cỡ
//! thì lớp đó trượt tới bằng lò xo, đổi nội dung thì chỉ lớp đó được vẽ lại. Nút không có khoá vẽ chung vào lớp
//! của nút cha gần nhất có khoá.

// So hai hàm bị coi là khác nhau thì chỉ thừa một lần dựng lại vùng bấm, không sai hình.
#![allow(unpredictable_function_pointer_comparisons)]

use pilune_core::color::{Color, WHITE};
use pilune_core::data::{Pic, WindowId};
use pilune_core::msg::{Nav, Sorted, TrayNav};

/// Tên icon, trùng tên class trong `docs/mockup/assets/icons.css`:
/// `f-…` là icon đặc một màu và `m-…` là logo một màu, tô theo [`Node::color`]. `k-…` là icon màu, `i-…` là logo.
/// Icon của app khác không nằm ở đây: luôn lấy từ chính app rồi hiện bằng [`Kind::Pic`], không vẽ lại.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Icon(pub &'static str);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Len {
    /// Vừa nội dung.
    #[default]
    Fit,
    Px(f32),
    /// Chia phần còn trống theo tỉ lệ.
    Fill(f32),
}

/// Chỗ đứng của con: theo chiều chính khi dùng cho `justify`, theo chiều kia khi dùng cho `align`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
    /// Chỉ cho `justify`: đẩy con đầu và con cuối ra hai mép.
    Between,
    /// Chỉ cho `align`: giãn hết chiều kia.
    Stretch,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    Color(Color),
    /// Chuyển màu từ trên xuống. Mốc tính bằng pixel từ mép trên, nên khung cao lên thì màu không bị kéo giãn.
    Down(Vec<(f32, Color)>),
    /// Chuyển màu từ trên xuống, mốc là tỉ lệ chiều cao từ 0 tới 1.
    Fade(Vec<(f32, Color)>),
    /// Ảnh phủ kín, giữ tỉ lệ. Thừa hai bên thì cắt đều, thừa chiều cao thì cắt phía dưới.
    Pic(Pic),
    /// Nền kính mờ phía sau khung (`HostBackdropBrush` + Gaussian Blur), phủ lớp màu bán trong suốt bên trên.
    Glass(Box<Fill>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gesture {
    Click,
    Middle,
    Right,
    Double,
    Enter,
    Leave,
}

/// Lớp đổi chỗ, đổi cỡ hay đổi nội dung thì chuyển động thế nào. Lò xo lấy ở mục 4.5 của bản thiết kế.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Motion {
    /// Đổi chỗ bằng lò xo Trượt. Đổi nội dung thì thay ngay tại chỗ.
    #[default]
    Slide,
    /// Nền chọn: mép đi trước dùng lò xo Trượt, mép đi sau dùng lò xo Đuổi, nên nền giãn rồi co. Màu đổi dần.
    Stretch,
    /// Chữ số: đổi nội dung thì số cũ trượt lên, số mới trượt vào.
    Roll,
    /// Vòng và thanh số liệu: giá trị đổi bằng lò xo Đuổi.
    Value,
    /// Trang con: trang mới (khoá mới) vào từ bên phải. Trang đang xem đổi nội dung thì đứng yên.
    PageForward,
    /// Trang con: trang mới vào từ bên trái.
    PageBack,
    /// Đổi ngay, không chuyển động. Dùng cho thanh đang kéo và sóng nhạc.
    Jump,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key(pub u64);

impl Key {
    pub fn of(name: &str) -> Self {
        // FNV-1a, để khoá không đổi giữa các lần dựng.
        Self(name.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)))
    }
    /// Nút mang khoá này chỉ hiện khi Windows không cho ảnh của cửa sổ đó. Đặt nó ngay dưới [`Kind::Window`].
    pub fn no_shot(window: WindowId) -> Self {
        Self::at("no-shot", window)
    }
    pub fn at(name: &str, i: impl std::fmt::Display) -> Self {
        Self::of(&format!("{name}/{i}"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub weight: u32,
    /// Giãn chữ, pixel.
    pub spacing: f32,
    /// Chiều cao dòng, nhân với cỡ chữ. Mockup dùng 1,25.
    pub line: f32,
    /// Số dòng tối đa. Dài hơn thì cắt bằng dấu ba chấm.
    pub lines: u32,
}

impl TextStyle {
    pub const fn new(size: f32, weight: u32) -> Self {
        Self { size, weight, spacing: 0.0, line: 1.25, lines: 1 }
    }
}

/// Hình vẽ tay, toạ độ tính trong khung của nút. `Accent` không có ở đây: người gọi truyền màu thật.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Terminal(std::sync::Arc<crate::grid::Row>),
    /// Vòng số liệu: tâm giữa nút, bắt đầu từ đỉnh, theo chiều kim đồng hồ. `value` từ 0 tới 1.
    Ring { radius: f32, width: f32, value: f32, color: Color, track: Color },
    /// Thanh số liệu nằm ngang phủ kín nút, hai đầu tròn.
    Bar { value: f32, color: Color, track: Color },
    /// Đường biểu đồ. Giá trị từ 0 tới 1, từ trái sang phải. `area` là màu tô phía dưới.
    Line { points: Vec<f32>, width: f32, color: Color, area: Option<Color> },
    /// Viền chạy quanh nút, vẽ `value` phần chu vi, bắt đầu từ giữa cạnh trên. Hai đầu tròn như pill, trừ khi nút có
    /// [`Node::radius`].
    Edge { width: f32, value: f32, color: Color },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind<A> {
    Row(Vec<Node<A>>),
    Col(Vec<Node<A>>),
    /// Các con chồng lên nhau, con sau nằm trên.
    Stack(Vec<Node<A>>),
    Text(String, TextStyle),
    Icon(Icon, f32),
    Pic(Pic),
    Shape(Shape),
    /// Ô gõ một dòng. `make` tạo hành động khi nhấn Enter.
    /// `secret` là ô khoá bí mật: chữ hiện thành dấu chấm.
    Input { hint: String, style: TextStyle, make: fn(String) -> A, live: Option<Live<A>>, secret: bool },
    /// Ảnh trực tiếp của một cửa sổ, phủ kín nút và cắt phần thừa. Windows vẽ ảnh đè lên mọi thứ trong cùng cửa sổ,
    /// nên không đặt gì lên trên nút này. Độ mờ lấy theo [`Node::opacity`], góc bo theo [`Node::radius`].
    Window(WindowId),
    Space,
}

/// Ô gõ báo từng thay đổi, và nhận nội dung từ bên ngoài.
#[derive(Clone, Debug, PartialEq)]
pub struct Live<A> {
    /// Nội dung bên ngoài đang biết. Ô chỉ lấy nó khi `turn` đổi, còn lại chữ trong ô là do người dùng gõ: tay gõ nhanh hơn
    /// vòng cập nhật nên hai bên lệch nhau là chuyện thường.
    pub value: String,
    pub turn: u32,
    pub typed: fn(String) -> A,
    /// Mũi tên lên xuống, Enter. Mũi tên trái phải chỉ gửi khi ô trống. Trả `None` thì ô tự xử lý như thường.
    pub nav: fn(Nav) -> Option<A>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node<A> {
    pub kind: Kind<A>,
    pub w: Len,
    pub h: Len,
    pub max_w: Option<f32>,
    pub max_h: Option<f32>,
    /// Trái, trên, phải, dưới.
    pub pad: [f32; 4],
    pub gap: f32,
    pub justify: Align,
    pub align: Align,
    pub fill: Option<Fill>,
    /// Nền khi rê chuột, phủ lên `fill`.
    pub hover: Option<Color>,
    pub radius: f32,
    /// Màu chữ và màu icon một màu. Con không đặt thì lấy của cha.
    pub color: Option<Color>,
    pub opacity: f32,
    pub key: Option<Key>,
    pub motion: Motion,
    /// Cuộn dọc khi nội dung cao hơn khung. Nút phải có `key` để nhớ vị trí cuộn.
    pub scroll: bool,
    /// Chỉ cho nút `scroll`: cuộn tới một con.
    pub reveal: Option<Reveal>,
    /// Lún xuống còn tỉ lệ này khi nhấn.
    pub press: f32,
    pub on: Vec<(Gesture, A)>,
    /// Lăn chuột, nhận số nấc.
    pub wheel: Option<fn(i32) -> A>,
    pub drag: Option<Drag<A>>,
    /// Kéo nút đi chỗ khác, thả ở đâu thì nút có cùng nhóm nhận: xem [`Drop`].
    pub carry: Option<u64>,
    pub accept: Option<Drop<A>>,
    /// Món trong một hàng kéo đổi chỗ được, xem [`Sort`].
    pub sort: Option<Sort<A>>,
    /// Kéo nút này ra ngoài để thả file vào ứng dụng khác (`DoDragDrop`, `CF_HDROP`).
    pub drag_file: Option<String>,
    /// Phóng to cả lớp của nút này, như icon trên Dock. Cần có khoá.
    pub zoom: Option<Zoom>,
    /// Đặt ở nút gốc của khung: báo chỗ của chuột theo chiều ngang mỗi khi nó đi trên một nút bấm trong khung,
    /// và báo `None` một lần khi nó rời đi.
    pub follow: Option<Follow<A>>,
    /// Đặt ở nút gốc của khung không có ô gõ: nhận phím mũi tên, Enter, `Shift+F10` hoặc phím Menu.
    pub on_nav: Option<fn(TrayNav) -> Option<A>>,
    /// Tên đọc cho công cụ hỗ trợ. Rê chuột 0,4 giây thì hiện tên này khi `tip` bật.
    pub label: Option<String>,
    pub tip: bool,
}

/// Hành động ứng với chỗ của chuột, xem [`Node::follow`].
pub type Follow<A> = fn(Option<f32>) -> A;

/// Lớp phóng to `by` lần quanh điểm giữa hàng `y` của nút, chỗ của nó trong bố cục không đổi. Có giá trị này thì lớp
/// được vẽ sẵn ở cỡ lớn, nên đổi `by` không phải vẽ lại và phóng to vẫn nét.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zoom {
    pub by: f32,
    pub y: f32,
}

/// Cuộn tới con có khoá `key` mỗi khi `turn` đổi. `turn` đứng yên thì người dùng cuộn đi đâu cũng được.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reveal {
    pub key: Key,
    pub turn: u32,
    /// Đưa con lên sát mép trên. Không thì chỉ cuộn vừa đủ để thấy trọn con đó, đang thấy trọn thì đứng yên.
    pub top: bool,
}

/// Kéo ngang trong nút, hoặc bấm vào một chỗ trong nút.
#[derive(Clone, Debug, PartialEq)]
pub struct Drag<A> {
    /// Nhận `slot` và vị trí từ 0 tới 1.
    pub make: fn(u64, f32) -> A,
    pub slot: u64,
    /// Khoảng cách từ mỗi đầu nút tới vị trí 0 và 1, bằng bán kính núm kéo.
    pub inset: f32,
}

impl<A> Drag<A> {
    /// Hành động khi chuột ở `x`, tính từ mép trái của nút rộng `w`.
    pub fn at(&self, x: f32, w: f32) -> A {
        (self.make)(self.slot, ((x - self.inset) / (w - 2.0 * self.inset).max(1.0)).clamp(0.0, 1.0))
    }
}

/// Nút nhận thứ đang được kéo. `make` nhận giá trị `carry` của nút bị kéo.
#[derive(Clone, Debug, PartialEq)]
pub struct Drop<A> {
    pub make: fn(u64, u64) -> A,
    /// Tham số thứ hai của `make`, để biết thả vào đâu.
    pub slot: u64,
}

/// Món trong một hàng ngang mà người dùng kéo để đổi chỗ. Trong lúc kéo, `make` được báo mỗi khi món tới gần một món khác,
/// nên bên ngoài xếp lại hàng ngay và các món kia dạt ra. Nút gốc của khung thì cả khung đi theo chuột, nút khác thì là
/// bóng của nó.
#[derive(Clone, Debug, PartialEq)]
pub struct Sort<A> {
    pub id: u64,
    /// Món đang kéo chỉ nhường chỗ với các món cùng nhóm (nhóm cụm và nhóm app tách riêng).
    pub group: u64,
    /// `None` là món đứng yên, chỉ làm mốc cho món khác.
    pub make: Option<fn(u64, Sorted) -> A>,
}

impl<A> Node<A> {
    pub fn new(kind: Kind<A>) -> Self {
        Self {
            kind,
            w: Len::Fit,
            h: Len::Fit,
            max_w: None,
            max_h: None,
            pad: [0.0; 4],
            gap: 0.0,
            justify: Align::Start,
            align: Align::Start,
            fill: None,
            hover: None,
            radius: 0.0,
            color: None,
            opacity: 1.0,
            key: None,
            motion: Motion::Slide,
            scroll: false,
            reveal: None,
            press: 1.0,
            on: vec![],
            wheel: None,
            drag: None,
            carry: None,
            accept: None,
            sort: None,
            drag_file: None,
            zoom: None,
            follow: None,
            on_nav: None,
            label: None,
            tip: false,
        }
    }
    pub fn size(self, w: f32, h: f32) -> Self {
        self.w(Len::Px(w)).h(Len::Px(h))
    }
    pub fn w(mut self, v: Len) -> Self {
        self.w = v;
        self
    }
    pub fn h(mut self, v: Len) -> Self {
        self.h = v;
        self
    }
    /// Chiếm hết phần còn trống theo chiều ngang.
    pub fn grow(self) -> Self {
        self.w(Len::Fill(1.0))
    }
    pub fn max_w(mut self, v: f32) -> Self {
        self.max_w = Some(v);
        self
    }
    pub fn max_h(mut self, v: f32) -> Self {
        self.max_h = Some(v);
        self
    }
    /// Trái, trên, phải, dưới.
    pub fn pad(mut self, l: f32, t: f32, r: f32, b: f32) -> Self {
        self.pad = [l, t, r, b];
        self
    }
    pub fn gap(mut self, v: f32) -> Self {
        self.gap = v;
        self
    }
    pub fn justify(mut self, v: Align) -> Self {
        self.justify = v;
        self
    }
    pub fn align(mut self, v: Align) -> Self {
        self.align = v;
        self
    }
    /// Con nằm giữa cả hai chiều.
    pub fn center(self) -> Self {
        self.justify(Align::Center).align(Align::Center)
    }
    pub fn fill(mut self, v: Fill) -> Self {
        self.fill = Some(v);
        self
    }
    pub fn bg(self, c: Color) -> Self {
        self.fill(Fill::Color(c))
    }
    pub fn hover(mut self, c: Color) -> Self {
        self.hover = Some(c);
        self
    }
    pub fn radius(mut self, v: f32) -> Self {
        self.radius = v;
        self
    }
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
    pub fn opacity(mut self, v: f32) -> Self {
        self.opacity = v;
        self
    }
    pub fn key(mut self, k: Key, m: Motion) -> Self {
        self.key = Some(k);
        self.motion = m;
        self
    }
    pub fn scroll(mut self) -> Self {
        self.scroll = true;
        self
    }
    /// Nút bấm: nhận cú bấm trái, có tên, lún nhẹ khi nhấn.
    pub fn button(mut self, label: impl Into<String>, a: A) -> Self {
        self.label = Some(label.into());
        self.press = 0.96;
        self.on(Gesture::Click, a)
    }
    pub fn on(mut self, g: Gesture, a: A) -> Self {
        self.on.push((g, a));
        self
    }
    pub fn wheel(mut self, f: fn(i32) -> A) -> Self {
        self.wheel = Some(f);
        self
    }
    pub fn reveal(mut self, key: Key, turn: u32, top: bool) -> Self {
        self.reveal = Some(Reveal { key, turn, top });
        self
    }
    pub fn drag(mut self, slot: u64, inset: f32, make: fn(u64, f32) -> A) -> Self {
        self.drag = Some(Drag { make, slot, inset });
        self
    }
    pub fn sort(self, id: u64, make: Option<fn(u64, Sorted) -> A>) -> Self {
        self.sort_in(0, id, make)
    }
    pub fn sort_in(mut self, group: u64, id: u64, make: Option<fn(u64, Sorted) -> A>) -> Self {
        self.sort = Some(Sort { id, group, make });
        self
    }
    pub fn carry(mut self, id: u64) -> Self {
        self.carry = Some(id);
        self
    }
    pub fn accept(mut self, slot: u64, make: fn(u64, u64) -> A) -> Self {
        self.accept = Some(Drop { make, slot });
        self
    }
    /// Kéo nút này ra ngoài cửa sổ để thả file vào ứng dụng khác (`DoDragDrop`, `CF_HDROP`).
    pub fn drag_file(mut self, path: impl Into<String>) -> Self {
        self.drag_file = Some(path.into());
        if self.carry.is_none() {
            self.carry = Some(u64::MAX);
        }
        self
    }
    pub fn zoom(mut self, by: f32, y: f32) -> Self {
        self.zoom = Some(Zoom { by, y });
        self
    }
    pub fn follow(mut self, f: Follow<A>) -> Self {
        self.follow = Some(f);
        self
    }
    pub fn on_nav(mut self, f: fn(TrayNav) -> Option<A>) -> Self {
        self.on_nav = Some(f);
        self
    }
    pub fn tip(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self.tip = true;
        self
    }
}

pub fn row<A>(c: impl Into<Vec<Node<A>>>) -> Node<A> {
    Node::new(Kind::Row(c.into())).align(Align::Center)
}
pub fn col<A>(c: impl Into<Vec<Node<A>>>) -> Node<A> {
    Node::new(Kind::Col(c.into())).align(Align::Stretch)
}
pub fn stack<A>(c: impl Into<Vec<Node<A>>>) -> Node<A> {
    Node::new(Kind::Stack(c.into()))
}
pub fn text<A>(s: impl Into<String>, size: f32, weight: u32) -> Node<A> {
    Node::new(Kind::Text(s.into(), TextStyle::new(size, weight)))
}
/// `size` là cạnh của ô chứa icon.
pub fn icon<A>(name: &'static str, size: f32) -> Node<A> {
    Node::new(Kind::Icon(Icon(name), size)).size(size, size)
}
pub fn pic<A>(p: &Pic, w: f32, h: f32) -> Node<A> {
    Node::new(Kind::Pic(p.clone())).size(w, h)
}
pub fn shape<A>(s: Shape, w: Len, h: Len) -> Node<A> {
    Node::new(Kind::Shape(s)).w(w).h(h)
}
pub fn space<A>() -> Node<A> {
    Node::new(Kind::Space).grow()
}

/// Màu mặc định của chữ khi không nút nào đặt màu.
pub const INK: Color = WHITE;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_stable_and_distinct() {
        assert_eq!(Key::of("pill"), Key::of("pill"));
        assert_ne!(Key::at("tray", 1), Key::at("tray", 2));
    }
}
