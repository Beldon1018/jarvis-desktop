//! 原生命中区快照。窗口子类只查询这个表，不读取 UI 业务状态。

use std::sync::{Mutex, OnceLock};

static HIT: OnceLock<Mutex<Vec<(i32, i32, i32, i32)>>> = OnceLock::new();
static ROUND_HIT: OnceLock<Mutex<Option<RoundedHit>>> = OnceLock::new();
static ROUND_RADIUS: OnceLock<Mutex<f32>> = OnceLock::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoundedHit {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub radius: i32,
}

impl RoundedHit {
    pub fn contains(self, x: i32, y: i32) -> bool {
        if x < self.left || x >= self.right || y < self.top || y >= self.bottom {
            return false;
        }
        let radius = self
            .radius
            .max(0)
            .min((self.right - self.left).min(self.bottom - self.top) / 2);
        if radius <= 0 {
            return true;
        }
        let (left, right) = (self.left + radius, self.right - radius);
        let (top, bottom) = (self.top + radius, self.bottom - radius);
        let cx = if x < left {
            left
        } else if x > right {
            right
        } else {
            return true;
        };
        let cy = if y < top {
            top
        } else if y > bottom {
            bottom
        } else {
            return true;
        };
        let (dx, dy) = (x - cx, y - cy);
        dx * dx + dy * dy <= radius * radius
    }
}

pub fn hit() -> &'static Mutex<Vec<(i32, i32, i32, i32)>> {
    HIT.get_or_init(|| Mutex::new(Vec::new()))
}

fn round_hit() -> &'static Mutex<Option<RoundedHit>> {
    ROUND_HIT.get_or_init(|| Mutex::new(None))
}

fn round_radius() -> &'static Mutex<f32> {
    ROUND_RADIUS.get_or_init(|| Mutex::new(0.0))
}

/// UI 只提供逻辑圆角半径；原生层在裁剪偏移确定后再换算物理区域。
pub fn set_round_hit_radius(radius: f32) {
    *round_radius().lock().unwrap_or_else(|e| e.into_inner()) = radius.max(0.0);
}

/// 主岛使用圆角命中轮廓；通知、菜单等额外区域仍使用矩形并集。
pub fn set_round_hit(hit: Option<RoundedHit>) {
    *round_hit().lock().unwrap_or_else(|e| e.into_inner()) = hit;
}

pub fn clear_round_hit() {
    set_round_hit(None);
    set_round_hit_radius(0.0);
}

pub fn current_round_hit_radius() -> f32 {
    *round_radius().lock().unwrap_or_else(|e| e.into_inner())
}

pub fn current_round_hit() -> Option<RoundedHit> {
    *round_hit().lock().unwrap_or_else(|e| e.into_inner())
}

/// 物理像素、窗口坐标；右下边界为开区间。
pub fn inside_hit(x: i32, y: i32) -> bool {
    if hit()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(|&(l, t, r, b)| x >= l && x < r && y >= t && y < b)
    {
        return true;
    }
    round_hit()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some_and(|shape| shape.contains(x, y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounded_hit_removes_transparent_corners_and_bottom_margin() {
        let shape = RoundedHit {
            left: 10,
            top: 20,
            right: 190,
            bottom: 50,
            radius: 15,
        };
        assert!(shape.contains(100, 35));
        assert!(shape.contains(10, 35));
        assert!(!shape.contains(11, 21));
        assert!(!shape.contains(100, 50));
    }
}
