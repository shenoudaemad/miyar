//! Linux reader: everything comes from documented sysfs / hwmon interfaces.
//!
//! Interfaces used (all documented by the kernel):
//!   /sys/class/drm/cardN/device/{vendor,product_name,vbios_version,
//!       mem_info_vram_total,current_link_speed,max_link_speed,
//!       gpu_busy_percent,mem_busy_percent,power_dpm_force_performance_level,
//!       pp_dpm_sclk,pp_dpm_mclk,hwmon/hwmonM/*}
//!   Documentation/gpu/amdgpu/thermal.rst  (hwmon: temp1..3, power1_*, fan1_*)
//!   /sys/class/hwmon/hwmonN  (k10temp: tempN_input / tempN_label)
//!   /sys/devices/system/cpu/cpu0/cpufreq/*  and  .../cpu/amd_pstate/status
//!   /proc/cpuinfo, /proc/sys/kernel/osrelease, /etc/os-release

use crate::model::{GpuSample, Platform, Snapshot};
use std::fs;
use std::path::{Path, PathBuf};

fn read_str(p: &Path) -> Option<String> {
    fs::read_to_string(p).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn read_u64(p: &Path) -> Option<u64> {
    read_str(p)?.parse::<u64>().ok()
}

fn read_f64(p: &Path) -> Option<f64> {
    read_str(p)?.parse::<f64>().ok()
}

fn sub(p: &Path, name: &str) -> PathBuf {
    p.join(name)
}

/// "0: 500Mhz" / "1: 2300Mhz *" -> (level, mhz, active)
pub fn parse_dpm_table(text: &str) -> Vec<(u32, u64, bool)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let active = line.ends_with('*');
        let cleaned = line.trim_end_matches('*').trim();
        let (level_part, rest) = match cleaned.split_once(':') {
            Some(v) => v,
            None => continue,
        };
        let level = level_part.trim().parse::<u32>().unwrap_or(0);
        let digits: String = rest
            .trim()
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if let Ok(mhz) = digits.parse::<u64>() {
            out.push((level, mhz, active));
        }
    }
    out
}

fn dpm_current(levels: &[(u32, u64, bool)]) -> Option<u64> {
    levels.iter().find(|(_, _, a)| *a).map(|(_, m, _)| *m)
}

fn dpm_max(levels: &[(u32, u64, bool)]) -> Option<u64> {
    levels.iter().map(|(_, m, _)| *m).max()
}

/// Read temperatures from one hwmon directory using the labels the amdgpu and
/// k10temp drivers publish.
fn read_hwmon_temps(dir: &Path) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.starts_with("temp") || !name.ends_with("_input") {
                continue;
            }
            let idx = &name["temp".len()..name.len() - "_input".len()];
            let value = match read_f64(&e.path()) {
                Some(v) => v / 1000.0,
                None => continue,
            };
            let label = read_str(&sub(dir, &format!("temp{}_label", idx))).unwrap_or_default();
            out.push((label, value));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn pick_temp(temps: &[(String, f64)], needle: &str) -> Option<f64> {
    temps
        .iter()
        .find(|(label, _)| label.to_lowercase().contains(needle))
        .map(|(_, v)| *v)
}

pub fn collect(root: &Path) -> Snapshot {
    let mut snap = Snapshot::empty(Platform::Linux, &root.display().to_string());
    snap.kernel = read_str(&sub(root, "proc/sys/kernel/osrelease"));
    snap.os = read_str(&sub(root, "etc/os-release")).and_then(|text| {
        text.lines()
            .find(|l| l.starts_with("PRETTY_NAME="))
            .map(|l| l.trim_start_matches("PRETTY_NAME=").trim_matches('"').to_string())
    });
    snap.amdgpu_module_version = read_str(&sub(root, "sys/module/amdgpu/version"));

    // ---- GPUs ----------------------------------------------------------
    let drm = sub(root, "sys/class/drm");
    let mut cards: Vec<PathBuf> = Vec::new();
    if let Ok(entries) = fs::read_dir(&drm) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.starts_with("card") {
                continue;
            }
            let rest = &name["card".len()..];
            if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit()) {
                continue; // skip connectors such as card0-DP-1
            }
            cards.push(e.path());
        }
    }
    cards.sort();
    if cards.is_empty() {
        snap.notes.push(format!(
            "no DRM card in {} (no GPU driver bound, or a container/VM without device access)",
            drm.display()
        ));
    }

    for card in &cards {
        let device = sub(card, "device");
        let vendor = read_str(&sub(&device, "vendor")).unwrap_or_default();
        if !vendor.eq_ignore_ascii_case("0x1002") {
            snap.non_amd_gpus += 1;
            continue;
        }
        let mut gpu = GpuSample {
            card: card.file_name().unwrap_or_default().to_string_lossy().to_string(),
            ..Default::default()
        };
        gpu.name = read_str(&sub(&device, "product_name"));
        gpu.driver = Some("amdgpu".to_string());
        gpu.driver_version = snap.amdgpu_module_version.clone();
        gpu.vbios = read_str(&sub(&device, "vbios_version"));
        gpu.vram_total_bytes = read_u64(&sub(&device, "mem_info_vram_total"));
        gpu.gfx_busy_pct = read_f64(&sub(&device, "gpu_busy_percent"));
        gpu.mem_busy_pct = read_f64(&sub(&device, "mem_busy_percent"));
        gpu.perf_level = read_str(&sub(&device, "power_dpm_force_performance_level"));
        gpu.pcie_current = read_str(&sub(&device, "current_link_speed"));
        gpu.pcie_max = read_str(&sub(&device, "max_link_speed"));
        if let Some(uevent) = read_str(&sub(&device, "uevent")) {
            for line in uevent.lines() {
                if let Some(v) = line.strip_prefix("PCI_ID=") {
                    gpu.pci_id = Some(v.to_string());
                }
            }
        }
        if let Some(text) = read_str(&sub(&device, "pp_dpm_sclk")) {
            let levels = parse_dpm_table(&text);
            gpu.sclk_mhz = dpm_current(&levels);
            gpu.sclk_max_mhz = dpm_max(&levels);
        }
        if let Some(text) = read_str(&sub(&device, "pp_dpm_mclk")) {
            gpu.mclk_mhz = dpm_current(&parse_dpm_table(&text));
        }

        // hwmon: temperatures, power, fan
        let hwmon_root = sub(&device, "hwmon");
        if let Ok(entries) = fs::read_dir(&hwmon_root) {
            for e in entries.flatten() {
                let dir = e.path();
                if read_str(&sub(&dir, "name")).as_deref() != Some("amdgpu") {
                    continue;
                }
                let temps = read_hwmon_temps(&dir);
                gpu.temp_edge_c = pick_temp(&temps, "edge");
                gpu.temp_junction_c = pick_temp(&temps, "junction");
                gpu.temp_mem_c = pick_temp(&temps, "mem");
                if gpu.temp_edge_c.is_none() {
                    gpu.temp_edge_c = temps.first().map(|(_, v)| *v);
                }
                gpu.temp_crit_c = read_f64(&sub(&dir, "temp1_crit")).map(|v| v / 1000.0);
                let power_avg = read_f64(&sub(&dir, "power1_average"))
                    .or_else(|| read_f64(&sub(&dir, "power1_input")));
                gpu.power_avg_w = power_avg.map(|v| v / 1_000_000.0);
                gpu.power_cap_w = read_f64(&sub(&dir, "power1_cap")).map(|v| v / 1_000_000.0);
                gpu.power_cap_max_w =
                    read_f64(&sub(&dir, "power1_cap_max")).map(|v| v / 1_000_000.0);
                gpu.fan_rpm = read_u64(&sub(&dir, "fan1_input"));
                gpu.sensors_readable = !temps.is_empty() || gpu.power_avg_w.is_some();
            }
        }
        snap.gpus.push(gpu);
    }

    // ---- CPU -----------------------------------------------------------
    if let Some(cpuinfo) = read_str(&sub(root, "proc/cpuinfo")) {
        let mut threads = 0u32;
        for line in cpuinfo.lines() {
            if line.starts_with("processor") {
                threads += 1;
            }
            if let Some(v) = line.strip_prefix("model name") {
                if snap.cpu.model.is_none() {
                    snap.cpu.model = Some(v.trim().trim_start_matches(':').trim().to_string());
                }
            }
            if let Some(v) = line.strip_prefix("vendor_id") {
                if snap.cpu.vendor.is_none() {
                    snap.cpu.vendor = Some(v.trim().trim_start_matches(':').trim().to_string());
                }
            }
        }
        if threads > 0 {
            snap.cpu.threads = Some(threads);
        }
    }

    let hwmon = sub(root, "sys/class/hwmon");
    if let Ok(entries) = fs::read_dir(&hwmon) {
        for e in entries.flatten() {
            let dir = e.path();
            if read_str(&sub(&dir, "name")).as_deref() != Some("k10temp") {
                continue;
            }
            snap.cpu.thermal_driver_seen = true;
            for (label, value) in read_hwmon_temps(&dir) {
                let l = label.to_lowercase();
                if l.contains("tctl") || l.is_empty() {
                    if snap.cpu.tctl_c.is_none() {
                        snap.cpu.tctl_c = Some(value);
                    }
                } else if l.contains("tccd") || l.contains("tdie") {
                    snap.cpu.tccd_c.push(value);
                }
            }
        }
    }
    if !snap.cpu.thermal_driver_seen {
        snap.notes.push(
            "no k10temp hwmon device: the CPU temperature sensor is not exposed here \
             (common inside containers, or when the module is not loaded)"
                .to_string(),
        );
    }

    let cpufreq = sub(root, "sys/devices/system/cpu/cpu0/cpufreq");
    snap.cpu.scaling_driver = read_str(&sub(&cpufreq, "scaling_driver"));
    snap.cpu.governor = read_str(&sub(&cpufreq, "scaling_governor"));
    snap.cpu.cur_mhz = read_u64(&sub(&cpufreq, "scaling_cur_freq")).map(|khz| khz / 1000);
    snap.cpu.min_mhz = read_u64(&sub(&cpufreq, "cpuinfo_min_freq")).map(|khz| khz / 1000);
    snap.cpu.max_mhz = read_u64(&sub(&cpufreq, "cpuinfo_max_freq")).map(|khz| khz / 1000);
    snap.cpu.epp = read_str(&sub(&cpufreq, "energy_performance_preference"));
    snap.cpu.amd_pstate_status = read_str(&sub(root, "sys/devices/system/cpu/amd_pstate/status"));

    snap
}

/// One-line live view used by `miyar sensors --samples N`.
pub fn compact_line(snap: &Snapshot) -> String {
    let mut parts: Vec<String> = Vec::new();
    for g in &snap.gpus {
        let mut g_parts: Vec<String> = Vec::new();
        if let Some(v) = g.temp_junction_c.or(g.temp_edge_c) {
            g_parts.push(format!("{:.0}°C", v));
        }
        if let Some(v) = g.power_avg_w {
            g_parts.push(format!("{:.0}W", v));
        }
        if let Some(v) = g.sclk_mhz {
            g_parts.push(format!("{}MHz", v));
        }
        if let Some(v) = g.gfx_busy_pct {
            g_parts.push(format!("{:.0}%", v));
        }
        if let Some(v) = g.fan_rpm {
            g_parts.push(format!("{}rpm", v));
        }
        parts.push(format!("{} {}", g.card, g_parts.join(" ")));
    }
    if let Some(v) = snap.cpu.tctl_c {
        parts.push(format!("cpu {:.0}°C", v));
    }
    if let Some(v) = snap.cpu.cur_mhz {
        parts.push(format!("cpu {}MHz", v));
    }
    if parts.is_empty() {
        "no readable AMD sensor".to_string()
    } else {
        parts.join(" | ")
    }
}
