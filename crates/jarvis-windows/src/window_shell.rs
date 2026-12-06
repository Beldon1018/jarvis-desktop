//! 无边框置顶窗口的 Win32 样式兜底与 GPU 透明兼容判定。

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, GWL_STYLE, HWND_TOPMOST,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WS_CAPTION, WS_EX_ACCEPTFILES,
    WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_MAXIMIZEBOX,
    WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};


/// 图形上下文和原生样式就绪后重新启用逐像素合成；不能只依赖创建 HWND 时的请求。
pub fn enable_alpha_composition(hwnd: HWND) -> windows::core::Result<()> {
    #[cfg(feature = "sdk-material")]
    if eframe::egui_wgpu::winit::direct_composition_active(hwnd.0 as isize) {
        return Ok(());
    }
    use windows::Win32::Graphics::Dwm::{
        DwmEnableBlurBehindWindow, DWM_BLURBEHIND, DWM_BB_BLURREGION, DWM_BB_ENABLE,
    };
    use windows::Win32::Graphics::Gdi::{CreateRectRgn, DeleteObject};
    unsafe {
        let region = CreateRectRgn(0, 0, -1, -1);
        if region.0.is_null() {
            return Err(windows::core::Error::from_win32());
        }
        let blur = DWM_BLURBEHIND {
            dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION,
            fEnable: true.into(),
            hRgnBlur: region,
            ..Default::default()
        };
        let result = DwmEnableBlurBehindWindow(hwnd, &blur);
        let _ = DeleteObject(region);
        result
    }
}

/// winit 会在显示/改属性时重写窗口样式，所以每帧按需兜一次底。
pub unsafe fn apply_style(hwnd: HWND, editing: bool, raise: bool) {
    let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
    let want = (style | WS_POPUP.0 as isize)
        & !((WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0)
            as isize);
    let mut frame_changed = false;
    if want != style {
        SetWindowLongPtrW(hwnd, GWL_STYLE, want);
        frame_changed = true;
    }
    let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
    // 保留透明交换链创建时的位；去掉任务栏/拖放样式，置顶由 SetWindowPos 管理。
    let mut want_ex = (ex | WS_EX_TOOLWINDOW.0 as isize)
        & !(WS_EX_APPWINDOW.0 as isize)
        & !(WS_EX_ACCEPTFILES.0 as isize);
    if editing {
        want_ex &= !(WS_EX_NOACTIVATE.0 as isize);
    } else {
        want_ex |= WS_EX_NOACTIVATE.0 as isize;
    }
    if want_ex != ex {
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, want_ex);
    }
    let topmost = ex & WS_EX_TOPMOST.0 as isize != 0;
    if frame_changed || !topmost || raise {
        let mut flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        // 输入状态只切换激活权限，避免重画无边框窗口的非客户区。
        if frame_changed {
            flags |= SWP_FRAMECHANGED;
        }
        let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
    }
}


/// 只识别同屏顶部的宽条窗口，普通弹窗、全屏窗口和其他屏幕不触发抬高。
pub unsafe fn top_bar_above(
    hwnd: HWND,
    bounds: crate::window_bounds::PixelRect,
    target: Option<windows::Win32::Foundation::RECT>,
) -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{GetWindowRgnBox, NULLREGION};
    use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindow, GetWindowLongPtrW, GetWindowRect, IsWindowVisible, GWL_EXSTYLE, GW_HWNDPREV,
        WS_EX_LAYERED, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    };

    let mut island = RECT::default();
    if !IsWindowVisible(hwnd).as_bool() || GetWindowRect(hwnd, &mut island).is_err() {
        return false;
    }
    if let Some(target) = target {
        if GetWindowRgnBox(hwnd, &mut RECT::default()) == NULLREGION {
            return false;
        }
        island.left = island.left.max(target.left);
        island.top = island.top.max(target.top);
        island.right = island.right.min(target.right);
        island.bottom = island.bottom.min(target.bottom);
        if island.left >= island.right || island.top >= island.bottom {
            return false;
        }
    }
    let mut current = hwnd;
    let click_through = (WS_EX_LAYERED | WS_EX_TRANSPARENT).0 as isize;
    while let Ok(previous) = GetWindow(current, GW_HWNDPREV) {
        current = previous;
        let style = GetWindowLongPtrW(current, GWL_EXSTYLE);
        if style & WS_EX_TOPMOST.0 as isize == 0
            || style & click_through == click_through
            || !IsWindowVisible(current).as_bool()
            || !IsWindowEnabled(current).as_bool()
        {
            continue;
        }
        let mut bar = RECT::default();
        if GetWindowRect(current, &mut bar).is_ok()
            && bar.top <= bounds.top
            && bar.bottom > bounds.top
            && bar.bottom - bar.top <= (bounds.bottom - bounds.top) / 8
            && bar.right - bar.left >= (bounds.right - bounds.left) / 2
            && bar.left < island.right
            && bar.right > island.left
            && bar.top < island.bottom
            && bar.bottom > island.top
        {
            return true;
        }
    }
    false
}

/// 交给系统的画面可能没有透明通道（DX12、Vulkan、部分 AMD 驱动）。
/// 这些路径需要改用分层窗口或轮廓兜底，不能直接信任交换链 alpha。
pub fn surface_needs_outline_clip(
    backend: Option<eframe::wgpu::Backend>,
    vendor: &str,
    renderer: &str,
) -> bool {
    use eframe::wgpu::Backend;
    if matches!(backend, Some(Backend::Dx12 | Backend::Vulkan)) {
        return true;
    }
    if renderer.to_ascii_lowercase().contains("radeon") {
        return true;
    }
    [vendor, renderer].into_iter().any(|name| {
        let name = name.to_ascii_lowercase();
        name.contains("advanced micro devices")
            || name
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|word| matches!(word, "amd" | "ati"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_opaque_surfaces_need_outline_or_layered_fallback() {
        for (backend, vendor, renderer) in [
            (Some(eframe::wgpu::Backend::Dx12), "", ""),
            (Some(eframe::wgpu::Backend::Vulkan), "", ""),
            (None, "ATI Technologies Inc.", "AMD Radeon RX 6750 GRE 12GB"),
            (None, "Advanced Micro Devices, Inc.", "Radeon RX 7900 XT"),
        ] {
            assert!(surface_needs_outline_clip(backend, vendor, renderer));
        }
        assert!(!surface_needs_outline_clip(
            Some(eframe::wgpu::Backend::Gl),
            "Apple",
            "Apple M2"
        ));
    }
}
