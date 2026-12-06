//! macOS 蓝牙快照：由 `jarvis-macos` 读取系统数据，根模块只做兼容类型转换。

use super::{AirPodsBattery,BatteryReading,BatterySource,Device,DeviceKind};
use jarvis_platform::wireless::{BatteryPart, WirelessKind, WirelessSnapshot};
use std::time::Instant;

fn device_kind(kind: WirelessKind, name: &str) -> DeviceKind {
    use DeviceKind::*;
    match kind {
        WirelessKind::Headphones => Headphones,
        WirelessKind::Earbuds => Earbuds,
        WirelessKind::EarbudsStem => EarbudsStem,
        WirelessKind::EarbudsStemTips => EarbudsStemTips,
        WirelessKind::OpenEar => OpenEar,
        WirelessKind::Bone => Bone,
        WirelessKind::HearingAid => HearingAid,
        WirelessKind::Speaker => Speaker,
        WirelessKind::Mic => Mic,
        WirelessKind::Keyboard => Keyboard,
        WirelessKind::Mouse => Mouse,
        WirelessKind::Trackpad => Trackpad,
        WirelessKind::Pen => Pen,
        WirelessKind::Presenter => Presenter,
        WirelessKind::Remote => Remote,
        WirelessKind::Gamepad => Gamepad,
        WirelessKind::JoyCon => JoyCon,
        WirelessKind::Phone => Phone,
        WirelessKind::Tablet => Tablet,
        WirelessKind::Watch => Watch,
        WirelessKind::Band => Band,
        WirelessKind::Health => Health,
        WirelessKind::Receiver24G => Receiver24G,
        WirelessKind::Other => super::device_kind(name, false, None),
    }
}

fn localized_name(name: &str) -> String {
    match name {
        "AirPods Max" => crate::tr!("AirPods Max", "AirPods Max").into(),
        "AirPods Pro" => crate::tr!("AirPods Pro", "AirPods Pro").into(),
        "AirPods (3rd generation)" => crate::tr!("AirPods（第 3 代）", "AirPods (3rd generation)").into(),
        "AirPods (2nd generation)" => crate::tr!("AirPods（第 2 代）", "AirPods (2nd generation)").into(),
        "AirPods (1st generation)" => crate::tr!("AirPods（第 1 代）", "AirPods (1st generation)").into(),
        _ => name.to_string(),
    }
}

fn reading(part: &BatteryPart, now: Instant) -> Option<BatteryReading> {
    Some(BatteryReading {
        percent: part.percent?,
        source: BatterySource::AirPods,
        observed: now,
        value_since: now,
        charging: part.charging,
        approximate: part.approximate,
    })
}

fn convert(snapshot: WirelessSnapshot, now: Instant) -> Device {
    let name = localized_name(&snapshot.name);
    let find = |id: &str| snapshot.parts.iter().find(|part| part.id == id);
    let left = find("left").and_then(|part| reading(part, now));
    let right = find("right").and_then(|part| reading(part, now));
    let case = find("case").and_then(|part| reading(part, now));
    let headset = find("headset").and_then(|part| reading(part, now));
    let airpods = (!snapshot.parts.is_empty()).then(|| AirPodsBattery {
        left: left.clone(),
        right: right.clone(),
        case: case.clone(),
        headset: headset.clone(),
    });
    let main = snapshot.battery.as_ref().and_then(|part| reading(part, now));
    let battery = main.as_ref().map(|reading| reading.percent);
    Device {
        id: snapshot.id,
        name,
        battery,
        kind: device_kind(snapshot.kind, &snapshot.name),
        reading: main,
        connected: snapshot.connected,
        airpods_supported: airpods.is_some(),
        airpods,
        ..Device::default()
    }
}

pub(super) fn snapshot() -> Vec<Device> {
    let now = Instant::now();
    jarvis_macos::wireless::snapshot()
        .into_iter()
        .map(|device| convert(device, now))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use jarvis_platform::wireless::BatteryPart;

    #[test]
    fn platform_snapshot_maps_all_airpods_parts() {
        let snapshot = WirelessSnapshot {
            id: "airpods".into(),
            name: "AirPods Pro".into(),
            kind: WirelessKind::EarbudsStemTips,
            connected: true,
            battery: Some(BatteryPart {
                id: "main".into(),
                label: "main".into(),
                percent: Some(94),
                charging: None,
                approximate: false,
            }),
            parts: ["left", "right", "case"]
                .into_iter()
                .zip([100, 94, 28])
                .map(|(id, percent)| BatteryPart {
                    id: id.into(),
                    label: id.into(),
                    percent: Some(percent),
                    charging: None,
                    approximate: false,
                })
                .collect(),
        };
        let device = convert(snapshot, Instant::now());
        assert_eq!(device.kind, DeviceKind::EarbudsStemTips);
        assert_eq!(device.battery, Some(94));
        let parts = device.airpods.unwrap();
        assert_eq!(parts.left.unwrap().percent, 100);
        assert_eq!(parts.right.unwrap().percent, 94);
        assert_eq!(parts.case.unwrap().percent, 28);
    }
}
