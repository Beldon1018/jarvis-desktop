//! 蓝牙与无线设备快照协议。

use crate::PlatformError;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WirelessKind {
    Headphones,
    Earbuds,
    EarbudsStem,
    EarbudsStemTips,
    OpenEar,
    Bone,
    HearingAid,
    Speaker,
    Mic,
    Keyboard,
    Mouse,
    Trackpad,
    Pen,
    Presenter,
    Remote,
    Gamepad,
    JoyCon,
    Phone,
    Tablet,
    Watch,
    Band,
    Health,
    Receiver24G,
    #[default]
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatteryPart {
    pub id: String,
    pub label: String,
    pub percent: Option<u8>,
    pub charging: Option<bool>,
    pub approximate: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WirelessSnapshot {
    pub id: String,
    pub name: String,
    pub kind: WirelessKind,
    pub connected: bool,
    pub battery: Option<BatteryPart>,
    pub parts: Vec<BatteryPart>,
}

pub trait WirelessProvider: Send + Sync {
    fn devices(&self) -> Result<Vec<WirelessSnapshot>, PlatformError>;
}
