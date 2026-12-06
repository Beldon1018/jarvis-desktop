//! Win32 显示器枚举与精确刷新率解析。

use jarvis_platform::display::DisplayRect;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowsDisplay {
    pub id: String,
    pub device_number: String,
    pub device_name: String,
    pub bounds: DisplayRect,
    pub work_area: DisplayRect,
    /// 本屏底边注册的自动隐藏栏窗口句柄，0 表示没有。
    pub auto_bottom: usize,
    pub primary: bool,
    pub dpi: u32,
    pub refresh_millihertz: u32,
}

#[cfg(windows)]
thread_local! {
    static REFRESH_RATES: std::cell::RefCell<Option<Vec<([u16; 32], u32)>>> = const { std::cell::RefCell::new(None) };
}

#[cfg(windows)]
pub fn invalidate_refresh_rates() {
    REFRESH_RATES.with_borrow_mut(|rates| *rates = None);
}

#[cfg(any(windows, test))]
fn current_rate(precise: Option<u32>, mode_hz: u32) -> u32 {
    // 部分驱动切换刷新率时不会广播分辨率变化，周期检查仍以当前模式为准。
    let nominal = mode_hz.saturating_mul(1000);
    precise
        .filter(|mhz| mode_hz <= 1 || mhz.abs_diff(nominal) <= 1000)
        .unwrap_or(nominal)
}

#[cfg(windows)]
fn active_refresh_rates() -> Vec<([u16; 32], u32)> {
    use windows_sys::Win32::{Devices::Display::*, Foundation::ERROR_SUCCESS};
    // DEVMODE 只有整数 Hz。活动显示路径能区分 59.94/60、143.97/144 等模式。
    unsafe {
        let (mut path_count, mut mode_count) = (0, 0);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
            != ERROR_SUCCESS
        {
            return Vec::new();
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        if QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut path_count,
            paths.as_mut_ptr(),
            &mut mode_count,
            modes.as_mut_ptr(),
            std::ptr::null_mut(),
        ) != ERROR_SUCCESS
        {
            return Vec::new();
        }
        paths[..path_count as usize]
            .iter()
            .filter_map(|path| {
                let rate = path.targetInfo.refreshRate;
                let denominator = u64::from(rate.Denominator);
                let mhz = u32::try_from(
                    (u64::from(rate.Numerator) * 1000 + denominator / 2)
                        .checked_div(denominator)?,
                )
                .ok()?;
                if mhz <= 1000 {
                    return None;
                }
                let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
                source.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                    size: std::mem::size_of_val(&source) as u32,
                    adapterId: path.sourceInfo.adapterId,
                    id: path.sourceInfo.id,
                };
                (DisplayConfigGetDeviceInfo(&mut source.header) == 0)
                    .then_some((source.viewGdiDeviceName, mhz))
            })
            .collect()
    }
}

#[cfg(windows)]
pub fn connected() -> Vec<WindowsDisplay> {
    use windows::{
        core::PCWSTR,
        Win32::{
            Foundation::{BOOL, LPARAM, RECT},
            Graphics::Gdi::*,
            UI::WindowsAndMessaging::EDD_GET_DEVICE_INTERFACE_NAME,
        },
    };
    fn text(value: &[u16]) -> String {
        String::from_utf16_lossy(
            &value[..value.iter().position(|c| *c == 0).unwrap_or(value.len())],
        )
    }
    unsafe extern "system" fn collect(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(monitor, &mut info.monitorInfo).as_bool() {
            let device = text(&info.szDevice);
            let mut details = DISPLAY_DEVICEW {
                cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            let found = EnumDisplayDevicesW(
                PCWSTR(info.szDevice.as_ptr()),
                0,
                &mut details,
                EDD_GET_DEVICE_INTERFACE_NAME,
            )
            .as_bool();
            let stable_id = if found {
                text(&details.DeviceID)
            } else {
                String::new()
            };
            let name = if found {
                text(&details.DeviceString)
            } else {
                String::new()
            };
            let number = device.trim_start_matches(r"\\.\DISPLAY").to_string();
            let r = info.monitorInfo.rcMonitor;
            let primary = info.monitorInfo.dwFlags & 1 != 0;
            use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
            let (mut dpi, mut dpi_y) = (96, 96);
            if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y).is_err()
                || dpi == 0
            {
                dpi = 96;
            }
            use windows::Win32::UI::Shell::{
                SHAppBarMessage, ABE_BOTTOM, ABM_GETAUTOHIDEBAREX, APPBARDATA,
            };
            let mut bar = APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                uEdge: ABE_BOTTOM,
                rc: r,
                ..Default::default()
            };
            let auto_bottom = SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &mut bar);
            let work = info.monitorInfo.rcWork;
            let precise = REFRESH_RATES.with_borrow_mut(|cache| {
                cache
                    .get_or_insert_with(active_refresh_rates)
                    .iter()
                    .find(|(name, _)| *name == info.szDevice)
                    .map(|entry| entry.1)
            });
            let mut mode = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            let mode_hz = if EnumDisplaySettingsW(
                PCWSTR(info.szDevice.as_ptr()),
                ENUM_CURRENT_SETTINGS,
                &mut mode,
            )
            .as_bool()
            {
                mode.dmDisplayFrequency
            } else {
                0
            };
            let refresh_millihertz = current_rate(precise, mode_hz);
            let displays = &mut *(data.0 as *mut Vec<WindowsDisplay>);
            displays.push(WindowsDisplay {
                id: if stable_id.is_empty() {
                    device
                } else {
                    stable_id
                },
                device_number: number,
                device_name: name,
                bounds: DisplayRect {
                    left: r.left,
                    top: r.top,
                    right: r.right,
                    bottom: r.bottom,
                },
                work_area: DisplayRect {
                    left: work.left,
                    top: work.top,
                    right: work.right,
                    bottom: work.bottom,
                },
                auto_bottom,
                primary,
                dpi,
                refresh_millihertz,
            });
        }
        BOOL(1)
    }
    let mut displays: Vec<WindowsDisplay> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(collect),
            LPARAM(&mut displays as *mut Vec<WindowsDisplay> as isize),
        );
    }
    displays.sort_by(|a, b| a.device_number.cmp(&b.device_number));
    displays
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_rate_prefers_precise_mode_when_consistent() {
        assert_eq!(current_rate(Some(59_940), 59), 59_940);
        assert_eq!(current_rate(Some(59_940), 144), 144_000);
        assert_eq!(current_rate(Some(143_970), 0), 143_970);
        assert_eq!(current_rate(None, 120), 120_000);
    }
}
