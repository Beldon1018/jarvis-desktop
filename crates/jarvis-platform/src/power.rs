//! 电源与系统负载协议。

use crate::PlatformError;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PowerSnapshot {
    pub battery_percent: Option<u8>,
    pub charging: bool,
    pub on_ac: bool,
}

pub trait PowerProvider: Send + Sync {
    fn snapshot(&self) -> Result<PowerSnapshot, PlatformError>;
}
