//! Lật trang trong một khung. Chỉ dựng trang kề khi kéo qua phía đó.
//! Trong suốt cử chỉ chỉ đổi Offset, Size và vùng cắt của Composition.

use super::*;

struct Press {
    x: f32,
    y: f32,
    at: Instant,
    last: (f32, Instant),
    speed: f32,
}

struct Neighbour<A> {
    index: usize,
    frame: Frame<A>,
    laid: Laid,
    view: LayerSet,
}

struct Glide {
    start: Instant,
    from: f32,
    to: f32,
    dest: usize,
}

pub(super) struct Pages<A> {
    index: usize,
    count: usize,
    make: fn(usize) -> A,
    press: Option<Press>,
    moving: bool,
    dx: f32,
    requested: Vec<usize>,
    neighbours: Vec<Neighbour<A>>,
    glide: Option<Glide>,
    wheel: i32,
    wheel_at: Instant,
}

fn step(index: usize, count: usize, next: bool) -> usize {
    if next { (index + 1).min(count - 1) } else { index.saturating_sub(1) }
}

fn finish(dx: f32, width: f32, speed: f32) -> bool {
    dx.abs() > 8.0 && (dx.abs() > width * 0.32 || speed * dx.signum() > 0.55)
}

fn drag_offset(dx: f32, width: f32, edge: bool) -> f32 {
    if edge { dx * 0.25 / (1.0 + dx.abs() / (width * 0.45)) } else { dx.clamp(-width, width) }
}

impl<A: PartialEq> Pages<A> {
    pub(super) fn busy(&self) -> bool {
        self.moving || self.glide.is_some()
    }

    pub(super) fn bytes(&self) -> usize {
        self.neighbours.iter().map(|n| n.view.pixel_bytes()).sum()
    }

    pub(super) fn button(&self, clicked: &A) -> Option<usize> {
        (0..self.count).find(|&i| (self.make)(i) == *clicked)
    }

    pub(super) fn key(&self, vk: u16, shift: bool) -> Vec<Input<A>> {
        if self.busy() { return vec![]; }
        let dest = if vk == VK_TAB.0 {
            (self.index + if shift { self.count - 1 } else { 1 }) % self.count
        } else {
            step(self.index, self.count, vk == VK_RIGHT.0)
        };
        vec![Input::PreparePage(dest)]
    }

    pub(super) fn press(&mut self, x: f32, y: f32) {
        let at = Instant::now();
        self.press = Some(Press { x, y, at, last: (x, at), speed: 0.0 });
    }
}

impl<A: Clone + PartialEq + 'static> Win<A> {
    /// Trong khi trượt, giữ nguyên cây và ảnh ngay cả khi đồng hồ hay nguồn dữ liệu vừa cập nhật.
    pub fn paging(&self, index: usize, count: usize, make: fn(usize) -> A) -> bool {
        let mut st = self.inner.state.borrow_mut();
        if let Some(p) = &st.pages && (p.index, p.count) == (index, count) {
            return p.busy();
        }
        self.inner.reset_pages(&mut st);
        if count >= 2 && index < count {
            st.pages = Some(Pages {
                index, count, make, press: None, moving: false, dx: 0.0,
                requested: vec![], neighbours: vec![], glide: None, wheel: 0, wheel_at: Instant::now(),
            });
        }
        false
    }

    /// Nút trang, phím và con lăn dùng chung đường trượt với thao tác kéo.
    pub fn prepare_page(&self, index: usize, build: impl FnOnce() -> Frame<A>) -> windows::core::Result<()> {
        let mut st = self.inner.state.borrow_mut();
        let Some(p) = &st.pages else { return Ok(()) };
        if index >= p.count || index == p.index || st.frames.len() != 1 || st.active_press.is_some() || st.grip_drag.is_some()
            || p.neighbours.iter().any(|n| n.index == index)
            || (p.busy() && !p.requested.contains(&index))
        {
            return Ok(());
        }
        let animate = !p.busy();
        let scale = st.scale;
        let mut frame = build();
        let r = frame.rect;
        let ui = &self.inner.ui;
        layer::lift(&mut frame.content, frame.id);
        let laid = layout(ui.ink(), &frame.content, r.w, r.h);
        let view = LayerSet::new(ui.compositor(), ui.painter(), ui.ink(), frame.id, &frame.content, &laid, scale, &st.scrolls)?;
        let m = frame.shadow.margin();
        self.inner.expand_hwnd_to_include(&mut st, RectF {
            x: r.x - m[0], y: r.y - m[1], w: r.w + m[0] + m[2], h: r.h + m[1] + m[3],
        });
        let f = &st.frames[0];
        f.shell.SetSize(Vector2 { x: (r.w * scale).ceil(), y: (r.h.max(f.frame.rect.h) * scale).ceil() })?;
        f.shell.Children()?.InsertAtTop(&view.root)?;
        let p = st.pages.as_mut().unwrap();
        p.neighbours.push(Neighbour { index, frame, laid, view });
        if animate {
            self.inner.start_page(&mut st);
            self.inner.glide(&mut st, index);
        }
        place(&mut st);
        Ok(())
    }
}

/// Nội suy cả toạ độ Y để mép dưới luôn nằm yên khi thanh ở dưới.
fn place<A>(st: &mut WinState<A>) {
    let (Some(p), Some(f)) = (&st.pages, st.frames.first_mut()) else { return };
    let r = f.frame.rect;
    let scale = st.scale;
    let dx = p.dx;
    let mut y = r.y;
    let mut height = r.h;
    let _ = f.view.root.SetOffset(Vector3 { x: dx * scale, y: 0., z: 0. });
    for n in &p.neighbours {
        let sign = if n.index > p.index { 1.0 } else { -1.0 };
        let _ = n.view.root.SetOffset(Vector3 { x: (dx + sign * r.w) * scale, y: 0., z: 0. });
        if dx * sign < 0.0 {
            let t = dx.abs() / r.w;
            y += (n.frame.rect.y - r.y) * t;
            height += (n.frame.rect.h - r.h) * t;
        }
    }
    let at = Vector3 { x: (r.x * scale).round(), y: (y * scale).round(), z: 0. };
    let size = Vector2 { x: (r.w * scale).round(), y: (height * scale).round() };
    let (off, clip, _) = clip_geom_target(size.x, size.y, f.frame.radius, scale);
    let _ = f.shell_outer.SetOffset(at);
    let _ = f.shell_outer.SetSize(size);
    let _ = f.shadow_visual.SetOffset(at);
    let _ = f.shadow_visual.SetSize(size);
    let _ = f.clip_geom.SetOffset(off);
    let _ = f.clip_geom.SetSize(clip);
    f.pos_track.snap(Vector2 { x: at.x, y: at.y });
    f.size_track.snap(size);
    f.clip_off_track.snap(off);
    f.clip_size_track.snap(clip);
}

impl<A: Clone + PartialEq + 'static> WinInner<A> {
    fn start_page(&self, st: &mut WinState<A>) {
        // Vị trí của lớp đang do biểu thức căn giữa điều khiển. Gắn lại khi thả.
        let _ = st.frames[0].view.root.StopAnimation(h!("Offset"));
        self.release_active_press(st);
        self.cancel_tip(st);
        if let Some(ho) = &mut st.hover_overlay { ho.hide(self.ui.compositor(), true); }
        if let Some(ring) = &st.focus_ring { ring.hide(); }
    }

    pub(super) fn page_move(&self, st: &mut WinState<A>, x: f32, y: f32) -> Option<Vec<Input<A>>> {
        let p = st.pages.as_mut()?;
        if p.glide.is_some() { return Some(vec![]); }
        let press = p.press.as_mut()?;
        let dx = x - press.x;
        let dy = y - press.y;
        let now = Instant::now();
        let width = st.frames.first()?.frame.rect.w;
        let start = !p.moving;
        if start {
            if dx.abs().max(dy.abs()) <= 8.0 { return Some(vec![]); }
            // Kéo dọc hoặc giữ lâu trên ô trước khi kéo vẫn là sắp xếp.
            let tile = st.active_press.as_ref().is_some_and(|a| a.sort.is_some());
            if dx.abs() <= dy.abs() || (tile && now.duration_since(press.at).as_millis() >= 300) {
                p.press = None;
                return None;
            }
            p.moving = true;
        }
        let ms = now.duration_since(press.last.1).as_secs_f32() * 1000.0;
        if ms >= 1.0 && x != press.last.0 {
            press.speed = (x - press.last.0) / ms;
            press.last = (x, now);
        }
        let dest = step(p.index, p.count, dx < 0.);
        p.dx = drag_offset(dx, width, dest == p.index);
        let mut out = vec![];
        if dest != p.index && !p.requested.contains(&dest) {
            p.requested.push(dest);
            out.push(Input::PreparePage(dest));
        }
        if start {
            self.start_page(st);
        }
        place(st);
        Some(out)
    }

    pub(super) fn page_release(&self, st: &mut WinState<A>, cancel: bool) {
        let Some(p) = &mut st.pages else { return };
        let Some(press) = p.press.take() else { return };
        if !p.moving { return; }
        let speed = if press.last.1.elapsed().as_millis() < 90 { press.speed } else { 0. };
        let dest = if !cancel && finish(p.dx, st.frames[0].frame.rect.w, speed) {
            step(p.index, p.count, p.dx < 0.)
        } else { p.index };
        self.glide(st, dest);
    }

    // Esc có thể tới sau khi thả chuột, khi đó không còn Press để page_release xử lý.
    pub(super) fn cancel_page(&self, st: &mut WinState<A>) {
        if let Some(p) = &mut st.pages && p.busy() {
            p.press = None;
            let index = p.index;
            self.glide(st, index);
        }
    }

    fn glide(&self, st: &mut WinState<A>, dest: usize) {
        let p = st.pages.as_mut().unwrap();
        let w = st.frames[0].frame.rect.w;
        let to = if dest == p.index { 0. } else if dest > p.index { -w } else { w };
        p.glide = Some(Glide { start: Instant::now(), from: p.dx, to, dest });
        // SAFETY: Hẹn riêng cửa sổ đang trượt, huỷ ở cuối hoặc khi ẩn.
        unsafe { let _ = SetTimer(Some(self.hwnd), TIMER_PAGE, 15, None); }
    }

    pub(super) fn tick_page(&self, now: Instant) -> Vec<Input<A>> {
        let mut st = self.state.borrow_mut();
        let Some(p) = &mut st.pages else { return vec![] };
        let Some(g) = &p.glide else { return vec![] };
        let t = if self.ui.is_reduced_motion() { 1.0 } else {
            (now.duration_since(g.start).as_secs_f32() / 0.20).min(1.0)
        };
        let (dest, make) = (g.dest, p.make);
        p.dx = g.to + (g.from - g.to) * (1.0 - t).powi(3);
        place(&mut st);
        if t < 1.0 { return vec![]; }
        let WinState { pages, frames, scrolls, .. } = &mut *st;
        let p = pages.as_mut().unwrap();
        let f = &mut frames[0];
        if let Some(i) = p.neighbours.iter().position(|n| n.index == dest) {
            let n = p.neighbours.swap_remove(i);
            std::mem::replace(&mut f.view, n.view).close(&f.shell);
            f.frame = n.frame;
            f.laid = n.laid;
            let r = f.frame.rect;
            f.hit = hit::build_with_root(f.id, &f.frame.content, &f.laid, (r.x, r.y), scrolls);
            p.index = dest;
        }
        let index = p.index;
        self.reset_pages(&mut st);
        st.kbd_focus = None;
        st.hovered_target = None;
        self.sync_hwnd_bounds(&mut st, true);
        let mut out = vec![Input::Do(make(index))];
        if (!st.tracking_mouse || !hit::rect_contains(st.frames[0].frame.rect, st.pointer.0, st.pointer.1))
            && let Some(a) = &st.frames[0].frame.leave {
            out.push(Input::Do(a.clone()));
            st.hovered_frame = None;
        }
        out
    }

    pub(super) fn reset_pages(&self, st: &mut WinState<A>) {
        let Some(p) = st.pages.as_mut() else { return };
        if p.busy() {
            // SAFETY: Hẹn giờ thuộc chính HWND này.
            unsafe { let _ = KillTimer(Some(self.hwnd), TIMER_PAGE); }
            p.dx = 0.;
            place(st);
            if let Some(f) = st.frames.first() {
                for n in st.pages.as_mut().unwrap().neighbours.drain(..) {
                    n.view.close(&f.shell);
                }
                let _ = attach_top_center_expr(self.ui.compositor(), &f.shell_outer, &f.view.root, f.view.width_px);
            }
            self.ui.schedule_trim();
        }
        st.pages = None;
    }

    pub(super) fn page_wheel(&self, delta: i32) -> Vec<Input<A>> {
        let mut st = self.state.borrow_mut();
        let Some(p) = &mut st.pages else { return vec![] };
        if p.busy() { return vec![]; }
        if p.wheel_at.elapsed().as_millis() > 220 || p.wheel.signum() != delta.signum() { p.wheel = 0; }
        p.wheel_at = Instant::now();
        p.wheel += delta;
        if p.wheel.abs() < 60 { return vec![]; }
        p.wheel = 0;
        vec![Input::PreparePage(step(p.index, p.count, delta > 0))]
    }
}

#[cfg(feature = "mau")]
impl<A: Clone + PartialEq + 'static> Win<A> {
    /// Bơm toạ độ logic vào đúng đường kéo của cửa sổ ẩn, không phát sự kiện chuột Windows.
    pub fn measure_swipe(&self, steps: usize, mut build: impl FnMut(usize) -> Frame<A>) -> (usize, usize, usize) {
        let mut st = self.inner.state.borrow_mut();
        let w = st.frames[0].frame.rect.w;
        st.pages.as_mut().unwrap().press(w, 0.);
        drop(st);
        let paints = || crate::painter::PAINTS.with(|v| v.get());
        let before = paints();
        let mut trees = 0;
        for i in 1..=steps {
            let x = w * (1. - 0.75 * i as f32 / steps as f32);
            let events = self.inner.page_move(&mut self.inner.state.borrow_mut(), x, 0.).unwrap();
            for event in events {
                if let Input::PreparePage(page) = event {
                    self.prepare_page(page, || {
                        trees += 1;
                        build(page)
                    }).unwrap();
                }
            }
        }
        let peak = self.layer_bytes();
        self.inner.page_release(&mut self.inner.state.borrow_mut(), false);
        self.inner.tick_page(Instant::now() + Duration::from_secs(1));
        (trees, paints() - before, peak)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direction_distance_speed_and_resistance() {
        assert!(!finish(8., 438., 3.));
        assert!(!finish(75., 438., 0.3));
        assert!(!finish(75., 438., -0.9));
        assert!(finish(-75., 438., -0.9));
        assert!(finish(160., 438., 0.));
        assert_eq!(step(0, 3, false), 0);
        assert_eq!(step(2, 3, true), 2);
        assert_eq!(drag_offset(-75., 438., false), -75.);
        assert!(drag_offset(-75., 438., true).abs() < 20.);
        assert_eq!(drag_offset(500., 438., false), 438.);
    }
}
