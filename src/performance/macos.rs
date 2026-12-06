//! macOS 性能采样：CPU、逐核、内存、网络、磁盘、分区和程序排行。

use super::{Process, Reading, Volume, LIST_LEN};
use regex::Regex;
use std::collections::HashMap;
use std::process::Command;
use std::time::Instant;
use sysinfo::{
    CpuRefreshKind, Disks, MemoryRefreshKind, Networks, ProcessesToUpdate, RefreshKind, System,
};

pub(super) struct Sampler {
    system: System,
    networks: Networks,
    disks: Disks,
    net_at: Option<Instant>,
    net_total: Option<[u64; 2]>,
    disk_at: Option<Instant>,
    gpu_name: Option<String>,
    gpu_vram_total: Option<u64>,
}

impl Sampler {
    pub fn read_requested(
        &mut self,
        now: Instant,
        detail: bool,
        _temperature: bool,
        _power: u16,
    ) -> Reading {
        let mut reading = Reading::default();
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        reading.cpu = Some(self.system.global_cpu_usage());
        reading.cores = self
            .system
            .cpus()
            .iter()
            .map(|cpu| cpu.cpu_usage())
            .collect();
        reading.cpu_mhz = self
            .system
            .cpus()
            .iter()
            .map(|cpu| cpu.frequency() as f32)
            .reduce(f32::max)
            .filter(|mhz| *mhz > 0.0);
        reading.gpu_name = self.gpu_name.clone().unwrap_or_default();
        if let Some(stats) = gpu_stats() {
            reading.gpu = stats.utilization;
            reading.gpu_temp = stats.temperature_c;
            reading.gpu_watts = stats.power_w;
            reading.gpu_power_kind = reading.gpu_watts.map(|_| super::GpuPowerKind::Board);
            let total = self.gpu_vram_total.or(stats.vram_total);
            reading.video_memory = stats.vram_used.zip(total);
        }
        reading.memory = Some((self.system.used_memory(), self.system.total_memory()));
        let free = self.system.free_memory();
        let available = self.system.available_memory();
        reading.memory_free = Some(free);
        reading.memory_cache = Some(available.saturating_sub(free));

        self.networks.refresh(true);
        let totals = self
            .networks
            .list()
            .values()
            .fold([0u64; 2], |mut total, data| {
                total[0] = total[0].saturating_add(data.total_received());
                total[1] = total[1].saturating_add(data.total_transmitted());
                total
            });
        if let Some((at, previous)) = self.net_at.zip(self.net_total) {
            let secs = now.duration_since(at).as_secs_f64();
            if (0.0..=5.0).contains(&secs) && secs > 0.0 {
                reading.network = [
                    Some(totals[0].saturating_sub(previous[0]) as f32 / secs as f32),
                    Some(totals[1].saturating_sub(previous[1]) as f32 / secs as f32),
                ];
            }
        }
        reading.net_total = Some(totals);
        self.net_at = Some(now);
        self.net_total = Some(totals);

        self.disks.refresh(true);
        let mut read = 0.0;
        let mut write = 0.0;
        let disk_secs = self
            .disk_at
            .map(|at| now.duration_since(at).as_secs_f64())
            .filter(|secs| (0.0..=5.0).contains(secs))
            .unwrap_or(1.0);
        let mut volumes = Vec::new();
        for disk in self.disks.list() {
            let usage = disk.usage();
            read += usage.read_bytes as f32 / disk_secs as f32;
            write += usage.written_bytes as f32 / disk_secs as f32;
            let total = disk.total_space();
            let available = disk.available_space();
            volumes.push(Volume {
                letter: disk
                    .mount_point()
                    .to_string_lossy()
                    .chars()
                    .next()
                    .unwrap_or('/'),
                used: total.saturating_sub(available),
                total,
            });
        }
        reading.disk = [Some(read), Some(write)];
        self.disk_at = Some(now);
        volumes.sort_by(|a, b| b.total.cmp(&a.total));
        volumes.dedup_by_key(|volume| volume.letter);
        reading.volumes = volumes;

        if detail {
            self.system.refresh_processes(ProcessesToUpdate::All, true);
            let cores = reading.cores.len().max(1) as f32;
            let mut programs: HashMap<String, Process> = HashMap::new();
            let mut biggest: HashMap<String, u64> = HashMap::new();
            for process in self.system.processes().values() {
                let name = process.name().to_string_lossy().to_string();
                if name.is_empty() {
                    continue;
                }
                let entry = programs.entry(name.clone()).or_insert_with(|| Process {
                    name: name.clone(),
                    ..Default::default()
                });
                let cpu = (process.cpu_usage() / cores).clamp(0.0, 100.0);
                let disk = process.disk_usage();
                entry.cpu += cpu;
                entry.io += (disk.read_bytes + disk.written_bytes) as f32;
                let memory = process.memory();
                entry.memory = entry.memory.saturating_add(memory);
                if entry.pid == 0 || memory > biggest.get(&name).copied().unwrap_or(0) {
                    entry.pid = process.pid().as_u32() as usize;
                    biggest.insert(name.clone(), memory);
                }
            }
            let mut programs: Vec<_> = programs.into_values().collect();
            programs.sort_by(|a, b| b.memory.cmp(&a.memory));
            reading.by_memory = programs.iter().take(LIST_LEN).cloned().collect();
            programs.sort_by(|a, b| b.cpu.total_cmp(&a.cpu));
            reading.by_cpu = programs
                .iter()
                .take(LIST_LEN)
                .filter(|program| program.cpu > 0.0)
                .cloned()
                .collect();
            programs.sort_by(|a, b| b.io.total_cmp(&a.io));
            reading.by_io = programs
                .iter()
                .take(5)
                .filter(|program| program.io > 0.0)
                .cloned()
                .collect();
        }
        reading
    }
}

impl Sampler {
    fn initialize(&mut self) {
        self.system = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::everything())
                .with_memory(MemoryRefreshKind::everything()),
        );
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.networks = Networks::new_with_refreshed_list();
        self.disks = Disks::new_with_refreshed_list();
        if let Some((name, vram)) = gpu_info() {
            self.gpu_name = Some(name);
            self.gpu_vram_total = vram;
        }
    }
}

impl Default for Sampler {
    fn default() -> Self {
        let mut sampler = Self {
            system: System::new(),
            networks: Networks::new(),
            disks: Disks::new(),
            net_at: None,
            net_total: None,
            disk_at: None,
            gpu_name: None,
            gpu_vram_total: None,
        };
        sampler.initialize();
        sampler
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct GpuStats {
    utilization: Option<f32>,
    vram_used: Option<u64>,
    vram_total: Option<u64>,
    temperature_c: Option<f32>,
    power_w: Option<f32>,
}

fn number(text: &str, key: &str) -> Option<f32> {
    let pattern = format!(r#""{}"=([0-9]+(?:\.[0-9]+)?)"#, regex::escape(key));
    Regex::new(&pattern)
        .ok()?
        .captures(text)?
        .get(1)?
        .as_str()
        .parse()
        .ok()
}

fn integer(text: &str, key: &str) -> Option<u64> {
    number(text, key).map(|value| value as u64)
}

fn gpu_stats() -> Option<GpuStats> {
    let output = Command::new("/usr/sbin/ioreg")
        .args([
            "-r",
            "-c",
            "IOAccelerator",
            "-d",
            "1",
            "-k",
            "PerformanceStatistics",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let used = integer(&text, "inUseVidMemoryBytes");
    let free = integer(&text, "vramFreeBytes");
    Some(GpuStats {
        utilization: number(&text, "Device Utilization %")
            .or_else(|| number(&text, "GPU Activity(%)")),
        vram_used: used,
        vram_total: used.zip(free).map(|(used, free)| used.saturating_add(free)),
        temperature_c: number(&text, "Temperature(C)"),
        power_w: number(&text, "Total Power(W)"),
    })
}

fn gpu_info() -> Option<(String, Option<u64>)> {
    let output = Command::new("/usr/sbin/system_profiler")
        .args(["SPDisplaysDataType", "-json"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    let gpu = value.get("SPDisplaysDataType")?.as_array()?.first()?;
    let name = gpu
        .get("sppci_model")
        .and_then(serde_json::Value::as_str)
        .or_else(|| gpu.get("_name").and_then(serde_json::Value::as_str))?
        .to_string();
    let vram = gpu
        .get("spdisplays_vram")
        .and_then(serde_json::Value::as_str)
        .and_then(parse_size);
    Some((name, vram))
}

fn parse_size(text: &str) -> Option<u64> {
    let mut parts = text.split_whitespace();
    let value = parts.next()?.parse::<f64>().ok()?;
    let unit = parts.next()?.to_ascii_uppercase();
    let factor = match unit.as_str() {
        "KB" => 1024.0,
        "MB" => 1024.0 * 1024.0,
        "GB" => 1024.0 * 1024.0 * 1024.0,
        "TB" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((value * factor) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[test]
    fn parses_ioaccelerator_and_vram_strings() {
        let text = r#"{"Device Utilization %"=12,"GPU Activity(%)"=6,"inUseVidMemoryBytes"=1094287360,"vramFreeBytes"=150102016,"Temperature(C)"=57,"Total Power(W)"=21}"#;
        assert_eq!(number(text, "Device Utilization %"), Some(12.0));
        assert_eq!(number(text, "Temperature(C)"), Some(57.0));
        assert_eq!(integer(text, "inUseVidMemoryBytes"), Some(1094287360));
        assert_eq!(parse_size("8 GB"), Some(8 * 1024 * 1024 * 1024));
        assert_eq!(parse_size("1536 MB"), Some(1536 * 1024 * 1024));
    }

    #[test]
    fn reads_real_cpu_memory_and_core_data() {
        let mut sampler = Sampler::default();
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        let reading = sampler.read_requested(Instant::now(), false, false, 0);
        assert!(reading.cpu.is_some());
        assert!(reading.memory.is_some_and(|(_, total)| total > 0));
        assert!(!reading.cores.is_empty());
    }
}
