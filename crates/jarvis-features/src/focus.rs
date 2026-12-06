//! 番茄专注的纯状态机。
//!
//! 这里不读取设置、不播放声音、不发送通知；根应用只把 [`Pomo::tick`] 返回的阶段完成事件
//! 映射为宠物反馈、系统提醒和插件回调。

/// 专注阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Focus,
    Rest,
}

impl Phase {
    pub fn label(self, english: bool) -> &'static str {
        match (self, english) {
            (Self::Focus, false) => "专注时间",
            (Self::Rest, false) => "休息",
            (Self::Focus, true) => "Focus time",
            (Self::Rest, true) => "Break",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Focus => Self::Rest,
            Self::Rest => Self::Focus,
        }
    }
}

/// 一次专注/休息阶段结束。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Completed {
    pub finished: Phase,
    pub next: Phase,
    /// 刚刚结束的阶段原本配置的分钟数。
    pub minutes: u32,
}

/// 番茄计时状态。
#[derive(Clone, Debug, PartialEq)]
pub struct Pomo {
    pub phase: Phase,
    pub remaining: f32,
    pub running: bool,
    /// 当前阶段开始时配置的分钟数，供自动化插件在阶段完成时读取。
    pub configured_minutes: u32,
}

impl Pomo {
    pub fn new(focus_seconds: f32) -> Self {
        Self {
            phase: Phase::Focus,
            remaining: focus_seconds,
            running: false,
            configured_minutes: (focus_seconds / 60.0).round().max(0.0) as u32,
        }
    }

    pub fn reset_remaining(&mut self, seconds: f32) {
        self.remaining = seconds.max(0.0);
        self.configured_minutes = (self.remaining / 60.0).round() as u32;
    }

    /// 当前阶段剩余比例，限制在 `0..=1`。
    pub fn progress(&self, phase_seconds: f32) -> f32 {
        if phase_seconds <= 0.0 {
            return 0.0;
        }
        (self.remaining / phase_seconds).clamp(0.0, 1.0)
    }

    /// 推进计时。阶段耗尽时自动切到下一阶段，但暂停等待用户开始。
    pub fn tick(
        &mut self,
        elapsed: f32,
        focus_seconds: f32,
        rest_seconds: f32,
    ) -> Option<Completed> {
        if !self.running || !elapsed.is_finite() || elapsed <= 0.0 {
            return None;
        }
        self.remaining -= elapsed;
        if self.remaining > 0.0 {
            return None;
        }
        let finished = self.phase;
        let next = finished.next();
        let minutes = self.configured_minutes;
        self.phase = next;
        self.reset_remaining(match next {
            Phase::Focus => focus_seconds,
            Phase::Rest => rest_seconds,
        });
        self.running = false;
        Some(Completed {
            finished,
            next,
            minutes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_completion_switches_to_rest_and_waits_for_user() {
        let mut pomo = Pomo::new(25.0 * 60.0);
        pomo.running = true;
        pomo.remaining = 0.01;
        let done = pomo.tick(0.02, 25.0 * 60.0, 5.0 * 60.0).unwrap();
        assert_eq!(done.finished, Phase::Focus);
        assert_eq!(done.next, Phase::Rest);
        assert_eq!(done.minutes, 25);
        assert_eq!(pomo.phase, Phase::Rest);
        assert_eq!(pomo.remaining, 300.0);
        assert!(!pomo.running);
    }

    #[test]
    fn rest_completion_cycles_back_to_focus() {
        let mut pomo = Pomo::new(25.0 * 60.0);
        pomo.phase = Phase::Rest;
        pomo.reset_remaining(5.0 * 60.0);
        pomo.running = true;
        let done = pomo.tick(301.0, 25.0 * 60.0, 5.0 * 60.0).unwrap();
        assert_eq!(done.next, Phase::Focus);
        assert_eq!(pomo.phase, Phase::Focus);
        assert_eq!(pomo.remaining, 1500.0);
    }

    #[test]
    fn paused_or_negative_ticks_do_not_advance() {
        let mut pomo = Pomo::new(60.0);
        assert!(pomo.tick(10.0, 60.0, 30.0).is_none());
        assert_eq!(pomo.remaining, 60.0);
        pomo.running = true;
        assert!(pomo.tick(-1.0, 60.0, 30.0).is_none());
        assert!(pomo.tick(f32::NAN, 60.0, 30.0).is_none());
        assert_eq!(pomo.remaining, 60.0);
    }

    #[test]
    fn progress_is_bounded_and_labels_are_localized() {
        let mut pomo = Pomo::new(120.0);
        assert_eq!(pomo.progress(120.0), 1.0);
        pomo.remaining = -5.0;
        assert_eq!(pomo.progress(120.0), 0.0);
        assert_eq!(pomo.progress(0.0), 0.0);
        assert_eq!(Phase::Focus.label(false), "专注时间");
        assert_eq!(Phase::Rest.label(true), "Break");
    }
}
