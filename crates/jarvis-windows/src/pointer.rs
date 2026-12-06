//! 指针拖入、折叠岛边缘唤醒和按键状态监视。
//!
//! 这些逻辑需要 Win32 全局光标与窗口 region，但不依赖贾维斯的业务页面。

use eframe::egui::{self, Rect};
use jarvis_core::navigation::Dock;
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetWindowLongPtrW, GetWindowRect, IsWindow, GWL_EXSTYLE, WS_EX_TRANSPARENT,
};

/// 文件拖入判定：必须从感应区外进入，移动超过阈值后才算拖入。
#[derive(Default)]
pub struct DragCapture {
    origin: Option<(i32, i32)>,
    moved: bool,
}

impl DragCapture {
    pub fn update(
        &mut self,
        down: bool,
        cursor: Option<(i32, i32)>,
        zone: Option<(i32, i32, i32, i32)>,
        threshold: (i32, i32),
    ) -> bool {
        let Some(cursor) = cursor.filter(|_| down && zone.is_some()) else {
            *self = Self::default();
            return false;
        };
        let inside = |(x, y): (i32, i32)| {
            zone.is_some_and(|(l, t, r, b)| x >= l && x < r && y >= t && y < b)
        };
        let origin = *self.origin.get_or_insert(cursor);
        self.moved |= (cursor.0 - origin.0).abs() > threshold.0
            || (cursor.1 - origin.1).abs() > threshold.1;
        // 只接收从感应区外拖进来的文件：在岛下方按下不能扩大窗口区域。
        self.moved && !inside(origin) && inside(cursor)
    }
}

/// 指针唤醒线程读取的快照。
#[derive(Clone, Copy, Default)]
pub struct PointerWake {
    pub canvas: Option<RECT>,
    pub pill_edge: Option<RECT>,
    pub outside_hover_cursor: Option<(i32, i32)>,
}

impl PointerWake {
    pub fn pill_edge_contains(self, cursor: POINT) -> bool {
        let Some((canvas, edge)) = self.canvas.zip(self.pill_edge) else {
            return false;
        };
        let (x, y) = (cursor.x - canvas.left, cursor.y - canvas.top);
        x >= edge.left && x < edge.right && y >= edge.top && y < edge.bottom
    }
}

/// 折叠岛靠近屏幕边缘的可唤醒细条（物理像素）。
pub fn collapsed_pill_edge(hit: Rect, ppp: f32, dock: Dock, gap: f32) -> Option<RECT> {
    if !hit.is_positive() || dock.is_side() {
        return None;
    }
    let gap = gap.min(hit.height());
    let (top, bottom) = if dock == Dock::Bottom {
        (hit.bottom() - gap, hit.bottom())
    } else {
        (hit.top(), hit.top() + gap)
    };
    let px = |v: f32| (v * ppp).round() as i32;
    Some(RECT {
        left: px(hit.left()),
        top: px(top),
        right: px(hit.right()),
        bottom: px(bottom),
    })
}

/// 每 80 ms 检查拖放和收不到鼠标消息的悬停位置。
pub fn watch_drag(hwnd: HWND, ctx: egui::Context, wake: Arc<Mutex<PointerWake>>) {
    let raw = hwnd.0 as isize;
    let mut was_down = false;
    let mut last_hover = None;
    let mut was_over_pill_edge = false;
    let _ = std::thread::Builder::new()
        .name("jarvis-drag-watch".into())
        .spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_millis(80));
            unsafe {
                let hwnd = HWND(raw as *mut _);
                if !IsWindow(hwnd).as_bool() {
                    return;
                }
                let down = GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0
                    || GetAsyncKeyState(VK_RBUTTON.0 as i32) < 0;
                // 松开后补一帧，让拖放状态及时复位。
                if was_down && !down {
                    ctx.request_repaint();
                }
                was_down = down;
                let passive = GetWindowLongPtrW(hwnd, GWL_EXSTYLE)
                    & WS_EX_TRANSPARENT.0 as isize
                    != 0;
                let wake = *wake.lock().unwrap_or_else(|e| e.into_inner());
                let mut cursor = POINT::default();
                if (down || passive || wake.pill_edge.is_some() || wake.outside_hover_cursor.is_some())
                    && GetCursorPos(&mut cursor).is_err()
                {
                    continue;
                }
                if wake
                    .outside_hover_cursor
                    .is_some_and(|last| last != (cursor.x, cursor.y))
                {
                    ctx.request_repaint_of(egui::ViewportId::ROOT);
                }
                let over_pill_edge = !down && wake.pill_edge_contains(cursor);
                if over_pill_edge && !was_over_pill_edge {
                    ctx.request_repaint_of(egui::ViewportId::ROOT);
                }
                was_over_pill_edge = over_pill_edge;
                if !down && !passive {
                    last_hover = None;
                    continue;
                }
                let mut rect = RECT::default();
                if GetWindowRect(hwnd, &mut rect).is_err() {
                    continue;
                }
                if down {
                    if let Some(bounds) = wake.canvas {
                        rect = bounds;
                    }
                } else {
                    let pos = (cursor.x - rect.left, cursor.y - rect.top);
                    if last_hover.replace(pos) == Some(pos) {
                        continue;
                    }
                    let mut bounds = RECT::default();
                    windows::Win32::Graphics::Gdi::GetWindowRgnBox(hwnd, &mut bounds);
                    if pos.0 < bounds.left
                        || pos.0 >= bounds.right
                        || pos.1 < bounds.top
                        || pos.1 >= bounds.bottom
                    {
                        continue;
                    }
                }
                if cursor.x >= rect.left
                    && cursor.x < rect.right
                    && cursor.y >= rect.top
                    && cursor.y < rect.bottom
                {
                    ctx.request_repaint();
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_capture_requires_movement_and_entry_and_resets_after_release() {
        let mut capture = DragCapture::default();
        let zone = Some((110, 0, 530, 120));
        assert!(!capture.update(true, Some((90, 50)), zone, (3, 3)));
        assert!(!capture.update(true, Some((92, 50)), zone, (3, 3)));
        assert!(capture.update(true, Some((130, 50)), zone, (3, 3)));
        assert!(!capture.update(false, Some((130, 50)), zone, (3, 3)));
        assert!(!capture.update(true, Some((130, 50)), zone, (3, 3)));
    }

    #[test]
    fn pill_edge_uses_physical_pixels_and_rejects_side_docks() {
        let hit = Rect::from_min_max(egui::pos2(200.0, 0.0), egui::pos2(400.0, 40.0));
        let edge = collapsed_pill_edge(hit, 2.0, Dock::Top, 8.0).unwrap();
        assert_eq!((edge.left, edge.top, edge.right, edge.bottom), (400, 0, 800, 16));
        assert!(collapsed_pill_edge(hit, 2.0, Dock::Left, 8.0).is_none());
    }
}
