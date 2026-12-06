//! 原生命中区快照。窗口子类只查询这个表，不读取 UI 业务状态。

use std::sync::{Mutex, OnceLock};

static HIT: OnceLock<Mutex<Vec<(i32, i32, i32, i32)>>> = OnceLock::new();

pub fn hit() -> &'static Mutex<Vec<(i32, i32, i32, i32)>> {
    HIT.get_or_init(|| Mutex::new(Vec::new()))
}

/// 物理像素、窗口坐标；右下边界为开区间。
pub fn inside_hit(x: i32, y: i32) -> bool {
    hit()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(|&(l, t, r, b)| x >= l && x < r && y >= t && y < b)
}
