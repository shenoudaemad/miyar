//! Sample sysfs trees.
//!
//! There is no AMD GPU on the machine this project was built on, so the sensor
//! readers are tested against trees like these. They are written from code
//! rather than committed as a hundred tiny files, and `miyar fixtures` writes
//! the same trees for anyone who wants to try the sensor path without the
//! hardware.
//!
//! The file names, units and value ranges follow what the kernel documents:
//! `Documentation/gpu/amdgpu/thermal.rst` (hwmon temp1..3, power1_*, fan1_*),
//! `Documentation/hwmon/k10temp.rst` (tempN_input / tempN_label) and the
//! cpufreq/amd-pstate sysfs attributes.

use std::fs;
use std::io;
use std::path::Path;

fn write(root: &Path, rel: &str, value: &str) -> io::Result<()> {
    let path = root.join(rel);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, format!("{}\n", value))
}

pub struct GpuSpec {
    pub card: &'static str,
    pub name: &'static str,
    pub device: &'static str,
    pub hwmon: &'static str,
    pub temps: [(&'static str, u32); 3],
    pub temp_crit: u32,
    pub power_avg_uw: u64,
    pub power_cap_uw: u64,
    pub power_cap_max_uw: u64,
    pub fan_rpm: u32,
    pub sclk: &'static [(u32, u32)],
    pub sclk_active: u32,
    pub mclk: &'static [(u32, u32)],
    pub mclk_active: u32,
    pub busy: u32,
    pub mem_busy: u32,
    pub perf_level: &'static str,
    pub pcie_current: &'static str,
    pub pcie_max: &'static str,
    pub vbios: &'static str,
    pub vram: u64,
}

pub struct CpuSpec {
    pub model: &'static str,
    pub vendor: &'static str,
    pub family: u32,
    pub threads: u32,
    pub scaling_driver: &'static str,
    pub governor: &'static str,
    pub cur_khz: u64,
    pub max_khz: u64,
    pub min_khz: u64,
    pub epp: &'static str,
    pub amd_pstate: Option<&'static str>,
    pub k10temp: Option<(&'static str, u32, &'static [u32])>,
}

pub struct Machine {
    pub dir: &'static str,
    pub os_pretty: &'static str,
    pub kernel: &'static str,
    pub amdgpu_module: Option<&'static str>,
    pub gpu: Option<GpuSpec>,
    pub non_amd_gpu: Option<(&'static str, &'static str)>,
    pub extra_hwmon: Option<(&'static str, &'static str, u32)>,
    pub cpu: CpuSpec,
}

const RX_7900_XTX: GpuSpec = GpuSpec {
    card: "card0",
    name: "Navi 31 [Radeon RX 7900 XTX]",
    device: "0x744c",
    hwmon: "hwmon3",
    temps: [("edge", 47000), ("junction", 52000), ("mem", 48000)],
    temp_crit: 100000,
    power_avg_uw: 52_000_000,
    power_cap_uw: 339_000_000,
    power_cap_max_uw: 400_000_000,
    fan_rpm: 1420,
    sclk: &[(0, 500), (1, 1500), (2, 2100), (3, 2400)],
    sclk_active: 3,
    mclk: &[(0, 96), (1, 1250)],
    mclk_active: 1,
    busy: 87,
    mem_busy: 41,
    perf_level: "auto",
    pcie_current: "16.0 GT/s PCIe",
    pcie_max: "16.0 GT/s PCIe",
    vbios: "113-D7020100-102",
    vram: 25_753_026_560,
};

const RX_7800_XT_CONSTRAINED: GpuSpec = GpuSpec {
    card: "card1",
    name: "Navi 32 [Radeon RX 7800 XT]",
    device: "0x747e",
    hwmon: "hwmon5",
    temps: [("edge", 88000), ("junction", 97000), ("mem", 86000)],
    temp_crit: 100000,
    power_avg_uw: 190_000_000,
    power_cap_uw: 200_000_000,
    power_cap_max_uw: 263_000_000,
    fan_rpm: 2450,
    sclk: &[(0, 500), (1, 1400), (2, 2430)],
    sclk_active: 1,
    mclk: &[(0, 97), (1, 1218)],
    mclk_active: 1,
    busy: 99,
    mem_busy: 76,
    perf_level: "low",
    pcie_current: "8.0 GT/s PCIe",
    pcie_max: "16.0 GT/s PCIe",
    vbios: "113-3E4710U-X01",
    vram: 17_163_091_968,
};

const RYZEN_9950X: CpuSpec = CpuSpec {
    model: "AMD Ryzen 9 9950X 16-Core Processor",
    vendor: "AuthenticAMD",
    family: 26,
    threads: 32,
    scaling_driver: "amd-pstate-epp",
    governor: "powersave",
    cur_khz: 4_200_000,
    max_khz: 5_700_000,
    min_khz: 400_000,
    epp: "balance_performance",
    amd_pstate: Some("active"),
    k10temp: Some(("hwmon4", 63500, &[58000, 59250])),
};

const RYZEN_5600X: CpuSpec = CpuSpec {
    model: "AMD Ryzen 5 5600X 6-Core Processor",
    vendor: "AuthenticAMD",
    family: 25,
    threads: 12,
    scaling_driver: "acpi-cpufreq",
    governor: "powersave",
    cur_khz: 2_200_000,
    max_khz: 4_650_000,
    min_khz: 2_200_000,
    epp: "",
    amd_pstate: None,
    k10temp: Some(("hwmon6", 71250, &[68250])),
};

const INTEL_12700K: CpuSpec = CpuSpec {
    model: "Intel(R) Core(TM) i7-12700K",
    vendor: "GenuineIntel",
    family: 6,
    threads: 20,
    scaling_driver: "intel_pstate",
    governor: "powersave",
    cur_khz: 3_600_000,
    max_khz: 5_000_000,
    min_khz: 800_000,
    epp: "balance_performance",
    amd_pstate: None,
    k10temp: None,
};

pub const MACHINES: [Machine; 3] = [
    Machine {
        dir: "rx7900xtx_9950x",
        os_pretty: "Arch Linux",
        kernel: "6.14.0-arch1",
        amdgpu_module: Some("6.14.0"),
        gpu: Some(RX_7900_XTX),
        non_amd_gpu: None,
        extra_hwmon: None,
        cpu: RYZEN_9950X,
    },
    Machine {
        dir: "rx7800xt_5600x_constrained",
        os_pretty: "Ubuntu 24.04.4 LTS",
        kernel: "6.8.0-51-generic",
        amdgpu_module: Some("6.8.12"),
        gpu: Some(RX_7800_XT_CONSTRAINED),
        non_amd_gpu: None,
        extra_hwmon: None,
        cpu: RYZEN_5600X,
    },
    Machine {
        dir: "no_amd",
        os_pretty: "Ubuntu 24.04.4 LTS",
        kernel: "6.8.0-51-generic",
        amdgpu_module: None,
        gpu: None,
        non_amd_gpu: Some(("card0", "0x56a0")),
        extra_hwmon: Some(("hwmon0", "coretemp", 45000)),
        cpu: INTEL_12700K,
    },
];

fn write_gpu(root: &Path, spec: &GpuSpec) -> io::Result<()> {
    let dev = format!("sys/class/drm/{}/device", spec.card);
    write(root, &format!("{}/vendor", dev), "0x1002")?;
    write(root, &format!("{}/device", dev), spec.device)?;
    write(
        root,
        &format!("{}/uevent", dev),
        &format!(
            "DRIVER=amdgpu\nPCI_CLASS=30000\nPCI_ID=1002:{}\nPCI_SUBSYS_ID=1002:{}\n",
            spec.device.trim_start_matches("0x"),
            spec.device.trim_start_matches("0x")
        ),
    )?;
    write(root, &format!("{}/product_name", dev), spec.name)?;
    write(root, &format!("{}/vbios_version", dev), spec.vbios)?;
    write(root, &format!("{}/mem_info_vram_total", dev), &spec.vram.to_string())?;
    write(root, &format!("{}/gpu_busy_percent", dev), &spec.busy.to_string())?;
    write(root, &format!("{}/mem_busy_percent", dev), &spec.mem_busy.to_string())?;
    write(root, &format!("{}/power_dpm_force_performance_level", dev), spec.perf_level)?;
    write(root, &format!("{}/current_link_speed", dev), spec.pcie_current)?;
    write(root, &format!("{}/max_link_speed", dev), spec.pcie_max)?;
    let sclk: Vec<String> = spec
        .sclk
        .iter()
        .map(|(i, f)| format!("{}: {}Mhz{}", i, f, if *i == spec.sclk_active { " *" } else { "" }))
        .collect();
    write(root, &format!("{}/pp_dpm_sclk", dev), &sclk.join("\n"))?;
    let mclk: Vec<String> = spec
        .mclk
        .iter()
        .map(|(i, f)| format!("{}: {}Mhz{}", i, f, if *i == spec.mclk_active { " *" } else { "" }))
        .collect();
    write(root, &format!("{}/pp_dpm_mclk", dev), &mclk.join("\n"))?;

    let hm = format!("{}/hwmon/{}", dev, spec.hwmon);
    write(root, &format!("{}/name", hm), "amdgpu")?;
    for (i, (label, value)) in spec.temps.iter().enumerate() {
        write(root, &format!("{}/temp{}_input", hm, i + 1), &value.to_string())?;
        write(root, &format!("{}/temp{}_label", hm, i + 1), label)?;
    }
    write(root, &format!("{}/temp1_crit", hm), &spec.temp_crit.to_string())?;
    write(root, &format!("{}/power1_average", hm), &spec.power_avg_uw.to_string())?;
    write(root, &format!("{}/power1_cap", hm), &spec.power_cap_uw.to_string())?;
    write(root, &format!("{}/power1_cap_max", hm), &spec.power_cap_max_uw.to_string())?;
    write(root, &format!("{}/fan1_input", hm), &spec.fan_rpm.to_string())?;
    write(root, &format!("{}/freq1_input", hm), "2400000000")?;
    Ok(())
}

fn write_cpu(root: &Path, spec: &CpuSpec) -> io::Result<()> {
    let mut cpuinfo = String::new();
    for i in 0..spec.threads {
        cpuinfo.push_str(&format!(
            "processor\t: {}\nvendor_id\t: {}\ncpu family\t: {}\nmodel\t\t: 2\n\
             model name\t: {}\nstepping\t: 0\ncpu MHz\t\t: 4200.000\n\n",
            i, spec.vendor, spec.family, spec.model
        ));
    }
    write(root, "proc/cpuinfo", cpuinfo.trim_end())?;

    let cf = "sys/devices/system/cpu/cpu0/cpufreq";
    write(root, &format!("{}/scaling_driver", cf), spec.scaling_driver)?;
    write(root, &format!("{}/scaling_governor", cf), spec.governor)?;
    write(root, &format!("{}/scaling_cur_freq", cf), &spec.cur_khz.to_string())?;
    write(root, &format!("{}/cpuinfo_max_freq", cf), &spec.max_khz.to_string())?;
    write(root, &format!("{}/cpuinfo_min_freq", cf), &spec.min_khz.to_string())?;
    if !spec.epp.is_empty() {
        write(root, &format!("{}/energy_performance_preference", cf), spec.epp)?;
    }
    if let Some(status) = spec.amd_pstate {
        write(root, "sys/devices/system/cpu/amd_pstate/status", status)?;
    }
    if let Some((hwmon, tctl, ccds)) = spec.k10temp {
        let hm = format!("sys/class/hwmon/{}", hwmon);
        write(root, &format!("{}/name", hm), "k10temp")?;
        write(root, &format!("{}/temp1_input", hm), &tctl.to_string())?;
        write(root, &format!("{}/temp1_label", hm), "Tctl")?;
        for (i, value) in ccds.iter().enumerate() {
            write(root, &format!("{}/temp{}_input", hm, i + 3), &value.to_string())?;
            write(root, &format!("{}/temp{}_label", hm, i + 3), &format!("Tccd{}", i + 1))?;
        }
    }
    Ok(())
}

/// Write one sample machine tree under `root`.
pub fn write_machine(root: &Path, machine: &Machine) -> io::Result<()> {
    write(
        root,
        "etc/os-release",
        &format!("NAME=\"{}\"\nPRETTY_NAME=\"{}\"\nID=fixture\n", machine.os_pretty, machine.os_pretty),
    )?;
    write(root, "proc/sys/kernel/osrelease", machine.kernel)?;
    if let Some(version) = machine.amdgpu_module {
        write(root, "sys/module/amdgpu/version", version)?;
    }
    if let Some(gpu) = &machine.gpu {
        write_gpu(root, gpu)?;
    }
    if let Some((card, device)) = machine.non_amd_gpu {
        let dev = format!("sys/class/drm/{}/device", card);
        write(root, &format!("{}/vendor", dev), "0x8086")?;
        write(root, &format!("{}/device", dev), device)?;
    }
    if let Some((hwmon, name, temp)) = machine.extra_hwmon {
        let hm = format!("sys/class/hwmon/{}", hwmon);
        write(root, &format!("{}/name", hm), name)?;
        write(root, &format!("{}/temp1_input", hm), &temp.to_string())?;
    }
    write_cpu(root, &machine.cpu)
}

/// Write all sample machines under `dir`, one subdirectory each.
pub fn write_all(dir: &Path) -> io::Result<Vec<String>> {
    let mut written = Vec::new();
    for machine in MACHINES.iter() {
        let root = dir.join(machine.dir);
        write_machine(&root, machine)?;
        written.push(root.display().to_string());
    }
    Ok(written)
}
