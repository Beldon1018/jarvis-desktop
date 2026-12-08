//! NSWindow 透明窗口与点击穿透适配。

use objc2::msg_send;
use objc2::runtime::AnyObject;
use raw_window_handle::RawWindowHandle;

/// 持有由 eframe 创建的 NSWindow 指针，不拥有窗口生命周期。
pub struct NativeWindow {
    window: *mut AnyObject,
    ignores_mouse: bool,
}

impl NativeWindow {
    /// 从原始 AppKit 窗口句柄配置透明无阴影窗口。
    pub fn configure(handle: RawWindowHandle) -> Option<Self> {
        let RawWindowHandle::AppKit(handle) = handle else {
            return None;
        };
        let view = handle.ns_view.as_ptr() as *mut AnyObject;
        if view.is_null() {
            return None;
        }
        let window: *mut AnyObject = unsafe { msg_send![view, window] };
        if window.is_null() {
            return None;
        }
        unsafe {
            let _: () = msg_send![window, setHasShadow: false];
            let _: () = msg_send![window, setOpaque: false];
            let clear: *mut AnyObject = msg_send![objc2::class!(NSColor), clearColor];
            if !clear.is_null() {
                let _: () = msg_send![window, setBackgroundColor: clear];
                // NSWindow 透明不代表 contentView 透明。交换链之外的 view 如果保留
                // 默认白色 layer，岛体四周会出现白边和整块白底。
                let _: () = msg_send![view, setWantsLayer: true];
                let layer: *mut AnyObject = msg_send![view, layer];
                if !layer.is_null() {
                    let _: () = msg_send![layer, setOpaque: false];
                }
            }
            // 透明留白默认忽略鼠标，由主循环根据命中区动态切换。
            let _: () = msg_send![window, setIgnoresMouseEvents: true];
        }
        Some(Self {
            window,
            ignores_mouse: true,
        })
    }

    pub fn ignores_mouse_events(&self) -> bool {
        self.ignores_mouse
    }

    pub fn set_ignores_mouse_events(&mut self, ignore: bool) {
        // winit/AppKit 可能在窗口激活或尺寸变化时重设该属性。缓存只用于
        // 读取当前期望值，不能阻止我们每帧把正确状态重新写回窗口。
        unsafe {
            let _: () = msg_send![self.window, setIgnoresMouseEvents: ignore];
        }
        self.ignores_mouse = ignore;
    }
}
