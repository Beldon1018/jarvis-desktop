//! Windows 电源状态读取。

#[cfg(windows)]
pub fn read() -> (Option<u8>, bool) {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut status = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut status) }.is_ok() {
        let percent = if status.BatteryLifePercent == 255 {
            None
        } else {
            Some(status.BatteryLifePercent)
        };
        (percent, status.ACLineStatus == 1)
    } else {
        (None, false)
    }
}
