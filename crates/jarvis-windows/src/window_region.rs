//! Win32 窗口轮廓区域。
//!
//! 这里只负责把 UI 层给出的闭合轮廓转换为 `SetWindowRgn` 可消费的多边形/圆角矩形并集，
//! 不读取业务设置、不决定何时显示哪一页。

use jarvis_ui::glass_shape::GlassShape;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreatePolygonRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject,
    OffsetRgn, SetWindowRgn, HRGN, RGN_COPY, RGN_OR, WINDING,
};

/// 把逻辑坐标轮廓换算成物理像素键。键同时用于避免重复提交相同的系统区域。
pub fn glass_key(shapes: &[GlassShape], ppp: f32) -> Vec<i32> {
    let px = |v: f32| (v * ppp).round() as i32;
    let mut key = Vec::new();
    for shape in shapes {
        match shape {
            GlassShape::Outline(_)
            | GlassShape::Notch { .. }
            | GlassShape::Docked { .. } => {
                let points = shape.outline();
                key.push(-1);
                key.push(points.len() as i32);
                for p in &points {
                    key.push(px(p.x));
                    key.push(px(p.y));
                }
            }
            GlassShape::Round(r, radius) => key.extend([
                -2,
                px(r.left()),
                px(r.top()),
                px(r.right()),
                px(r.bottom()),
                px(*radius * 2.0),
            ]),
        }
    }
    key
}

/// 按 [`glass_key`] 的结果合成窗口区域。多块轮廓取并集；失败时返回 `None`。
pub unsafe fn glass_region(key: &[i32]) -> Option<HRGN> {
    let mut out: Option<HRGN> = None;
    let mut i = 0;
    while i < key.len() {
        let part = match key[i] {
            -1 => {
                let n = key[i + 1] as usize;
                if i + 2 + n * 2 > key.len() {
                    return None;
                }
                let points: Vec<POINT> = (0..n)
                    .map(|j| POINT {
                        x: key[i + 2 + j * 2],
                        y: key[i + 3 + j * 2],
                    })
                    .collect();
                i += 2 + n * 2;
                if points.len() < 3 {
                    continue;
                }
                CreatePolygonRgn(&points, WINDING)
            }
            _ => {
                if i + 5 >= key.len() {
                    return None;
                }
                let (l, t, r, b, d) = (
                    key[i + 1],
                    key[i + 2],
                    key[i + 3],
                    key[i + 4],
                    key[i + 5],
                );
                i += 6;
                CreateRoundRectRgn(l, t, r + 1, b + 1, d, d)
            }
        };
        if part.0.is_null() {
            continue;
        }
        match out {
            None => out = Some(part),
            Some(all) => {
                let _ = CombineRgn(all, all, part, RGN_OR);
                let _ = DeleteObject(part);
            }
        }
    }
    out
}

/// 窗口接管设置成功的区域；成功后区域归系统所有，失败时由调用方释放。
pub fn apply_outline(hwnd: HWND, key: &[i32], redraw: bool) -> bool {
    apply_outline_with_feather(hwnd, key, redraw, false, [0, 0])
}

/// 与 [`apply_outline`] 相同，可在窗口外扩若干物理像素为羽化边缘留出空间。
pub fn apply_outline_with_feather(
    hwnd: HWND,
    key: &[i32],
    redraw: bool,
    feather: bool,
    [x, y]: [i32; 2],
) -> bool {
    unsafe {
        let Some(rgn) = glass_region(key) else {
            return false;
        };
        if feather {
            let edge = CreateRectRgn(0, 0, 0, 0);
            if !edge.0.is_null() {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    for _ in 0..2 {
                        let _ = CombineRgn(edge, rgn, HRGN::default(), RGN_COPY);
                        let _ = OffsetRgn(edge, dx, dy);
                        let _ = CombineRgn(rgn, rgn, edge, RGN_OR);
                    }
                }
                let _ = DeleteObject(edge);
            }
        }
        if x != 0 || y != 0 {
            let _ = OffsetRgn(rgn, -x, -y);
        }
        if SetWindowRgn(hwnd, rgn, redraw) != 0 {
            return true;
        }
        let _ = DeleteObject(rgn);
        false
    }
}
