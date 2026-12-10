//! 常驻吉祥物的视线编排，单位都是逻辑点。不读取系统指针，也不驱动重绘。
use crate::anim::{hash01, lerp, smoothstep};

/// 快速移开视线、停一拍，再慢慢看回正面。只传实际可见的清醒时间。
pub fn idle_glance(age: f32) -> f32 {
    const PERIOD: f32 = 5.8;
    let cycle = (age / PERIOD) as u64;
    let phase = age % PERIOD - (0.85 + 0.8 * hash01(cycle));
    let hold = 0.65 + 0.4 * hash01(cycle.wrapping_add(1));
    let amount = smoothstep(0.0, 0.22, phase) * (1.0 - smoothstep(hold, hold + 0.5, phase));
    let side = if cycle % 2 == 0 { -1.0 } else { 1.0 };
    side * 3.0 * amount
}

/// 近处优先看光标；光标渐远后交还给待机动作，避免眼睛整天钉在屏幕一角。
pub fn gaze_target(pointer_delta: Option<[f32; 2]>, glance: f32) -> [f32; 2] {
    let rest = [glance, -0.22 * glance.abs()];
    let Some([dx, dy]) = pointer_delta else {
        return rest;
    };
    let attention = 1.0 - smoothstep(72.0, 180.0, dx.hypot(dy));
    [
        lerp(rest[0], (dx / 14.0).clamp(-3.0, 3.0), attention),
        lerp(rest[1], (dy / 28.0).clamp(-1.3, 1.5), attention),
    ]
}

/// 常驻栏分给猫的实际槽位，不含两边的组件间隔。
pub const SLOT_WIDTH: f32 = 32.0;
pub const SLOT_HEIGHT: f32 = 30.0;
/// 相对于槽位中线和上沿的静止眼位。用固定基准判断接近，抬头本身不会反复触发悬停。
pub const REST_EYES: [f32; 2] = [2.8, 16.8];

/// 一个常驻槽里的内置形象，按稳定键存储，不随语言或选项排序改变。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Avatar {
    #[default]
    PeekingCat,
    Lens,
    Courier,
}
impl Avatar {
    pub const ALL: [Self; 3] = [Self::PeekingCat, Self::Lens, Self::Courier];
    pub const fn key(self) -> &'static str {
        match self {
            Self::PeekingCat => "peeking-cat",
            Self::Lens => "lumen-eye",
            Self::Courier => "pixel-courier",
        }
    }
    pub fn from_key(key: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|a| a.key() == key)
            .unwrap_or_default()
    }
    /// 注册点由静止轮廓而非每一帧的内容确定，眨眼和递信不会拖动整个槽位。
    pub const fn art_offset(self) -> [f32; 2] {
        match self {
            Self::PeekingCat => [1.25, -1.0],
            Self::Lens | Self::Courier => [0.0, 0.0],
        }
    }
    pub const fn eyes_in_slot(self) -> [f32; 2] {
        let [x, y] = match self {
            Self::PeekingCat => REST_EYES,
            Self::Lens => [0.0, 15.0],
            Self::Courier => [-2.0, 12.0],
        };
        let [dx, dy] = self.art_offset();
        [x + dx, y + dy]
    }
}

/// 驻足才探头：耳朵先听见，头与尾巴先后跟上；爪子始终不移动。
#[derive(Clone, Copy, Debug, Default)]
pub struct Peek {
    near_for: f32,
    pub ear: f32,
    pub lift: f32,
    pub tail: f32,
    /// 向光标一侧歪头的程度，范围 [-1, 1]；中线附近保持上次方向。
    pub tilt: f32,
    facing: f32,
}

impl Peek {
    /// `near_x` 是已经过悬停判定的光标相对眼睛的横坐标；`None` 表示离开或有高优先级状态。
    pub fn step(&mut self, near_x: Option<f32>, visible: bool, motion: bool, dt: f32) {
        if !motion {
            *self = Self::default();
            return;
        }
        if !visible {
            self.near_for = 0.0;
            return;
        }
        self.near_for = if let Some(x) = near_x {
            // 手停在正下方时几像素的抖动不应反复把头摆向两侧。
            if x.abs() > 6.0 {
                self.facing = x.signum();
            } else if self.facing == 0.0 {
                self.facing = 1.0;
            }
            (self.near_for + dt).min(1.0)
        } else {
            0.0
        };
        let toward = |from, to, rate| crate::anim::approach(from, to, rate, dt);
        self.ear = toward(self.ear, if near_x.is_some() { 1.0 } else { 0.0 }, 15.0);
        self.lift = toward(self.lift, smoothstep(0.20, 0.42, self.near_for), 9.0);
        self.tail = toward(self.tail, self.lift, 5.0);
        // 先探头看清，再歪头；移开时一次回正，不来回摆动。
        self.tilt = toward(
            self.tilt,
            self.facing * smoothstep(0.36, 0.68, self.near_for),
            7.5,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_passing_pointer_only_perks_an_ear_and_hidden_time_never_builds_a_peek() {
        let mut p = Peek::default();
        p.step(Some(15.0), true, true, 0.15);
        assert!(p.ear > 0.8 && p.lift == 0.0 && p.tail == 0.0);
        p.step(Some(15.0), false, true, 15.0);
        p.step(Some(15.0), true, true, 0.1);
        assert_eq!(p.lift, 0.0);
        for _ in 0..7 {
            p.step(Some(15.0), true, true, 0.05);
        }
        assert!(p.ear > p.lift && p.lift > 0.5 && p.tail < p.lift);
        for _ in 0..35 {
            p.step(None, true, true, 0.05);
        }
        assert!(p.ear < 0.001 && p.lift < 0.001 && p.tail < 0.001);
        p.step(Some(15.0), true, false, 3.0);
        assert_eq!([p.ear, p.lift, p.tail], [0.0; 3]);
    }

    #[test]
    fn head_cock_waits_for_the_peek_holds_through_jitter_and_unwinds() {
        let mut p = Peek::default();
        for _ in 0..6 {
            p.step(Some(-24.0), true, true, 0.05);
        }
        assert!(p.lift > 0.0 && p.tilt.abs() < 0.001);
        for _ in 0..20 {
            p.step(Some(-24.0), true, true, 0.05);
        }
        assert!(p.tilt < -0.97);
        for x in [1.0, -2.0, 3.0, -4.0] {
            p.step(Some(x), true, true, 0.05);
        }
        assert!(p.tilt < -0.97);
        for _ in 0..20 {
            p.step(Some(24.0), true, true, 0.05);
        }
        assert!(p.tilt > 0.97);
        let before = p.tilt;
        p.step(None, true, true, 0.05);
        assert!(p.tilt > 0.0 && p.tilt < before);
        for _ in 0..24 {
            p.step(None, true, true, 0.05);
        }
        assert!(p.tilt.abs() < 0.001);
        p.step(Some(24.0), true, true, 1.0);
        p.step(Some(24.0), true, false, 0.05);
        assert_eq!((p.tilt, p.lift), (0.0, 0.0));
    }

    #[test]
    fn glances_read_at_idle_frame_rate_and_leave_quiet_time() {
        let samples: Vec<_> = (0..232).map(|i| idle_glance(i as f32 / 20.0)).collect();
        assert!(samples[..116].iter().any(|x| *x < -2.9));
        assert!(samples[116..].iter().any(|x| *x > 2.9));
        assert!(samples.iter().filter(|x| x.abs() < 0.01).count() > 160);
        assert!(samples.windows(2).all(|p| (p[1] - p[0]).abs() < 1.1));
    }

    #[test]
    fn nearby_pointer_wins_and_distant_pointer_releases_attention() {
        let glance = -3.0;
        assert_eq!(gaze_target(Some([0.0, 0.0]), glance), [0.0, 0.0]);
        let near = gaze_target(Some([56.0, 42.0]), glance);
        assert!((near[0] - 3.0).abs() < 1e-5 && (near[1] - 1.5).abs() < 1e-5);
        assert_eq!(gaze_target(Some([-42.0, -42.0]), 0.0), [-3.0, -1.3]);
        let far = gaze_target(Some([1000.0, 650.0]), glance);
        assert_eq!(far, gaze_target(None, glance));
        let between = gaze_target(Some([120.0, 0.0]), glance);
        assert!(between[0] > far[0] && between[0] < 3.0);
    }
}
