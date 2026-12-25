//! Năm lò xo chuẩn mục 4.5, quy đổi `Period = T / (2π)` cho `Windows.UI.Composition`,
//! và theo dõi vận tốc giải tích để giữ đà khi đổi hướng giữa chừng.

use std::time::{Duration, Instant};

use windows::Foundation::Numerics::{Vector2, Vector3};
use windows::Foundation::{IReference, TimeSpan};
use windows::UI::Composition::{
    Compositor, SpringScalarNaturalMotionAnimation, SpringVector2NaturalMotionAnimation,
    SpringVector3NaturalMotionAnimation,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spring {
    Press,
    Slide,
    Follow,
    Open,
    Close,
}

impl Spring {
    pub const fn params(self) -> (f32, f32) {
        match self {
            Self::Press => (0.24, 0.86),
            Self::Slide => (0.34, 0.74),
            Self::Follow => (0.50, 0.84),
            Self::Open => (0.50, 0.76),
            Self::Close => (0.34, 1.0),
        }
    }

    /// Quy đổi chu kỳ `T` (theo `motion.js`: `omega = 2*pi/T`) sang `Period` của
    /// `Windows.UI.Composition` (`Period = T / (2*pi)`).
    pub fn composition_period(self) -> TimeSpan {
        let (period_secs, _) = self.params();
        let tau_secs = f64::from(period_secs) / std::f64::consts::TAU;
        TimeSpan {
            duration: (tau_secs * 10_000_000.0).round() as i64,
        }
    }

    pub fn scalar(
        self,
        compositor: &Compositor,
        final_value: f32,
        initial_velocity: Option<f32>,
    ) -> windows::core::Result<SpringScalarNaturalMotionAnimation> {
        let (_, damping) = self.params();
        let anim = compositor.CreateSpringScalarAnimation()?;
        anim.SetPeriod(self.composition_period())?;
        anim.SetDampingRatio(damping)?;
        let target: IReference<f32> = final_value.into();
        anim.SetFinalValue(&target)?;
        if let Some(v) = initial_velocity {
            anim.SetInitialVelocity(v)?;
        }
        Ok(anim)
    }

    pub fn vector2(
        self,
        compositor: &Compositor,
        final_value: Vector2,
        initial_velocity: Option<Vector2>,
    ) -> windows::core::Result<SpringVector2NaturalMotionAnimation> {
        let (_, damping) = self.params();
        let anim = compositor.CreateSpringVector2Animation()?;
        anim.SetPeriod(self.composition_period())?;
        anim.SetDampingRatio(damping)?;
        let target: IReference<Vector2> = final_value.into();
        anim.SetFinalValue(&target)?;
        if let Some(v) = initial_velocity {
            anim.SetInitialVelocity(v)?;
        }
        Ok(anim)
    }

    pub fn vector3(
        self,
        compositor: &Compositor,
        final_value: Vector3,
        initial_velocity: Option<Vector3>,
    ) -> windows::core::Result<SpringVector3NaturalMotionAnimation> {
        let (_, damping) = self.params();
        let anim = compositor.CreateSpringVector3Animation()?;
        anim.SetPeriod(self.composition_period())?;
        anim.SetDampingRatio(damping)?;
        let target: IReference<Vector3> = final_value.into();
        anim.SetFinalValue(&target)?;
        if let Some(v) = initial_velocity {
            anim.SetInitialVelocity(v)?;
        }
        Ok(anim)
    }

    /// Đánh giá nghiệm giải tích `(x(t), v(t))` của lò xo tuyến tính có vận tốc đầu `v0`.
    pub fn sample(self, x0: f32, v0: f32, target: f32, dt_secs: f32) -> (f32, f32) {
        if dt_secs <= 0.0 {
            return (x0, v0);
        }
        let (period, zeta) = self.params();
        let omega = std::f32::consts::TAU / period;
        let y0 = x0 - target;
        let t = dt_secs;

        if zeta >= 1.0 - 1e-4 {
            // Tắt dần tới hạn: y(t) = (A + B*t) * e^(-w*t)
            let a = y0;
            let b = v0 + omega * y0;
            let e = (-omega * t).exp();
            let y = (a + b * t) * e;
            let v = (b - omega * (a + b * t)) * e;
            (target + y, v)
        } else {
            // Tắt dần dưới tới hạn
            let wd = omega * (1.0 - zeta * zeta).sqrt();
            let a = y0;
            let b = (v0 + zeta * omega * y0) / wd;
            let e = (-zeta * omega * t).exp();
            let (s, c) = (wd * t).sin_cos();
            let y = e * (a * c + b * s);
            let v = e * ((-zeta * omega * a + wd * b) * c + (-zeta * omega * b - wd * a) * s);
            (target + y, v)
        }
    }

    /// Thời gian lắng tối đa xấp xỉ để đặt bộ hẹn thu cửa sổ và dọn mặt vẽ.
    pub const fn max_settle_ms(self) -> u64 {
        match self {
            Self::Press => 360,
            Self::Slide => 560,
            Self::Follow => 760,
            Self::Open => 820,
            Self::Close => 620,
        }
    }
}

/// Theo dõi một đại lượng lò xo 1D để lấy mẫu vận tốc khi đổi hướng giữa chừng.
#[derive(Clone, Copy, Debug)]
pub struct TrackedSpring {
    pub x0: f32,
    pub v0: f32,
    pub target: f32,
    pub spring: Spring,
    pub started: Instant,
    settled_flag: bool,
}

impl TrackedSpring {
    pub fn settled(val: f32) -> Self {
        Self {
            x0: val,
            v0: 0.0,
            target: val,
            spring: Spring::Slide,
            started: Instant::now() - Duration::from_secs(10),
            settled_flag: true,
        }
    }

    pub fn snap(&mut self, val: f32) {
        self.x0 = val;
        self.v0 = 0.0;
        self.target = val;
        self.settled_flag = true;
    }

    pub fn current(&self, now: Instant) -> (f32, f32) {
        if self.settled_flag {
            return (self.target, 0.0);
        }
        let dt = now.saturating_duration_since(self.started).as_secs_f32();
        self.spring.sample(self.x0, self.v0, self.target, dt)
    }

    pub fn retarget(&mut self, spring: Spring, new_target: f32, now: Instant) -> f32 {
        let (cur_x, cur_v) = self.current(now);
        self.x0 = cur_x;
        self.v0 = cur_v;
        self.target = new_target;
        self.spring = spring;
        self.started = now;
        self.settled_flag = (cur_x - new_target).abs() < 1e-3 && cur_v.abs() < 1e-2;
        cur_v
    }

    pub fn is_settled(&self, now: Instant, pos_eps: f32, vel_eps: f32) -> bool {
        if self.settled_flag {
            return true;
        }
        let dt = now.saturating_duration_since(self.started).as_secs_f32();
        if dt >= 2.0 {
            return true;
        }
        let (x, v) = self.spring.sample(self.x0, self.v0, self.target, dt);
        (x - self.target).abs() <= pos_eps && v.abs() <= vel_eps
    }

    pub fn settle_deadline(&self) -> Option<Instant> {
        if self.settled_flag {
            None
        } else {
            Some(self.started + Duration::from_millis(self.spring.max_settle_ms()))
        }
    }
}

/// Theo dõi một đại lượng lò xo 2D (`Offset`, `Size`, `CornerRadius`).
#[derive(Clone, Copy, Debug)]
pub struct TrackedSpring2 {
    pub x0: Vector2,
    pub v0: Vector2,
    pub target: Vector2,
    pub spring: Spring,
    pub started: Instant,
    settled_flag: bool,
}

impl TrackedSpring2 {
    pub fn settled(val: Vector2) -> Self {
        Self {
            x0: val,
            v0: Vector2::zero(),
            target: val,
            spring: Spring::Open,
            started: Instant::now() - Duration::from_secs(10),
            settled_flag: true,
        }
    }

    pub fn snap(&mut self, val: Vector2) {
        self.x0 = val;
        self.v0 = Vector2::zero();
        self.target = val;
        self.settled_flag = true;
    }

    pub fn current(&self, now: Instant) -> (Vector2, Vector2) {
        if self.settled_flag {
            return (self.target, Vector2::zero());
        }
        let dt = now.saturating_duration_since(self.started).as_secs_f32();
        let (x, vx) = self.spring.sample(self.x0.x, self.v0.x, self.target.x, dt);
        let (y, vy) = self.spring.sample(self.x0.y, self.v0.y, self.target.y, dt);
        (Vector2 { x, y }, Vector2 { x: vx, y: vy })
    }

    pub fn retarget(&mut self, spring: Spring, new_target: Vector2, now: Instant) -> Vector2 {
        let (cur_x, cur_v) = self.current(now);
        self.x0 = cur_x;
        self.v0 = cur_v;
        self.target = new_target;
        self.spring = spring;
        self.started = now;
        self.settled_flag = (cur_x.x - new_target.x).abs() < 1e-3
            && (cur_x.y - new_target.y).abs() < 1e-3
            && cur_v.x.abs() < 1e-2
            && cur_v.y.abs() < 1e-2;
        cur_v
    }

    pub fn is_settled(&self, now: Instant) -> bool {
        if self.settled_flag {
            return true;
        }
        let dt = now.saturating_duration_since(self.started).as_secs_f32();
        if dt >= 2.0 {
            return true;
        }
        let (p, v) = self.current(now);
        (p.x - self.target.x).abs() <= 0.25
            && (p.y - self.target.y).abs() <= 0.25
            && v.x.abs() <= 2.0
            && v.y.abs() <= 2.0
    }

    pub fn settle_deadline(&self) -> Option<Instant> {
        if self.settled_flag {
            None
        } else {
            Some(self.started + Duration::from_millis(self.spring.max_settle_ms()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win::Ui;

    #[test]
    fn springs_match_mockup() {
        assert_eq!(Spring::Press.params(), (0.24, 0.86));
        assert_eq!(Spring::Slide.params(), (0.34, 0.74));
        assert_eq!(Spring::Follow.params(), (0.50, 0.84));
        assert_eq!(Spring::Open.params(), (0.50, 0.76));
        assert_eq!(Spring::Close.params(), (0.34, 1.0));
    }

    #[test]
    fn composition_spring_builders_set_period_and_damping() {
        let ui = Ui::new().expect("Ui::new() phải thành công");
        let comp = ui.compositor();
        let s = Spring::Open
            .scalar(comp, 755.0, None)
            .expect("Spring::Open.scalar phải thành công");
        // 0.50 / (2*pi) = 0.079577 s -> 795_775 ticks (100 ns)
        assert!((s.Period().unwrap().duration - 795_775).abs() <= 2);
        assert!((s.DampingRatio().unwrap() - 0.76).abs() < 1e-5);

        let v = Spring::Close
            .vector2(
                comp,
                Vector2 { x: 288.0, y: 34.0 },
                Some(Vector2 { x: 10.0, y: -20.0 }),
            )
            .expect("Spring::Close.vector2 phải thành công");
        // 0.34 / (2*pi) = 0.054113 s -> 541_127 ticks (100 ns)
        assert!((v.Period().unwrap().duration - 541_127).abs() <= 2);
        assert!((v.DampingRatio().unwrap() - 1.0).abs() < 1e-5);
        assert_eq!(v.InitialVelocity().unwrap(), Vector2 { x: 10.0, y: -20.0 });
    }

    #[test]
    fn analytical_spring_converges_and_keeps_initial_velocity() {
        let (x1, v1) = Spring::Open.sample(34.0, 0.0, 755.0, 0.10);
        assert!(x1 > 34.0 && v1 > 100.0);
        // Đảo chiều giữ nguyên vận tốc đầu v1 > 0: vị trí ban đầu tiếp tục trôi theo đà trước khi quay lại.
        let (x2, v2) = Spring::Close.sample(x1, v1, 34.0, 0.008);
        assert!(x2 > x1 && v2 > 0.0, "x1={x1}, x2={x2}, v1={v1}, v2={v2}");
        let (xf, vf) = Spring::Close.sample(x1, v1, 34.0, 1.5);
        assert!((xf - 34.0).abs() < 0.1 && vf.abs() < 0.5);
    }

    #[test]
    fn tracked_spring2_retarget_preserves_momentum() {
        let t0 = Instant::now();
        let mut s = TrackedSpring2::settled(Vector2 { x: 288.0, y: 34.0 });
        s.retarget(Spring::Open, Vector2 { x: 438.0, y: 486.0 }, t0);
        let t1 = t0 + Duration::from_millis(100);
        let v_mid = s.retarget(Spring::Close, Vector2 { x: 288.0, y: 34.0 }, t1);
        assert!(v_mid.y > 500.0, "vận tốc lúc đảo chiều phải dương lớn: {}", v_mid.y);
        let (p_after, _) = s.current(t1 + Duration::from_millis(8));
        assert!(p_after.y > s.x0.y, "phải tiếp tục trôi thêm theo đà");
        assert!(s.is_settled(t1 + Duration::from_secs(2)));
    }
}
