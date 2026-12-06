//! 灵动岛悬停意图状态机。
//!
//! 规则：
//! - 进入岛体后先等待意图时间，期间只给出轻微胀大反馈；
//! - 意图成立后展开；
//! - 离开后等待退场时间，期间重新进入会取消收起；
//! - 前台切换或拖动造成的强制锁不参与自动展开。

/// 悬停状态机的时间参数，单位均为秒。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoverTuning {
    pub intent: f64,
    pub minimal_intent: f64,
    pub leave_delay: f64,
}

impl Default for HoverTuning {
    fn default() -> Self {
        Self {
            intent: 0.20,
            minimal_intent: 0.40,
            leave_delay: 0.12,
        }
    }
}

/// 当前帧应该执行的交互动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoverDecision {
    /// 不展开，也不显示悬停反馈。
    Idle,
    /// 仍在意图缓冲期，显示轻微胀大。
    Swell,
    /// 意图成立，展开面板。
    Open,
    /// 保持当前展开状态。
    Hold,
    /// 已满足离开延迟，开始收起。
    Close,
}

/// 意图缓冲期的视觉反馈。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntentFeedback {
    None,
    Swell,
}

impl HoverDecision {
    pub fn feedback(self) -> IntentFeedback {
        match self {
            Self::Swell => IntentFeedback::Swell,
            Self::Idle | Self::Open | Self::Hold | Self::Close => IntentFeedback::None,
        }
    }
}

/// 可复现、无平台依赖的悬停计时器。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HoverLatch {
    hover_since: Option<f64>,
    leave_since: Option<f64>,
}

impl HoverLatch {
    pub fn new() -> Self {
        Self::default()
    }

    /// 清空当前悬停与离开计时，用于锁定、拖动或页面切换。
    pub fn clear(&mut self) {
        self.hover_since = None;
        self.leave_since = None;
    }

    /// 保留悬停计时，只取消即将发生的收起。
    pub fn cancel_leave(&mut self) {
        self.leave_since = None;
    }

    pub fn hover_pending(&self) -> bool {
        self.hover_since.is_some()
    }

    pub fn leaving(&self) -> bool {
        self.leave_since.is_some()
    }

    /// 推进状态机并返回本帧动作。
    ///
    /// `want` 是已经过锁、编辑态和浮层条件过滤后的展开意愿；本状态机只负责
    /// 时间意图，不重复判断业务条件。
    pub fn update(
        &mut self,
        want: bool,
        is_open: bool,
        now: f64,
        minimal: bool,
        locked: bool,
        dragging: bool,
        immediate: bool,
        tuning: HoverTuning,
    ) -> HoverDecision {
        if dragging || locked {
            self.clear();
            return if is_open {
                HoverDecision::Hold
            } else {
                HoverDecision::Idle
            };
        }

        if want {
            self.leave_since = None;
            let since = *self.hover_since.get_or_insert(now);
            let intent = if minimal {
                tuning.minimal_intent
            } else {
                tuning.intent
            };
            if !is_open && (immediate || elapsed_at_least(now, since, intent)) {
                HoverDecision::Open
            } else if !is_open {
                HoverDecision::Swell
            } else {
                HoverDecision::Hold
            }
        } else if is_open {
            let since = *self.leave_since.get_or_insert(now);
            if elapsed_at_least(now, since, tuning.leave_delay) {
                self.hover_since = None;
                self.leave_since = None;
                HoverDecision::Close
            } else {
                HoverDecision::Hold
            }
        } else {
            self.clear();
            HoverDecision::Idle
        }
    }
}

fn elapsed_at_least(now: f64, since: f64, duration: f64) -> bool {
    now - since + 1e-9 >= duration
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tune() -> HoverTuning {
        HoverTuning {
            intent: 0.20,
            minimal_intent: 0.40,
            leave_delay: 0.12,
        }
    }

    #[test]
    fn opens_only_after_intent_delay() {
        let mut latch = HoverLatch::new();
        assert_eq!(
            latch.update(true, false, 10.0, false, false, false, false, tune()),
            HoverDecision::Swell
        );
        assert_eq!(
            latch.update(true, false, 10.19, false, false, false, false, tune()),
            HoverDecision::Swell
        );
        assert_eq!(
            latch.update(true, false, 10.20, false, false, false, false, tune()),
            HoverDecision::Open
        );
        assert_eq!(
            latch.update(true, true, 10.30, false, false, false, false, tune()),
            HoverDecision::Hold
        );
    }

    #[test]
    fn minimal_mode_waits_longer() {
        let mut latch = HoverLatch::new();
        assert_eq!(
            latch.update(true, false, 1.0, true, false, false, false, tune()),
            HoverDecision::Swell
        );
        assert_eq!(
            latch.update(true, false, 1.39, true, false, false, false, tune()),
            HoverDecision::Swell
        );
        assert_eq!(
            latch.update(true, false, 1.40, true, false, false, false, tune()),
            HoverDecision::Open
        );
    }

    #[test]
    fn drag_import_can_open_without_waiting_for_intent() {
        let mut latch = HoverLatch::new();
        assert_eq!(
            latch.update(true, false, 0.0, false, false, false, true, tune()),
            HoverDecision::Open
        );
    }

    #[test]
    fn reentering_cancels_the_close_delay() {
        let mut latch = HoverLatch::new();
        assert_eq!(
            latch.update(false, true, 2.0, false, false, false, false, tune()),
            HoverDecision::Hold
        );
        assert!(latch.leaving());
        assert_eq!(
            latch.update(true, true, 2.10, false, false, false, false, tune()),
            HoverDecision::Hold
        );
        assert!(!latch.leaving());
    }

    #[test]
    fn closes_after_leave_delay_and_rearms_from_clean_state() {
        let mut latch = HoverLatch::new();
        assert_eq!(
            latch.update(false, true, 3.0, false, false, false, false, tune()),
            HoverDecision::Hold
        );
        assert_eq!(
            latch.update(false, true, 3.12, false, false, false, false, tune()),
            HoverDecision::Close
        );
        assert!(!latch.hover_pending());
        assert!(!latch.leaving());
        assert_eq!(
            latch.update(true, false, 4.0, false, false, false, false, tune()),
            HoverDecision::Swell
        );
    }

    #[test]
    fn lock_and_drag_clear_pending_timers() {
        for (locked, dragging) in [(true, false), (false, true), (true, true)] {
            let mut latch = HoverLatch::new();
            assert_eq!(
                latch.update(true, false, 1.0, false, false, false, false, tune()),
                HoverDecision::Swell
            );
            assert_eq!(
                latch.update(true, false, 1.1, false, locked, dragging, false, tune()),
                HoverDecision::Idle
            );
            assert!(!latch.hover_pending());
            assert!(!latch.leaving());
        }
    }

    #[test]
    fn locked_open_state_does_not_start_leave_countdown() {
        let mut latch = HoverLatch::new();
        assert_eq!(
            latch.update(false, true, 5.0, false, true, false, false, tune()),
            HoverDecision::Hold
        );
        assert!(!latch.leaving());
    }
}
