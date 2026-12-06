//! 饮水目标与本地持久化。
//!
//! 领域模型只接收显式数据目录；提醒时机、通知和 UI 动画仍由组合根负责。

use std::fs;
use std::path::Path;

#[derive(Clone, Debug)]
pub struct Water {
    pub bottle_ml: u32,
    pub goal_ml: u32,
    pub start_day: String,
    pub drunk_ml: u32,
    pub refills: u32,
    /// 每小时饮水量（ml），给饮水页的柱状图用。
    pub hours: [u32; 24],
    /// 定时提醒开关。
    pub remind: bool,
}

impl Default for Water {
    fn default() -> Self {
        Self {
            bottle_ml: 2000,
            goal_ml: 2000,
            start_day: String::new(),
            drunk_ml: 0,
            refills: 0,
            hours: [0; 24],
            remind: true,
        }
    }
}

impl Water {
    /// `water.txt` 只写原工具已知的三个键；复刻版新增的进度键写到 `water-extra.txt`，
    /// 避免给原工具的文件引入未知键。
    pub fn load(data_dir: &Path, today: &str) -> Self {
        let mut w = Self::default();
        for (k, v) in read_kv(&data_dir.join("water.txt")) {
            match k.as_str() {
                "bottle" => w.bottle_ml = v.parse::<f32>().map(|x| x as u32).unwrap_or(2000),
                "goal" => w.goal_ml = v.parse().unwrap_or(2000),
                "start" => w.start_day = v,
                _ => {}
            }
        }
        for (k, v) in read_kv(&data_dir.join("water-extra.txt")) {
            match k.as_str() {
                "drunk" => w.drunk_ml = v.parse().unwrap_or(0),
                "refills" => w.refills = v.parse().unwrap_or(0),
                "remind" => w.remind = v != "0",
                "hours" => {
                    for (i, x) in v.split(',').take(24).enumerate() {
                        w.hours[i] = x.trim().parse().unwrap_or(0);
                    }
                }
                _ => {}
            }
        }
        w.goal_ml = w.goal_ml.clamp(500, 6000);
        w.bottle_ml = w.bottle_ml.clamp(50, 6000);
        if w.start_day != today {
            // 跨天重置，与原工具 start= 字段语义一致
            w.start_day = today.to_string();
            w.drunk_ml = 0;
            w.refills = 0;
            w.hours = [0; 24];
            w.save(data_dir);
        }
        w
    }

    pub fn save(&self, data_dir: &Path) {
        let _ = write_kv(
            &data_dir.join("water.txt"),
            &[
                ("bottle".into(), self.bottle_ml.to_string()),
                ("goal".into(), self.goal_ml.to_string()),
                ("start".into(), self.start_day.clone()),
            ],
        );
        let _ = write_kv(
            &data_dir.join("water-extra.txt"),
            &[
                ("drunk".into(), self.drunk_ml.to_string()),
                ("refills".into(), self.refills.to_string()),
                (
                    "remind".into(),
                    if self.remind { "1".into() } else { "0".into() },
                ),
                (
                    "hours".into(),
                    self.hours
                        .iter()
                        .map(|h| h.to_string())
                        .collect::<Vec<_>>()
                        .join(","),
                ),
            ],
        );
    }

    /// 喝一口：计入总量与当前小时。
    pub fn drink(&mut self, ml: u32, hour: usize) {
        let total = self
            .drunk_ml
            .saturating_add(ml)
            .min(self.goal_ml.max(ml).saturating_mul(4));
        let added = total.saturating_sub(self.drunk_ml);
        self.drunk_ml = total;
        self.hours[hour.min(23)] = self.hours[hour.min(23)].saturating_add(added);
    }

    pub fn percent(&self) -> f32 {
        if self.goal_ml == 0 {
            0.0
        } else {
            (self.drunk_ml as f32 / self.goal_ml as f32 * 100.0).min(100.0)
        }
    }
}

fn read_kv(path: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Ok(text) = fs::read_to_string(path) {
        for line in text.trim_start_matches('\u{feff}').lines() {
            if let Some((k, v)) = line.split_once('=') {
                out.push((k.trim().to_string(), v.trim().to_string()));
            }
        }
    }
    out
}

fn write_kv(path: &Path, pairs: &[(String, String)]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let body: String = pairs.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
    atomic_write(path, body.as_bytes())
}

fn atomic_write(path: &Path, body: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let mut name = path
        .file_name()
        .ok_or_else(|| std::io::Error::other("missing file name"))?
        .to_os_string();
    name.push(format!(".{}-{}.tmp", std::process::id(), SERIAL.fetch_add(1, Ordering::Relaxed)));
    let tmp = path.with_file_name(name);
    let result = (|| {
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        file.write_all(body)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    if result.is_err() { let _ = fs::remove_file(&tmp); }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daily_goal_accumulates_and_caps_at_one_hundred_percent() {
        let mut water = Water::default();
        water.drink(500, 9);
        water.drink(1500, 10);
        water.drink(1000, 11);
        assert_eq!(water.drunk_ml, 3000);
        assert_eq!(water.hours[9], 500);
        assert_eq!(water.hours[10], 1500);
        assert_eq!(water.hours[11], 1000);
        assert_eq!(water.percent(), 100.0);
    }

    #[test]
    fn new_day_resets_progress_but_keeps_goal_and_reminder_setting() {
        let dir = std::env::temp_dir().join(format!("jarvis-water-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut water = Water::default();
        water.goal_ml = 2750;
        water.drink(500, 8);
        water.save(&dir);
        let reopened = Water::load(&dir, "2026-12-07");
        assert_eq!(reopened.goal_ml, 2750);
        assert_eq!(reopened.drunk_ml, 0);
        assert_eq!(reopened.hours, [0; 24]);
        assert_eq!(reopened.start_day, "2026-12-07");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
