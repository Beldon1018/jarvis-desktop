//! macOS 蓝牙与 AirPods 电量适配器。
//!
//! 读取 `system_profiler SPBluetoothDataType -json`，把左右耳和充电盒拆成独立部件。

use jarvis_platform::wireless::{BatteryPart, WirelessKind, WirelessProvider, WirelessSnapshot};
use jarvis_platform::PlatformError;

pub struct SystemWireless;

impl WirelessProvider for SystemWireless {
    fn devices(&self) -> Result<Vec<WirelessSnapshot>, PlatformError> {
        Ok(snapshot())
    }
}

pub fn snapshot() -> Vec<WirelessSnapshot> {
    let output = std::process::Command::new("/usr/sbin/system_profiler")
        .args(["SPBluetoothDataType", "-json"])
        .output()
        .ok();
    let Some(output) = output.filter(|output| output.status.success()) else {
        return Vec::new();
    };
    serde_json::from_slice::<serde_json::Value>(&output.stdout)
        .ok()
        .map(|value| parse(&value))
        .unwrap_or_default()
}

fn percent(value: Option<&serde_json::Value>) -> Option<u8> {
    let value = value?;
    let text = match value {
        serde_json::Value::String(text) => text.trim().trim_end_matches('%').to_string(),
        serde_json::Value::Number(number) => number.to_string(),
        _ => return None,
    };
    text.parse::<f32>()
        .ok()
        .filter(|value| value.is_finite() && (0.0..=100.0).contains(value))
        .map(|value| value.round() as u8)
}

fn hex(value: Option<&serde_json::Value>) -> Option<u32> {
    let text = value?.as_str()?.trim();
    text.strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .and_then(|value| u32::from_str_radix(value, 16).ok())
        .or_else(|| text.parse().ok())
}

fn part(id: &str, percent: Option<u8>) -> Option<BatteryPart> {
    percent.map(|percent| BatteryPart {
        id: id.into(),
        label: id.into(),
        percent: Some(percent),
        charging: None,
        approximate: false,
    })
}

fn airpods_name(name: &str, vendor: Option<u32>, product: Option<u32>) -> String {
    if vendor != Some(0x004C) {
        return name.to_string();
    }
    match product {
        Some(0x200D) => "AirPods Max",
        Some(0x2024) => "AirPods Pro",
        Some(0x2014) => "AirPods (3rd generation)",
        Some(0x200F) => "AirPods (2nd generation)",
        Some(0x2002) => "AirPods (1st generation)",
        _ => name,
    }
    .to_string()
}

fn kind(name: &str, minor: &str) -> WirelessKind {
    let name = name.to_ascii_lowercase();
    let minor = minor.to_ascii_lowercase();
    if name.contains("airpods pro") {
        WirelessKind::EarbudsStemTips
    } else if name.contains("airpods max") || name.contains("headphone") || minor.contains("headphone") {
        WirelessKind::Headphones
    } else if name.contains("airpods") || minor.contains("earbud") {
        WirelessKind::EarbudsStem
    } else if name.contains("mouse") || minor.contains("mouse") {
        WirelessKind::Mouse
    } else if name.contains("keyboard") || minor.contains("keyboard") {
        WirelessKind::Keyboard
    } else if name.contains("trackpad") || minor.contains("trackpad") {
        WirelessKind::Trackpad
    } else if name.contains("watch") || minor.contains("watch") {
        WirelessKind::Watch
    } else if name.contains("speaker") || minor.contains("speaker") {
        WirelessKind::Speaker
    } else {
        WirelessKind::Other
    }
}

fn parse_device(name: &str, info: &serde_json::Value, connected: bool) -> Option<WirelessSnapshot> {
    let object = info.as_object()?;
    let get = |key: &str| object.get(key);
    let address = get("device_address")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let vendor = hex(get("device_vendorID"));
    let product = hex(get("device_productID"));
    let display_name = airpods_name(name, vendor, product);
    let minor = get("device_minorType")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let is_phone = display_name.to_lowercase().contains("ipad")
        || display_name.to_lowercase().contains("iphone")
        || minor.eq_ignore_ascii_case("phone");
    if is_phone {
        return None;
    }

    let parts: Vec<_> = [
        ("left", percent(get("device_batteryLevelLeft"))),
        ("right", percent(get("device_batteryLevelRight"))),
        ("case", percent(get("device_batteryLevelCase"))),
        ("headset", percent(get("device_batteryLevelMain"))),
    ]
    .into_iter()
    .filter_map(|(id, value)| part(id, value))
    .collect();
    let main_percent = parts
        .iter()
        .filter(|part| part.id != "case")
        .filter_map(|part| part.percent)
        .min()
        .or_else(|| parts.iter().filter_map(|part| part.percent).min());
    let battery = main_percent.map(|percent| BatteryPart {
        id: "main".into(),
        label: "main".into(),
        percent: Some(percent),
        charging: None,
        approximate: false,
    });
    let id = if address.is_empty() {
        format!("mac-bt:{display_name}")
    } else {
        format!("mac-bt:{address}")
    };
    Some(WirelessSnapshot {
        id,
        name: display_name.clone(),
        kind: kind(&display_name, minor),
        connected,
        battery,
        parts,
    })
}

pub fn parse(value: &serde_json::Value) -> Vec<WirelessSnapshot> {
    let mut devices = Vec::new();
    let Some(controllers) = value
        .get("SPBluetoothDataType")
        .and_then(serde_json::Value::as_array)
    else {
        return devices;
    };
    for controller in controllers {
        for (section, connected) in [("device_connected", true), ("device_not_connected", false)] {
            let Some(entries) = controller.get(section).and_then(serde_json::Value::as_array) else {
                continue;
            };
            for entry in entries {
                let Some(object) = entry.as_object() else {
                    continue;
                };
                for (name, info) in object {
                    if let Some(device) = parse_device(name, info, connected) {
                        devices.push(device);
                    }
                }
            }
        }
    }
    devices.sort_by(|a, b| {
        b.connected
            .cmp(&a.connected)
            .then_with(|| a.name.cmp(&b.name))
    });
    devices
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_airpods_component_battery_from_system_profiler() {
        let value = json!({"SPBluetoothDataType":[{
            "device_connected":[{"助听器":{
                "device_address":"28:2D:7F:CB:59:39",
                "device_batteryLevelCase":"28%",
                "device_batteryLevelLeft":"100%",
                "device_batteryLevelRight":"94%",
                "device_productID":"0x2024",
                "device_vendorID":"0x004C",
                "device_minorType":"Headphones"
            }}],
            "device_not_connected":[{"刘沛东的iPad":{"device_address":"50:23:A2:A2:C4:1C"}}]
        }]});
        let devices = parse(&value);
        assert_eq!(devices.len(), 1);
        let device = &devices[0];
        assert_eq!(device.name, "AirPods Pro");
        assert!(device.connected);
        assert_eq!(device.battery.as_ref().unwrap().percent, Some(94));
        assert_eq!(device.kind, WirelessKind::EarbudsStemTips);
        assert_eq!(device.parts.len(), 3);
        assert_eq!(device.parts[0].percent, Some(100));
        assert_eq!(device.parts[1].percent, Some(94));
        assert_eq!(device.parts[2].percent, Some(28));
    }
}
